// SPDX-License-Identifier: LGPL-2.1-or-later
//! Rotinas puras de `ACBrDFeUtil.pas` portadas do snapshot r49422.
use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};

use crate::validar_codigo_uf;
use acbr_math::modulo11_ascii;
#[cfg(feature = "std")]
use acbr_util::current_year_utc;
use acbr_util::only_number;
use acbr_validador::{
    validar_cnpj as validador_validar_cnpj, validar_cnpj_ou_cpf as validador_validar_cnpj_ou_cpf,
    validar_cpf as validador_validar_cpf, validar_gtin as validador_validar_gtin,
    validar_ie as validador_validar_ie, validar_prefixo_gtin as validador_validar_prefixo_gtin,
    validar_uf as validador_validar_uf,
};

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
fn num(s: &str) -> i64 {
    s.parse().unwrap_or(0)
}
fn modulo11(s: &str, first: u8, last: u8) -> Option<char> {
    modulo11_ascii(s.as_bytes(), first, last).map(|n| char::from(b'0' + n))
}
#[cfg(feature = "std")]
fn current_yy() -> i32 {
    current_year_utc().rem_euclid(100)
}
fn slice(s: &str, start: usize, len: usize) -> &str {
    s.get(start..start.saturating_add(len)).unwrap_or("")
}

