// SPDX-License-Identifier: LGPL-2.1-or-later
use super::{BoletoError, Date};

/// Dados do beneficiário final opcionais, gerados no registro tipo 7 Bradesco CNAB 400.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BradescoCnab400Avalista {
    pub nome: String,
    pub logradouro: String,
    pub numero: String,
    pub bairro: String,
    pub cep: String,
    pub cidade: String,
    pub uf: String,
}

/// Campos já resolvidos pelas regras de negócio do ACBr e usados na remessa Bradesco CNAB 400.
/// Os campos dependentes de título (ocorrência, espécie, multa, protesto e tipo de sacado)
/// são fornecidos explicitamente para que o chamador use os mesmos códigos do banco.
#[derive(Debug, Clone, PartialEq)]
pub struct BradescoCnab400Titulo {
    pub carteira: String,
    pub agencia: String,
    pub conta: String,
    pub conta_dv: String,
    pub controle_participante: String,
    pub multa_indicador: bool,
    pub multa_percentual: f64,
    pub nosso_numero: String,
    pub nosso_numero_dv: String,
    pub desconto_antecipado_dia: f64,
    /// Campo de emissão do boleto (1 caractere), conforme DefineTipoBoleto do ACBr.
    pub tipo_boleto: String,
    pub ocorrencia: String,
    pub numero_documento: String,
    pub vencimento: Date,
    pub valor: f64,
    pub especie: String,
    pub data_documento: Date,
    pub protesto: String,
    pub juros_diario: f64,
    pub data_desconto: Option<Date>,
    pub desconto: f64,
    pub mensagens_instrucao: Vec<String>,
    pub data_desconto2: Option<Date>,
    pub desconto2: f64,
    pub data_desconto3: Option<Date>,
    pub desconto3: f64,
    pub avalista: Option<BradescoCnab400Avalista>,
    pub iof: f64,
    pub abatimento: f64,
    /// Código de inscrição do pagador, com 2 posições (01 CPF, 02 CNPJ).
    pub tipo_sacado: String,
    pub documento_sacado: String,
    pub nome_sacado: String,
    pub endereco_sacado: String,
    pub mensagem_sacado: String,
    pub cep_sacado: String,
    /// Quando preenchido, substitui a mensagem do cedente pelos dados do beneficiário final.
    pub documento_beneficiario_final: String,
    pub nome_beneficiario_final: String,
    pub mensagem_cedente: String,
    pub sequencial: usize,
    pub chave_nfe: Option<String>,
}

fn ascii(value: &str) -> Result<(), BoletoError> {
    if value.is_ascii() {
        Ok(())
    } else {
        Err(BoletoError::InvalidRecordField)
    }
}

fn left(value: &str, width: usize, pad: char) -> Result<String, BoletoError> {
    ascii(value)?;
    let value: String = value.chars().take(width).collect();
    let padding = width.saturating_sub(value.chars().count());
    Ok(format!("{}{}", pad.to_string().repeat(padding), value))
}

