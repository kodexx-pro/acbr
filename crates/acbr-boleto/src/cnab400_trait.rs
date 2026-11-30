// SPDX-License-Identifier: LGPL-2.1-or-later
use super::{
    BoletoError, BradescoCnab400Titulo, CaixaCnab400Titulo, ItauCnab400Titulo,
    SantanderCnab400Titulo, SicoobCnab400Titulo, SicrediCnab400Titulo, UnicredRsCnab400Titulo,
    UnicredScCnab400Titulo,
};

/// Interface comum para gerar os registros CNAB 400 de um título.
/// `first_sequence` é o número (1-based) do primeiro registro deste título.
pub trait Cnab400TitleRecords {
    fn generate_cnab400_records(&self, first_sequence: usize) -> Result<Vec<String>, BoletoError>;
}

impl Cnab400TitleRecords for ItauCnab400Titulo {
    fn generate_cnab400_records(&self, first_sequence: usize) -> Result<Vec<String>, BoletoError> {
        if first_sequence == 0 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        self.registros(first_sequence)
    }
}

impl Cnab400TitleRecords for BradescoCnab400Titulo {
    fn generate_cnab400_records(&self, first_sequence: usize) -> Result<Vec<String>, BoletoError> {
        if first_sequence == 0 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        self.gerar_registros(first_sequence - 1)
    }
}

impl Cnab400TitleRecords for CaixaCnab400Titulo {
    fn generate_cnab400_records(&self, first_sequence: usize) -> Result<Vec<String>, BoletoError> {
        if first_sequence == 0 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        self.cnab400_records(first_sequence)
    }
}

impl Cnab400TitleRecords for SantanderCnab400Titulo {
    fn generate_cnab400_records(&self, first_sequence: usize) -> Result<Vec<String>, BoletoError> {
        if first_sequence == 0 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        self.cnab400_records(first_sequence)
    }
}

impl Cnab400TitleRecords for SicoobCnab400Titulo {
    fn generate_cnab400_records(&self, first_sequence: usize) -> Result<Vec<String>, BoletoError> {
        if first_sequence == 0 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        self.cnab400_records(first_sequence)
    }
}

impl Cnab400TitleRecords for SicrediCnab400Titulo {
    fn generate_cnab400_records(&self, first_sequence: usize) -> Result<Vec<String>, BoletoError> {
        if first_sequence == 0 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        self.cnab400_records(first_sequence)
    }
}

impl Cnab400TitleRecords for UnicredRsCnab400Titulo {
    fn generate_cnab400_records(&self, first_sequence: usize) -> Result<Vec<String>, BoletoError> {
        if first_sequence == 0 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        self.gerar_registros(first_sequence - 1)
    }
}

impl Cnab400TitleRecords for UnicredScCnab400Titulo {
    fn generate_cnab400_records(&self, first_sequence: usize) -> Result<Vec<String>, BoletoError> {
        if first_sequence == 0 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        self.gerar_registros(first_sequence - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Date;

    #[test]
    fn common_cnab400_contract_dispatches_itau_and_rejects_zero_sequence() {
        let title = ItauCnab400Titulo {
            tipo_beneficiario: "01".into(),
            documento_beneficiario: "12345678000199".into(),
            agencia: "1234".into(),
            conta: "12345".into(),
            conta_dv: "6".into(),
            carteira: "109".into(),
            numero_documento: "DOC-1".into(),
            nosso_numero: "12345678".into(),
            ocorrencia: "01".into(),
            vencimento: Date::new(2026, 12, 31).unwrap(),
            valor: 1.0,
            especie: "01".into(),
            aceite: "N".into(),
            data_documento: Date::new(2026, 11, 30).unwrap(),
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
            endereco_sacado: "RUA 1".into(),
            bairro_sacado: "CENTRO".into(),
            cep_sacado: "12345678".into(),
            cidade_sacado: "CIDADE".into(),
            uf_sacado: "SP".into(),
            mensagem_avalista: "".into(),
            data_mora: None,
            dias_protesto: 0,
            percentual_multa: 0.0,
            multa_valor_fixo: false,
            data_multa: None,
        };
        let records = Cnab400TitleRecords::generate_cnab400_records(&title, 4).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].len(), 400);
        assert_eq!(&records[0][394..400], "000004");
        assert_eq!(
            Cnab400TitleRecords::generate_cnab400_records(&title, 0),
            Err(BoletoError::InvalidCnabRecord)
        );
    }
}