pub fn formatar_numero_documento_fiscal(value: &str) -> String {
    let v = format!("{:0>9}", value);
    format!(
        "{}.{}.{}",
        slice(&v, 0, 3),
        slice(&v, 3, 3),
        slice(&v, 6, 3)
    )
}
pub fn formatar_numero_documento_fiscal_nfse(value: &str) -> String {
    let v = format!("{:0>15}", value);
    format!("{}.{}", slice(&v, 0, 4), slice(&v, 4, 11))
}
pub fn formatar_chave_acesso(value: &str) -> String {
    let key = remover_literal_chave(value);
    key.as_bytes()
        .chunks_exact(4)
        .map(|c| core::str::from_utf8(c).unwrap_or(""))
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn valida_uf_cidade(uf: i32, cidade: i32) -> bool {
    uf.to_string().get(..2) == cidade.to_string().get(..2)
}
pub fn gerar_codigo_numerico(numero: i32) -> i32 {
    let mut s = format!("{numero}{}", numero.to_string().repeat(9));
    for _ in 0..9 {
        let bytes = s.as_bytes();
        let sum: u32 = (0..9)
            .map(|j| u32::from(bytes[j].saturating_sub(b'0')) * (j as u32 + 2))
            .sum();
        s = format!("{}{s}", sum % 11);
    }
    s.get(..8).and_then(|v| v.parse().ok()).unwrap_or(0)
}
pub fn validar_codigo_dfe(codigo: i64, numero_dfe: i64, digits: usize) -> bool {
    if codigo == numero_dfe {
        return false;
    }
    let invalid7: [i64; 20] = [
        0, 1111111, 2222222, 3333333, 4444444, 5555555, 6666666, 7777777, 8888888, 9999999,
        1234567, 2345678, 3456789, 4567890, 5678901, 6789012, 7890123, 8901234, 9012345, 123456,
    ];
    let invalid8: [i64; 20] = [
        0, 11111111, 22222222, 33333333, 44444444, 55555555, 66666666, 77777777, 88888888,
        99999999, 12345678, 23456789, 34567890, 45678901, 56789012, 67890123, 78901234, 89012345,
        90123456, 1234567,
    ];
    match digits {
        7 => !invalid7.contains(&codigo),
        8 => !invalid8.contains(&codigo),
        _ => false,
    }
}
pub fn valida_didsi(value: &str, year: i32) -> bool {
    let v = only_number(value);
    let yy = year.rem_euclid(100);
    if !(11..=12).contains(&v.len()) || !matches!(v.as_bytes()[0], b'2' | b'4') {
        return false;
    }
    let y = num(slice(&v, 1, 2)) as i32;
    y >= yy - 1
        && y <= yy + 1
        && slice(&v, v.len() - 1, 1)
            == modulo11(slice(&v, 0, v.len() - 1), 2, 9)
                .map(|c| c.to_string())
                .unwrap_or_default()
}
pub fn valida_dire(value: &str, year: i32) -> bool {
    value.len() == 12 && digits(value) && {
        let y = num(slice(value, 0, 2)) as i32;
        y >= year.rem_euclid(100) - 1 && y <= year.rem_euclid(100) + 1
    }
}
pub fn valida_re(value: &str, year: i32) -> bool {
    if value.is_empty() || value == "000000000000" {
        return true;
    }
    if value.len() != 12 || !digits(value) {
        return false;
    }
    let y = num(slice(value, 0, 2)) as i32;
    let serie = num(slice(value, 9, 3));
    y >= year.rem_euclid(100) - 1 && y <= year.rem_euclid(100) + 1 && (1..=999).contains(&serie)
}
pub fn valida_drawback(value: &str, year: i32) -> bool {
    let mut v = only_number(value);
    if v.len() == 11 {
        v = v[2..].to_string();
    }
    if v.len() != 9 || !digits(&v) {
        return false;
    }
    let y = num(slice(&v, 0, 2)) as i32;
    y >= year.rem_euclid(100) - 2
        && y <= year.rem_euclid(100) + 2
        && slice(&v, 8, 1)
            == modulo11(slice(&v, 0, 8), 2, 9)
                .map(|c| c.to_string())
                .unwrap_or_default()
}
pub fn valida_suframa(value: &str) -> bool {
    let mut v = only_number(value);
    if v.len() < 9 {
        v = format!("0{v}");
    }
    if v.len() != 9 || !digits(&v) {
        return false;
    }
    let setor = num(slice(&v, 0, 2));
    let local = num(slice(&v, 6, 2));
    [1, 2, 10, 11, 20, 60].contains(&setor)
        && [1, 10, 30].contains(&local)
        && slice(&v, 8, 1)
            == modulo11(slice(&v, 0, 8), 2, 9)
                .map(|c| c.to_string())
                .unwrap_or_default()
}
pub fn valida_recopi(value: &str) -> bool {
    let v = only_number(value);
    v.len() == 20
        && slice(&v, 18, 1)
            == modulo11(slice(&v, 0, 18), 1, 18)
                .map(|c| c.to_string())
                .unwrap_or_default()
        && slice(&v, 19, 1)
            == modulo11(slice(&v, 0, 19), 1, 19)
                .map(|c| c.to_string())
                .unwrap_or_default()
}
pub fn valida_nve(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 6
        && b[0].is_ascii_alphabetic()
        && b[1].is_ascii_alphabetic()
        && b[2..].iter().all(u8::is_ascii_digit)
}
pub fn gerar_digito(chave: &str) -> Option<u8> {
    let v = remover_literal_chave(chave).to_ascii_uppercase();
    if v.len() != 43 {
        return None;
    }
    modulo11_ascii(v.as_bytes(), 2, 9)
}
pub fn gerar_digito_municipio(municipio: &str) -> String {
    const EX: &[&str] = &[
        "2201919", "2202251", "2201988", "2611533", "3117836", "3152131", "4305871", "5203939",
        "5203962",
    ];
    if municipio == "9999999" {
        return municipio.into();
    }
    if let Some(x) = EX.iter().find(|x| municipio.starts_with(&x[..6])) {
        return (*x).into();
    }
    if municipio.len() < 6
        || !digits(municipio)
        || !validar_codigo_uf(num(slice(municipio, 0, 2)) as i32)
        || slice(municipio, 2, 4) == "0000"
    {
        return "Codigo Invalido".into();
    }
    let weights = b"121212";
    let sum: u32 = municipio
        .bytes()
        .take(6)
        .zip(weights)
        .map(|(d, w)| {
            let x = u32::from(d - b'0') * u32::from(*w - b'0');
            if x > 9 {
                x / 10 + x % 10
            } else {
                x
            }
        })
        .sum();
    format!("{}{}", slice(municipio, 0, 6), (10 - sum % 10) % 10)
}
pub fn validar_aamm(value: &str) -> bool {
    value.len() == 4 && digits(value) && (1..=12).contains(&num(slice(value, 2, 2)))
}
pub fn validar_c_list_serv(value: i32) -> bool {
    const CODES: &[i32] = &[
        101, 102, 103, 104, 105, 106, 107, 108, 201, 302, 303, 304, 305, 401, 402, 403, 404, 405,
        406, 407, 408, 409, 410, 411, 412, 413, 414, 415, 416, 417, 418, 419, 420, 421, 422, 423,
        501, 502, 503, 504, 505, 506, 507, 508, 509, 601, 602, 603, 604, 605, 701, 702, 703, 704,
        705, 706, 707, 708, 709, 710, 711, 712, 713, 716, 717, 718, 719, 720, 721, 722, 801, 802,
        901, 902, 903, 1001, 1002, 1003, 1004, 1005, 1006, 1007, 1008, 1009, 1010, 1101, 1102,
        1103, 1104, 1201, 1202, 1203, 1204, 1205, 1206, 1207, 1208, 1209, 1210, 1211, 1212, 1213,
        1214, 1215, 1216, 1217, 1302, 1303, 1304, 1305, 1401, 1402, 1403, 1404, 1405, 1406, 1407,
        1408, 1409, 1410, 1411, 1412, 1413, 1501, 1502, 1503, 1504, 1505, 1506, 1507, 1508, 1509,
        1510, 1511, 1512, 1513, 1514, 1515, 1516, 1517, 1518, 1601, 1701, 1702, 1703, 1704, 1705,
        1706, 1708, 1709, 1710, 1711, 1712, 1713, 1714, 1715, 1716, 1717, 1718, 1719, 1720, 1721,
        1722, 1723, 1724, 1801, 1901, 2001, 2002, 2003, 2101, 2201, 2301, 2401, 2501, 2502, 2503,
        2504, 2601, 2701, 2801, 2901, 3001, 3101, 3201, 3301, 3401, 3501, 3601, 3701, 3801, 3901,
        4001,
    ];
    CODES.contains(&value)
}
pub fn validar_chave(value: &str) -> bool {
    let k = remover_literal_chave(value);
    if k.len() != 44 || !digits(&k) || gerar_digito(&k[..43]) != k[43..].parse::<u8>().ok() {
        return false;
    }
    if !validar_codigo_uf(num(slice(&k, 0, 2)) as i32) || !validar_aamm(slice(&k, 2, 4)) {
        return false;
    }
    let doc = extrair_cnpj_cpf_chave_acesso(&k);
    if doc.len() == 11 {
        validador_validar_cpf(&doc).is_ok()
    } else {
        validador_validar_cnpj(&doc).is_ok()
    }
}
pub fn validar_cnpj_dfe(value: &str) -> bool {
    validador_validar_cnpj(value).is_ok()
}
pub fn validar_cpf_dfe(value: &str) -> bool {
    validador_validar_cpf(value).is_ok()
}
pub fn validar_cnpj_ou_cpf_dfe(value: &str) -> bool {
    validador_validar_cnpj_ou_cpf(value).is_ok()
}
pub fn validar_mod(modelo: i32, versao: f64) -> bool {
    if versao < 4.0 {
        modelo == 1
    } else {
        modelo == 1 || modelo == 2
    }
}
pub fn validar_municipio(code: i32) -> bool {
    const EX: &[i32] = &[
        2201919, 2202251, 2201988, 2611533, 3117836, 3152131, 4305871, 5203939, 5203962,
    ];
    if code == 9999999 {
        return true;
    }
    let s = code.to_string();
    if EX
        .iter()
        .any(|special| *special / 10 == num(slice(&s, 0, 6)) as i32)
    {
        return EX.contains(&code);
    }
    if s.len() != 7 || !validar_codigo_uf(num(slice(&s, 0, 2)) as i32) || slice(&s, 2, 4) == "0000"
    {
        return false;
    }
    gerar_digito_municipio(&s) == s
}
pub fn validar_numeros(value: &str) -> bool {
    digits(value)
}
pub fn validar_uf_dfe(value: &str) -> bool {
    validador_validar_uf(value).is_ok()
}
pub fn validar_ie_dfe(value: &str, uf: &str) -> bool {
    validador_validar_ie(value, uf).is_ok()
}
pub fn validar_isuf(value: &str) -> bool {
    let n = only_number(value);
    if n.len() < 9 {
        return false;
    }
    let b = n.as_bytes();
    let sum: u32 = (0..9)
        .map(|i| u32::from(b[i] - b'0') * (10 - i) as u32)
        .sum();
    num(slice(&n, 8, 1)) == {
        let d = 11 - (sum % 11);
        if d > 9 {
            0
        } else {
            d as i64
        }
    }
}
pub fn validar_gtin_dfe(value: &str) -> bool {
    validador_validar_gtin(value).is_ok()
}
pub fn validar_prefixo_gtin_dfe(value: &str) -> bool {
    validador_validar_prefixo_gtin(value).is_ok()
}
pub fn validar_protocolo(value: &str, year: i32) -> bool {
    let b = value.as_bytes();
    if b.len() != 15 || !digits(value) {
        return false;
    }
    let uf = num(slice(value, 1, 2)) as i32;
    let y = 2000 + num(slice(value, 3, 2)) as i32;
    num(slice(value, 5, 10)) > 0
        && y > 2000
        && y <= year
        && matches!(b[0],b'1'..=b'5'|b'7'..=b'9')
        && validar_codigo_uf(uf)
}
pub fn validar_recibo(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 15
        && digits(value)
        && num(slice(value, 0, 2)) > 0
        && validar_codigo_uf(num(slice(value, 0, 2)) as i32)
        && matches!(b[2], b'0'..=b'4')
        && num(slice(value, 3, 12)) > 0
}

pub fn remover_literal_chave(value: &str) -> String {
    let b = value.as_bytes();
    for i in 0..b.len().saturating_sub(1) {
        if b[i].is_ascii_digit() && b[i + 1].is_ascii_digit() {
            return value[i..].to_string();
        }
    }
    String::new()
}
pub fn remover_literal_id_chave(value: &str) -> String {
    if value
        .get(..2)
        .map(|s| s.eq_ignore_ascii_case("ID"))
        .unwrap_or(false)
    {
        value[2..].to_string()
    } else {
        value.to_string()
    }
}
pub fn extrair_modelo_chave_acesso(value: &str) -> String {
    slice(&remover_literal_chave(value), 20, 2).to_string()
}
pub fn extrair_uf_chave_acesso(value: &str) -> i32 {
    num(slice(&remover_literal_chave(value), 0, 2)) as i32
}
pub fn extrair_cnpj_cpf_chave_acesso(value: &str) -> String {
    let k = remover_literal_chave(value);
    let model = num(slice(&k, 20, 2));
    let serie = num(slice(&k, 22, 3));
    let emis = num(slice(&k, 34, 1));
    let nff = num(slice(&k, 29, 1));
    if matches!(model, 55 | 65) {
        if emis == 3 {
            if nff == 2 {
                slice(&k, 9, 11).into()
            } else {
                slice(&k, 6, 14).into()
            }
        } else if (910..=969).contains(&serie) {
            slice(&k, 9, 11).into()
        } else {
            slice(&k, 6, 14).into()
        }
    } else if model == 57 && emis == 3 {
        slice(&k, 9, 11).into()
    } else if model == 58 && (920..=969).contains(&serie) {
        slice(&k, 9, 11).into()
    } else {
        slice(&k, 6, 14).into()
    }
}
pub fn extrair_serie_chave_acesso(value: &str) -> i32 {
    let k = remover_literal_chave(value);
    if slice(&k, 20, 2) == "59" {
        num(slice(&k, 22, 9)) as i32
    } else {
        num(slice(&k, 22, 3)) as i32
    }
}
pub fn extrair_numero_chave_acesso(value: &str) -> i32 {
    let k = remover_literal_chave(value);
    if slice(&k, 20, 2) == "59" {
        num(slice(&k, 31, 6)) as i32
    } else {
        num(slice(&k, 25, 9)) as i32
    }
}
pub fn extrair_tipo_emissao_chave_acesso(value: &str) -> i32 {
    let k = remover_literal_chave(value);
    if slice(&k, 20, 2) == "59" {
        0
    } else {
        num(slice(&k, 34, 1)) as i32
    }
}
pub fn extrair_codigo_chave_acesso(value: &str) -> i32 {
    let k = remover_literal_chave(value);
    match num(slice(&k, 20, 2)) {
        59 => num(slice(&k, 37, 6)) as i32,
        62 | 66 | 99 => num(slice(&k, 36, 7)) as i32,
        _ => num(slice(&k, 35, 8)) as i32,
    }
}
pub fn extrair_digito_chave_acesso(value: &str) -> i32 {
    remover_literal_chave(value)
        .chars()
        .last()
        .and_then(|c| c.to_digit(10))
        .unwrap_or(0) as i32
}
pub fn executar_ajuste_tag_nro(corrigir: bool, nro: &str) -> String {
    let n = nro.trim();
    if corrigir && digits(n) && n.len() == 1 {
        format!("00{n}")
    } else if corrigir && digits(n) && n.len() == 2 {
        format!("0{n}")
    } else {
        n.to_string()
    }
}
pub fn extrair_chave_msg(msg: &str) -> String {
    msg.as_bytes()
        .windows(44)
        .filter(|w| w.iter().all(u8::is_ascii_digit))
        .filter_map(|w| core::str::from_utf8(w).ok())
        .find(|s| validar_chave(s))
        .unwrap_or("")
        .to_string()
}
pub fn extrair_protocolo_msg(msg: &str, year: i32) -> String {
    msg.as_bytes()
        .windows(15)
        .filter(|w| w.iter().all(u8::is_ascii_digit))
        .filter_map(|w| core::str::from_utf8(w).ok())
        .find(|s| validar_protocolo(s, year))
        .unwrap_or("")
        .to_string()
}
pub fn extrair_recibo_msg(msg: &str) -> String {
    msg.as_bytes()
        .windows(15)
        .filter(|w| w.iter().all(u8::is_ascii_digit))
        .filter_map(|w| core::str::from_utf8(w).ok())
        .find(|s| validar_recibo(s))
        .unwrap_or("")
        .to_string()
}
pub fn xml_esta_assinado(xml: &str) -> bool {
    xml.to_ascii_lowercase().contains("<signature")
}
pub fn encontrar_uri(xml: &str, element: &str, id_attr: &str) -> Result<String, &'static str> {
    let attr = if id_attr.is_empty() { "Id" } else { id_attr };
    let start = if element.is_empty() {
        0
    } else {
        xml.find(&format!("<{element}")).unwrap_or(xml.len())
    };
    let tail = &xml[start..];
    let needle = format!("{attr}=");
    let Some(p) = tail.find(&needle) else {
        return Ok(String::new());
    };
    let after = &tail[p + needle.len()..];
    let Some(q) = after.find('"') else {
        return Err("Não encontrei inicio do URI: aspas inicial");
    };
    let v = &after[q + 1..];
    let Some(end) = v.find('"') else {
        return Err("Não encontrei inicio do URI: aspas final");
    };
    Ok(v[..end].to_string())
}

