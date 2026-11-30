// SPDX-License-Identifier: LGPL-2.1-or-later
use super::{
    BoletoError, Cnab400TitleRecords, CnabFileBuilder, CnabRecordWidth, Date, FixedWidthRecord,
};

fn only_digits(value: &str) -> Result<String, BoletoError> {
    if value.bytes().all(|byte| byte.is_ascii_digit()) {
        Ok(value.to_owned())
    } else {
        Err(BoletoError::InvalidRecordField)
    }
}

fn date(value: Date) -> Result<String, BoletoError> {
    Date::new(value.year, value.month, value.day)?;
    Ok(format!(
        "{:02}{:02}{:02}",
        value.day,
        value.month,
        value.year.rem_euclid(100)
    ))
}

fn build_file(header: String, details: Vec<String>) -> Result<String, BoletoError> {
    let record_count = details
        .len()
        .checked_add(2)
        .filter(|count| *count <= 999_999)
        .ok_or(BoletoError::InvalidCnabRecord)?;
    let mut trailer = FixedWidthRecord::new(400);
    trailer.set(1, 1, "9", false, ' ')?;
    trailer.set(395, 6, &format!("{record_count:06}"), true, '0')?;

    let mut file = CnabFileBuilder::new(CnabRecordWidth::Cnab400);
    file.set_header(&header)?;
    for detail in details {
        file.push_detail(&detail)?;
    }
    file.set_trailer(&trailer.render(' ')?)?;
    file.finish()
}

/// Dados do header Itaú CNAB 400. O Itaú sobrescreve o header genérico da unit base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItauCnab400Header {
    pub agencia: String,
    pub conta: String,
    pub conta_dv: String,
    pub nome_beneficiario: String,
    pub data_geracao: Date,
}

impl ItauCnab400Header {
    pub fn record(&self) -> Result<String, BoletoError> {
        let mut record = FixedWidthRecord::new(400);
        record.set(1, 1, "0", false, ' ')?;
        record.set(2, 1, "1", false, ' ')?;
        record.set(3, 7, "REMESSA", false, ' ')?;
        record.set(10, 2, "01", false, ' ')?;
        record.set(12, 15, "COBRANCA", false, ' ')?;
        record.set(27, 4, &only_digits(&self.agencia)?, true, '0')?;
        record.set(31, 2, "00", false, ' ')?;
        record.set(33, 5, &only_digits(&self.conta)?, true, '0')?;
        record.set(38, 1, &self.conta_dv, true, '0')?;
        record.set(47, 30, &self.nome_beneficiario.to_uppercase(), false, ' ')?;
        record.set(77, 3, "341", true, '0')?;
        record.set(80, 15, "BANCO ITAU SA", false, ' ')?;
        record.set(95, 6, &date(self.data_geracao)?, false, ' ')?;
        record.set(395, 6, "000001", true, '0')?;
        record.render(' ')
    }
}

/// Monta arquivo de remessa Itaú CNAB 400 usando os registros bancários dos títulos.
pub struct ItauCnab400Remittance;

impl ItauCnab400Remittance {
    pub fn generate<T: Cnab400TitleRecords>(
        header: &ItauCnab400Header,
        titles: &[T],
    ) -> Result<String, BoletoError> {
        let mut details = Vec::new();
        for title in titles {
            details.extend(title.generate_cnab400_records(details.len() + 2)?);
        }
        build_file(header.record()?, details)
    }
}

/// Dados do header genérico CNAB 400 usados pelo Bradesco (TACBrBancoClass).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BradescoCnab400Header {
    pub codigo_cedente: String,
    pub nome_beneficiario: String,
    pub codigo_banco: String,
    pub nome_banco: String,
    pub data_geracao: Date,
    pub codigo_parametro_movimento: String,
    pub numero_remessa: u32,
}

