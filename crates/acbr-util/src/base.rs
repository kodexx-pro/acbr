// SPDX-License-Identifier: LGPL-2.1-or-later
//! Portable helpers ported from `ACBrUtil.Base` (SVN r49422).
use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FormatMask {
    Msk4x2,
    Msk7x2,
    Msk9x2,
    Msk10x2,
    Msk13x2,
    Msk15x2,
    Msk6x3,
    Msk6x4,
    MskAliq,
}

pub fn pos_ex_a(needle: &str, haystack: &str, offset: usize) -> usize {
    if offset == 0 {
        return 0;
    }
    haystack
        .get(offset.saturating_sub(1)..)
        .and_then(|s| s.find(needle))
        .map_or(0, |p| p + offset)
}
pub fn int_to_str_zero(value: i64, width: usize) -> String {
    let s = value.to_string();
    if s.starts_with('-') {
        format!("-{:0>width$}", &s[1..], width = width.saturating_sub(1))
    } else {
        format!("{s:0>width$}", width = width)
    }
}
pub fn string_to_float(input: &str) -> Result<f64, ()> {
    let input = input.trim();
    if input.is_empty() {
        return Err(());
    }
    let last_sep = input
        .char_indices()
        .filter(|(_, c)| *c == '.' || *c == ',')
        .map(|(i, _)| i)
        .last();
    let mut normalized = String::new();
    for (i, c) in input.char_indices() {
        match c {
            '.' | ',' if Some(i) == last_sep => normalized.push('.'),
            '.' | ',' => {}
            _ => normalized.push(c),
        }
    }
    normalized.parse::<f64>().map_err(|_| ())
}