/// Códigos de país presentes na tabela de `ValidarCodigoPais` do snapshot ACBr.
const CODIGOS_PAIS: &[u16] = &[
    132, 175, 230, 310, 370, 400, 418, 434, 477, 531, 590, 639, 647, 655, 698, 699, 728, 736, 779,
    809, 817, 833, 850, 876, 884, 906, 930, 973, 981, 990, 1015, 1058, 1082, 1112, 1155, 1198,
    1279, 1376, 1414, 1457, 1490, 1504, 1508, 1511, 1538, 1546, 1589, 1600, 1619, 1635, 1651, 1694,
    1732, 1775, 1830, 1872, 1902, 1937, 1953, 1961, 1988, 1996, 2003, 2291, 2321, 2356, 2399, 2402,
    2437, 2445, 2453, 2461, 2470, 2496, 2518, 2534, 2550, 2593, 2674, 2712, 2755, 2810, 2852, 2895,
    2917, 2933, 2976, 3018, 3050, 3093, 3131, 3174, 3255, 3298, 3310, 3344, 3379, 3417, 3450, 3514,
    3557, 3573, 3595, 3611, 3654, 3697, 3727, 3751, 3794, 3832, 3867, 3913, 3964, 3999, 4030, 4111,
    4200, 4235, 4260, 4278, 4316, 4340, 4383, 4405, 4421, 4456, 4472, 4499, 4502, 4525, 4553, 4588,
    4618, 4642, 4677, 4723, 4740, 4766, 4774, 4855, 4880, 4885, 4901, 4936, 4944, 4952, 4979, 4985,
    4995, 5010, 5053, 5070, 5088, 5118, 5177, 5215, 5258, 5282, 5312, 5355, 5380, 5428, 5452, 5487,
    5517, 5568, 5665, 5738, 5754, 5762, 5780, 5800, 5860, 5894, 5932, 5991, 6033, 6076, 6114, 6238,
    6254, 6289, 6408, 6475, 6602, 6653, 6700, 6750, 6769, 6777, 6781, 6858, 6874, 6904, 6912, 6955,
    6971, 6980, 6998, 7005, 7056, 7102, 7153, 7200, 7285, 7315, 7358, 7370, 7412, 7447, 7480, 7501,
    7544, 7560, 7595, 7600, 7641, 7676, 7706, 7722, 7765, 7803, 7820, 7838, 7889, 7919, 7951, 8001,
    8052, 8109, 8150, 8206, 8230, 8249, 8273, 8281, 8311, 8338, 8451, 8478, 8486, 8508, 8583, 8630,
    8664, 8702, 8737, 8885, 8907, 8958, 9903, 9946, 9950, 9970,
];
/// Retorna 1 para código tabelado, 0 para código não tabelado com DV correto e -1 para DV inválido.
pub fn validar_codigo_pais(code: i32) -> i16 {
    if !(0..=9999).contains(&code) {
        return -1;
    }
    if CODIGOS_PAIS.contains(&(code as u16)) {
        return 1;
    }
    let s = format!("{code:04}");
    let b = s.as_bytes();
    let sum = u32::from(b[0] - b'0') * 4 + u32::from(b[1] - b'0') * 3 + u32::from(b[2] - b'0') * 2;
    let remainder = sum % 11;
    let last = u32::from(b[3] - b'0');
    if remainder < 2 {
        if last == 0 {
            0
        } else {
            -1
        }
    } else if 11 - remainder == last {
        0
    } else {
        -1
    }
}

