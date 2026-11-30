// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BancoBrasilCnab400CabecalhoRetorno {
    pub nome_cedente: String,
    pub agencia: String,
    pub agencia_dv: String,
    pub conta: String,
    pub conta_dv: String,
    pub convenio: String,
    pub numero_arquivo: u32,
    pub data_arquivo: Option<Date>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BancoBrasilCnab400TituloRetorno {
    pub tipo_registro: char,
    pub nosso_numero: String,
    pub carteira: String,
    pub controle_participante: String,
    pub numero_documento: String,
    pub codigo_ocorrencia: u8,
    pub motivo_rejeicao: Option<String>,
    pub liquidado: bool,
    pub data_ocorrencia: Option<Date>,
    pub vencimento: Option<Date>,
    pub valor_documento: f64,
    pub valor_despesa_cobranca: f64,
    pub valor_outras_despesas: f64,
    pub valor_iof: f64,
    pub valor_abatimento: f64,
    pub valor_desconto: f64,
    pub valor_recebido: f64,
    pub valor_mora_juros: f64,
    pub valor_outros_creditos: f64,
    pub data_credito: Option<Date>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BancoBrasilCnab400Retorno {
    pub cabecalho: BancoBrasilCnab400CabecalhoRetorno,
    pub titulos: Vec<BancoBrasilCnab400TituloRetorno>,
}

impl BancoBrasilCnab400Retorno {
    pub fn parse(contents: &str) -> Result<Self, BoletoError> {
        let lines: Vec<&str> = contents.lines().collect();
        if lines.len() < 2
            || lines
                .iter()
                .any(|line| line.len() != 400 || !line.is_ascii())
        {
            return Err(BoletoError::InvalidCnabRecord);
        }
        let header = lines[0].as_bytes();
        let trailer = lines.last().unwrap().as_bytes();
        if header[0] != b'0' || trailer[0] != b'9' {
            return Err(BoletoError::InvalidCnabOrder);
        }
        if &header[76..79] != b"001" {
            return Err(BoletoError::InvalidBankCode);
        }

        let convenio_6 = trim_field(&header[40..46]);
        let convenio_7 = trim_field(&header[149..156]);
        let convenio = if convenio_6.bytes().any(|b| b != b'0') {
            convenio_6
        } else {
            convenio_7
        };
        let cabecalho = BancoBrasilCnab400CabecalhoRetorno {
            nome_cedente: trim_field(&header[46..76]),
            agencia: trim_field(&header[26..30]),
            agencia_dv: trim_field(&header[30..31]),
            conta: trim_field(&header[31..39]),
            conta_dv: trim_field(&header[39..40]),
            convenio,
            numero_arquivo: parse_u32(&header[100..107]),
            data_arquivo: parse_date(&header[94..100]),
        };

        let mut titulos = Vec::new();
        for line in &lines[1..lines.len() - 1] {
            let b = line.as_bytes();
            let kind = b[0];
            if kind != b'1' && kind != b'7' {
                continue;
            }
            let occurrence = parse_u32(&b[108..110]) as u8;
            let wallet = trim_field(&b[106..108]);
            let long_agreement = cabecalho.convenio.len() > 6;
            let long_number = !long_agreement
                && cabecalho.convenio.len() == 6
                && !matches!(wallet.as_str(), "12" | "15" | "17" | "18");
            let our_number = if long_agreement {
                trim_field(&b[70..80])
            } else if long_number {
                trim_field(&b[62..73])
            } else {
                trim_field(&b[68..73])
            };
            let reason = if (2..=10).contains(&occurrence)
                || if long_agreement {
                    occurrence == 85 || occurrence == 86
                } else {
                    occurrence >= 85
                } {
                Some(trim_field(if long_agreement {
                    &b[86..88]
                } else {
                    &b[80..82]
                }))
            } else {
                None
            };
            let credited = &b[175..181];
            let credited_date = if credited.iter().any(|x| *x != b'0' && *x != b' ') {
                parse_date(credited)
            } else {
                None
            };

            titulos.push(BancoBrasilCnab400TituloRetorno {
                tipo_registro: kind as char,
                nosso_numero: our_number,
                carteira: wallet,
                controle_participante: trim_field(if long_agreement {
                    &b[38..63]
                } else {
                    &b[37..62]
                }),
                numero_documento: trim_field(&b[116..126]),
                codigo_ocorrencia: occurrence,
                motivo_rejeicao: reason,
                liquidado: (5..=8).contains(&occurrence) || occurrence == 15 || occurrence == 46,
                data_ocorrencia: parse_date(&b[110..116]),
                vencimento: parse_date(&b[146..152]),
                valor_documento: parse_cents(&b[152..165]),
                valor_despesa_cobranca: parse_cents(&b[181..188]),
                valor_outras_despesas: parse_cents(&b[188..201]),
                valor_iof: parse_cents(&b[214..227]),
                valor_abatimento: parse_cents(&b[227..240]),
                valor_desconto: parse_cents(&b[240..253]),
                valor_recebido: parse_cents(&b[253..266]),
                valor_mora_juros: parse_cents(&b[266..279]),
                valor_outros_creditos: parse_cents(&b[279..292]),
                data_credito: credited_date,
            });
        }

        Ok(Self { cabecalho, titulos })
    }
}

impl BancoBrasilCnab400TituloRetorno {
    /// Descrição do código de ocorrência do retorno CNAB 400 do BB.
    pub fn descricao_ocorrencia(&self) -> Option<&'static str> {
        descricao_ocorrencia_cnab400(self.codigo_ocorrencia)
    }
}

