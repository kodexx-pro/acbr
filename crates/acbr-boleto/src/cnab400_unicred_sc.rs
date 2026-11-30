// SPDX-License-Identifier: LGPL-2.1-or-later
use super::{banks_extra::UnicredScLayout, BoletoError, Date};

/// Dados resolvidos para gerar os registros CNAB 400 próprios da unit Unicred SC.
#[derive(Debug, Clone, PartialEq)]
pub struct UnicredScCnab400Titulo {
    pub carteira: String,
    pub agencia: String,
    pub conta: String,
    pub conta_dv: String,
    pub controle_participante: String,
    pub multa_percentual: f64,
    pub nosso_numero: String,
    pub nosso_numero_dv: String,
    pub desconto_por_dia: f64,
    pub ocorrencia: String,
    pub numero_documento: String,
    pub vencimento: Date,
    pub valor: f64,
    pub especie_documento: String,
    pub data_documento: Date,
    pub protesto: String,
    pub juros_diario: f64,
    pub data_desconto: Option<Date>,
    pub desconto: f64,
    pub iof: f64,
    pub abatimento: f64,
    pub tipo_sacado: String,
    pub documento_sacado: String,
    pub nome_sacado: String,
    pub logradouro_sacado: String,
    pub numero_sacado: String,

    pub cep_sacado: String,
    pub bairro_sacado: String,
    pub cidade_sacado: String,
    pub uf_sacado: String,
    /// Mensagens exibidas no boleto; a primeira entra no detalhe e as seguintes no tipo 2.
    pub mensagens: Vec<String>,
}

fn digits(value: &str) -> String {
    value.chars().filter(|c| c.is_ascii_digit()).collect()
}

fn alphanumeric(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn strip_accents(value: &str) -> String {
    value
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'E',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
            'ç' | 'Ç' => 'C',
            'ñ' | 'Ñ' => 'N',
            other => other.to_ascii_uppercase(),
        })
        .collect()
}

fn left(value: &str, width: usize, pad: char) -> Result<String, BoletoError> {
    if !value.is_ascii() {
        return Err(BoletoError::InvalidRecordField);
    }
    let value: String = value.chars().take(width).collect();
    Ok(format!(
        "{}{}",
        pad.to_string().repeat(width.saturating_sub(value.len())),
        value
    ))
}

fn right(value: &str, width: usize, pad: char) -> Result<String, BoletoError> {
    if !value.is_ascii() {
        return Err(BoletoError::InvalidRecordField);
    }
    let mut value: String = value.chars().take(width).collect();
    value.push_str(&pad.to_string().repeat(width.saturating_sub(value.len())));
    Ok(value)
}

fn number(value: &str, width: usize) -> Result<String, BoletoError> {
    let value = digits(value);
    if value.len() > width {
        return Err(BoletoError::InvalidRecordField);
    }
    Ok(format!("{value:0>width$}"))
}

