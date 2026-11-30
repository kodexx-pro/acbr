// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BancoBrasilCnab240Headers {
    pub arquivo: String,
    pub lote: String,
}

impl BancoBrasilCnab240Headers {
    pub fn gerar(
        cedente: &BancoBrasilCnab400Cedente,
        carteira: &str,
        numero_remessa: u32,
        data_geracao: Date,
        hora_geracao: &str,
        versao_arquivo: u16,
        homologacao: bool,
    ) -> Result<Self, BoletoError> {
        let date = format!(
            "{:02}{:02}{:04}",
            data_geracao.day, data_geracao.month, data_geracao.year
        );
        Date::new(data_geracao.year, data_geracao.month, data_geracao.day)?;
        if hora_geracao.len() != 6 || !hora_geracao.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BoletoError::InvalidRecordField);
        }
        if numero_remessa > 999_999 {
            return Err(BoletoError::InvalidRecordField);
        }
        let version = match versao_arquivo {
            30 | 40 | 80 | 82 | 83 | 84 | 87 => versao_arquivo,
            _ => 30,
        };
        let batch_version = match version {
            30 => 20,
            40 => 30,
            80 => 40,
            82 => 41,
            83 => 42,
            84 => 43,
            87 => 45,
            _ => 0,
        };
        let kind = match cedente.tipo_documento.as_str() {
            "01" => "1",
            "02" => "2",
            _ => return Err(BoletoError::InvalidPayer),
        };
        let doc: String = cedente
            .documento
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        let convenio = cedente.convenio.trim();
        let agency: String = cedente
            .agencia
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        let account: String = cedente
            .conta
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        let wallet = numeric_field(carteira, 2)?;
        let modality = numeric_field(cedente.modalidade.trim(), 3)?;
        let agency_digit = fit(&cedente.agencia_dv, 1, '0', false)?;
        let account_digit = fit(&cedente.conta_dv, 1, '0', false)?;
        let name = remove_accents(&cedente.nome.to_uppercase());
        let bank_name = "BANCO DO BRASIL";

        let mut file = String::new();
        file.push_str("00100000");
        file.push_str(&" ".repeat(9));
        file.push_str(kind);
        file.push_str(&numeric_field(&doc, 14)?);
        file.push_str(&numeric_field(convenio, 9)?);
        file.push_str("0014");
        file.push_str(&wallet);
        file.push_str(&modality);
        file.push_str("  ");
        file.push_str(&numeric_field(&agency, 5)?);
        file.push_str(&agency_digit);
        file.push_str(&numeric_field(&account, 12)?);
        file.push_str(&account_digit);
        file.push(' ');
        file.push_str(&fit(&name, 30, ' ', false)?);
        file.push_str(&fit(bank_name, 30, ' ', false)?);
        file.push_str(&" ".repeat(10));
        file.push('1');
        file.push_str(&date);
        file.push_str(hora_geracao);
        file.push_str(&format!("{numero_remessa:06}"));
        file.push_str(&format!("{version:03}"));
        file.push_str("00000");
        file.push_str(&" ".repeat(20));
        file.push_str(&"0".repeat(20));
        file.push_str(&" ".repeat(11));
        file.push_str(if version == 30 { "CSP" } else { "   " });
        file.push_str(if version == 30 { "000" } else { "   " });
        file.push_str("  ");
        file.push_str(&" ".repeat(10));

        let mut batch = String::new();
        batch.push_str("00100011R01  ");
        batch.push_str(&format!("{batch_version:03}"));
        batch.push(' ');
        batch.push_str(kind);
        batch.push_str(&numeric_field(&doc, 15)?);
        batch.push_str(&numeric_field(convenio, 9)?);
        batch.push_str("0014");
        batch.push_str(&wallet);
        batch.push_str(&modality);
        batch.push_str(if homologacao { "TS" } else { "  " });
        batch.push_str(&numeric_field(&agency, 5)?);
        batch.push_str(&agency_digit);
        batch.push_str(&numeric_field(&account, 12)?);
        batch.push_str(&account_digit);
        batch.push(' ');
        batch.push_str(&fit(&name, 30, ' ', false)?);
        batch.push_str(&" ".repeat(80));
        batch.push_str(&format!("{numero_remessa:08}"));
        batch.push_str(&date);
        batch.push_str(&"0".repeat(8));
        batch.push_str(&" ".repeat(33));

        if file.len() != 240 || batch.len() != 240 || !file.is_ascii() || !batch.is_ascii() {
            return Err(BoletoError::InvalidCnabRecord);
        }
        Ok(Self {
            arquivo: file,
            lote: batch,
        })
    }
}

fn fit(value: &str, width: usize, pad: char, right: bool) -> Result<String, BoletoError> {
    if !value.is_ascii() || value.len() > width {
        return Err(BoletoError::InvalidRecordField);
    }
    Ok(format_field(value, width, right, pad))
}

fn remove_accents(value: &str) -> String {
    value
        .chars()
        .map(|c| match c {
            'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
            'É' | 'È' | 'Ê' | 'Ë' => 'E',
            'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
            'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
            'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
            'Ç' => 'C',
            'Ñ' => 'N',
            _ => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cedente() -> BancoBrasilCnab400Cedente {
        BancoBrasilCnab400Cedente {
            documento: "12.345.678/0001-99".into(),
            tipo_documento: "02".into(),
            agencia: "1234".into(),
            agencia_dv: "5".into(),
            conta: "12345678".into(),
            conta_dv: "9".into(),
            convenio: "123456789".into(),
            nome: "EMPRESA SÃO JOSÉ".into(),
            modalidade: "1".into(),
        }
    }

    #[test]
    fn generates_bb_cnab240_file_and_batch_headers() {
        let headers = BancoBrasilCnab240Headers::gerar(
            &cedente(),
            "17",
            42,
            Date::new(2026, 11, 30).unwrap(),
            "070809",
            87,
            true,
        )
        .unwrap();
        assert_eq!(headers.arquivo.len(), 240);
        assert_eq!(headers.lote.len(), 240);
        assert!(headers.arquivo.starts_with("00100000 "));
        assert_eq!(&headers.arquivo[163..166], "087");
        assert_eq!(&headers.lote[13..16], "045");
        assert_eq!(&headers.lote[51..53], "TS");
        assert!(headers.arquivo.contains("EMPRESA SAO JOSE"));
    }

    #[test]
    fn defaults_unknown_cnab240_version_and_checks_timestamp() {
        let headers = BancoBrasilCnab240Headers::gerar(
            &cedente(),
            "17",
            42,
            Date::new(2026, 11, 30).unwrap(),
            "070809",
            99,
            false,
        )
        .unwrap();
        assert_eq!(&headers.arquivo[163..166], "030");
        assert_eq!(&headers.lote[13..16], "020");
        assert_eq!(&headers.arquivo[222..225], "CSP");
        assert_eq!(
            BancoBrasilCnab240Headers::gerar(
                &cedente(),
                "17",
                42,
                Date::new(2026, 11, 30).unwrap(),
                "7am",
                30,
                false,
            ),
            Err(BoletoError::InvalidRecordField)
        );
    }
}
