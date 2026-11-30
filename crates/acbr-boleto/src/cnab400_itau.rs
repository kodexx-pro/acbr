// SPDX-License-Identifier: LGPL-2.1-or-later
use super::{BoletoError, Date, FixedWidthRecord};

/// Campos prontos para serializar o detalhe CNAB 400 do Itaú.
///
/// Ocorrência, espécie, tipo de inscrição e códigos de instrução devem ser
/// resolvidos pelas regras do título antes de chamar `registros`.
#[derive(Debug, Clone, PartialEq)]
pub struct ItauCnab400Titulo {
    pub tipo_beneficiario: String,
    pub documento_beneficiario: String,
    pub agencia: String,
    pub conta: String,
    pub conta_dv: String,
    pub carteira: String,
    pub numero_documento: String,
    pub nosso_numero: String,
    pub ocorrencia: String,
    pub vencimento: Date,
    pub valor: f64,
    pub especie: String,
    pub aceite: String,
    pub data_documento: Date,
    pub instrucao1: String,
    pub instrucao2: String,
    pub juros_diario: f64,
    pub data_desconto: Option<Date>,
    pub desconto: f64,
    pub iof: f64,
    pub abatimento: f64,
    pub tipo_sacado: String,
    pub documento_sacado: String,
    pub nome_sacado: String,
    pub endereco_sacado: String,
    pub bairro_sacado: String,
    pub cep_sacado: String,
    pub cidade_sacado: String,
    pub uf_sacado: String,
    /// Mensagem de instrução já montada; máximo de 30 caracteres.
    pub mensagem_avalista: String,
    pub data_mora: Option<Date>,
    pub dias_protesto: u8,
    pub percentual_multa: f64,
    pub multa_valor_fixo: bool,
    pub data_multa: Option<Date>,
}

fn date(value: Option<Date>) -> String {
    value
        .map(|d| format!("{:02}{:02}{:02}", d.day, d.month, d.year.rem_euclid(100)))
        .unwrap_or_else(|| "000000".to_owned())
}

fn amount(value: f64, width: usize) -> Result<String, BoletoError> {
    if !value.is_finite() || value < 0.0 {
        return Err(BoletoError::InvalidRecordField);
    }
    let cents = (value * 100.0).round();
    if cents > 10_f64.powi(width as i32) - 1.0 {
        return Err(BoletoError::InvalidRecordField);
    }
    Ok(format!("{:0width$}", cents as u64, width = width))
}

fn ascii(value: &str) -> Result<String, BoletoError> {
    if !value.is_ascii() {
        return Err(BoletoError::InvalidRecordField);
    }
    Ok(value.to_uppercase())
}

fn digits(value: &str) -> Result<String, BoletoError> {
    let result: String = value.chars().filter(char::is_ascii_digit).collect();
    if result.len() != value.len() {
        return Err(BoletoError::InvalidRecordField);
    }
    Ok(result)
}

impl ItauCnab400Titulo {
    /// Gera o registro de detalhe Tipo 1 e, se houver multa, o complemento Tipo 2.
    pub fn registros(&self, primeiro_sequencial: usize) -> Result<Vec<String>, BoletoError> {
        let mut detail = FixedWidthRecord::new(400);
        let fields = [
            (1, 1, "1".to_owned(), false, ' '),
            (2, 2, digits(&self.tipo_beneficiario)?, true, '0'),
            (4, 14, digits(&self.documento_beneficiario)?, true, '0'),
            (18, 4, digits(&self.agencia)?, true, '0'),
            (22, 2, "00".to_owned(), false, ' '),
            (24, 5, digits(&self.conta)?, true, '0'),
            (29, 1, ascii(&self.conta_dv)?, false, ' '),
            (34, 4, "0000".to_owned(), false, ' '),
            (38, 25, ascii(&self.numero_documento)?, false, ' '),
            (63, 8, digits(&self.nosso_numero)?, true, '0'),
            (71, 13, "0000000000000".to_owned(), false, ' '),
            (84, 3, digits(&self.carteira)?, false, ' '),
            (108, 1, "I".to_owned(), false, ' '),
            (109, 2, digits(&self.ocorrencia)?, true, '0'),
            (111, 10, ascii(&self.numero_documento)?, false, ' '),
            (121, 6, date(Some(self.vencimento)), false, ' '),
            (127, 13, amount(self.valor, 13)?, true, '0'),
            (140, 3, "341".to_owned(), true, '0'),
            (143, 5, "00000".to_owned(), false, ' '),
            (148, 2, digits(&self.especie)?, true, '0'),
            (150, 1, ascii(&self.aceite)?, false, ' '),
            (151, 6, date(Some(self.data_documento)), false, ' '),
            (157, 2, digits(&self.instrucao1)?, true, '0'),
            (159, 2, digits(&self.instrucao2)?, true, '0'),
            (161, 13, amount(self.juros_diario, 13)?, true, '0'),
            (174, 6, date(self.data_desconto), false, ' '),
            (180, 13, amount(self.desconto, 13)?, true, '0'),
            (193, 13, amount(self.iof, 13)?, true, '0'),
            (206, 13, amount(self.abatimento, 13)?, true, '0'),
            (219, 2, digits(&self.tipo_sacado)?, true, '0'),
            (221, 14, digits(&self.documento_sacado)?, true, '0'),
            (235, 30, ascii(&self.nome_sacado)?, false, ' '),
            (275, 40, ascii(&self.endereco_sacado)?, false, ' '),
            (315, 12, ascii(&self.bairro_sacado)?, false, ' '),
            (327, 8, digits(&self.cep_sacado)?, true, '0'),
            (335, 15, ascii(&self.cidade_sacado)?, false, ' '),
            (350, 2, ascii(&self.uf_sacado)?, false, ' '),
            (352, 30, ascii(&self.mensagem_avalista)?, false, ' '),
            (386, 6, date(self.data_mora), false, ' '),
            (392, 2, format!("{:02}", self.dias_protesto), true, '0'),
            (395, 6, format!("{:06}", primeiro_sequencial), true, '0'),
        ];
        for (start, width, value, right, pad) in fields {
            detail.set(start, width, &value, right, pad)?;
        }

        let mut records = vec![detail.render(' ')?];
        if self.percentual_multa > 0.0 {
            let mut penalty = FixedWidthRecord::new(400);
            penalty.set(1, 1, "2", false, ' ')?;
            penalty.set(
                2,
                1,
                if self.multa_valor_fixo { "1" } else { "2" },
                false,
                ' ',
            )?;
            penalty.set(3, 8, &date_yyyymmdd(self.data_multa), false, ' ')?;
            penalty.set(11, 13, &amount(self.percentual_multa, 13)?, true, '0')?;
            penalty.set(
                395,
                6,
                &format!("{:06}", primeiro_sequencial + 1),
                true,
                '0',
            )?;
            records.push(penalty.render(' ')?);
        }
        Ok(records)
    }
}

