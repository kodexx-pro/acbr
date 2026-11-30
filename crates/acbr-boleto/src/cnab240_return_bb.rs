// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BancoBrasilCnab240CabecalhoRetorno {
    pub documento_cedente: String,
    pub tipo_documento: String,
    pub nome_cedente: String,
    pub convenio: String,
    pub agencia: String,
    pub agencia_dv: String,
    pub conta: String,
    pub conta_dv: String,
    pub numero_arquivo: u32,
    pub data_arquivo: Option<Date>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BancoBrasilCnab240TituloRetorno {
    pub nosso_numero: String,
    pub carteira: String,
    pub controle_participante: String,
    pub numero_documento: String,
    pub codigo_ocorrencia: u8,
    pub motivos_rejeicao: Vec<String>,
    pub valor_documento: f64,
    pub valor_despesa_cobranca: f64,
    pub valor_outras_despesas: f64,
    pub valor_iof: f64,
    pub valor_abatimento: f64,
    pub valor_desconto: f64,
    pub valor_pago: f64,
    pub valor_recebido: f64,
    pub valor_mora_juros: f64,
    pub valor_outros_creditos: f64,
    pub codigo_liquidacao: Option<String>,
    pub vencimento: Option<Date>,
    pub data_ocorrencia: Option<Date>,
    pub data_credito: Option<Date>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BancoBrasilCnab240Retorno {
    pub cabecalho: BancoBrasilCnab240CabecalhoRetorno,
    pub titulos: Vec<BancoBrasilCnab240TituloRetorno>,
}

impl BancoBrasilCnab240Retorno {
    pub fn parse(contents: &str) -> Result<Self, BoletoError> {
        let lines: Vec<&str> = contents.lines().collect();
        if lines.len() < 4
            || lines
                .iter()
                .any(|line| line.len() != 240 || !line.is_ascii())
        {
            return Err(BoletoError::InvalidCnabRecord);
        }
        let header = lines[0].as_bytes();
        if &header[0..3] != b"001" {
            return Err(BoletoError::InvalidBankCode);
        }
        let batch_header = lines[1].as_bytes();
        let file_trailer = lines.last().unwrap().as_bytes();
        if header[7] != b'0' || batch_header[7] != b'1' || file_trailer[7] != b'9' {
            return Err(BoletoError::InvalidCnabOrder);
        }
        if lines.iter().any(|line| &line.as_bytes()[0..3] != b"001") {
            return Err(BoletoError::InvalidBankCode);
        }
        let trailer = lines[lines.len() - 2].as_bytes();
        if trailer[7] != b'5' {
            return Err(BoletoError::InvalidCnabOrder);
        }

        let doc_type = match header[17] {
            b'1' => "01",
            b'2' => "02",
            _ => return Err(BoletoError::InvalidPayer),
        };
        let document_range = if doc_type == "01" { 21..32 } else { 18..32 };
        let documento_cedente = only_digits(trim(&header[document_range]));
        if (doc_type == "01" && documento_cedente.len() != 11)
            || (doc_type == "02" && documento_cedente.len() != 14)
        {
            return Err(BoletoError::InvalidPayer);
        }
        let convenio = trim(&header[32..41]);
        let cabecalho = BancoBrasilCnab240CabecalhoRetorno {
            documento_cedente,
            tipo_documento: doc_type.into(),
            nome_cedente: trim(&header[72..102]),
            convenio: convenio.trim_start_matches('0').to_owned(),
            agencia: trim(&header[52..57]),
            agencia_dv: trim(&header[57..58]),
            conta: trim(&header[58..70]),
            conta_dv: trim(&header[70..71]),
            numero_arquivo: parse_u32(&header[157..163])?,
            data_arquivo: parse_date_ddmmyyyy(&header[143..151])?,
        };

        let mut titulos: Vec<BancoBrasilCnab240TituloRetorno> = Vec::new();
        for line in &lines[2..lines.len() - 2] {
            let b = line.as_bytes();
            if b[7] != b'3' {
                continue;
            }
            match b[13] {
                b'T' => {
                    let occurrence = parse_u32(&b[15..17])?;
                    let wallet = trim(&b[57..58]);
                    let our_number = our_number_from_return(&cabecalho.convenio, b);
                    let reasons = b[213..223]
                        .chunks_exact(2)
                        .map(trim)
                        .filter(|reason| !reason.is_empty())
                        .collect();
                    titulos.push(BancoBrasilCnab240TituloRetorno {
                        nosso_numero: our_number,
                        carteira: wallet,
                        controle_participante: trim(&b[105..130]),
                        numero_documento: trim(&b[58..73]),
                        codigo_ocorrencia: u8::try_from(occurrence)
                            .map_err(|_| BoletoError::InvalidRecordField)?,
                        motivos_rejeicao: reasons,
                        valor_documento: parse_cents(&b[81..96])?,
                        valor_despesa_cobranca: parse_cents(&b[198..213])?,
                        valor_outras_despesas: 0.0,
                        valor_iof: 0.0,
                        valor_abatimento: 0.0,
                        valor_desconto: 0.0,
                        valor_pago: 0.0,
                        valor_recebido: 0.0,
                        valor_mora_juros: 0.0,
                        valor_outros_creditos: 0.0,
                        codigo_liquidacao: None,
                        vencimento: parse_date_ddmmyyyy(&b[73..81])?,
                        data_ocorrencia: None,
                        data_credito: None,
                    });
                }
                b'U' => {
                    let title = titulos.last_mut().ok_or(BoletoError::InvalidCnabOrder)?;
                    title.codigo_liquidacao = Some(trim(&b[15..17]));
                    title.valor_mora_juros = parse_cents(&b[17..32])?;
                    title.valor_desconto = parse_cents(&b[32..47])?;
                    title.valor_abatimento = parse_cents(&b[47..62])?;
                    title.valor_iof = parse_cents(&b[62..77])?;
                    title.valor_pago = parse_cents(&b[77..92])?;
                    title.valor_recebido = parse_cents(&b[92..107])?;
                    title.valor_outras_despesas = parse_cents(&b[107..122])?;
                    title.valor_outros_creditos = parse_cents(&b[122..137])?;
                    title.data_ocorrencia = parse_date_ddmmyyyy(&b[137..145])?;
                    title.data_credito = parse_date_ddmmyyyy(&b[145..153])?;
                }
                _ => {}
            }
        }
        Ok(Self { cabecalho, titulos })
    }
}

fn our_number_from_return(convenio: &str, line: &[u8]) -> String {
    let raw = if convenio.len() == 6 && trim(&line[37..57]).len() == 17 {
        &line[37..54]
    } else if convenio.len() <= 4 {
        &line[41..48]
    } else if convenio.len() <= 6 {
        &line[43..48]
    } else if convenio.len() == 7 {
        &line[44..54]
    } else {
        &line[37..57]
    };
    trim(raw)
}

fn only_digits(value: String) -> String {
    value.chars().filter(|c| c.is_ascii_digit()).collect()
}

fn trim(value: &[u8]) -> String {
    String::from_utf8_lossy(value).trim().to_owned()
}

fn parse_u32(value: &[u8]) -> Result<u32, BoletoError> {
    let field = trim(value);
    if field.is_empty() {
        return Ok(0);
    }
    field.parse().map_err(|_| BoletoError::InvalidRecordField)
}

fn parse_cents(value: &[u8]) -> Result<f64, BoletoError> {
    let field = trim(value);
    if field.is_empty() {
        return Ok(0.0);
    }
    if !field.bytes().all(|b| b.is_ascii_digit()) {
        return Err(BoletoError::InvalidRecordField);
    }
    let cents: u64 = field.parse().map_err(|_| BoletoError::InvalidAmount)?;
    Ok(cents as f64 / 100.0)
}

fn parse_date_ddmmyyyy(value: &[u8]) -> Result<Option<Date>, BoletoError> {
    let field = trim(value);
    if field.is_empty() || field.bytes().all(|b| b == b'0') {
        return Ok(None);
    }
    if field.len() != 8 || !field.bytes().all(|b| b.is_ascii_digit()) {
        return Err(BoletoError::InvalidDate);
    }
    let day = field[0..2].parse().map_err(|_| BoletoError::InvalidDate)?;
    let month = field[2..4].parse().map_err(|_| BoletoError::InvalidDate)?;
    let year = field[4..8].parse().map_err(|_| BoletoError::InvalidDate)?;
    Date::new(year, month, day).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(record: &mut [u8], range: std::ops::Range<usize>, value: &str) {
        assert_eq!(range.len(), value.len());
        record[range].copy_from_slice(value.as_bytes());
    }

    fn detail(segment: u8, seq: &str) -> Vec<u8> {
        let mut r = vec![b' '; 240];
        fill(&mut r, 0..3, "001");
        fill(&mut r, 3..7, "0001");
        r[7] = b'3';
        fill(&mut r, 8..13, seq);
        r[13] = segment;
        fill(&mut r, 15..17, "06");
        r
    }

    #[test]
    fn parses_bb_cnab240_header_title_and_settlement_segment() {
        let headers = BancoBrasilCnab240Headers::gerar(
            &BancoBrasilCnab400Cedente {
                documento: "12.345.678/0001-99".into(),
                tipo_documento: "02".into(),
                agencia: "1234".into(),
                agencia_dv: "5".into(),
                conta: "12345678".into(),
                conta_dv: "9".into(),
                convenio: "123456".into(),
                nome: "EMPRESA TESTE".into(),
                modalidade: "1".into(),
            },
            "17",
            42,
            Date::new(2026, 12, 2).unwrap(),
            "070809",
            87,
            false,
        )
        .unwrap();
        let mut t = detail(b'T', "00001");
        fill(&mut t, 37..57, "00012345678901234   ");
        fill(&mut t, 57..58, "1");
        fill(&mut t, 58..73, "DOC-123        ");
        fill(&mut t, 73..81, "15122026");
        fill(&mut t, 81..96, "000000000012345");
        fill(&mut t, 105..130, "CTRL-0001                ");
        fill(&mut t, 198..213, "000000000000250");
        fill(&mut t, 213..223, "A1        ");

        let mut u = detail(b'U', "00002");
        fill(&mut u, 17..32, "000000000000100");
        fill(&mut u, 32..47, "000000000000200");
        fill(&mut u, 47..62, "000000000000300");
        fill(&mut u, 62..77, "000000000000400");
        fill(&mut u, 77..92, "000000000000500");
        fill(&mut u, 92..107, "000000000000600");
        fill(&mut u, 107..122, "000000000000700");
        fill(&mut u, 122..137, "000000000000800");
        fill(&mut u, 137..145, "01122026");
        fill(&mut u, 145..153, "02122026");

        let mut batch_trailer = vec![b' '; 240];
        fill(&mut batch_trailer, 0..8, "00100015");
        let mut file_trailer = vec![b' '; 240];
        fill(&mut file_trailer, 0..8, "00199999");
        let records = [
            headers.arquivo,
            headers.lote,
            String::from_utf8(t).unwrap(),
            String::from_utf8(u).unwrap(),
            String::from_utf8(batch_trailer).unwrap(),
            String::from_utf8(file_trailer).unwrap(),
        ];
        let parsed = BancoBrasilCnab240Retorno::parse(&records.join("\r\n")).unwrap();
        assert_eq!(parsed.cabecalho.nome_cedente.trim(), "EMPRESA TESTE");
        assert_eq!(parsed.cabecalho.convenio, "123456");
        assert_eq!(parsed.cabecalho.numero_arquivo, 42);
        assert_eq!(
            parsed.cabecalho.data_arquivo,
            Some(Date::new(2026, 12, 2).unwrap())
        );
        assert_eq!(parsed.titulos.len(), 1);
        let title = &parsed.titulos[0];
        assert_eq!(title.nosso_numero, "00012345678901234");
        assert_eq!(title.carteira, "1");
        assert_eq!(title.numero_documento.trim(), "DOC-123");
        assert_eq!(title.codigo_ocorrencia, 6);
        assert_eq!(title.motivos_rejeicao, vec!["A1"]);
        assert_eq!(title.valor_documento, 123.45);
        assert_eq!(title.valor_despesa_cobranca, 2.5);
        assert_eq!(title.valor_mora_juros, 1.0);
        assert_eq!(title.valor_desconto, 2.0);
        assert_eq!(title.valor_abatimento, 3.0);
        assert_eq!(title.valor_iof, 4.0);
        assert_eq!(title.valor_pago, 5.0);
        assert_eq!(title.valor_recebido, 6.0);
        assert_eq!(title.valor_outras_despesas, 7.0);
        assert_eq!(title.valor_outros_creditos, 8.0);
        assert_eq!(title.codigo_liquidacao.as_deref(), Some("06"));
        assert_eq!(title.data_ocorrencia, Some(Date::new(2026, 12, 1).unwrap()));
        assert_eq!(title.data_credito, Some(Date::new(2026, 12, 2).unwrap()));
    }

    #[test]
    fn rejects_invalid_bank_record_order_and_width() {
        let mut header = vec![b' '; 240];
        fill(&mut header, 0..3, "999");
        header[7] = b'0';
        let mut lote = vec![b' '; 240];
        fill(&mut lote, 0..8, "99900011");
        let mut trailer_lote = vec![b' '; 240];
        fill(&mut trailer_lote, 0..8, "99900015");
        let mut trailer_file = vec![b' '; 240];
        fill(&mut trailer_file, 0..8, "99999999");
        let rows = [
            String::from_utf8(header).unwrap(),
            String::from_utf8(lote).unwrap(),
            " ".repeat(240),
            String::from_utf8(trailer_lote).unwrap(),
            String::from_utf8(trailer_file).unwrap(),
        ];
        assert_eq!(
            BancoBrasilCnab240Retorno::parse(&rows.join("\r\n")),
            Err(BoletoError::InvalidBankCode)
        );
        let malformed = ["x"; 4].join("\r\n");
        assert_eq!(
            BancoBrasilCnab240Retorno::parse(&malformed),
            Err(BoletoError::InvalidCnabRecord)
        );
    }
}