pub fn string_to_float_def(input: &str, default: f64) -> f64 {
    if input.trim().is_empty() {
        default
    } else {
        string_to_float(input).unwrap_or(default)
    }
}
pub fn float_mask(digits: i16, thousands: bool) -> String {
    if digits <= 0 {
        "0".into()
    } else {
        format!(
            "{}0.{}",
            if thousands { "," } else { "" },
            "0".repeat(digits as usize)
        )
    }
}
pub fn float_to_int_str(value: f64, decimal_digits: i16) -> String {
    let mut pow = 1.0_f64;
    for _ in 0..i32::from(decimal_digits).abs() {
        pow *= 10.0;
    }
    let v = value * pow;
    if !v.is_finite() || v > i64::MAX as f64 || v < i64::MIN as f64 {
        return "0".into();
    }
    ((v + if v.is_sign_negative() { -0.5 } else { 0.5 }) as i64).to_string()
}
pub fn string_decimal_to_float(input: &str, decimal_digits: i16) -> Result<f64, ()> {
    let digits = decimal_digits.max(0) as usize;
    let negative = input.starts_with('-');
    let raw = input.trim_start_matches('-');
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(());
    }
    let padded = format!("{:0>width$}", raw, width = digits.saturating_add(1));
    let split = padded.len().saturating_sub(digits);
    let normalized = if digits == 0 {
        padded
    } else {
        format!("{}.{}", &padded[..split], &padded[split..])
    };
    let n = normalized.parse::<f64>().map_err(|_| ())?;
    Ok(if negative { -n } else { n })
}
pub fn float_to_string(value: f64, decimal_separator: char, decimals: Option<usize>) -> String {
    let mut s = match decimals {
        Some(n) => format!("{value:.n$}"),
        None => value.to_string(),
    };
    if decimal_separator != '.' {
        s = s.replace('.', &decimal_separator.to_string());
    }
    s
}
pub fn format_float_br(value: f64, decimals: usize, thousands: bool) -> String {
    let fixed = format!("{value:.decimals$}");
    let (integer, fraction) = fixed.split_once('.').unwrap_or((&fixed, ""));
    let (sign, digits) = integer
        .strip_prefix('-')
        .map_or(("", integer), |d| ("-", d));
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if thousands && i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(c);
    }
    if decimals == 0 {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped},{fraction}")
    }
}
pub fn esta_vazio(value: &str) -> bool {
    value.is_empty()
}
pub fn nao_esta_vazio(value: &str) -> bool {
    !esta_vazio(value)
}
pub fn esta_zerado_f64(value: f64) -> bool {
    value == 0.0
}
pub fn esta_zerado_i32(value: i32) -> bool {
    value == 0
}
pub fn nao_esta_zerado_f64(value: f64) -> bool {
    !esta_zerado_f64(value)
}
pub fn nao_esta_zerado_i32(value: i32) -> bool {
    !esta_zerado_i32(value)
}
pub fn tamanho_igual_str(value: &str, size: usize) -> bool {
    value.chars().count() == size
}
pub fn tamanho_igual_i32(value: i32, size: usize) -> bool {
    value.to_string().len() == size
}
pub fn tamanho_menor(value: &str, size: usize) -> bool {
    value.chars().count() < size
}
pub fn traduz_comando(input: &str) -> Vec<u8> {
    asc_to_bytes(input.split(" | ").next().unwrap_or(input))
}
pub fn asc_to_bytes(input: &str) -> Vec<u8> {
    input
        .trim()
        .split(',')
        .filter(|t| !t.is_empty())
        .map(|t| {
            let token = t.trim();
            if let Some(n) = token.strip_prefix('#').and_then(|n| n.parse::<u8>().ok()) {
                n
            } else {
                token.as_bytes().first().copied().unwrap_or_default()
            }
        })
        .collect()
}
pub fn bytes_to_asc(input: &[u8]) -> String {
    input
        .iter()
        .map(|b| format!("#{b}"))
        .collect::<alloc::vec::Vec<_>>()
        .join(",")
}
pub fn ean13_dv(code: &str) -> Option<char> {
    if !code.bytes().all(|b| b.is_ascii_digit()) || code.len() > 12 {
        return None;
    }
    let padded = format!("{:0>12}", code);
    let sum: u32 = padded
        .bytes()
        .enumerate()
        .map(|(i, b)| u32::from(b - b'0') * if i % 2 == 0 { 1 } else { 3 })
        .sum();
    Some(char::from(b'0' + ((10 - sum % 10) % 10) as u8))
}
pub fn ean13_valido(code: &str) -> bool {
    code.len() == 13
        && code.bytes().all(|b| b.is_ascii_digit())
        && code.chars().nth(12) == ean13_dv(&code[..12])
}
pub fn codigo_uf_para_uf(code: i32) -> &'static str {
    match code {
        12 => "AC",
        27 => "AL",
        16 => "AP",
        13 => "AM",
        29 => "BA",
        23 => "CE",
        53 | 90 | 91 => "DF",
        32 => "ES",
        52 => "GO",
        21 => "MA",
        51 => "MT",
        50 => "MS",
        31 => "MG",
        15 => "PA",
        25 => "PB",
        41 => "PR",
        26 => "PE",
        22 => "PI",
        33 => "RJ",
        24 => "RN",
        43 => "RS",
        11 => "RO",
        14 => "RR",
        42 => "SC",
        35 => "SP",
        28 => "SE",
        17 => "TO",
        _ => "",
    }
}
pub fn uf_para_codigo_uf(uf: &str) -> i32 {
    match uf {
        "AC" => 12,
        "AL" => 27,
        "AP" => 16,
        "AM" => 13,
        "BA" => 29,
        "CE" => 23,
        "DF" => 53,
        "ES" => 32,
        "GO" => 52,
        "MA" => 21,
        "MT" => 51,
        "MS" => 50,
        "MG" => 31,
        "PA" => 15,
        "PB" => 25,
        "PR" => 41,
        "PE" => 26,
        "PI" => 22,
        "RJ" => 33,
        "RN" => 24,
        "RS" => 43,
        "RO" => 11,
        "RR" => 14,
        "SC" => 42,
        "SP" => 35,
        "SE" => 28,
        "TO" => 17,
        _ => 0,
    }
}
fn leap(y: i32) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}
fn valid_date(y: i32, m: u32, d: u32) -> bool {
    let max = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if leap(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    };
    d > 0 && d <= max
}
pub fn validar_ddmmaaaa(s: &str) -> bool {
    s.len() == 8
        && s.bytes().all(|b| b.is_ascii_digit())
        && valid_date(
            s[4..8].parse().unwrap_or(0),
            s[2..4].parse().unwrap_or(0),
            s[..2].parse().unwrap_or(0),
        )
}
pub fn validar_mmaaaa(s: &str) -> bool {
    s.len() == 6 && s.bytes().all(|b| b.is_ascii_digit()) && validar_ddmmaaaa(&format!("01{s}"))
}
pub fn validar_ddmm(s: &str) -> bool {
    if s.len() != 4 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let y = crate::datetime::current_year_utc();
    validar_ddmmaaaa(&format!("{s}{y:04}"))
}
pub fn validar_ddmmaa(s: &str) -> bool {
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let century = crate::datetime::current_year_utc() / 100 * 100;
    validar_ddmmaaaa(&format!(
        "{}{:02}{:02}",
        &s[..4],
        century,
        s[4..].parse::<u32>().unwrap_or(0)
    ))
}
pub fn validar_mmaa(s: &str) -> bool {
    s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit()) && validar_ddmmaa(&format!("01{s}"))
}
pub fn validar_hhmmss(s: &str) -> bool {
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let h = s[..2].parse::<u32>().unwrap_or(99);
    let m = s[2..4].parse::<u32>().unwrap_or(99);
    let sec = s[4..].parse::<u32>().unwrap_or(99);
    h < 24 && m < 60 && sec < 60
}
pub fn validar_hhmm(s: &str) -> bool {
    s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit()) && validar_hhmmss(&format!("{s}00"))
}