fn date_yyyymmdd(value: Option<Date>) -> String {
    value
        .map(|d| format!("{:04}{:02}{:02}", d.year, d.month, d.day))
        .unwrap_or_else(|| "00000000".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title() -> ItauCnab400Titulo {
        ItauCnab400Titulo {
            tipo_beneficiario: "01".into(),
            documento_beneficiario: "12345678000199".into(),
            agencia: "1234".into(),
            conta: "12345".into(),
            conta_dv: "6".into(),
            carteira: "109".into(),
            numero_documento: "DOC-42".into(),
            nosso_numero: "12345678".into(),
            ocorrencia: "01".into(),
            vencimento: Date::new(2026, 12, 31).unwrap(),
            valor: 123.45,
            especie: "01".into(),
            aceite: "N".into(),
            data_documento: Date::new(2026, 11, 30).unwrap(),
            instrucao1: "00".into(),
            instrucao2: "00".into(),
            juros_diario: 0.50,
            data_desconto: None,
            desconto: 0.0,
            iof: 0.0,
            abatimento: 0.0,
            tipo_sacado: "01".into(),
            documento_sacado: "12345678901".into(),
            nome_sacado: "JOAO DA SILVA".into(),
            endereco_sacado: "RUA A, 12".into(),
            bairro_sacado: "CENTRO".into(),
            cep_sacado: "12345678".into(),
            cidade_sacado: "SAO PAULO".into(),
            uf_sacado: "SP".into(),
            mensagem_avalista: "PAGAR ATE VENCIMENTO".into(),
            data_mora: None,
            dias_protesto: 5,
            percentual_multa: 0.0,
            multa_valor_fixo: false,
            data_multa: None,
        }
    }

    #[test]
    fn itau_cnab400_detail_respects_manual_positions_and_width() {
        let record = title().registros(7).unwrap().remove(0);
        assert_eq!(record.len(), 400);
        assert_eq!(&record[0..1], "1");
        assert_eq!(&record[17..21], "1234");
        assert_eq!(&record[62..70], "12345678");
        assert_eq!(&record[120..126], "311226");
        assert_eq!(&record[126..139], "0000000012345");
        assert_eq!(&record[394..400], "000007");
    }

    #[test]
    fn itau_cnab400_adds_penalty_record_with_next_sequence() {
        let mut title = title();
        title.percentual_multa = 2.0;
        title.data_multa = Some(Date::new(2027, 1, 1).unwrap());
        let records = title.registros(10).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(&records[1][..2], "22");
        assert_eq!(&records[1][2..10], "20270101");
        assert_eq!(&records[1][10..23], "0000000000200");
        assert_eq!(&records[1][394..400], "000011");
    }

    #[test]
    fn itau_cnab400_rejects_overflow_and_invalid_money() {
        let mut oversized = title();
        oversized.numero_documento = "DOCUMENTO-MUITO-LONGO-PARA-O-CAMPO".into();
        assert_eq!(oversized.registros(1), Err(BoletoError::InvalidRecordField));
        let mut invalid_money = title();
        invalid_money.valor = f64::NAN;
        assert_eq!(
            invalid_money.registros(1),
            Err(BoletoError::InvalidRecordField)
        );
    }
}
