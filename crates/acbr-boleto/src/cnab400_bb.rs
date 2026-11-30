// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;

fn fit(value: &str, width: usize, pad: char, right: bool) -> Result<String, BoletoError> {
    if !value.is_ascii() || !pad.is_ascii() || value.len() > width {
        return Err(BoletoError::InvalidRecordField);
    }
    Ok(format_field(value, width, right, pad))
}

fn numeric(value: &str, width: usize) -> Result<String, BoletoError> {
    if !value.bytes().all(|b| b.is_ascii_digit()) || value.len() > width {
        return Err(BoletoError::InvalidRecordField);
    }
    fit(value, width, '0', true)
}

fn date_ddmmyy(date: Date) -> Result<String, BoletoError> {
    Date::new(date.year, date.month, date.day)?;
    Ok(format!(
        "{:02}{:02}{:02}",
        date.day,
        date.month,
        date.year.rem_euclid(100)
    ))
}

fn amount_cents(value: f64, width: usize) -> Result<String, BoletoError> {
    if !value.is_finite() || value < 0.0 {
        return Err(BoletoError::InvalidAmount);
    }
    let cents = (value * 100.0).round();
    if cents > 10_f64.powi(width as i32) - 1.0 {
        return Err(BoletoError::InvalidAmount);
    }
    Ok(format!("{:0width$}", cents as u64, width = width))
}

fn sequence(value: usize) -> Result<String, BoletoError> {
    if value == 0 || value > 999_999 {
        return Err(BoletoError::InvalidCnabRecord);
    }
    Ok(format!("{value:06}"))
}

