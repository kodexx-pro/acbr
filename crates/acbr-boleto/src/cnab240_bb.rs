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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BancoBrasilCnab240Remessa {
    /// Header do arquivo, header do lote, detalhes P/Q/R/S e trailers.
    pub registros: Vec<String>,
}

impl BancoBrasilCnab240Remessa {
    #[allow(clippy::too_many_arguments)]
    pub fn gerar(
        cedente: &BancoBrasilCnab400Cedente,
        carteira: &str,
        numero_remessa: u32,
        data_geracao: Date,
        hora_geracao: &str,
        versao_arquivo: u16,
        homologacao: bool,
        titulos: &[BancoBrasilCnab400Titulo],
    ) -> Result<Self, BoletoError> {
        let headers = BancoBrasilCnab240Headers::gerar(
            cedente,
            carteira,
            numero_remessa,
            data_geracao,
            hora_geracao,
            versao_arquivo,
            homologacao,
        )?;
        if titulos.len() > 99_997 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        let mut records = vec![headers.arquivo, headers.lote];
        let header_wallet = cnab_digits(carteira, 2)?;
        for title in titulos {
            if cnab_digits(&title.carteira, 2)? != header_wallet {
                return Err(BoletoError::InvalidRecordField);
            }
            let seq = records.len().saturating_sub(2);
            let details = detail_records(cedente, title, seq)?;
            records.extend(details);
        }
        let batch_count = records.len();
        let file_count = records.len() + 2;
        records.push(batch_trailer(batch_count)?);
        records.push(file_trailer(file_count)?);
        if records.iter().any(|r| r.len() != 240 || !r.is_ascii()) {
            return Err(BoletoError::InvalidCnabRecord);
        }
        Ok(Self { registros: records })
    }

    pub fn render(&self) -> Result<String, BoletoError> {
        if self.registros.len() < 4
            || self
                .registros
                .iter()
                .any(|r| r.len() != 240 || !r.is_ascii())
        {
            return Err(BoletoError::InvalidCnabRecord);
        }
        let mut output = self.registros.join("\r\n");
        output.push_str("\r\n");
        Ok(output)
    }
}