pub fn descricao_ocorrencia_cnab400(codigo: u8) -> Option<&'static str> {
    Some(match codigo {
        2 => "Confirmação de entrada de título",
        3 => "Comando recusado",
        5 => "Liquidado sem registro",
        6 => "Liquidação normal",
        7 => "Liquidação por conta",
        8 => "Liquidação por saldo",
        9 => "Baixa de título",
        10 => "Baixa solicitada",
        11 => "Títulos em ser",
        12 => "Abatimento concedido",
        13 => "Abatimento cancelado",
        14 => "Alteração de vencimento do título",
        15 => "Liquidação em cartório",
        16 => "Confirmação de alteração de juros de mora",
        17 => "Liquidação após baixa ou liquidação de título não registrado",
        19 => "Confirmação de recebimento de instruções para protesto",
        20 => "Débito em conta",
        21 => "Alteração do nome do sacado",
        22 => "Alteração do endereço do sacado",
        23 => "Indicação de encaminhamento a cartório",
        24 => "Sustar protesto",
        25 => "Dispensar juros",
        26 => "Alteração do número do título dado pelo cedente",
        28 => "Manutenção de título vencido",
        31 => "Conceder desconto",
        32 => "Não conceder desconto",
        33 => "Retificar desconto",
        34 => "Alterar data para desconto",
        35 => "Cobrar multa",
        36 => "Dispensar multa",
        37 => "Dispensar indexador",
        38 => "Dispensar prazo limite para recebimento",
        39 => "Alterar prazo limite para recebimento",
        41 => "Alteração do número de controle do participante",
        44 => "Título pago com cheque devolvido",
        46 => "Título pago com cheque, aguardando compensação",
        72 => "Alteração de tipo de cobrança",
        85 => "Inclusão de negativação",
        86 => "Exclusão de negativação",
        96 => "Despesas de protesto",
        97 => "Despesas de sustação de protesto",
        98 => "Débito de custas antecipadas",
        _ => return None,
    })
}

fn trim_field(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_owned()
}

fn parse_u32(bytes: &[u8]) -> u32 {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

fn parse_cents(bytes: &[u8]) -> f64 {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|cents| cents as f64 / 100.0)
        .unwrap_or(0.0)
}

