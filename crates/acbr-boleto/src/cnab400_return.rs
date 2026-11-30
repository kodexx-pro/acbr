// SPDX-License-Identifier: LGPL-2.1-or-later
use super::BoletoError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cnab400ReturnBank {
    Sicoob,
    Sicredi,
    Itau,
    Bradesco,
    BancoBrasil,
    Caixa,
    Santander,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cnab400ReturnedTitle {
    pub nosso_numero: String,
    pub seu_numero: String,
    pub numero_documento: String,
    pub ocorrencia: String,
    pub motivos_ocorrencia: Vec<String>,
    pub data_ocorrencia: String,
    pub vencimento: String,
    pub valor_documento_centavos: u64,
    pub tarifa_centavos: u64,
    pub outras_despesas_centavos: u64,
    pub iof_centavos: u64,
    pub abatimento_centavos: u64,
    pub desconto_centavos: u64,
    pub valor_recebido_centavos: u64,
    pub juros_centavos: u64,
    pub outros_creditos_centavos: u64,
    pub data_credito: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cnab400ReturnFile {
    pub bank: Cnab400ReturnBank,
    pub records: Vec<String>,
    pub titles: Vec<Cnab400ReturnedTitle>,
}

pub struct Cnab400ReturnParser;
impl Cnab400ReturnParser {
    pub fn parse(
        contents: &str,
        bank: Cnab400ReturnBank,
    ) -> Result<Cnab400ReturnFile, BoletoError> {
        let normalized = contents.replace("\r\n", "\n");
        if normalized.contains('\r') {
            return Err(BoletoError::InvalidCnabRecord);
        }
        let records: Vec<String> = normalized
            .split_terminator('\n')
            .map(str::to_owned)
            .collect();
        if records.len() < 2 || records.iter().any(|r| r.len() != 400 || !r.is_ascii()) {
            return Err(BoletoError::InvalidCnabRecord);
        }
        let header = &records[0];
        let valid_header = match bank {
            Cnab400ReturnBank::Sicoob => header.starts_with("02RETORNO"),
            Cnab400ReturnBank::Sicredi => field(header, 77, 3)? == "748",
            Cnab400ReturnBank::Itau => field(header, 77, 3)? == "341",
            Cnab400ReturnBank::Bradesco => field(header, 77, 3)? == "237",
            Cnab400ReturnBank::BancoBrasil => field(header, 77, 3)? == "001",
            Cnab400ReturnBank::Caixa => field(header, 77, 3)? == "104",
            Cnab400ReturnBank::Santander => matches!(field(header, 77, 3)?, "033" | "353"),
        };
        if !valid_header || field(records.last().unwrap(), 1, 1)? != "9" {
            return Err(BoletoError::InvalidCnabRecord);
        }

        let mut titles = Vec::new();
        for record in records.iter().skip(1).take(records.len() - 2) {
            let record_type = field(record, 1, 1)?;
            if record_type != "1"
                && !(matches!(
                    bank,
                    Cnab400ReturnBank::BancoBrasil | Cnab400ReturnBank::Caixa
                ) && record_type == "7")
            {
                continue;
            }
            titles.push(parse_title(record, bank, header)?);
        }
        Ok(Cnab400ReturnFile {
            bank,
            records,
            titles,
        })
    }
}

fn field(record: &str, start: usize, width: usize) -> Result<&str, BoletoError> {
    let start = start.checked_sub(1).ok_or(BoletoError::InvalidCnabRecord)?;
    record
        .get(start..start + width)
        .ok_or(BoletoError::InvalidCnabRecord)
}

fn number(record: &str, start: usize, width: usize) -> Result<u64, BoletoError> {
    let raw = field(record, start, width)?.trim();
    if raw.is_empty() {
        return Ok(0);
    }
    if !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(BoletoError::InvalidCnabRecord);
    }
    raw.parse().map_err(|_| BoletoError::InvalidCnabRecord)
}
fn nonzero_code(record: &str, start: usize, width: usize) -> Result<Option<String>, BoletoError> {
    let raw = field(record, start, width)?.trim();
    if raw.is_empty() || raw.bytes().all(|b| b == b'0') {
        return Ok(None);
    }
    if !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(BoletoError::InvalidCnabRecord);
    }
    Ok(Some(raw.to_owned()))
}