fn detail_records(
    cedente: &BancoBrasilCnab400Cedente,
    title: &BancoBrasilCnab400Titulo,
    first_sequence: usize,
) -> Result<Vec<String>, BoletoError> {
    let payer_document: String = title
        .pagador
        .documento
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let payer_kind = match payer_document.len() {
        11 => "1",
        14 => "2",
        _ => return Err(BoletoError::InvalidPayer),
    };
    let movement = cnab_movement(&title.ocorrencia)?;
    let agency = cnab_digits(&cedente.agencia, 5)?;
    let account = cnab_digits(&cedente.conta, 12)?;
    let our_number = format!("{}{}", title.nosso_numero, title.nosso_numero_dv);
    let our_number = fit(&our_number, 20, ' ', false)?;
    let wallet = cnab_digits(&title.carteira, 2)?;
    let wallet_kind = match wallet.as_str() {
        "11" | "12" => "1",
        "31" => "2",
        "51" => "4",
        _ => "7",
    };
    let document_number = cnab_ascii(&title.numero_documento)?;
    let due_date = date_ddmmyyyy(title.vencimento)?;
    let issue_date = date_ddmmyyyy(title.data_documento)?;
    let amount = cents_field(title.valor, 15)?;
    let interest_date = if title.juros_diario > 0.0 {
        due_date.clone()
    } else {
        "00000000".into()
    };
    let interest_amount = cents_field(title.juros_diario, 15)?;
    let (discount_code, discount_date) = match (&title.data_desconto, title.desconto > 0.0) {
        (Some(date), true) => ("1", date_ddmmyyyy(*date)?),
        (None, true) => ("3", "00000000".into()),
        _ => ("0", "00000000".into()),
    };
    let discount = cents_field(title.desconto, 15)?;
    let iof = cents_field(title.iof, 15)?;
    let rebate = cents_field(title.abatimento, 15)?;
    if title.dias_protesto > 99 {
        return Err(BoletoError::InvalidRecordField);
    }
    let delay_days = format!("{:02}", title.dias_protesto);
    let protest_code = if title.dias_protesto > 0 { "1" } else { "3" };

    let mut p = String::new();
    p.push_str("00100013");
    p.push_str(&sequence5(first_sequence + 1)?);
    p.push_str("P ");
    p.push_str(&movement);
    p.push_str(&agency);
    p.push_str(&fit(&cedente.agencia_dv, 1, '0', false)?);
    p.push_str(&account);
    p.push_str(&fit(&cedente.conta_dv, 1, '0', false)?);
    p.push(' ');
    p.push_str(&our_number);
    p.push_str(wallet_kind);
    p.push_str("1122");
    p.push_str(&fit(&document_number, 15, ' ', false)?);
    p.push_str(&due_date);
    p.push_str(&amount);
    p.push_str("00000 ");
    p.push_str(&species_code(&title.especie)?);
    p.push_str(if title.aceite { "A" } else { "N" });
    p.push_str(&issue_date);
    p.push_str(if title.juros_diario > 0.0 { "1" } else { "3" });
    p.push_str(&interest_date);
    p.push_str(&interest_amount);
    p.push_str(discount_code);
    p.push_str(&discount_date);
    p.push_str(&discount);
    p.push_str(&iof);
    p.push_str(&rebate);
    p.push_str(&fit(&title.controle_participante, 25, ' ', false)?);
    p.push_str(if title.dias_protesto > 0 {
        protest_code
    } else {
        "3"
    });
    p.push_str(if title.dias_protesto > 0 {
        &delay_days
    } else {
        "00"
    });
    p.push('0');
    p.push_str("000");
    p.push_str("09");
    p.push_str(&"0".repeat(10));
    p.push(' ');

    let payer_name = cnab_ascii(&title.pagador.nome)?;
    let address = cnab_ascii(&title.pagador.endereco)?;
    let neighborhood = cnab_ascii(&title.pagador.bairro)?;
    let city = cnab_ascii(&title.pagador.cidade)?;
    let state = cnab_ascii(&title.pagador.uf.to_uppercase())?;
    if state.len() != 2 {
        return Err(BoletoError::InvalidState);
    }
    let postal: String = title
        .pagador
        .cep
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let postal = cnab_digits(&postal, 8)?;
    let aval_document: String = title
        .avalista_documento
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let aval_kind = match aval_document.len() {
        0 => "0",
        11 => "1",
        14 => "2",
        _ => return Err(BoletoError::InvalidPayer),
    };
    let aval_document = if aval_document.is_empty() {
        "0".repeat(15)
    } else {
        cnab_digits(&aval_document, 15)?
    };
    let aval_name = cnab_ascii(&title.avalista_nome)?;
    let mut q = String::new();
    q.push_str("00100013");
    q.push_str(&sequence5(first_sequence + 2)?);
    q.push_str("Q ");
    q.push_str(&movement);
    q.push_str(payer_kind);
    q.push_str(&cnab_digits(&payer_document, 15)?);
    q.push_str(&fit(&payer_name, 40, ' ', false)?);
    q.push_str(&fit(&address, 40, ' ', false)?);
    q.push_str(&fit(&neighborhood, 15, ' ', false)?);
    q.push_str(&postal);
    q.push_str(&fit(&city, 15, ' ', false)?);
    q.push_str(&state);
    q.push_str(aval_kind);
    q.push_str(&aval_document);
    q.push_str(&fit(&aval_name, 40, ' ', false)?);
    q.push_str("000");
    q.push_str(&" ".repeat(20));
    q.push_str(&" ".repeat(8));

    let mut r = String::new();
    r.push_str("00100013");
    r.push_str(&sequence5(first_sequence + 3)?);
    r.push_str("R ");
    r.push_str(&movement);
    r.push_str(discount_code);
    r.push_str("00000000");
    r.push_str(&"0".repeat(15));
    r.push_str(discount_code);
    r.push_str("00000000");
    r.push_str(&"0".repeat(15));
    r.push_str(if title.multa_percentual > 0.0 {
        if title.multa_valor_fixo {
            "1"
        } else {
            "2"
        }
    } else {
        "0"
    });
    r.push_str(&match title.data_multa {
        Some(date) if title.multa_percentual > 0.0 => date_ddmmyyyy(date)?,
        _ => "00000000".into(),
    });
    r.push_str(&cents_field(title.multa_percentual, 15)?);
    r.push_str(&" ".repeat(10));
    r.push_str(&fit(&cnab_ascii(&title.mensagem)?, 40, ' ', false)?);
    r.push_str(&" ".repeat(60));
    r.push_str(&"0".repeat(8));
    r.push_str(&"0".repeat(24));
    r.push_str(&" ".repeat(9));

    let mut out = vec![p, q, r];
    if !title.pagador.email.is_empty() {
        let email = &title.pagador.email;
        let mut s = String::new();
        s.push_str("00100013");
        s.push_str(&sequence5(first_sequence + 4)?);
        s.push_str("S ");
        s.push_str(&movement);
        s.push_str("800");
        s.push_str(&fit(email, 140, ' ', false)?);
        s.push_str("00");
        s.push_str(&" ".repeat(78));
        out.push(s);
    }
    if out.iter().any(|record| record.len() != 240) {
        return Err(BoletoError::InvalidCnabRecord);
    }
    Ok(out)
}