fn parse_date(bytes: &[u8]) -> Option<Date> {
    let s = std::str::from_utf8(bytes).ok()?;
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_digit()) || s == "000000" {
        return None;
    }
    let day = s[0..2].parse().ok()?;
    let month = s[2..4].parse().ok()?;
    let year = 2000 + s[4..6].parse::<i32>().ok()?;
    Date::new(year, month, day).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BancoBrasilCnab400Cedente, BancoBrasilCnab400Remessa, BancoBrasilCnab400Titulo};

    fn fixture() -> BancoBrasilCnab400Titulo {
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
                email: String::new(),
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

    fn generated_file(convenio: &str, carteira: &str, long_record: bool) -> String {
        let cedente = BancoBrasilCnab400Cedente {
            documento: "12345678000199".into(),
            tipo_documento: "02".into(),
            agencia: "1234".into(),
            agencia_dv: "5".into(),
            conta: "12345678".into(),
            conta_dv: "9".into(),
            convenio: convenio.into(),
            nome: "EMPRESA TESTE".into(),
            modalidade: "1".into(),
        };
        let title = fixture();
        let file = BancoBrasilCnab400Remessa::gerar(
            &cedente,
            Date::new(2026, 11, 30).unwrap(),
            42,
            &[title],
        )
        .unwrap();
        let rendered = file.render().unwrap();
        let generated: Vec<&str> = rendered.lines().collect();
        let mut header = generated[0].as_bytes().to_vec();
        if long_record {
            header[149..156].copy_from_slice(convenio.as_bytes());
        }
        let header = String::from_utf8(header).unwrap();
        let mut return_detail = [b' '; 400];
        let kind = if long_record { b'7' } else { b'1' };
        return_detail[0] = kind;
        let mut put = |start: usize, value: &str| {
            return_detail[start - 1..start - 1 + value.len()].copy_from_slice(value.as_bytes());
        };
        put(38, "CTRL-0001");
        if long_record {
            put(71, "1234567890");
        } else {
            put(69, "45678");
        }
        put(107, carteira);
        put(109, "02");
        put(111, "301126");
        put(117, "DOC-42");
        put(147, "151226");
        put(153, "0000000012345");
        let detail = String::from_utf8(return_detail.to_vec()).unwrap();
        format!(
            "{}\r\n{}\r\n{}\r\n",
            header,
            detail,
            generated.last().unwrap()
        )
    }

    #[test]
    fn reads_bb_cnab400_short_agreement_return_fields() {
        let retorno =
            BancoBrasilCnab400Retorno::parse(&generated_file("123456", "17", false)).unwrap();
        assert_eq!(retorno.cabecalho.convenio, "123456");
        assert_eq!(retorno.cabecalho.numero_arquivo, 42);
        assert_eq!(retorno.titulos.len(), 1);
        let title = &retorno.titulos[0];
        assert_eq!(title.tipo_registro, '1');
        assert_eq!(title.nosso_numero, "45678");
        assert_eq!(title.controle_participante, "CTRL-0001");
        assert_eq!(title.numero_documento, "DOC-42");
        assert_eq!(title.codigo_ocorrencia, 2);
        assert_eq!(title.valor_documento, 123.45);
        assert_eq!(title.vencimento, Some(Date::new(2026, 12, 15).unwrap()));
        assert_eq!(
            title.descricao_ocorrencia(),
            Some("Confirmação de entrada de título")
        );
        assert_eq!(descricao_ocorrencia_cnab400(254), None);
    }

    #[test]
    fn reads_bb_cnab400_long_agreement_return_fields() {
        let file = generated_file("1234567", "17", true);
        let retorno = BancoBrasilCnab400Retorno::parse(&file).unwrap();
        assert_eq!(retorno.cabecalho.convenio, "1234567");
        assert_eq!(retorno.titulos[0].tipo_registro, '7');
        assert_eq!(retorno.titulos[0].nosso_numero, "1234567890");
    }

    #[test]
    fn rejects_wrong_bb_cnab400_bank_and_record_width() {
        let mut wrong = generated_file("123456", "17", false);
        wrong.replace_range(76..79, "237");
        assert_eq!(
            BancoBrasilCnab400Retorno::parse(&wrong),
            Err(BoletoError::InvalidBankCode)
        );
        assert_eq!(
            BancoBrasilCnab400Retorno::parse("bad"),
            Err(BoletoError::InvalidCnabRecord)
        );
    }
}