pub fn string_to_asc(input: &[u8]) -> String {
    bytes_to_asc(input)
}
pub fn format_float_br_mask(mask: FormatMask, value: f64) -> String {
    match mask {
        FormatMask::Msk4x2 => format_float_br(value, 2, true),
        FormatMask::Msk7x2
        | FormatMask::Msk9x2
        | FormatMask::Msk10x2
        | FormatMask::Msk13x2
        | FormatMask::Msk15x2 => format_float_br(value, 2, true),
        FormatMask::Msk6x3 => format_float_br(value, 3, true),
        FormatMask::Msk6x4 => format_float_br(value, 4, true),
        FormatMask::MskAliq => format!("{:.0}%", value * 100.0),
    }
}
pub fn float_to_string_format(value: f64, decimal_separator: char, format: &str) -> String {
    let decimals = format
        .rsplit_once('.')
        .map(|(_, d)| d.chars().filter(|c| *c == '0' || *c == '#').count())
        .unwrap_or(0);
    let mut s = format_float_br(value, decimals, format.contains(','));
    if decimal_separator != ',' {
        s = s.replace(',', &decimal_separator.to_string())
    }
    s
}
pub fn tamanho_igual_str_or_err<'a>(
    value: &str,
    size: usize,
    message: &'a str,
) -> Result<(), &'a str> {
    if tamanho_igual_str(value, size) {
        Ok(())
    } else {
        Err(message)
    }
}
pub fn tamanho_igual_i32_or_err(value: i32, size: usize, message: &str) -> Result<(), &str> {
    if tamanho_igual_i32(value, size) {
        Ok(())
    } else {
        Err(message)
    }
}
pub fn esta_zerado_i32_or_err(value: i32, message: &str) -> Result<(), &str> {
    if value == 0 {
        Err(message)
    } else {
        Ok(())
    }
}
/// Interpreta `#nn,valor,#nn` como bytes, conforme `ACBrUtil.Base.AscToString`.
/// Tokens numéricos fora de 0..=255 ou malformados são mantidos como texto.
pub fn asc_to_string(input: &str) -> alloc::vec::Vec<u8> {
    let mut output = alloc::vec::Vec::new();
    for token in input.trim().split(',') {
        if token.is_empty() {
            continue;
        }
        if let Some(number) = token.strip_prefix('#').and_then(|s| s.parse::<u16>().ok()) {
            if number <= u8::MAX as u16 {
                output.push(number as u8);
                continue;
            }
        }
        output.extend_from_slice(token.as_bytes());
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    #[test]
    fn numeric_and_masks() {
        assert_eq!(string_to_float("1.234,56"), Ok(1234.56));
        assert_eq!(string_to_float("1,234.56"), Ok(1234.56));
        assert_eq!(float_mask(3, true), ",0.000");
        assert_eq!(format_float_br(1234567.5, 2, true), "1.234.567,50");
        assert_eq!(float_to_int_str(12.345, 2), "1235");
        assert_eq!(string_decimal_to_float("123", 2), Ok(1.23));
    }
    #[test]
    fn ean_and_uf() {
        assert_eq!(ean13_dv("789490001151"), Some('7'));
        assert!(ean13_valido("7894900011517"));
        assert_eq!(uf_para_codigo_uf("SC"), 42);
        assert_eq!(codigo_uf_para_uf(91), "DF");
    }
    #[test]
    fn calendar_validation() {
        assert!(validar_ddmmaaaa("29022024"));
        assert!(!validar_ddmmaaaa("29022023"));
        assert!(validar_hhmm("2359"));
        assert!(!validar_hhmm("2460"));
        assert!(validar_ddmm("3112"));
    }
    #[test]
    fn command_translation() {
        assert_eq!(traduz_comando("#13,#10 | newline"), vec![13, 10]);
        assert_eq!(asc_to_string("#13,v,#10"), vec![13, b'v', 10]);
        assert_eq!(asc_to_string("#256,abc,#x"), b"#256abc#x");
        assert_eq!(pos_ex_a("b", "abc", 2), 2);
    }
}
