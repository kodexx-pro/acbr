// SPDX-License-Identifier: LGPL-2.1-or-later
//! Portable date/time operations based on Delphi `TDateTime` and `ACBrUtil.DateTime` (SVN r49422).
use alloc::{
    format,
    string::{String, ToString},
};
const UNIX_TDATE: f64 = 25569.0;
const MS_DAY: f64 = 86_400_000.0;
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y - i32::from(m <= 2);
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = (y - era * 400) as u32;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era as i64) * 146097 + doe as i64 - 719468
}
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut y = yoe as i32 + era as i32 * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    y += i32::from(m <= 2);
    (y, m, d)
}
fn parts(value: f64) -> Option<(i32, u32, u32, u32, u32, u32, u32)> {
    if !value.is_finite() {
        return None;
    }
    let day = libm::floor(value) as i64;
    let (y, m, d) = civil_from_days(day + days_from_civil(1899, 12, 30));
    let frac = value - day as f64;
    let ms = libm::floor((frac * MS_DAY) + 0.5) as u32 % 86_400_000;
    Some((
        y,
        m,
        d,
        ms / 3_600_000,
        (ms / 60_000) % 60,
        (ms / 1000) % 60,
        ms % 1000,
    ))
}
pub fn encode_datetime(y: i32, m: u32, d: u32, h: u32, min: u32, s: u32, ms: u32) -> Option<f64> {
    if m == 0 || m > 12 || h > 23 || min > 59 || s > 59 || ms > 999 {
        return None;
    }
    let max = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 0,
    };
    if d == 0 || d > max {
        return None;
    }
    let base = days_from_civil(y, m, d) - days_from_civil(1899, 12, 30);
    Some(
        base as f64
            + (h as f64 * 3_600_000.0 + min as f64 * 60_000.0 + s as f64 * 1000.0 + ms as f64)
                / MS_DAY,
    )
}
pub fn datetime_todh(value: f64) -> Option<String> {
    let (y, m, d, h, n, s, _) = parts(value)?;
    Some(format!("{y:04}-{m:02}-{d:02}T{h:02}:{n:02}:{s:02}"))
}
pub fn datetime_to_data_hora(value: f64) -> Option<String> {
    let (y, m, d, h, n, s, _) = parts(value)?;
    Some(format!("{d:02}{m:02}{y:04}{h:02}{n:02}{s:02}"))
}
pub fn time_to_decimal(value: f64) -> Option<f64> {
    let (_, _, _, h, n, _, _) = parts(value)?;
    Some(h as f64 + n as f64 / 60.0)
}
pub fn date_to_iso8601(value: f64) -> Option<String> {
    let (y, m, d, _, _, _, _) = parts(value)?;
    Some(format!("{y:04}-{m:02}-{d:02}"))
}
pub fn datetime_to_iso8601(value: f64, timezone: &str, milliseconds: bool) -> Option<String> {
    let (y, m, d, h, n, s, ms) = parts(value)?;
    let tz = if timezone.is_empty() { "Z" } else { timezone };
    Some(if milliseconds {
        format!("{y:04}-{m:02}-{d:02}T{h:02}:{n:02}:{s:02}.{ms:03}{tz}")
    } else {
        format!("{y:04}-{m:02}-{d:02}T{h:02}:{n:02}:{s:02}{tz}")
    })
}
fn number(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        None
    } else {
        s.parse().ok()
    }
}
pub fn iso8601_to_datetime(input: &str) -> Option<f64> {
    let b = input.as_bytes();
    if b.len() < 10 || b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') {
        return None;
    }
    let y = number(&input[0..4])? as i32;
    let m = number(&input[5..7])?;
    let d = number(&input[8..10])?;
    let (h, n, s, ms) = if b.len() >= 19 {
        if b.get(10) != Some(&b'T') && b.get(10) != Some(&b' ') {
            return None;
        }
        if b.get(13) != Some(&b':') || b.get(16) != Some(&b':') {
            return None;
        }
        let ms = if b.len() > 19 && b[19] == b'.' {
            let end = input[20..]
                .find(|c: char| !c.is_ascii_digit())
                .map(|i| 20 + i)
                .unwrap_or(b.len());
            let mut frac = input[20..end].to_string();
            frac.truncate(3);
            while frac.len() < 3 {
                frac.push('0')
            }
            number(&frac).unwrap_or(0)
        } else {
            0
        };
        (
            number(&input[11..13])?,
            number(&input[14..16])?,
            number(&input[17..19])?,
            ms,
        )
    } else {
        (0, 0, 0, 0)
    };
    encode_datetime(y, m, d, h, n, s, ms)
}
pub fn sto_d(input: &str) -> f64 {
    let s = input.trim();
    if s.len() < 8 {
        return 0.0;
    }
    let parse = |a, b| number(s.get(a..b).unwrap_or(""));
    encode_datetime(
        parse(0, 4).unwrap_or(0) as i32,
        parse(4, 6).unwrap_or(0),
        parse(6, 8).unwrap_or(0),
        parse(8, 10).unwrap_or(0),
        parse(10, 12).unwrap_or(0),
        parse(12, 14).unwrap_or(0),
        0,
    )
    .unwrap_or(0.0)
}
pub fn d_to_s(value: f64) -> Option<String> {
    let (y, m, d, _, _, _, _) = parts(value)?;
    Some(format!("{y:04}{m:02}{d:02}"))
}
pub fn dt_to_s(value: f64) -> Option<String> {
    let (y, m, d, h, n, s, _) = parts(value)?;
    Some(format!("{y:04}{m:02}{d:02}{h:02}{n:02}{s:02}"))
}
#[cfg(feature = "std")]
pub fn current_year_utc() -> i32 {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86400) as i64)
        .unwrap_or(0);
    civil_from_days(days).0
}
#[cfg(not(feature = "std"))]
pub fn current_year_utc() -> i32 {
    2000
}
#[cfg(feature = "std")]
pub fn now_datetime() -> Option<f64> {
    Some(chrono::Utc::now().timestamp_millis() as f64 / MS_DAY + UNIX_TDATE)
}
#[cfg(not(feature = "std"))]
pub fn now_datetime() -> Option<f64> {
    None
}
pub fn unix_datetime_base() -> f64 {
    UNIX_TDATE
}
pub fn datetime_to_unix_milliseconds(value: f64) -> Option<i64> {
    let v = (value - UNIX_TDATE) * MS_DAY;
    if v.is_finite() && v >= i64::MIN as f64 && v <= i64::MAX as f64 {
        Some((v + if v < 0.0 { -0.5 } else { 0.5 }) as i64)
    } else {
        None
    }
}
pub fn unix_milliseconds_to_datetime(value: i64) -> f64 {
    UNIX_TDATE + value as f64 / MS_DAY
}
pub fn bias_to_timezone(bias: i32) -> String {
    if bias == 0 {
        return "Z".into();
    }
    format!(
        "{}{:02}:{:02}",
        if bias > 0 { '-' } else { '+' },
        bias.abs() / 60,
        bias.abs() % 60
    )
}
pub fn str_is_timezone(s: &str) -> bool {
    if s.eq_ignore_ascii_case("Z") {
        return true;
    }
    let b = s.as_bytes();
    b.len() == 6
        && (b[0] == b'+' || b[0] == b'-')
        && b[3] == b':'
        && b[1..3].iter().chain(b[4..6].iter()).all(u8::is_ascii_digit)
}
pub fn str_has_timezone(s: &str) -> bool {
    s.ends_with('Z')
        || s.ends_with('z')
        || s.get(s.len().saturating_sub(6)..)
            .map(str_is_timezone)
            .unwrap_or(false)
}
pub fn timezone_to_bias(s: &str) -> Option<i32> {
    let s = s.trim();
    if s.eq_ignore_ascii_case("Z") {
        return Some(0);
    }
    let tz = if s.len() > 6 { &s[s.len() - 6..] } else { s };
    if !str_is_timezone(tz) {
        return None;
    }
    let h = number(&tz[1..3])? as i32;
    let m = number(&tz[4..6])? as i32;
    if h > 23 || m > 59 {
        return None;
    }
    Some((h * 60 + m) * if tz.starts_with('+') { -1 } else { 1 })
}
pub fn first_sunday(year: i32, month: u32) -> Option<f64> {
    let first = encode_datetime(year, month, 1, 0, 0, 0, 0)?;
    let dow = ((days_from_civil(year, month, 1) + 4).rem_euclid(7)) as i64;
    Some(first + ((7 - dow) % 7) as f64)
}
pub fn third_sunday(year: i32, month: u32) -> Option<f64> {
    Some(first_sunday(year, month)? + 14.0)
}
pub fn easter_date(year: i32) -> Option<f64> {
    let a = year % 19;
    let b = year / 100;
    let c = year % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = (h + l - 7 * m + 114) % 31 + 1;
    encode_datetime(year, month as u32, day as u32, 0, 0, 0, 0)
}
pub fn carnival_date(year: i32) -> Option<f64> {
    Some(easter_date(year)? - 47.0)
}
pub fn daylight_start(year: i32) -> Option<f64> {
    if year >= 2019 {
        Some(0.0)
    } else if year >= 2018 {
        first_sunday(year, 11)
    } else {
        third_sunday(year, 10)
    }
}
pub fn daylight_end(year: i32) -> Option<f64> {
    if year > 2019 {
        return Some(0.0);
    }
    let third = third_sunday(year, 2)?;
    let sun = carnival_date(year)? - 2.0;
    Some(if libm::fabs(sun - third) < 0.000001 {
        third + 7.0
    } else {
        third
    })
}
pub fn is_working_day(value: f64) -> Option<bool> {
    let (y, m, d, _, _, _, _) = parts(value)?;
    let dow = (days_from_civil(y, m, d) + 4).rem_euclid(7);
    Some(dow != 0 && dow != 6)
}
pub fn working_days_between(start: f64, end: f64) -> Option<i32> {
    if start <= 0.0 {
        return Some(0);
    }
    let (mut day, finish) = (libm::floor(start) as i64 + 1, libm::floor(end) as i64);
    let mut n = 0;
    while day <= finish {
        if is_working_day(day as f64)? {
            n += 1
        }
        day += 1
    }
    Some(n)
}
pub fn inc_working_day(value: f64, amount: i32) -> Option<f64> {
    let mut day = libm::floor(value) as i64;
    let step = if amount < 0 { -1 } else { 1 };
    if amount == 0 {
        while !is_working_day(day as f64)? {
            day += 1
        }
        return Some(day as f64 + value - libm::floor(value));
    }
    let mut done = 0;
    while done != amount {
        day += step;
        if is_working_day(day as f64)? {
            done += step as i32
        }
    }
    Some(day as f64 + value - libm::floor(value))
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimeZoneModoDeteccao {
    Sistema,
    Pcn,
    Manual,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimeZoneConf {
    pub modo: TimeZoneModoDeteccao,
    pub timezone: String,
}
impl Default for TimeZoneConf {
    fn default() -> Self {
        Self {
            modo: TimeZoneModoDeteccao::Sistema,
            timezone: String::new(),
        }
    }
}
impl TimeZoneConf {
    pub fn set_modo(&mut self, modo: TimeZoneModoDeteccao) {
        self.modo = modo;
        if modo != TimeZoneModoDeteccao::Manual {
            self.timezone.clear()
        } else if self.timezone.is_empty() {
            self.timezone = get_utc_sistema().unwrap_or_default()
        }
    }
    pub fn set_timezone(&mut self, value: &str) -> Result<(), &'static str> {
        if self.modo != TimeZoneModoDeteccao::Manual {
            self.timezone.clear();
            return Ok(());
        }
        let value = if value.trim().is_empty() {
            get_utc_sistema().ok_or("timezone do sistema indisponível")?
        } else {
            value.to_string()
        };
        if !str_is_timezone(&value) || value.eq_ignore_ascii_case("Z") {
            return Err("timezone deve usar o formato ±HH:MM");
        }
        let h = number(&value[1..3]).unwrap_or(99);
        let m = number(&value[4..6]).unwrap_or(99);
        if h > 14 || m > 59 {
            return Err("offset fora da faixa ACBr");
        }
        self.timezone = value;
        Ok(())
    }
}
#[cfg(feature = "std")]
pub fn get_utc_sistema() -> Option<String> {
    let minutes = -chrono::Local::now().offset().local_minus_utc() / 60;
    Some(bias_to_timezone(minutes))
}
#[cfg(not(feature = "std"))]
pub fn get_utc_sistema() -> Option<String> {
    None
}
pub fn get_utc(modo: TimeZoneModoDeteccao, manual: &str, uf: &str, value: f64) -> Option<String> {
    match modo {
        TimeZoneModoDeteccao::Sistema => get_utc_sistema(),
        TimeZoneModoDeteccao::Pcn => get_utc_uf(uf, value),
        TimeZoneModoDeteccao::Manual => {
            if str_is_timezone(manual) {
                Some(manual.to_string())
            } else {
                None
            }
        }
    }
}
pub fn ajustar_data_hora_para_uf(value: f64, uf: &str) -> Option<(f64, String)> {
    Some((value, get_utc_uf(uf, value)?))
}
pub fn get_utc_uf(uf: &str, value: f64) -> Option<String> {
    let (year, month, _, _, _, _, _) = parts(value)?;
    let eligible = matches!(
        uf,
        "MT" | "MS" | "GO" | "MG" | "ES" | "RJ" | "SP" | "PR" | "SC" | "RS" | "DF"
    );
    let start_year = if month < 10 { year - 1 } else { year };
    let end_year = if month < 10 { year } else { year + 1 };
    let dst = eligible
        && daylight_start(start_year).unwrap_or(0.0) <= value
        && daylight_end(end_year).unwrap_or(0.0) >= value;
    let base = uf_utc(uf);
    if dst && base == "-04:00" {
        Some("-03:00".into())
    } else if dst && base == "-03:00" {
        Some("-02:00".into())
    } else {
        Some(base.into())
    }
}
pub fn is_horario_de_verao(uf: &str, value: f64) -> Option<bool> {
    get_utc_uf(uf, value).map(|z| z != uf_utc(uf))
}
pub fn uf_utc(uf: &str) -> &'static str {
    match uf {
        "AC" => "-05:00",
        "AM" | "RR" | "RO" | "MT" | "MS" => "-04:00",
        "90" | "91" | "" | "AP" | "PA" | "MA" | "PI" | "TO" | "GO" | "CE" | "RN" | "PB" | "PE"
        | "AL" | "SE" | "BA" | "MG" | "ES" | "RJ" | "SP" | "PR" | "SC" | "RS" | "DF" => "-03:00",
        _ => "-03:00",
    }
}
pub fn ajustar_data_hora_para_uf_com<F>(value: f64, uf: &str, adjust: F) -> Option<(f64, String)>
where
    F: FnOnce(f64, &str) -> (f64, String),
{
    let (date, tz) = ajustar_data_hora_para_uf(value, uf)?;
    Some(adjust(date, &tz))
}
pub fn date_time_with_timezone_code(value: f64, uf_code: i32) -> Option<String> {
    date_time_with_timezone(value, crate::base::codigo_uf_para_uf(uf_code))
}
pub fn get_utc_uf_offset(uf: &str) -> &'static str {
    uf_utc(uf)
}