impl BradescoCnab400Header {
    pub fn record(&self) -> Result<String, BoletoError> {
        if self.numero_remessa > 9_999_999 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        let mut record = FixedWidthRecord::new(400);
        record.set(1, 1, "0", false, ' ')?;
        record.set(2, 1, "1", false, ' ')?;
        record.set(3, 7, "REMESSA", false, ' ')?;
        record.set(10, 2, "01", false, ' ')?;
        record.set(12, 15, "COBRANCA", false, ' ')?;
        record.set(27, 20, &only_digits(&self.codigo_cedente)?, true, '0')?;
        record.set(47, 30, &self.nome_beneficiario.to_uppercase(), false, ' ')?;
        record.set(77, 3, &only_digits(&self.codigo_banco)?, true, '0')?;
        record.set(80, 15, &self.nome_banco.to_uppercase(), false, ' ')?;
        record.set(95, 6, &date(self.data_geracao)?, false, ' ')?;
        record.set(108, 3, &self.codigo_parametro_movimento, true, ' ')?;
        record.set(111, 7, &format!("{:07}", self.numero_remessa), true, '0')?;
        record.set(395, 6, "000001", true, '0')?;
        record.render(' ')
    }
}

/// Monta arquivo de remessa Bradesco CNAB 400 conforme header/trailer herdados do ACBr.
pub struct BradescoCnab400Remittance;

impl BradescoCnab400Remittance {
    pub fn generate<T: Cnab400TitleRecords>(
        header: &BradescoCnab400Header,
        titles: &[T],
    ) -> Result<String, BoletoError> {
        let mut details = Vec::new();
        for title in titles {
            details.extend(title.generate_cnab400_records(details.len() + 2)?);
        }
        build_file(header.record()?, details)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BradescoCnab400Titulo, ItauCnab400Titulo};

    fn date() -> Date {
        Date::new(2026, 11, 30).unwrap()
    }

    fn itau_title() -> ItauCnab400Titulo {
        ItauCnab400Titulo {
            tipo_beneficiario: "02".into(),
            documento_beneficiario: "12345678000199".into(),
            agencia: "1234".into(),
            conta: "12345".into(),
            conta_dv: "6".into(),
            carteira: "109".into(),
            numero_documento: "NF-1".into(),
            nosso_numero: "12345678".into(),
            ocorrencia: "01".into(),
            vencimento: date(),
            valor: 123.45,
            especie: "01".into(),
            aceite: "N".into(),
            data_documento: date(),
            instrucao1: "00".into(),
            instrucao2: "00".into(),
            juros_diario: 0.0,
            data_desconto: None,
            desconto: 0.0,
            iof: 0.0,
            abatimento: 0.0,
            tipo_sacado: "01".into(),
            documento_sacado: "12345678901".into(),
            nome_sacado: "PAGADOR".into(),
            endereco_sacado: "RUA UM".into(),
            bairro_sacado: "CENTRO".into(),
            cep_sacado: "89801000".into(),
            cidade_sacado: "CHAPECO".into(),
            uf_sacado: "SC".into(),
            mensagem_avalista: String::new(),
            data_mora: None,
            dias_protesto: 0,
            percentual_multa: 0.0,
            multa_valor_fixo: false,
            data_multa: None,
        }
    }

    fn bradesco_title() -> BradescoCnab400Titulo {
        BradescoCnab400Titulo {
            carteira: "09".into(),
            agencia: "1234".into(),
            conta: "12345".into(),
            conta_dv: "6".into(),
            controle_participante: "CTRL-1".into(),
            multa_indicador: false,
            multa_percentual: 0.0,
            nosso_numero: "12345678901".into(),
            nosso_numero_dv: "2".into(),
            desconto_antecipado_dia: 0.0,
            tipo_boleto: "1".into(),
            ocorrencia: "01".into(),
            numero_documento: "NF-1".into(),
            vencimento: date(),
            valor: 123.45,
            especie: "01".into(),
            data_documento: date(),
            protesto: "00".into(),
            juros_diario: 0.0,
            data_desconto: None,
            desconto: 0.0,
            mensagens_instrucao: vec![],
            data_desconto2: None,
            desconto2: 0.0,
            data_desconto3: None,
            desconto3: 0.0,
            avalista: None,
            iof: 0.0,
            abatimento: 0.0,
            tipo_sacado: "01".into(),
            documento_sacado: "12345678901".into(),
            nome_sacado: "PAGADOR".into(),
            endereco_sacado: "RUA UM".into(),
            mensagem_sacado: String::new(),
            cep_sacado: "89801000".into(),
            documento_beneficiario_final: String::new(),
            nome_beneficiario_final: String::new(),
            mensagem_cedente: String::new(),
            sequencial: 0,
            chave_nfe: None,
        }
    }