fn money(value: f64, width: usize) -> Result<String, BoletoError> {
    if !value.is_finite() || value < 0.0 {
        return Err(BoletoError::InvalidAmount);
    }
    let raw = value * 100.0;
    let floor = raw.floor();
    let frac = raw - floor;
    let rounded = if (frac - 0.5).abs() < 1e-9 {
        if (floor as u64) % 2 == 0 {
            floor
        } else {
            floor + 1.0
        }
    } else {
        raw.round()
    };
    if rounded > 10_f64.powi(width as i32) - 1.0 {
        return Err(BoletoError::InvalidAmount);
    }
    Ok(format!("{:0width$}", rounded as u64, width = width))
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

fn sequence(value: usize) -> Result<String, BoletoError> {
    if value == 0 || value > 999_999 {
        return Err(BoletoError::InvalidCnabRecord);
    }
    Ok(format!("{value:06}"))
}

impl UnicredScCnab400Titulo {
    /// Gera o registro tipo 1 e, se houver mensagens além da primeira, o registro tipo 2 herdado.
    pub fn gerar_registros(&self, registros_anteriores: usize) -> Result<Vec<String>, BoletoError> {
        let detail_seq = registros_anteriores
            .checked_add(1)
            .ok_or(BoletoError::InvalidCnabRecord)?;
        let mut line = String::from("1");
        line.push_str(&" ".repeat(19));
        line.push_str("00090");
        line.push_str(&number(&self.agencia, 4)?);
        line.push_str(&number(&self.conta, 7)?);
        line.push_str(&left(self.conta_dv.trim(), 1, ' ')?);
        line.push_str(&right(&self.controle_participante, 25, ' ')?);
        line.push_str("000");
        line.push(if self.multa_percentual > 0.0 {
            '2'
        } else {
            '0'
        });
        line.push_str(&money(
            if self.multa_percentual > 0.0 {
                self.multa_percentual
            } else {
                0.0
            },
            4,
        )?);
        line.push_str(&number(&self.nosso_numero, 11)?);
        line.push_str(&left(self.nosso_numero_dv.trim(), 1, '0')?);
        line.push_str(&money(self.desconto_por_dia, 10)?);
        line.push_str("2 ");
        line.push_str(&" ".repeat(10));
        line.push_str(" 2  ");
        line.push_str(&left(&self.ocorrencia, 2, '0')?);
        line.push_str(&right(&self.numero_documento, 10, ' ')?);
        line.push_str(&date(self.vencimento)?);
        line.push_str(&money(self.valor, 13)?);
        line.push_str("00000000");
        line.push_str(&right(
            &UnicredScLayout::especie_documento(&self.especie_documento),
            2,
            ' ',
        )?);
        line.push('N');
        line.push_str(&date(self.data_documento)?);
        line.push_str(&left(&self.protesto, 4, '0')?);
        line.push_str(&money(self.juros_diario, 13)?);
        match self.data_desconto {
            Some(value) if value.year >= 1 => line.push_str(&date(value)?),
            _ => line.push_str("000000"),
        }
        line.push_str(&money(self.desconto, 13)?);
        line.push_str(&money(self.iof, 13)?);
        line.push_str(&money(self.abatimento, 13)?);
        line.push_str(&left(&self.tipo_sacado, 2, '0')?);
        line.push_str(&left(&alphanumeric(&self.documento_sacado), 14, '0')?);
        line.push_str(&right(&self.nome_sacado, 40, ' ')?);
        line.push_str(&right(
            &format!("{} {}", self.logradouro_sacado, self.numero_sacado),
            40,
            ' ',
        )?);
        line.push_str(&right(
            &strip_accents(self.mensagens.first().map(String::as_str).unwrap_or("")),
            12,
            ' ',
        )?);
        line.push_str(&right(&digits(&self.cep_sacado), 8, ' ')?);
        line.push_str(&right(&self.bairro_sacado, 20, ' ')?);
        line.push_str(&right(&self.cidade_sacado, 38, ' ')?);
        line.push_str(&right(&self.uf_sacado, 2, ' ')?);
        line.push_str(&sequence(detail_seq)?);
        if line.len() != 400 {
            return Err(BoletoError::InvalidCnabRecord);
        }

        let mut records = vec![line.to_uppercase()];
        if self.mensagens.len() > 1 {
            records.push(self.gerar_instrucoes(registros_anteriores + records.len() + 1)?);
        }
        Ok(records)
    }

    fn gerar_instrucoes(&self, seq: usize) -> Result<String, BoletoError> {
        let mut line = String::from("2");
        for index in 1..=4 {
            line.push_str(&right(
                &strip_accents(self.mensagens.get(index).map(String::as_str).unwrap_or("")),
                80,
                ' ',
            )?);
        }
        line.push_str("000000");
        line.push_str(&"0".repeat(13));
        line.push_str("000000");
        line.push_str(&"0".repeat(13));
        line.push_str(&" ".repeat(7));
        line.push_str(&number(&self.carteira, 3)?);
        line.push_str(&number(&self.agencia, 5)?);
        line.push_str(&number(&self.conta, 7)?);
        line.push_str(&left(&self.conta_dv, 1, ' ')?);
        line.push_str(&number(&self.nosso_numero, 11)?);
        line.push_str(&left(&self.nosso_numero_dv, 1, ' ')?);
        line.push_str(&sequence(seq)?);
        if line.len() != 400 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        Ok(line.to_uppercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title() -> UnicredScCnab400Titulo {
        UnicredScCnab400Titulo {
            carteira: "09".into(),
            agencia: "1234".into(),
            conta: "1234567".into(),
            conta_dv: "X".into(),
            controle_participante: "DOC-42".into(),
            multa_percentual: 2.0,
            nosso_numero: "12345678901".into(),
            nosso_numero_dv: "4".into(),
            desconto_por_dia: 0.0,
            ocorrencia: "01".into(),
            numero_documento: "NF-9".into(),
            vencimento: Date::new(2026, 12, 31).unwrap(),
            valor: 123.45,
            especie_documento: "DM".into(),
            data_documento: Date::new(2026, 11, 30).unwrap(),
            protesto: "0000".into(),
            juros_diario: 0.25,
            data_desconto: None,
            desconto: 5.0,
            iof: 0.0,
            abatimento: 0.0,
            tipo_sacado: "01".into(),
            documento_sacado: "12345678901".into(),
            nome_sacado: "PAGADOR".into(),
            logradouro_sacado: "RUA UM".into(),
            numero_sacado: "10".into(),

            cep_sacado: "89800000".into(),
            bairro_sacado: "CENTRO".into(),
            cidade_sacado: "CHAPECO".into(),
            uf_sacado: "SC".into(),
            mensagens: vec!["PRIMEIRA".into(), "ação complementar".into()],
        }
    }

    #[test]
    fn unicred_sc_genera_detalhe_nas_posicoes_proprias() {
        let lines = title().gerar_registros(0).unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].len(), 400);
        assert_eq!(&lines[0][0..1], "1");
        assert_eq!(&lines[0][20..37], "0009012341234567X");
        assert_eq!(&lines[0][120..126], "311226");
        assert_eq!(&lines[0][147..149], "01");
        assert_eq!(&lines[0][394..400], "000001");
        assert_eq!(lines[1].len(), 400);
        assert_eq!(&lines[1][0..1], "2");
        assert_eq!(&lines[1][1..18], "ACAO COMPLEMENTAR");
        assert_eq!(&lines[1][394..400], "000002");
    }

    #[test]
    fn unicred_sc_rejeita_sequencia_excedida() {
        let mut t = title();
        t.mensagens.truncate(1);
        assert_eq!(
            t.gerar_registros(999_999),
            Err(BoletoError::InvalidCnabRecord)
        );
    }
}
