// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;

/// Regras de campo livre do Sicredi (748), a partir de ACBrBancoSicredi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SicrediLayout {
    pub modalidade: String,
    pub codigo_geracao: String,
    pub agencia: String,
    pub digito_agencia: String,
    pub codigo_cedente: String,
    /// Indica que a cooperativa é responsável por gerar o nosso número.
    pub emissao_banco: bool,
}

impl SicrediLayout {
    fn nosso_numero_base(&self, title: &Titulo) -> Result<String, BoletoError> {
        let nn: String = title
            .nosso_numero
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        if nn.is_empty() || (self.emissao_banco && nn == "00000") {
            return Err(BoletoError::InvalidFreeField);
        }
        let nn = if nn.len() > 5 {
            &nn[nn.len() - 5..]
        } else {
            nn.as_str()
        };
        let nn = numeric_field(nn, 5)?;
        if !self.codigo_geracao.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BoletoError::InvalidFreeField);
        }
        if self.emissao_banco && self.codigo_geracao.len() == 3 {
            Ok(format!("{}{}{}", &self.codigo_geracao[0..3], nn, ""))
        } else {
            let date = title.data_documento.ok_or(BoletoError::InvalidDate)?;
            Ok(format!(
                "{:02}{}{}",
                date.year.rem_euclid(100),
                self.codigo_geracao,
                nn
            ))
        }
    }

    pub fn digito_nosso_numero(&self, title: &Titulo) -> Result<u8, BoletoError> {
        let agency = numeric_field(&self.agencia, 4)?;
        let agency_digit = self.agency_digit()?;
        let creditor = numeric_field(&self.codigo_cedente, 5)?;
        let nn = self.nosso_numero_base(title)?;
        sicredi_modulo11(&format!("{agency}{agency_digit}{creditor}{nn}"))
    }

    fn agency_digit(&self) -> Result<String, BoletoError> {
        if self.digito_agencia.bytes().any(|b| b.is_ascii_alphabetic()) {
            return Ok("00".into());
        }
        let digits: String = self
            .digito_agencia
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        numeric_field(&digits, 2)
    }
}

impl BankLayout for SicrediLayout {
    fn bank_code(&self) -> &str {
        "748"
    }

    fn free_field(&self, title: &Titulo) -> Result<String, BoletoError> {
        let trimmed_modality = self.modalidade.trim();
        let modality = if trimmed_modality.is_empty() {
            "1"
        } else if trimmed_modality.is_ascii() {
            &trimmed_modality[..1]
        } else {
            return Err(BoletoError::InvalidFreeField);
        };
        if !modality.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BoletoError::InvalidFreeField);
        }
        let nn = self.nosso_numero_base(title)?;
        let dv = self.digito_nosso_numero(title)?;
        let mut base = String::new();
        base.push_str(modality);
        base.push('1');
        base.push_str(&nn);
        base.push_str(&char::from(b'0' + dv).to_string());
        base.push_str(&numeric_field(&self.agencia, 4)?);
        base.push_str(&self.agency_digit()?);
        base.push_str(&numeric_field(&self.codigo_cedente, 5)?);
        base.push_str("10");
        let field_dv = sicredi_modulo11(&base)?;
        base.push(char::from(b'0' + field_dv));
        if base.len() != 25 {
            return Err(BoletoError::InvalidFreeField);
        }
        Ok(base)
    }

    fn calculate_nosso_numero_dv(&self, title: &Titulo) -> Result<Option<String>, BoletoError> {
        Ok(Some(self.digito_nosso_numero(title)?.to_string()))
    }
}

fn sicredi_modulo11(digits: &str) -> Result<u8, BoletoError> {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(BoletoError::InvalidFreeField);
    }
    let mut weight = 2u32;
    let mut sum = 0u32;
    for byte in digits.bytes().rev() {
        sum += u32::from(byte - b'0') * weight;
        weight = if weight == 9 { 2 } else { weight + 1 };
    }
    let remainder = sum % 11;
    Ok(if remainder < 2 {
        0
    } else {
        (11 - remainder) as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(number: &str, date: Date) -> Titulo {
        Titulo {
            nosso_numero: number.into(),
            numero_documento: "DOC-1".into(),
            especie: "DM".into(),
            aceite: false,
            data_documento: Some(date),
            data_processamento: None,
            vencimento: Date::new(2026, 12, 15).unwrap(),
            valor: 123.45,
            carteira: "1".into(),
            instrucoes: vec![],
            pagador: Pagador::default(),
        }
    }

    fn layout(emissao_banco: bool) -> SicrediLayout {
        SicrediLayout {
            modalidade: String::new(),
            codigo_geracao: "1".into(),
            agencia: "1234".into(),
            digito_agencia: "1".into(),
            codigo_cedente: "12345".into(),
            emissao_banco,
        }
    }

    #[test]
    fn builds_sicredi_free_field_and_barcode_for_client_issued_title() {
        let title = title("54321", Date::new(2024, 3, 15).unwrap());
        let layout = layout(false);
        assert_eq!(layout.digito_nosso_numero(&title).unwrap(), 6);
        assert_eq!(
            layout.calculate_nosso_numero_dv(&title).unwrap(),
            Some("6".into())
        );
        assert_eq!(
            layout.free_field(&title).unwrap(),
            "1124154321612340112345100"
        );
        let barcode = layout.barcode(&title).unwrap();
        assert_eq!(barcode.len(), 44);
        assert!(validar_codigo_barras(&barcode).unwrap());
        let line = linha_digitavel(&barcode).unwrap();
        assert_eq!(line.chars().filter(|c| c.is_ascii_digit()).count(), 47);
    }

    #[test]
    fn builds_sicredi_bank_issued_number_and_normalizes_agency_digit() {
        let title = title("54321", Date::new(2024, 3, 15).unwrap());
        let mut layout = layout(true);
        layout.codigo_geracao = "123".into();
        layout.digito_agencia = "A".into();
        assert_eq!(layout.digito_nosso_numero(&title).unwrap(), 2);
        let field = layout.free_field(&title).unwrap();
        assert_eq!(field.len(), 25);
        assert_eq!(field, "1112354321212340012345101");
        assert_eq!(field.get(15..17), Some("00"));
    }

    #[test]
    fn rejects_missing_sicredi_data() {
        let title = title("", Date::new(2024, 3, 15).unwrap());
        assert_eq!(
            layout(false).free_field(&title),
            Err(BoletoError::InvalidFreeField)
        );
    }
}