fn parse_title(
    record: &str,
    bank: Cnab400ReturnBank,
    header: &str,
) -> Result<Cnab400ReturnedTitle, BoletoError> {
    let record_type = field(record, 1, 1)?;
    let (
        nosso_start,
        nosso_width,
        seu_start,
        seu_width,
        doc_start,
        credit_start,
        credit_width,
        tariff_start,
        tariff_width,
        other_expenses_start,
        juros_start,
    ) = match bank {
        Cnab400ReturnBank::Sicoob => (67, 8, 38, 25, 117, 176, 6, 176, 13, 189, 267),
        Cnab400ReturnBank::Sicredi => (48, 9, 117, 10, 117, 329, 8, 176, 13, 189, 267),
        // ACBrBancoItau.DefinePosicaoNossoNumeroRetorno (CNAB 400), default
        // LerNossoNumeroCompleto=false: posição 86, oito dígitos.
        Cnab400ReturnBank::Itau => (86, 8, 38, 25, 117, 296, 6, 176, 13, 189, 267),
        // ACBrBancoBradesco inherits TACBrBancoClass's CNAB 400 layout.
        Cnab400ReturnBank::Bradesco => (71, 11, 38, 25, 117, 296, 6, 176, 13, 189, 267),
        // Banco do Brasil has position-6 and position-7 return layouts.
        Cnab400ReturnBank::BancoBrasil => {
            let agreement6 = field(header, 41, 6)?.trim_matches(|c| c == '0' || c == ' ');
            let agreement7 = field(header, 150, 7)?.trim_matches(|c| c == '0' || c == ' ');
            let agreement = if agreement6.is_empty() {
                agreement7
            } else {
                agreement6
            };
            let wallet = field(record, 107, 2)?;
            if record_type == "7" {
                (71, 10, 39, 25, 117, 176, 6, 182, 7, 189, 267)
            } else if agreement.len() > 6 {
                (71, 10, 38, 25, 117, 176, 6, 182, 7, 189, 267)
            } else if agreement.len() == 6 && !matches!(wallet, "12" | "15" | "17" | "18") {
                (63, 11, 38, 25, 117, 176, 6, 182, 7, 189, 267)
            } else {
                (69, 5, 38, 25, 117, 176, 6, 182, 7, 189, 267)
            }
        }
        // ACBrBancoCaixa.LerRetorno400: nosso número posição 59 (15 dígitos),
        // carteira/mensagem e crédito em posições específicas da Caixa.
        Cnab400ReturnBank::Caixa => (59, 15, 32, 25, 117, 294, 6, 176, 13, 189, 267),
        // ACBrBancoSantander.LerRetorno400: nosso número inicia na posição 63;
        // quando não se solicita leitura completa, são retornados 7 dígitos.
        Cnab400ReturnBank::Santander => (63, 7, 38, 25, 117, 296, 6, 176, 13, 189, 267),
    };
    let credit_raw = field(record, credit_start, credit_width)?.trim();
    let credit = (!credit_raw.is_empty() && credit_raw.bytes().any(|b| b != b'0'))
        .then(|| credit_raw.to_owned());
    let motivos_ocorrencia = match bank {
        Cnab400ReturnBank::Caixa => nonzero_code(record, 80, 2)?.into_iter().collect(),
        Cnab400ReturnBank::Santander if number(record, 135, 2)? > 0 => [137, 140, 143]
            .into_iter()
            .filter_map(|start| nonzero_code(record, start, 3).transpose())
            .collect::<Result<Vec<_>, _>>()?,
        _ => Vec::new(),
    };
    let juros_centavos = if bank == Cnab400ReturnBank::Santander {
        number(record, 202, 13)?
            .checked_mul(100)
            .and_then(|raw| raw.checked_add(number(record, juros_start, 13).ok()?))
            .ok_or(BoletoError::InvalidCnabRecord)?
    } else {
        number(record, juros_start, 13)?
    };
    Ok(Cnab400ReturnedTitle {
        nosso_numero: field(record, nosso_start, nosso_width)?.trim().to_owned(),
        seu_numero: field(record, seu_start, seu_width)?.trim().to_owned(),
        numero_documento: field(record, doc_start, 10)?.trim().to_owned(),
        ocorrencia: field(record, 109, 2)?.to_owned(),
        motivos_ocorrencia,
        data_ocorrencia: field(record, 111, 6)?.to_owned(),
        vencimento: field(record, 147, 6)?.to_owned(),
        valor_documento_centavos: number(record, 153, 13)?,
        tarifa_centavos: number(record, tariff_start, tariff_width)?,
        outras_despesas_centavos: number(record, other_expenses_start, 13)?,
        iof_centavos: number(record, 215, 13)?,
        abatimento_centavos: number(record, 228, 13)?,
        desconto_centavos: number(record, 241, 13)?,
        valor_recebido_centavos: number(record, 254, 13)?,
        juros_centavos,
        outros_creditos_centavos: number(record, 280, 13)?,
        data_credito: credit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(width: usize, fill: char) -> String {
        std::iter::repeat_n(fill, width).collect()
    }

    #[test]
    fn parses_sicoob_title_fields_and_cents() {
        let mut header = record(400, ' ');
        header.replace_range(0..9, "02RETORNO");
        let mut detail = record(400, ' ');
        detail.replace_range(0..1, "1");
        detail.replace_range(37..62, &format!("{:<25}", "NF-778"));
        detail.replace_range(66..74, "12345678");
        detail.replace_range(108..110, "06");
        detail.replace_range(110..116, "301126");
        detail.replace_range(116..126, "DOC-778   ");
        detail.replace_range(146..152, "311226");
        detail.replace_range(152..165, "0000000012345");
        detail.replace_range(253..266, "0000000012000");
        let mut trailer = record(400, ' ');
        trailer.replace_range(0..1, "9");
        let file = Cnab400ReturnParser::parse(
            &format!("{header}\r\n{detail}\r\n{trailer}\r\n"),
            Cnab400ReturnBank::Sicoob,
        )
        .unwrap();
        let title = &file.titles[0];
        assert_eq!(title.nosso_numero, "12345678");
        assert_eq!(title.seu_numero, "NF-778");
        assert_eq!(title.ocorrencia, "06");
        assert_eq!(title.valor_documento_centavos, 12345);
        assert_eq!(title.valor_recebido_centavos, 12000);
    }

    #[test]
    fn parses_sicredi_title_and_rejects_wrong_bank_or_record_width() {
        let mut header = record(400, ' ');
        header.replace_range(76..79, "748");
        let mut detail = record(400, ' ');
        detail.replace_range(0..1, "1");
        detail.replace_range(47..56, "123456789");
        detail.replace_range(108..110, "02");
        detail.replace_range(116..126, "NF-001    ");
        detail.replace_range(152..165, "0000000005000");
        let mut trailer = record(400, ' ');
        trailer.replace_range(0..1, "9");
        let body = format!("{header}\n{detail}\n{trailer}");
        let parsed = Cnab400ReturnParser::parse(&body, Cnab400ReturnBank::Sicredi).unwrap();
        assert_eq!(parsed.titles[0].nosso_numero, "123456789");
        assert_eq!(parsed.titles[0].valor_documento_centavos, 5000);
        assert!(Cnab400ReturnParser::parse(&body, Cnab400ReturnBank::Sicoob).is_err());
        assert!(Cnab400ReturnParser::parse(
            &format!("{}\n", &body[..400]),
            Cnab400ReturnBank::Sicredi
        )
        .is_err());
    }

    fn generic_return_fixture(bank_code: &str) -> (String, String, String) {
        let mut header = record(400, ' ');
        header.replace_range(0..1, "0");
        header.replace_range(76..79, bank_code);
        let mut detail = record(400, ' ');
        detail.replace_range(0..1, "1");
        detail.replace_range(108..110, "06");
        detail.replace_range(110..116, "301126");
        detail.replace_range(116..126, "DOC-100   ");
        detail.replace_range(146..152, "311226");
        detail.replace_range(152..165, "0000000012345");
        detail.replace_range(175..188, "0000000000123");
        detail.replace_range(188..201, "0000000000456");
        detail.replace_range(253..266, "0000000012000");
        let mut trailer = record(400, ' ');
        trailer.replace_range(0..1, "9");
        (header, detail, trailer)
    }

    #[test]
    fn parses_itau_return_fields_using_pascal_cnab400_positions() {
        let (header, mut detail, trailer) = generic_return_fixture("341");
        detail.replace_range(37..62, &format!("{:<25}", "IT-001"));
        detail.replace_range(85..93, "12345678");
        detail.replace_range(295..301, "011226");
        let parsed = Cnab400ReturnParser::parse(
            &format!("{header}\r\n{detail}\r\n{trailer}\r\n"),
            Cnab400ReturnBank::Itau,
        )
        .unwrap();
        let title = &parsed.titles[0];
        assert_eq!(title.nosso_numero, "12345678");
        assert_eq!(title.seu_numero, "IT-001");
        assert_eq!(title.ocorrencia, "06");
        assert_eq!(title.data_ocorrencia, "301126");
        assert_eq!(title.vencimento, "311226");
        assert_eq!(title.data_credito.as_deref(), Some("011226"));
        assert_eq!(title.valor_recebido_centavos, 12000);
        assert_eq!(title.tarifa_centavos, 123);
        assert_eq!(title.outras_despesas_centavos, 456);
    }

    #[test]
    fn parses_bradesco_inherited_generic_layout_and_checks_bank_code() {
        let (header, mut detail, trailer) = generic_return_fixture("237");
        detail.replace_range(37..62, &format!("{:<25}", "BR-222"));
        detail.replace_range(70..81, "00001234567");
        detail.replace_range(295..301, "021226");
        let parsed = Cnab400ReturnParser::parse(
            &format!("{header}\n{detail}\n{trailer}"),
            Cnab400ReturnBank::Bradesco,
        )
        .unwrap();
        let title = &parsed.titles[0];
        assert_eq!(title.nosso_numero, "00001234567");
        assert_eq!(title.seu_numero, "BR-222");
        assert_eq!(title.data_credito.as_deref(), Some("021226"));
        assert_eq!(title.tarifa_centavos, 123);
        assert!(Cnab400ReturnParser::parse(
            &format!("{header}\n{detail}\n{trailer}"),
            Cnab400ReturnBank::Itau,
        )
        .is_err());
    }

    #[test]
    fn parses_banco_brasil_position_six_return_and_special_tariff_fields() {
        let (mut header, mut detail, trailer) = generic_return_fixture("001");
        header.replace_range(40..46, "123456");
        detail.replace_range(37..62, &format!("{:<25}", "BB-333"));
        detail.replace_range(62..73, "00012345678");
        detail.replace_range(106..108, "01");
        detail.replace_range(175..181, "011226");
        detail.replace_range(181..188, "0000123");
        detail.replace_range(188..201, "0000000000456");
        let parsed = Cnab400ReturnParser::parse(
            &format!("{header}\n{detail}\n{trailer}"),
            Cnab400ReturnBank::BancoBrasil,
        )
        .unwrap();
        let title = &parsed.titles[0];
        assert_eq!(title.nosso_numero, "00012345678");
        assert_eq!(title.seu_numero, "BB-333");
        assert_eq!(title.tarifa_centavos, 123);
        assert_eq!(title.outras_despesas_centavos, 456);
        assert_eq!(title.data_credito.as_deref(), Some("011226"));
    }

    #[test]
    fn parses_caixa_detail_type_seven_with_bank_specific_offsets() {
        let (header, mut detail, trailer) = generic_return_fixture("104");
        detail.replace_range(0..1, "7");
        detail.replace_range(31..56, &format!("{:<25}", "CX-444"));
        detail.replace_range(58..73, "000000001234567");
        detail.replace_range(293..299, "031226");
        detail.replace_range(79..81, "12");
        let parsed = Cnab400ReturnParser::parse(
            &format!("{header}\r\n{detail}\r\n{trailer}\r\n"),
            Cnab400ReturnBank::Caixa,
        )
        .unwrap();
        let title = &parsed.titles[0];
        assert_eq!(title.nosso_numero, "000000001234567");
        assert_eq!(title.seu_numero, "CX-444");
        assert_eq!(title.motivos_ocorrencia, ["12"]);
        assert_eq!(title.data_credito.as_deref(), Some("031226"));
        assert_eq!(title.valor_recebido_centavos, 12000);
        assert_eq!(title.tarifa_centavos, 123);
    }

    #[test]
    fn parses_santander_return_fields_reasons_and_interest() {
        let (header, mut detail, trailer) = generic_return_fixture("033");
        detail.replace_range(62..69, "1234567");
        detail.replace_range(37..62, &format!("{:<25}", "SAN-555"));
        detail.replace_range(134..136, "01");
        detail.replace_range(136..139, "001");
        detail.replace_range(139..142, "002");
        detail.replace_range(142..145, "   ");
        detail.replace_range(201..214, "0000000000002");
        detail.replace_range(266..279, "0000000000034");
        detail.replace_range(295..301, "041226");
        let parsed = Cnab400ReturnParser::parse(
            &format!("{header}\n{detail}\n{trailer}"),
            Cnab400ReturnBank::Santander,
        )
        .unwrap();
        let title = &parsed.titles[0];
        assert_eq!(title.nosso_numero, "1234567");
        assert_eq!(title.seu_numero, "SAN-555");
        assert_eq!(title.ocorrencia, "06");
        assert_eq!(title.motivos_ocorrencia, ["001", "002"]);
        assert_eq!(title.tarifa_centavos, 123);
        assert_eq!(title.outras_despesas_centavos, 456);
        assert_eq!(title.juros_centavos, 234);
        assert_eq!(title.data_credito.as_deref(), Some("041226"));
    }
}