    fn assert_complete_file(file: &str, expected_details: usize) {
        assert!(file.ends_with("\r\n"));
        let lines: Vec<_> = file.trim_end_matches("\r\n").split("\r\n").collect();
        assert_eq!(lines.len(), expected_details + 2);
        assert!(lines.iter().all(|line| line.len() == 400));
        assert_eq!(&lines[0][..1], "0");
        assert_eq!(&lines[0][394..400], "000001");
        assert_eq!(&lines.last().unwrap()[..1], "9");
        assert_eq!(
            &lines.last().unwrap()[394..400],
            format!("{:06}", lines.len())
        );
    }

    #[test]
    fn itau_complete_remittance_has_header_details_and_trailer() {
        let header = ItauCnab400Header {
            agencia: "1234".into(),
            conta: "12345".into(),
            conta_dv: "6".into(),
            nome_beneficiario: "BENEFICIARIO".into(),
            data_geracao: date(),
        };
        let file = ItauCnab400Remittance::generate(&header, &[itau_title()]).unwrap();
        assert_complete_file(&file, 1);
        assert_eq!(&file[..9], "01REMESSA");
        assert_eq!(&file[..file.find("\r\n").unwrap()][76..79], "341");
    }

    #[test]
    fn bradesco_complete_remittance_has_header_details_and_trailer() {
        let header = BradescoCnab400Header {
            codigo_cedente: "12345".into(),
            nome_beneficiario: "BENEFICIARIO".into(),
            codigo_banco: "237".into(),
            nome_banco: "BRADESCO".into(),
            data_geracao: date(),
            codigo_parametro_movimento: " ".into(),
            numero_remessa: 42,
        };
        let file = BradescoCnab400Remittance::generate(&header, &[bradesco_title()]).unwrap();
        assert_complete_file(&file, 1);
        let header_line = file.split("\r\n").next().unwrap();
        assert_eq!(&header_line[76..79], "237");
        assert_eq!(&header_line[110..117], "0000042");
    }

    #[test]
    fn complete_remittances_keep_optional_records_in_sequence() {
        let itau_header = ItauCnab400Header {
            agencia: "1234".into(),
            conta: "12345".into(),
            conta_dv: "6".into(),
            nome_beneficiario: "BENEFICIARIO".into(),
            data_geracao: date(),
        };
        let mut itau = itau_title();
        itau.percentual_multa = 2.0;
        let itau_file = ItauCnab400Remittance::generate(&itau_header, &[itau]).unwrap();
        assert_complete_file(&itau_file, 2);
        let itau_lines: Vec<_> = itau_file.trim_end_matches("\r\n").split("\r\n").collect();
        assert_eq!(&itau_lines[1][..1], "1");
        assert_eq!(&itau_lines[2][..1], "2");
        assert_eq!(&itau_lines[2][394..400], "000003");

        let bradesco_header = BradescoCnab400Header {
            codigo_cedente: "12345".into(),
            nome_beneficiario: "BENEFICIARIO".into(),
            codigo_banco: "237".into(),
            nome_banco: "BRADESCO".into(),
            data_geracao: date(),
            codigo_parametro_movimento: " ".into(),
            numero_remessa: 42,
        };
        let mut bradesco = bradesco_title();
        bradesco.mensagens_instrucao = vec![String::new(), "INSTRUCAO".into()];
        let bradesco_file =
            BradescoCnab400Remittance::generate(&bradesco_header, &[bradesco]).unwrap();
        assert_complete_file(&bradesco_file, 2);
        let bradesco_lines: Vec<_> = bradesco_file
            .trim_end_matches("\r\n")
            .split("\r\n")
            .collect();
        assert_eq!(&bradesco_lines[1][..1], "1");
        assert_eq!(&bradesco_lines[2][..1], "2");
        assert_eq!(&bradesco_lines[2][394..400], "000003");
    }
}