/// Gera uma chave NFe/CTe/MDFe a partir dos campos já normalizados.
pub fn gerar_chave_acesso(
    uf: i32,
    aamm: &str,
    documento: &str,
    modelo: i32,
    serie: i32,
    numero: i64,
    tipo_emissao: i32,
    codigo: i64,
    site_autorizador: Option<i32>,
) -> Option<String> {
    if aamm.len() != 4 || !digits(aamm) {
        return None;
    }
    let doc = only_number(documento);
    if doc.len() > 14 {
        return None;
    }
    let cnpj = format!("{doc:0>14}");
    let codigo = if codigo == 0 || codigo == -1 {
        #[cfg(feature = "std")]
        {
            gerar_codigo_dfe(numero, if site_autorizador.is_some() { 7 } else { 8 })?
        }
        #[cfg(not(feature = "std"))]
        {
            return None;
        }
    } else if codigo <= -2 {
        0
    } else {
        codigo
    };
    let mut key =
        format!("{uf:0>2}{aamm}{cnpj}{modelo:0>2}{serie:0>3}{numero:0>9}{tipo_emissao:0>1}");
    if let Some(site) = site_autorizador {
        key.push_str(&format!("{site:0>1}{codigo:0>7}"));
    } else {
        key.push_str(&format!("{codigo:0>8}"));
    }
    if key.len() != 43 {
        return None;
    }
    let dv = modulo11_ascii(key.as_bytes(), 2, 9)?;
    key.push(char::from(b'0' + dv));
    Some(key)
}