/// Parses the common ACBr date forms (ISO, Brazilian DMY and slash-separated YMD).
pub fn string_to_datetime(input: &str, format: &str) -> Option<f64> {
    let clean = input.trim();
    if clean.is_empty() || clean == "0" {
        return Some(0.0);
    }
    if clean.as_bytes().get(4) == Some(&b'-') {
        return iso8601_to_datetime(clean);
    }
    let mut value = clean.to_string();
    if str_has_timezone(&value) {
        if value.ends_with('Z') || value.ends_with('z') {
            value.pop();
        } else if value.len() >= 6 {
            value.truncate(value.len() - 6)
        }
    }
    let (date, time) = value
        .split_once(' ')
        .map_or((value.as_str(), None), |(d, t)| (d, Some(t)));
    let components: alloc::vec::Vec<_> = date
        .split(|c: char| !c.is_ascii_digit())
        .filter(|x| !x.is_empty())
        .collect();
    let (mut y, m, d) = if components.len() == 3 {
        let order = format.to_ascii_lowercase();
        let mut positions = [
            (order.find('d').unwrap_or(usize::MAX), 'd'),
            (order.find('m').unwrap_or(usize::MAX), 'm'),
            (order.find('y').unwrap_or(usize::MAX), 'y'),
        ];
        positions.sort_by_key(|x| x.0);
        let year_first = components[0].len() == 4 || positions[0].1 == 'y';
        if year_first {
            (
                number(components[0])? as i32,
                number(components[1])?,
                number(components[2])?,
            )
        } else if positions[0].1 == 'm' {
            (
                number(components[2])? as i32,
                number(components[0])?,
                number(components[1])?,
            )
        } else {
            (
                number(components[2])? as i32,
                number(components[1])?,
                number(components[0])?,
            )
        }
    } else if components.len() == 1 && components[0].len() == 8 {
        let x = components[0];
        (number(&x[..4])? as i32, number(&x[4..6])?, number(&x[6..])?)
    } else {
        return None;
    };
    if y < 100 {
        y += 2000
    }
    let (h, n, sec, ms) = if let Some(t) = time {
        let t = t.trim();
        let items: alloc::vec::Vec<_> = t.split(':').collect();
        if items.len() < 2 {
            return None;
        }
        let h = number(items[0])?;
        let n = number(items[1])?;
        let (ss, ms) = if let Some(s) = items.get(2) {
            let (whole, fraction) = s.split_once('.').unwrap_or((s, ""));
            let mut frac = fraction.chars().take(3).collect::<String>();
            while frac.len() < 3 {
                frac.push('0')
            }
            (number(whole).unwrap_or(0), number(&frac).unwrap_or(0))
        } else {
            (0, 0)
        };
        (h, n, ss, ms)
    } else {
        (0, 0, 0, 0)
    };
    encode_datetime(y, m, d, h, n, sec, ms)
}