fn batch_trailer(record_count: usize) -> Result<String, BoletoError> {
    let count = count6(record_count)?;
    let mut r = String::from("00100015");
    r.push_str(&" ".repeat(9));
    r.push_str(&count);
    r.push_str(&"0".repeat(6 + 17 + 6 + 17 + 6 + 17 + 6 + 17));
    r.push_str(&" ".repeat(8 + 117));
    Ok(r)
}

fn file_trailer(record_count: usize) -> Result<String, BoletoError> {
    let count = count6(record_count)?;
    let mut r = String::from("00199999");
    r.push_str(&" ".repeat(9));
    r.push_str("000001");
    r.push_str(&count);
    r.push_str(&" ".repeat(6 + 205));
    Ok(r)
}

fn cnab_movement(value: &str) -> Result<String, BoletoError> {
    let value = value.trim();
    if value.len() != 2 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(BoletoError::InvalidRecordField);
    }
    Ok(value.to_owned())
}

fn cnab_digits(value: &str, width: usize) -> Result<String, BoletoError> {
    let digits: String = value.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || digits.len() > width {
        return Err(BoletoError::InvalidRecordField);
    }
    Ok(format!("{digits:0>width$}"))
}

fn species_code(value: &str) -> Result<String, BoletoError> {
    let normalized = value.trim().to_ascii_uppercase();
    let code = match normalized.as_str() {
        "CH" => "01",
        "DM" => "02",
        "DMI" => "03",
        "DS" => "04",
        "DSI" => "05",
        "DR" => "06",
        "LC" => "07",
        "NCC" => "08",
        "NCE" => "09",
        "NCI" => "10",
        "NCR" => "11",
        "NP" => "12",
        "NPR" => "13",
        "TM" => "14",
        "TS" => "15",
        "NS" => "16",
        "RC" => "17",
        "FAT" => "18",
        "ND" => "19",
        "AP" => "20",
        "ME" => "21",
        "PC" => "22",
        numeric if numeric.len() == 2 && numeric.bytes().all(|b| b.is_ascii_digit()) => numeric,
        _ => return Err(BoletoError::InvalidRecordField),
    };
    Ok(code.to_owned())
}

fn cents_field(value: f64, width: usize) -> Result<String, BoletoError> {
    if !value.is_finite() || value < 0.0 {
        return Err(BoletoError::InvalidAmount);
    }
    let cents = (value * 100.0).round();
    if cents >= 10_f64.powi(width as i32) {
        return Err(BoletoError::InvalidAmount);
    }
    Ok(format!("{:0width$}", cents as u64, width = width))
}

fn date_ddmmyyyy(date: Date) -> Result<String, BoletoError> {
    Date::new(date.year, date.month, date.day)?;
    Ok(format!("{:02}{:02}{:04}", date.day, date.month, date.year))
}

fn sequence5(value: usize) -> Result<String, BoletoError> {
    if value == 0 || value > 99_999 {
        return Err(BoletoError::InvalidCnabRecord);
    }
    Ok(format!("{value:05}"))
}

fn count6(value: usize) -> Result<String, BoletoError> {
    if value > 999_999 {
        return Err(BoletoError::InvalidCnabRecord);
    }
    Ok(format!("{value:06}"))
}

fn cnab_ascii(value: &str) -> Result<String, BoletoError> {
    let value = remove_accents(&value.to_uppercase());
    if value.is_ascii() {
        Ok(value)
    } else {
        Err(BoletoError::InvalidRecordField)
    }
}

#[cfg(test)]
mod remittance_tests {
    use super::*;