/// Retorna o dígito para uma chave de 43 posições (0..=9).
pub fn gerar_digito_chave(chave: &str) -> Option<u8> {
    gerar_digito(chave)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fiscal_document_numbers_and_access_key_roundtrip() {
        assert_eq!(formatar_numero_documento_fiscal("1"), "000.000.001");
        assert_eq!(
            formatar_numero_documento_fiscal_nfse("1"),
            "0000.00000000001"
        );
        let key =
            gerar_chave_acesso(35, "2611", "11222333000181", 55, 1, 1, 1, 12345678, None).unwrap();
        assert_eq!(key.len(), 44);
        assert!(validar_chave(&key), "{key}");
        assert_eq!(extrair_uf_chave_acesso(&key), 35);
        assert_eq!(extrair_cnpj_cpf_chave_acesso(&key), "11222333000181");
        assert_eq!(extrair_serie_chave_acesso(&key), 1);
        assert_eq!(extrair_numero_chave_acesso(&key), 1);
        assert_eq!(formatar_chave_acesso(&key).split(' ').count(), 11);
    }

    #[test]
    fn special_document_validations() {
        assert!(valida_re("", 2026));
        assert!(valida_re("000000000000", 2026));
        assert!(valida_dire("260000000000", 2026));
        assert!(!valida_dire("25000000000A", 2026));
        assert!(valida_nve("AA0001"));
        assert!(!valida_nve("A10001"));
        assert!(validar_aamm("2612"));
        assert!(!validar_aamm("2613"));
    }

    #[test]
    fn municipality_and_country_codes() {
        assert!(validar_municipio(2_201_919));
        assert!(!validar_municipio(2_201_910));
        assert_eq!(gerar_digito_municipio("2201910"), "2201919");
        assert_eq!(validar_codigo_pais(1058), 1);
        assert_eq!(validar_codigo_pais(0), 0);
        assert_eq!(validar_codigo_pais(1), -1);
    }

    #[test]
    fn protocol_receipt_and_reference_xml_helpers() {
        assert!(validar_protocolo("135261000000001", 2026));
        assert!(validar_recibo("351000000000001"));
        assert!(!validar_recibo("991000000000001"));
        assert_eq!(
            encontrar_uri("<NFe Id=\"NFe123\">", "NFe", "").unwrap(),
            "NFe123"
        );
        assert!(xml_esta_assinado("<Signature/>"));
        assert!(!xml_esta_assinado("<nfe/>"));
        assert_eq!(
            obter_dfe_xml(
                "<proc><NFe><infNFe>x</infNFe></NFe></proc>",
                "NFe",
                "urn:nfe"
            ),
            "<NFe xmlns=\"urn:nfe\"><infNFe>x</infNFe></NFe>"
        );
        assert!(validar_cnpj("11.222.333/0001-81"));
        assert!(validar_cpf("529.982.247-25"));
        assert!(validar_gtin("7894900011517"));
    }

    #[test]
    fn document_key_literals() {
        assert_eq!(remover_literal_id_chave("id1234"), "1234");
        assert_eq!(remover_literal_chave("NFe 123456789"), "123456789");
        assert!(validar_cnpj_dfe("11.222.333/0001-81"));
        assert!(validar_cpf_dfe("529.982.247-25"));
        assert!(validar_cnpj_ou_cpf_dfe("529.982.247-25"));
    }

    #[test]
    fn csrt_and_payload_hashes_match_reference_algorithm() {
        assert_eq!(
            calcular_hash_csrt("123", "key"),
            "ndUglrGl1EcFahwYPR568TSx0XI="
        );
        assert_eq!(
            calcular_hash_dados(b"data", "key").unwrap(),
            "ACDPvvg1xU8/PGfDIk+s5ti/gEY="
        );
        assert!(calcular_hash_dados(b"", "key").is_err());
    }

    #[test]
    fn document_code_generation_constraints() {
        assert!(!validar_codigo_dfe(1_234_567, 0, 7));
        assert!(validar_codigo_dfe(7_654_321, 0, 7));
        #[cfg(feature = "std")]
        {
            assert!(gerar_codigo_dfe(0, 8).is_some());
            let key =
                gerar_chave_acesso(35, "2611", "11222333000181", 55, 1, 1, 1, 0, None).unwrap();
            assert!(validar_chave(&key));
        }
    }
}