fn cpf_cnpj(value: &str, width: usize) -> Result<String, BoletoError> {
    let digits: String = value.chars().filter(|c| c.is_ascii_digit()).collect();
    numeric(&digits, width)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BancoBrasilCnab400Cedente {
    pub documento: String,
    /// 01 pessoa física, 02 pessoa jurídica.
    pub tipo_documento: String,
    pub agencia: String,
    pub agencia_dv: String,
    pub conta: String,
    pub conta_dv: String,
    pub convenio: String,
    pub nome: String,
    pub modalidade: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BancoBrasilCnab400Titulo {
    pub controle_participante: String,
    pub nosso_numero: String,
    pub nosso_numero_dv: String,
    pub carteira: String,
    /// Código de ocorrência CNAB BB: normalmente 01 para entrada.
    pub ocorrencia: String,
    pub numero_documento: String,
    pub vencimento: Date,
    pub valor: f64,
    /// Código de espécie CNAB (por exemplo, 01 = DM).
    pub especie: String,
    pub aceite: bool,
    pub data_documento: Date,
    pub instrucao1: String,
    pub instrucao2: String,
    pub juros_diario: f64,
    pub data_desconto: Option<Date>,
    pub desconto: f64,
    pub iof: f64,
    pub abatimento: f64,
    pub pagador: Pagador,
    pub avalista_nome: String,
    pub avalista_documento: String,
    /// 01 pessoa física, 02 pessoa jurídica.
    pub avalista_tipo_documento: String,
    pub mensagem: String,
    pub dias_protesto: u8,
    pub permite_pagamento_parcial: Option<bool>,
    pub multa_percentual: f64,
    pub multa_valor_fixo: bool,
    pub data_multa: Option<Date>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BancoBrasilCnab400Remessa {
    pub registros: Vec<String>,
}

impl BancoBrasilCnab400Remessa {
    pub fn gerar(
        cedente: &BancoBrasilCnab400Cedente,
        data_geracao: Date,
        numero_remessa: u32,
        titulos: &[BancoBrasilCnab400Titulo],
    ) -> Result<Self, BoletoError> {
        let mut records = vec![Self::header(cedente, data_geracao, numero_remessa)?];
        for title in titulos {
            let seq = records.len() + 1;
            records.push(Self::detail(cedente, title, seq)?);
            if title.ocorrencia == "01" {
                records.push(Self::penalty(title, records.len() + 1)?);
            }
            if !title.pagador.email.is_empty() {
                records.push(Self::email(title, records.len() + 1)?);
            }
        }
        let trailer = Self::trailer(records.len() + 1)?;
        records.push(trailer);
        if records.iter().any(|r| r.len() != 400 || !r.is_ascii()) {
            return Err(BoletoError::InvalidCnabRecord);
        }
        Ok(Self { registros: records })
    }

    pub fn render(&self) -> Result<String, BoletoError> {
        let mut file = CnabFileBuilder::new(CnabRecordWidth::Cnab400);
        let header = self
            .registros
            .first()
            .ok_or(BoletoError::InvalidCnabOrder)?;
        let trailer = self.registros.last().ok_or(BoletoError::InvalidCnabOrder)?;
        file.set_header(header)?;
        for record in &self.registros[1..self.registros.len() - 1] {
            file.push_detail(record)?;
        }
        file.set_trailer(trailer)?;
        file.finish()
    }

    fn header(
        cedente: &BancoBrasilCnab400Cedente,
        date: Date,
        remittance: u32,
    ) -> Result<String, BoletoError> {
        let convenio = cedente.convenio.trim();
        if convenio.is_empty()
            || !convenio.bytes().all(|b| b.is_ascii_digit())
            || remittance > 9_999_999
        {
            return Err(BoletoError::InvalidRecordField);
        }
        let large_agreement = convenio.len() > 6;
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
        let bank = "BANCODOBRASIL";
        let mut r = String::new();
        r.push_str("01REMESSA01");
        r.push_str(&fit("COBRANCA", 15, ' ', false)?);
        r.push_str(&numeric(&agency, 4)?);
        r.push_str(&fit(&cedente.agencia_dv, 1, ' ', false)?);
        r.push_str(&numeric(&account, 8)?);
        r.push_str(&fit(&cedente.conta_dv, 1, ' ', false)?);
        if large_agreement {
            r.push_str("000000");
        } else {
            r.push_str(&numeric(convenio, 6)?);
        }
        r.push_str(&fit(&cedente.nome.to_uppercase(), 30, ' ', false)?);
        r.push_str("001");
        r.push_str(&fit(bank, 15, ' ', false)?);
        r.push_str(&date_ddmmyy(date)?);
        r.push_str(&format!("{remittance:07}"));
        if large_agreement {
            r.push_str(&" ".repeat(22));
            r.push_str(&numeric(convenio, 7)?);
            r.push_str(&" ".repeat(258));
        } else {
            r.push_str(&" ".repeat(287));
        }
        r.push_str(&sequence(1)?);
        if r.len() != 400 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        Ok(r.to_uppercase())
    }

    fn detail(
        cedente: &BancoBrasilCnab400Cedente,
        title: &BancoBrasilCnab400Titulo,
        seq: usize,
    ) -> Result<String, BoletoError> {
        let large = cedente.convenio.trim().len() > 6;
        let cedente_document: String = cedente
            .documento
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        let payer_document: String = title
            .pagador
            .documento
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        if !matches!(cedente.tipo_documento.as_str(), "01" | "02")
            || !matches!(cedente_document.len(), 11 | 14)
            || !matches!(payer_document.len(), 11 | 14)
        {
            return Err(BoletoError::InvalidPayer);
        }
        if title.pagador.nome.trim().is_empty()
            || title.pagador.uf.len() != 2
            || !title.pagador.uf.bytes().all(|b| b.is_ascii_alphabetic())
        {
            return Err(BoletoError::InvalidPayer);
        }
        let avalista_document: String = title
            .avalista_documento
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        if !avalista_document.is_empty()
            && (!matches!(avalista_document.len(), 11 | 14)
                || !matches!(title.avalista_tipo_documento.as_str(), "01" | "02"))
        {
            return Err(BoletoError::InvalidPayer);
        }
        let cep_digits: String = title
            .pagador
            .cep
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        if cep_digits.len() != 8 {
            return Err(BoletoError::InvalidPostalCode);
        }
        let account = cpf_cnpj(&cedente.documento, 14)?;
        let agreement = cedente.convenio.trim();
        let agency: String = cedente
            .agencia
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        let account_number: String = cedente
            .conta
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        let mut r = String::new();
        r.push_str(if large { "7" } else { "1" });
        r.push_str(&fit(&cedente.tipo_documento, 2, '0', true)?);
        r.push_str(&account);
        r.push_str(&numeric(&agency, 4)?);
        r.push_str(&fit(&cedente.agencia_dv, 1, ' ', false)?);
        r.push_str(&numeric(&account_number, 8)?);
        r.push_str(&fit(&cedente.conta_dv, 1, ' ', false)?);
        if large {
            r.push_str(&numeric(agreement, 7)?);
        } else if agreement.len() == 4 {
            r.push_str(&numeric(agreement, 6)?);
        } else {
            r.push_str(&fit(agreement, 6, ' ', true)?);
        }
        r.push_str(&fit(&title.controle_participante, 25, ' ', false)?);
        if large {
            r.push_str(&numeric(&title.nosso_numero, 17)?);
        } else {
            r.push_str(&fit(&title.nosso_numero, 11, ' ', true)?);
            r.push_str(&fit(&title.nosso_numero_dv, 1, ' ', false)?);
        }
        r.push_str("0000   ");
        r.push_str(if title.avalista_documento.trim().is_empty() {
            " "
        } else {
            "A"
        });
        r.push_str("   ");
        r.push_str(&numeric(&cedente.modalidade, 3)?);
        r.push_str(&"0".repeat(if large { 7 } else { 13 }));
        r.push_str("     ");
        r.push_str(&fit(&title.carteira, 2, ' ', false)?);
        r.push_str(&numeric(&title.ocorrencia, 2)?);
        r.push_str(&fit(&title.numero_documento, 10, ' ', false)?);
        r.push_str(&date_ddmmyy(title.vencimento)?);
        r.push_str(&amount_cents(title.valor, 13)?);
        r.push_str("0010000 ");
        r.push_str(&numeric(&title.especie, 2)?);
        r.push_str(if title.aceite { "A" } else { "N" });
        r.push_str(&date_ddmmyy(title.data_documento)?);
        r.push_str(&numeric(&title.instrucao1, 2)?);
        r.push_str(&numeric(&title.instrucao2, 2)?);
        r.push_str(&amount_cents(title.juros_diario, 13)?);
        if title.desconto > 0.0 {
            if let Some(date) = title.data_desconto {
                r.push_str(&date_ddmmyy(date)?);
            } else {
                r.push_str("777777");
            }
        } else {
            r.push_str("000000");
        }
        r.push_str(&amount_cents(title.desconto, 13)?);
        r.push_str(&amount_cents(title.iof, 13)?);
        r.push_str(&amount_cents(title.abatimento, 13)?);
        let payer_doc: String = title
            .pagador
            .documento
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        let payer_type = if payer_doc.len() <= 11 { "01" } else { "02" };
        r.push_str(payer_type);
        r.push_str(&numeric(&payer_doc, 14)?);
        r.push_str(&fit(&title.pagador.nome.to_uppercase(), 37, ' ', false)?);
        r.push_str("   ");
        r.push_str(&fit(
            &title.pagador.endereco.to_uppercase(),
            40,
            ' ',
            false,
        )?);
        r.push_str(&fit(&title.pagador.bairro.to_uppercase(), 12, ' ', false)?);
        let cep: String = title
            .pagador
            .cep
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        r.push_str(&numeric(&cep, 8)?);
        r.push_str(&fit(&title.pagador.cidade.to_uppercase(), 15, ' ', false)?);
        r.push_str(&fit(&title.pagador.uf.to_uppercase(), 2, ' ', false)?);
        let avalista_message = if avalista_document.is_empty() {
            String::new()
        } else if title.avalista_tipo_documento == "02" {
            format!(
                "{} CNPJ{}",
                title.avalista_nome.chars().take(21).collect::<String>(),
                avalista_document
            )
        } else {
            format!(
                "{} CPF{}",
                title.avalista_nome.chars().take(25).collect::<String>(),
                avalista_document
            )
        };
        let message = if title.mensagem.is_empty() {
            avalista_message
        } else {
            title.mensagem.clone()
        };
        r.push_str(&fit(&message.to_uppercase(), 40, ' ', false)?);
        r.push_str(&format!("{:02}", title.dias_protesto));
        r.push_str(if large {
            match title.permite_pagamento_parcial {
                Some(false) => "N",
                Some(true) => "S",
                None => " ",
            }
        } else {
            " "
        });
        r.push_str(&sequence(seq)?);
        if r.len() != 400 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        Ok(r)
    }

    fn penalty(title: &BancoBrasilCnab400Titulo, seq: usize) -> Result<String, BoletoError> {
        let mut r = String::from("599");
        if title.multa_percentual > 0.0 {
            r.push(if title.multa_valor_fixo { '1' } else { '2' });
            if let Some(date) = title.data_multa {
                r.push_str(&date_ddmmyy(date)?);
            } else {
                return Err(BoletoError::InvalidDate);
            }
            r.push_str(&amount_cents(title.multa_percentual, 12)?);
        } else {
            r.push('9');
            r.push_str("000000");
            r.push_str("000000000000");
        }
        r.push_str("   ");
        r.push_str(&" ".repeat(369));
        r.push_str(&sequence(seq)?);
        if r.len() != 400 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        Ok(r)
    }

    fn email(title: &BancoBrasilCnab400Titulo, seq: usize) -> Result<String, BoletoError> {
        let mut r = String::from("501");
        r.push_str(&fit(&title.pagador.email, 136, ' ', false)?);
        r.push_str(&" ".repeat(255));
        r.push_str(&sequence(seq)?);
        if r.len() != 400 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        Ok(r)
    }

    fn trailer(seq: usize) -> Result<String, BoletoError> {
        let mut r = String::from("9");
        r.push_str(&" ".repeat(393));
        r.push_str(&sequence(seq)?);
        if r.len() != 400 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        Ok(r)
    }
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
            mensagem: String::new(),
            dias_protesto: 0,
            permite_pagamento_parcial: None,
            multa_percentual: 0.0,
            multa_valor_fixo: false,
            data_multa: None,
        }
    }

    #[test]
    fn emits_bb_cnab400_header_detail_penalty_email_and_trailer() {
        let remittance = BancoBrasilCnab400Remessa::gerar(
            &cedente(),
            Date::new(2026, 11, 30).unwrap(),
            42,
            &[titulo()],
        )
        .unwrap();
        assert_eq!(remittance.registros.len(), 5);
        assert!(remittance
            .registros
            .iter()
            .all(|r| r.len() == 400 && r.is_ascii()));
        assert!(remittance.registros[0].starts_with("01REMESSA01"));
        assert_eq!(&remittance.registros[0][79..94], "BANCODOBRASIL  ");
        assert!(remittance.registros[0].ends_with("000001"));
        assert!(remittance.registros[1].starts_with("1"));
        assert_eq!(&remittance.registros[1][126..139], "0000000012345");
        assert_eq!(&remittance.registros[1][218..220], "01");
        assert!(remittance.registros[1].ends_with("000002"));
        assert!(remittance.registros[2].starts_with("599"));
        assert!(remittance.registros[2].ends_with("000003"));
        assert!(remittance.registros[3].starts_with("501payer@example.test"));
        assert!(remittance.registros[3].ends_with("000004"));
        assert!(remittance.registros[4].starts_with("9"));
        assert!(remittance.registros[4].ends_with("000005"));
        let file = remittance.render().unwrap();
        assert_eq!(file.matches("\r\n").count(), 5);
        assert!(file.ends_with("\r\n"));
    }

    #[test]
    fn formats_avalista_message_and_indicator() {
        let mut title = titulo();
        title.avalista_nome = "AVALISTA TESTE".into();
        title.avalista_documento = "12.345.678/0001-90".into();
        title.avalista_tipo_documento = "02".into();
        title.pagador.email.clear();
        let remittance = BancoBrasilCnab400Remessa::gerar(
            &cedente(),
            Date::new(2026, 11, 30).unwrap(),
            1,
            &[title],
        )
        .unwrap();
        let detail = &remittance.registros[1];
        assert_eq!(detail.as_bytes()[81], b'A');
        assert!(detail.contains("AVALISTA TESTE CNPJ12345678000190"));
    }

    #[test]
    fn emits_bb_cnab400_long_agreement_record_type_seven() {
        let mut cedente = cedente();
        cedente.convenio = "1234567".into();
        let mut title = titulo();
        title.nosso_numero = "12345678901234567".into();
        title.permite_pagamento_parcial = Some(false);
        let remittance = BancoBrasilCnab400Remessa::gerar(
            &cedente,
            Date::new(2026, 11, 30).unwrap(),
            7,
            &[title],
        )
        .unwrap();
        let detail = &remittance.registros[1];
        assert!(detail.starts_with("7"));
        assert_eq!(detail.as_bytes()[393], b'N');
        assert_eq!(detail.len(), 400);
    }

    #[test]
    fn rejects_invalid_bb_cnab400_fields() {
        let mut bad = titulo();
        bad.valor = f64::NAN;
        assert_eq!(
            BancoBrasilCnab400Remessa::gerar(
                &cedente(),
                Date::new(2026, 11, 30).unwrap(),
                1,
                &[bad],
            ),
            Err(BoletoError::InvalidAmount)
        );
        assert_eq!(
            BancoBrasilCnab400Remessa::gerar(
                &cedente(),
                Date::new(2026, 11, 30).unwrap(),
                10_000_000,
                &[],
            ),
            Err(BoletoError::InvalidRecordField)
        );
    }
}