pub fn string_to_datetime_def(input: &str, default: f64, format: &str) -> f64 {
    string_to_datetime(input, format).unwrap_or(default)
}
pub fn format_datetime_br(value: f64, format: &str) -> Option<String> {
    let (y, m, d, h, n, s, ms) = parts(value)?;
    let effective = if format.is_empty() {
        "DD/MM/YYYY hh:nn:ss"
    } else {
        format
    };
    let mut out = effective.to_string();
    let tokens = [
        ("YYYY", format!("{y:04}")),
        ("yyyy", format!("{y:04}")),
        ("DD", format!("{d:02}")),
        ("dd", format!("{d:02}")),
        ("MM", format!("{m:02}")),
        ("mm", format!("{m:02}")),
        ("HH", format!("{h:02}")),
        ("hh", format!("{h:02}")),
        ("NN", format!("{n:02}")),
        ("nn", format!("{n:02}")),
        ("SS", format!("{s:02}")),
        ("ss", format!("{s:02}")),
        ("ZZZ", format!("{ms:03}")),
        ("zzz", format!("{ms:03}")),
    ];
    for (a, b) in tokens {
        out = out.replace(a, &b)
    }
    Some(out)
}
pub fn format_date_br(value: f64, format: &str) -> Option<String> {
    let f = if format.is_empty() {
        "DD/MM/YYYY"
    } else {
        format
    };
    format_datetime_br(libm::floor(value), f)
}
pub fn date_time_with_timezone(value: f64, uf: &str) -> Option<String> {
    let tz = get_utc_uf(uf, value)?;
    datetime_todh(value).map(|s| format!("{}{}", s, tz))
}
pub fn ajustar_data(input: &str) -> String {
    let s = input.trim();
    if !s.contains('/') {
        return s.to_string();
    }
    let parts: alloc::vec::Vec<_> = s.split('/').collect();
    if parts.len() != 2 && parts.len() != 3 {
        return s.to_string();
    }
    if parts[0].len() == 4 {
        format!(
            "{}/{:0>2}/{}",
            parts[0],
            parts[1],
            parts.get(2).copied().unwrap_or("1")
        )
    } else {
        let year = parts.get(2).copied().unwrap_or("0");
        let year = if year.len() <= 2 {
            format!("20{:0>2}", year)
        } else {
            year.to_string()
        };
        format!("{:0>2}/{:0>2}/{}", parts[0], parts[1], year)
    }
}
pub fn parse_data_hora(input: &str) -> String {
    let s = input
        .trim()
        .to_ascii_uppercase()
        .replace('T', " ")
        .replace('Z', "");
    let mut p = s.splitn(2, ' ');
    let date = p.next().unwrap_or("").replace('-', "/");
    let time = p.next().unwrap_or("");
    let time = time.split(['+', '-', '.']).next().unwrap_or(time);
    let d = ajustar_data(&date);
    if time.is_empty() {
        d
    } else {
        format!("{d} {time}")
    }
}
pub fn encode_data_hora(input: &str, date_format: &str) -> f64 {
    let parsed = parse_data_hora(input);
    string_to_datetime(&parsed, date_format).unwrap_or(0.0)
}
pub fn datetime_universal(value: f64, timezone: &str) -> Option<f64> {
    let bias = timezone_to_bias(timezone)?;
    Some(value + bias as f64 / 1440.0)
}
pub fn datetime_universal_to_local(value: f64, timezone: &str) -> Option<f64> {
    let bias = timezone_to_bias(timezone)?;
    Some(value - bias as f64 / 1440.0)
}
pub fn datetime_universal_system(value: f64) -> Option<f64> {
    let dt = if value == 0.0 { now_datetime()? } else { value };
    datetime_universal(dt, &get_utc_sistema()?)
}
pub fn datetime_universal_to_local_system(value: f64) -> Option<f64> {
    let dt = if value == 0.0 { now_datetime()? } else { value };
    datetime_universal_to_local(dt, &get_utc_sistema()?)
}
pub fn datetime_to_unix_milliseconds_local(value: f64) -> Option<i64> {
    let bias = timezone_to_bias(&get_utc_sistema()?)?;
    datetime_to_unix_milliseconds_with_bias(value, bias)
}
pub fn unix_milliseconds_to_datetime_local(value: i64) -> Option<f64> {
    let bias = timezone_to_bias(&get_utc_sistema()?)?;
    Some(unix_milliseconds_to_datetime_with_bias(value, bias))
}
pub fn datetime_to_unix_milliseconds_with_bias(value: f64, bias: i32) -> Option<i64> {
    datetime_to_unix_milliseconds(value + bias as f64 / 1440.0)
}
pub fn unix_milliseconds_to_datetime_with_bias(value: i64, bias: i32) -> f64 {
    unix_milliseconds_to_datetime(value) - bias as f64 / 1440.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tdate_and_iso() {
        let d = encode_datetime(1970, 1, 1, 0, 0, 0, 0).unwrap();
        assert_eq!(d, 25569.0);
        assert_eq!(d_to_s(d).as_deref(), Some("19700101"));
        assert_eq!(dt_to_s(d + 0.5).as_deref(), Some("19700101120000"));
        assert_eq!(
            datetime_todh(d + 0.5).as_deref(),
            Some("1970-01-01T12:00:00")
        );
        assert_eq!(
            iso8601_to_datetime("2024-02-29T12:34:56.123-03:00")
                .and_then(datetime_to_iso8601_for_test),
            Some("2024-02-29T12:34:56.123Z".into())
        );
    }
    fn datetime_to_iso8601_for_test(x: f64) -> Option<String> {
        datetime_to_iso8601(x, "", true)
    }
    #[test]
    fn easter_unix_tz() {
        assert_eq!(
            date_to_iso8601(easter_date(2024).unwrap()).as_deref(),
            Some("2024-03-31")
        );
        assert_eq!(
            date_to_iso8601(carnival_date(2024).unwrap()).as_deref(),
            Some("2024-02-13")
        );
        assert_eq!(datetime_to_unix_milliseconds(25569.0), Some(0));
        assert_eq!(timezone_to_bias("-03:00"), Some(180));
        assert_eq!(bias_to_timezone(180), "-03:00");
    }
    #[test]
    fn parse_format_and_legacy_dst() {
        let d = string_to_datetime("31/12/2024 23:59:58", "").unwrap();
        let us = string_to_datetime("12/31/2024", "MM/DD/YYYY").unwrap();
        assert_eq!(date_to_iso8601(us).as_deref(), Some("2024-12-31"));
        assert_eq!(
            datetime_to_iso8601(d, "", false).as_deref(),
            Some("2024-12-31T23:59:58Z")
        );
        assert_eq!(format_date_br(d, "").as_deref(), Some("31/12/2024"));
        assert_eq!(
            date_to_iso8601(
                get_utc_uf("RS", encode_datetime(2018, 11, 10, 0, 0, 0, 0).unwrap())
                    .map(|_| encode_datetime(2018, 11, 10, 0, 0, 0, 0).unwrap())
                    .unwrap()
            )
            .as_deref(),
            Some("2018-11-10")
        );
        let date = encode_datetime(2018, 11, 10, 0, 0, 0, 0).unwrap();
        assert_eq!(get_utc_uf("RS", date).as_deref(), Some("-02:00"));
        let mut conf = TimeZoneConf::default();
        conf.set_modo(TimeZoneModoDeteccao::Manual);
        assert!(conf.set_timezone("-03:00").is_ok());
        assert_eq!(conf.timezone, "-03:00");
    }
    #[test]
    fn work_days() {
        let mon = encode_datetime(2024, 1, 8, 0, 0, 0, 0).unwrap();
        assert_eq!(working_days_between(mon, mon + 4.0), Some(4));
        assert_eq!(
            date_to_iso8601(inc_working_day(mon, 5).unwrap()).as_deref(),
            Some("2024-01-15")
        );
    }
}