/// Hash CSRT do ACBr: SHA-1 sobre `CSRT + chave`, codificado em Base64.
pub fn calcular_hash_csrt(csrt: &str, chave: &str) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use sha1::{Digest, Sha1};
    STANDARD.encode(Sha1::digest(format!("{csrt}{chave}").as_bytes()))
}

/// Hash de stream do ACBr: Base64(SHA1(chave + Base64(dados))).
pub fn calcular_hash_dados(dados: &[u8], chave: &str) -> Result<String, &'static str> {
    if dados.is_empty() {
        return Err("Dados não especificados");
    }
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use sha1::{Digest, Sha1};
    let encoded = STANDARD.encode(dados);
    let mut input = String::from(chave);
    input.push_str(&encoded);
    Ok(STANDARD.encode(Sha1::digest(input.as_bytes())))
}

#[cfg(feature = "std")]
pub fn calcular_hash_arquivo(
    path: impl AsRef<std::path::Path>,
    chave: &str,
) -> std::io::Result<String> {
    let data = std::fs::read(path)?;
    calcular_hash_dados(&data, chave)
        .map_err(|message| std::io::Error::new(std::io::ErrorKind::InvalidInput, message))
}

/// Extrai um grupo XML e preserva a declaração; operação lexical equivalente ao ACBr.
pub fn obter_dfe_xml(xml: &str, grupo: &str, namespace: &str) -> String {
    let declaration = acbr_util::obtem_declaracao_xml(xml).unwrap_or_default();
    let open = format!("<{grupo}");
    let Some(start) = xml.find(&open) else {
        return String::new();
    };
    let after = &xml[start..];
    let Some(tag_end) = after.find('>') else {
        return String::new();
    };
    let opening = &after[..tag_end + 1];
    let close = format!("</{grupo}>");
    let Some(end) = after.find(&close) else {
        return String::new();
    };
    let body = &after[tag_end + 1..end];
    let tag = if opening.contains("xmlns") {
        opening.to_string()
    } else {
        format!("<{grupo} xmlns=\"{namespace}\">")
    };
    format!("{declaration}{tag}{body}{close}")
}