fn right(value: &str, width: usize, pad: char) -> Result<String, BoletoError> {
    ascii(value)?;
    let mut value: String = value.chars().take(width).collect();
    value.push_str(&pad.to_string().repeat(width.saturating_sub(value.len())));
    Ok(value)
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

fn numeric(value: &str, width: usize) -> Result<String, BoletoError> {
    let value = digits(value);
    if value.len() > width {
        return Err(BoletoError::InvalidRecordField);
    }
    Ok(format!("{value:0>width$}"))
}

fn cents(value: f64, width: usize) -> Result<String, BoletoError> {
    if !value.is_finite() || value < 0.0 {
        return Err(BoletoError::InvalidAmount);
    }
    // Delphi Round usa arredondamento para o par mais próximo.
    let scaled = value * 100.0;
    let floor = scaled.floor();
    let fraction = scaled - floor;
    let rounded = if (fraction - 0.5).abs() < 1e-9 {
        if (floor as u64) % 2 == 0 {
            floor
        } else {
            floor + 1.0
        }
    } else {
        scaled.round()
    };
    if rounded > 10_f64.powi(width as i32) - 1.0 {
        return Err(BoletoError::InvalidAmount);
    }
    Ok(format!("{:0width$}", rounded as u64, width = width))
}

fn date(date: Date) -> Result<String, BoletoError> {
    Date::new(date.year, date.month, date.day)?;
    Ok(format!(
        "{:02}{:02}{:02}",
        date.day,
        date.month,
        date.year.rem_euclid(100)
    ))
}

impl BradescoCnab400Titulo {
    /// Gera o detalhe base (400 caracteres) ou o detalhe estendido (444 com chave NF-e).
    pub fn gerar_detalhe(&self) -> Result<String, BoletoError> {
        if self.sequencial == 0 || self.sequencial > 999_999 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        let mut line = String::with_capacity(444);
        line.push('1');
        line.push_str(&"0".repeat(19));
        line.push('0');
        line.push_str(&numeric(&self.carteira, 3)?);
        line.push_str(&numeric(&self.agencia, 5)?);
        line.push_str(&numeric(&self.conta, 7)?);
        line.push_str(&left(self.conta_dv.trim(), 1, '0')?);
        line.push_str(&right(&self.controle_participante, 25, ' ')?);
        line.push_str("000");
        line.push(if self.multa_indicador { '2' } else { '0' });
        line.push_str(&cents(self.multa_percentual, 4)?);
        line.push_str(&numeric(&self.nosso_numero, 11)?);
        line.push_str(&left(self.nosso_numero_dv.trim(), 1, ' ')?);
        line.push_str(&cents(self.desconto_antecipado_dia, 10)?);
        line.push_str(&left(&self.tipo_boleto, 1, ' ')?);
        line.push(' ');
        line.push_str(&" ".repeat(10));
        line.push_str(" 2  ");
        line.push_str(&left(&self.ocorrencia, 2, '0')?);
        line.push_str(&right(&self.numero_documento, 10, ' ')?);
        line.push_str(&date(self.vencimento)?);
        line.push_str(&cents(self.valor, 13)?);
        line.push_str("00000000");
        line.push_str(&right(&self.especie, 2, ' ')?);
        line.push('N');
        line.push_str(&date(self.data_documento)?);
        line.push_str(&left(&self.protesto, 4, '0')?);
        line.push_str(&cents(self.juros_diario, 13)?);
        match self.data_desconto {
            Some(d) if d.year >= 2000 => line.push_str(&date(d)?),
            _ => line.push_str("000000"),
        }
        line.push_str(&cents(self.desconto, 13)?);
        line.push_str(&cents(self.iof, 13)?);
        line.push_str(&cents(self.abatimento, 13)?);
        line.push_str(&left(&self.tipo_sacado, 2, '0')?);
        line.push_str(&left(&alphanumeric(&self.documento_sacado), 14, '0')?);
        line.push_str(&right(&self.nome_sacado, 40, ' ')?);
        line.push_str(&right(&self.endereco_sacado, 40, ' ')?);
        line.push_str(&right(&self.mensagem_sacado, 12, ' ')?);
        line.push_str(&right(&digits(&self.cep_sacado), 8, ' ')?);
        let cedente_message = if self.documento_beneficiario_final.is_empty() {
            self.mensagem_cedente.clone()
        } else {
            format!(
                "{}  {}",
                left(&alphanumeric(&self.documento_beneficiario_final), 15, '0')?,
                right(&self.nome_beneficiario_final, 43, ' ')?
            )
        };
        line.push_str(&right(&cedente_message, 60, ' ')?);
        line.push_str(&format!("{:06}", self.sequencial));
        if let Some(key) = self.chave_nfe.as_deref().filter(|s| !s.is_empty()) {
            line.push_str(&right(key, 44, ' ')?);
        }
        if line.len() != 400 && line.len() != 444 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        Ok(line.to_uppercase())
    }

    /// Gera os registros do título na ordem do override Bradesco: detalhe, instruções e avalista.
    pub fn gerar_registros(&self, registros_anteriores: usize) -> Result<Vec<String>, BoletoError> {
        let mut title = self.clone();
        title.sequencial = checked_sequence(registros_anteriores + 1)?;
        let mut records = vec![title.gerar_detalhe()?];
        if title.mensagens_instrucao.len() > 1 {
            records.push(
                title.gerar_registro_instrucoes(checked_sequence(registros_anteriores + 2)?)?,
            );
        }
        if let Some(avalista) = &title.avalista {
            if !avalista.nome.is_empty() {
                let seq = checked_sequence(registros_anteriores + records.len() + 1)?;
                records.push(title.gerar_registro_avalista(avalista, seq)?);
            }
        }
        Ok(records)
    }

    fn gerar_registro_instrucoes(&self, sequence: usize) -> Result<String, BoletoError> {
        let mut line = String::from("2");
        for index in 1..=4 {
            let message = self
                .mensagens_instrucao
                .get(index)
                .map(|s| strip_accents(s))
                .unwrap_or_default();
            line.push_str(&right(&message, 80, ' ')?);
        }
        line.push_str(&date_or_zero(self.data_desconto2)?);
        line.push_str(&cents(self.desconto2, 13)?);
        line.push_str(&date_or_zero(self.data_desconto3)?);
        line.push_str(&cents(self.desconto3, 13)?);
        line.push_str(&" ".repeat(7));
        line.push_str(&numeric(&self.carteira, 3)?);
        line.push_str(&numeric(&self.agencia, 5)?);
        line.push_str(&numeric(&self.conta, 7)?);
        line.push_str(&left(&self.conta_dv, 1, ' ')?);
        line.push_str(&numeric(&self.nosso_numero, 11)?);
        line.push_str(&left(&self.nosso_numero_dv, 1, ' ')?);
        line.push_str(&format!("{sequence:06}"));
        if line.len() != 400 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        Ok(line.to_uppercase())
    }

    fn gerar_registro_avalista(
        &self,
        avalista: &BradescoCnab400Avalista,
        sequence: usize,
    ) -> Result<String, BoletoError> {
        let address = format!(
            "{} {} {}",
            avalista.logradouro, avalista.numero, avalista.bairro
        );
        let mut line = String::from("7");
        line.push_str(&right(address.trim(), 45, ' ')?);
        line.push_str(&right(&digits(&avalista.cep), 8, '0')?);
        line.push_str(&right(&avalista.cidade, 20, ' ')?);
        line.push_str(&right(&avalista.uf, 2, ' ')?);
        line.push_str(&" ".repeat(290));
        line.push_str(&numeric(&self.carteira, 3)?);
        line.push_str(&numeric(&self.agencia, 5)?);
        line.push_str(&numeric(&self.conta, 7)?);
        line.push_str(&left(&self.conta_dv, 1, ' ')?);
        line.push_str(&numeric(&self.nosso_numero, 11)?);
        line.push_str(&left(&self.nosso_numero_dv, 1, ' ')?);
        line.push_str(&format!("{sequence:06}"));
        if line.len() != 400 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        Ok(line.to_uppercase())
    }
}

fn checked_sequence(value: usize) -> Result<usize, BoletoError> {
    if value == 0 || value > 999_999 {
        Err(BoletoError::InvalidCnabRecord)
    } else {
        Ok(value)
    }
}

fn date_or_zero(value: Option<Date>) -> Result<String, BoletoError> {
    match value {
        Some(value) if value.year > 0 => date(value),
        _ => Ok("000000".into()),
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Bradesco400Variant;

    fn title() -> BradescoCnab400Titulo {
        BradescoCnab400Titulo {
            carteira: "09".into(),
            agencia: "1234".into(),
            conta: "123456".into(),
            conta_dv: "X".into(),
            controle_participante: "DOC-42".into(),
            multa_indicador: true,
            multa_percentual: 2.5,
            nosso_numero: "12345678901".into(),
            nosso_numero_dv: "P".into(),
            desconto_antecipado_dia: 1.25,
            tipo_boleto: "1".into(),
            ocorrencia: "01".into(),
            numero_documento: "NF-987".into(),
            vencimento: Date::new(2026, 12, 31).unwrap(),
            valor: 123.45,
            especie: "DM".into(),
            data_documento: Date::new(2026, 11, 30).unwrap(),
            protesto: "0000".into(),
            juros_diario: 0.25,
            data_desconto: None,
            desconto: 5.0,
            mensagens_instrucao: vec!["MENSAGEM PRINCIPAL".into(), "ação do pagador".into()],
            data_desconto2: None,
            desconto2: 0.0,
            data_desconto3: None,
            desconto3: 0.0,
            avalista: None,
            iof: 0.1,
            abatimento: 1.0,
            tipo_sacado: "01".into(),
            documento_sacado: "12345678901".into(),
            nome_sacado: "PAGADOR".into(),
            endereco_sacado: "RUA UM 10 CENTRO".into(),
            mensagem_sacado: "MENSAGEM".into(),
            cep_sacado: "89800000".into(),
            documento_beneficiario_final: String::new(),
            nome_beneficiario_final: String::new(),
            mensagem_cedente: "INSTRUCAO".into(),
            sequencial: 2,
            chave_nfe: None,
        }
    }

    #[test]
    fn detalhe_bradesco_tem_400_colunas_e_posicoes() {
        let line = title().gerar_detalhe().unwrap();
        assert_eq!(line.len(), 400);
        assert_eq!(&line[0..1], "1");
        assert_eq!(&line[20..37], "0009012340123456X");
        assert_eq!(&line[37..62], "DOC-42                   ");
        assert_eq!(&line[70..82], "12345678901P");
        assert_eq!(&line[120..126], "311226");
        assert_eq!(&line[126..139], "0000000012345");
        assert_eq!(&line[394..400], "000002");
    }

    #[test]
    fn documento_do_pagador_preserva_cnpj_alfanumerico() {
        let mut t = title();
        t.documento_sacado = "12.AB".into();
        let line = t.gerar_detalhe().unwrap();
        assert_eq!(&line[220..234], "000000000012AB");
    }

    #[test]
    fn chave_nfe_estende_detalhe_a_444_colunas() {
        let mut t = title();
        t.chave_nfe = Some("1".repeat(44));
        let line = t.gerar_detalhe().unwrap();
        assert_eq!(line.len(), 444);
        assert_eq!(&line[400..], &"1".repeat(44));
    }

    #[test]
    fn remessa_emite_detalhe_instrucoes_e_avalista_na_sequencia() {
        let mut t = title();
        t.avalista = Some(BradescoCnab400Avalista {
            nome: "AVALISTA".into(),
            logradouro: "RUA DOIS".into(),
            numero: "20".into(),
            bairro: "CENTRO".into(),
            cep: "89800000".into(),
            cidade: "CHAPECO".into(),
            uf: "SC".into(),
        });
        let lines = t.gerar_registros(5).unwrap();
        assert_eq!(lines.len(), 3);
        assert!(lines.iter().all(|line| line.len() == 400));
        assert_eq!(&lines[0][394..400], "000006");
        assert_eq!(&lines[1][0..1], "2");
        assert_eq!(&lines[1][1..16], "ACAO DO PAGADOR");
        assert_eq!(&lines[1][394..400], "000007");
        assert_eq!(&lines[2][0..1], "7");
        assert_eq!(&lines[2][394..400], "000008");
    }

    #[test]
    fn variante_bradesco_gera_detalhe_sem_linha_base_externa() {
        let line = Bradesco400Variant::Petra
            .gerar_registro_transacao_400(&title(), 0)
            .unwrap();
        assert_eq!(line.len(), 400);
        assert_eq!(&line[20..37], "00000000000000000");
        assert_eq!(&line[394..400], "000001");
    }

    #[test]
    fn rejeita_campos_que_ultrapassam_a_largura_numerica() {
        let mut t = title();
        t.nosso_numero = "123456789012".into();
        assert_eq!(t.gerar_detalhe(), Err(BoletoError::InvalidRecordField));
    }
}