    fn cedente() -> BancoBrasilCnab400Cedente {
        BancoBrasilCnab400Cedente {
            documento: "12.345.678/0001-99".into(),
            tipo_documento: "02".into(),
            agencia: "1234".into(),
            agencia_dv: "5".into(),
            conta: "12345678".into(),
            conta_dv: "9".into(),
            convenio: "123456".into(),
            nome: "EMPRESA TESTE".into(),
            modalidade: "1".into(),
        }
    }

    fn titulo() -> BancoBrasilCnab400Titulo {
        BancoBrasilCnab400Titulo {
            controle_participante: "CTRL-0001".into(),
            nosso_numero: "00012345678".into(),
            nosso_numero_dv: "9".into(),
            carteira: "17".into(),
            ocorrencia: "01".into(),
            numero_documento: "DOC-42".into(),
            vencimento: Date::new(2026, 12, 15).unwrap(),
            valor: 123.45,
            especie: "01".into(),
            aceite: false,
            data_documento: Date::new(2026, 11, 30).unwrap(),
            instrucao1: "00".into(),
            instrucao2: "00".into(),
            juros_diario: 0.0,
            data_desconto: None,
            desconto: 0.0,
            iof: 0.0,
            abatimento: 0.0,
            pagador: Pagador {
                nome: "PESSOA PAGADORA".into(),
                documento: "123.456.789-01".into(),
                endereco: "RUA CENTRAL, 10".into(),
                bairro: "CENTRO".into(),
                cidade: "CHAPECO".into(),
                uf: "SC".into(),
                cep: "89801000".into(),
                email: "payer@example.test".into(),
            },
            avalista_nome: String::new(),
            avalista_documento: String::new(),
            avalista_tipo_documento: String::new(),
            mensagem: "PAGUE ATE O VENCIMENTO".into(),
            dias_protesto: 0,
            permite_pagamento_parcial: None,
            multa_percentual: 0.0,
            multa_valor_fixo: false,
            data_multa: None,
        }
    }

    #[test]
    fn generates_bb_cnab240_segments_and_both_trailers() {
        let remittance = BancoBrasilCnab240Remessa::gerar(
            &cedente(),
            "17",
            42,
            Date::new(2026, 11, 30).unwrap(),
            "070809",
            87,
            true,
            &[titulo()],
        )
        .unwrap();
        assert_eq!(remittance.registros.len(), 8);
        assert!(remittance
            .registros
            .iter()
            .all(|r| r.len() == 240 && r.is_ascii()));
        for (index, segment) in ["P", "Q", "R", "S"].iter().enumerate() {
            let record = &remittance.registros[index + 2];
            assert_eq!(&record[13..14], *segment);
            assert_eq!(&record[8..13], &format!("{:05}", index + 1));
        }
        assert_eq!(&remittance.registros[2][57..62], "71122");
        assert_eq!(&remittance.registros[2][85..100], "000000000012345");
        assert_eq!(&remittance.registros[2][106..108], "01");
        assert_eq!(&remittance.registros[6][7..8], "5");
        assert_eq!(&remittance.registros[6][17..23], "000006");
        assert_eq!(&remittance.registros[7][7..8], "9");
        assert_eq!(&remittance.registros[7][23..29], "000008");
        assert!(remittance.registros[5].contains("payer@example.test"));
        let rendered = remittance.render().unwrap();
        assert!(rendered.ends_with("\r\n"));
        assert_eq!(rendered.split("\r\n").count(), 9);
    }

    #[test]
    fn sequences_multiple_titles_and_rejects_bad_payer() {
        let mut second = titulo();
        second.pagador.email.clear();
        let remittance = BancoBrasilCnab240Remessa::gerar(
            &cedente(),
            "17",
            42,
            Date::new(2026, 11, 30).unwrap(),
            "070809",
            30,
            false,
            &[titulo(), second.clone()],
        )
        .unwrap();
        assert_eq!(&remittance.registros[2][8..13], "00001");
        assert_eq!(&remittance.registros[5][8..13], "00004");
        assert_eq!(&remittance.registros[6][8..13], "00005");
        assert_eq!(&remittance.registros[7][8..13], "00006");
        second.pagador.documento = "123".into();
        assert_eq!(
            BancoBrasilCnab240Remessa::gerar(
                &cedente(),
                "17",
                42,
                Date::new(2026, 11, 30).unwrap(),
                "070809",
                30,
                false,
                &[second],
            ),
            Err(BoletoError::InvalidPayer)
        );
    }
}