/// A implementação Pascal desta rotina mantém o template desativado em comentário.
pub const fn signature_element() -> &'static str {
    ""
}

#[cfg(feature = "std")]
pub fn gerar_codigo_dfe(numero_dfe: i64, digitos: usize) -> Option<i64> {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    static SEED: AtomicU64 = AtomicU64::new(0);
    if !(1..=9).contains(&digitos) {
        return None;
    }
    let max = 10_i64.checked_pow(digitos as u32)?.saturating_sub(1);
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos() as u64;
    let mut state = SEED.fetch_add(time | 1, Ordering::Relaxed) ^ time ^ (numero_dfe as u64);
    for _ in 0..10000 {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let candidate = (state % (max as u64 + 1)) as i64;
        if validar_codigo_dfe(candidate, numero_dfe, digitos) {
            return Some(candidate);
        }
    }
    None
}

#[cfg(feature = "std")]
pub fn valida_didsi_atual(value: &str) -> bool {
    valida_didsi(value, current_yy())
}
#[cfg(feature = "std")]
pub fn valida_dire_atual(value: &str) -> bool {
    valida_dire(value, current_yy())
}
#[cfg(feature = "std")]
pub fn valida_re_atual(value: &str) -> bool {
    valida_re(value, current_yy())
}
#[cfg(feature = "std")]
pub fn valida_drawback_atual(value: &str) -> bool {
    valida_drawback(value, current_yy())
}
#[cfg(feature = "std")]
pub fn validar_protocolo_atual(value: &str) -> bool {
    validar_protocolo(value, current_year_utc())
}

/// Registro carregado do arquivo texto de municípios usado pelo componente TACBrIBGE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MunicipioIbge {
    pub codigo: i32,
    pub nome: String,
    pub uf: String,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TabelaIbge {
    municipios: Vec<MunicipioIbge>,
    ufs: Vec<(i32, String)>,
}
impl TabelaIbge {
    /// Carrega linhas ACBrIBGE.txt, aceitando tanto cabeçalho de UF quanto município.
    pub fn parse(text: &str) -> Self {
        let mut table = Self::default();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let fields: Vec<&str> = line.split('|').collect();
            if fields.len() < 4 {
                continue;
            }
            let Ok(code) = fields[0].parse::<i32>() else {
                continue;
            };
            if fields[0].len() == 2 {
                if fields[1].len() == 2 {
                    table.ufs.push((code, fields[1].to_ascii_uppercase()));
                }
                continue;
            }
            if fields[0].len() == 7 && fields[3].len() == 2 {
                table.municipios.push(MunicipioIbge {
                    codigo: code,
                    nome: fields[1].trim().to_string(),
                    uf: fields[3].to_ascii_uppercase(),
                });
            }
        }
        table
    }
    pub fn nome_municipio(&self, code: i32) -> Option<(&str, &str)> {
        self.municipios
            .iter()
            .find(|m| m.codigo == code)
            .map(|m| (m.nome.as_str(), m.uf.as_str()))
    }
    pub fn codigo_municipio(&self, name: &str, uf: &str) -> Option<i32> {
        self.municipios
            .iter()
            .find(|m| m.uf.eq_ignore_ascii_case(uf) && m.nome.eq_ignore_ascii_case(name))
            .map(|m| m.codigo)
    }
    pub fn codigo_uf(&self, uf: &str) -> Option<i32> {
        self.ufs
            .iter()
            .find(|(_, name)| name.eq_ignore_ascii_case(uf))
            .map(|(code, _)| *code)
    }
}
#[cfg(feature = "std")]
pub fn obter_nome_municipio(text: &str, code: i32) -> Option<(String, String)> {
    TabelaIbge::parse(text)
        .nome_municipio(code)
        .map(|(name, uf)| (name.to_string(), uf.to_string()))
}
#[cfg(feature = "std")]
pub fn obter_codigo_municipio(text: &str, name: &str, uf: &str) -> Option<i32> {
    TabelaIbge::parse(text).codigo_municipio(name, uf)
}
#[cfg(feature = "std")]
pub fn obter_codigo_uf(text: &str, uf: &str) -> Option<i32> {
    TabelaIbge::parse(text).codigo_uf(uf)
}

#[cfg(test)]
mod lookup_tests {
    use super::*;
    #[test]
    fn acbr_ibge_table_lookups() {
        let source = "35|SP|São Paulo|SE|Sudeste|0|0\n3500105|Adamantina|35|SP|0|0\n";
        let table = TabelaIbge::parse(source);
        assert_eq!(table.codigo_uf("sp"), Some(35));
        assert_eq!(table.nome_municipio(3500105), Some(("Adamantina", "SP")));
        assert_eq!(table.codigo_municipio("Adamantina", "SP"), Some(3500105));
    }
}

/// Equivalentes booleanos das rotinas de validação expostas por ACBrDFeUtil.
pub fn validar_cnpj(value: &str) -> bool {
    validador_validar_cnpj(value).is_ok()
}
pub fn validar_cpf(value: &str) -> bool {
    validador_validar_cpf(value).is_ok()
}
pub fn validar_cnpj_ou_cpf(value: &str) -> bool {
    validador_validar_cnpj_ou_cpf(value).is_ok()
}
pub fn validar_uf(value: &str) -> bool {
    validador_validar_uf(value).is_ok()
}
pub fn validar_ie(value: &str, uf: &str) -> bool {
    validador_validar_ie(value, uf).is_ok()
}
pub fn validar_gtin(value: &str) -> bool {
    validador_validar_gtin(value).is_ok()
}
pub fn validar_prefixo_gtin(value: &str) -> bool {
    validador_validar_prefixo_gtin(value).is_ok()
}

/// Adaptação de `DataHoraTimeZoneModoDeteccao` sem o objeto Delphi TACBrDFe.
/// `system_offset` e fornecido explicitamente para tornar o cálculo previsível.
pub fn data_hora_timezone_modo_deteccao(
    datetime: f64,
    uf: &str,
    conf: &acbr_util::TimeZoneConf,
    system_offset: &str,
) -> Option<f64> {
    use acbr_util::{datetime_universal, get_utc, timezone_to_bias, TimeZoneModoDeteccao};
    if conf.modo == TimeZoneModoDeteccao::Sistema {
        return Some(datetime);
    }
    let target = get_utc(conf.modo, &conf.timezone, uf, datetime)?;
    let utc = datetime_universal(datetime, system_offset)?;
    let target_bias = timezone_to_bias(&target)?;
    Some(utc - target_bias as f64 / 1440.0)
}
#[cfg(feature = "std")]
pub fn data_hora_timezone_modo_deteccao_sistema(
    datetime: f64,
    uf: &str,
    conf: &acbr_util::TimeZoneConf,
) -> Option<f64> {
    data_hora_timezone_modo_deteccao(datetime, uf, conf, &acbr_util::get_utc_sistema()?)
}

#[cfg(test)]
mod timezone_tests {
    use super::*;
    #[test]
    fn dfe_timezone_adapter_uses_explicit_offsets() {
        let conf = acbr_util::TimeZoneConf {
            modo: acbr_util::TimeZoneModoDeteccao::Manual,
            timezone: "+02:00".into(),
        };
        let converted = data_hora_timezone_modo_deteccao(25569.0, "SP", &conf, "-03:00").unwrap();
        assert!((converted - (25569.0 + 5.0 / 24.0)).abs() < 1e-9);
        let system = acbr_util::TimeZoneConf::default();
        assert_eq!(
            data_hora_timezone_modo_deteccao(25569.0, "SP", &system, "-03:00"),
            Some(25569.0)
        );
    }
}

/// Equivale ao overload de ValidaUFCidade que lança exceção, retornando mensagem em Err.
pub fn valida_uf_cidade_or_err(uf: i32, cidade: i32, mensagem: &str) -> Result<(), &str> {
    if valida_uf_cidade(uf, cidade) {
        Ok(())
    } else {
        Err(mensagem)
    }
}

/// Gera chave usando TDateTime Delphi: a data é convertida para AAMM e a UF vem do código ACBr.
pub fn gerar_chave_acesso_datetime(
    uf_code: i32,
    datetime: f64,
    documento: &str,
    modelo: i32,
    serie: i32,
    numero: i64,
    tipo_emissao: i32,
    codigo: i64,
    site_autorizador: Option<i32>,
) -> Option<String> {
    let date = acbr_util::d_to_s(datetime)?;
    let aamm = date.get(2..6)?;
    let uf = acbr_util::codigo_uf_para_uf(uf_code);
    if uf.is_empty() {
        return None;
    }
    gerar_chave_acesso(
        uf_code,
        aamm,
        documento,
        modelo,
        serie,
        numero,
        tipo_emissao,
        codigo,
        site_autorizador,
    )
}

#[cfg(test)]
mod date_key_tests {
    use super::*;
    #[test]
    fn datetime_access_key_uses_year_and_month() {
        let date = acbr_util::encode_datetime(2026, 11, 28, 12, 0, 0, 0).unwrap();
        let key =
            gerar_chave_acesso_datetime(35, date, "11222333000181", 55, 1, 1, 1, 12345678, None)
                .unwrap();
        assert_eq!(&key[2..6], "2611");
        assert!(valida_uf_cidade_or_err(33, 3304144, "invalid").is_ok());
        assert_eq!(
            valida_uf_cidade_or_err(32, 3304144, "invalid"),
            Err("invalid")
        );
    }
}
