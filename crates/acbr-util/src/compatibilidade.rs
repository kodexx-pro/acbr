// SPDX-License-Identifier: LGPL-2.1-or-later
//! Portable compatibility helpers from `ACBrUtil.Compatibilidade` (SVN r49422).

/// Delphi-compatible `RoundTo` using ties-to-even (the RTL `Round` behavior).
pub fn round_to(value: f64, digit: i32) -> f64 {
    let factor = libm::pow(10.0, digit as f64);
    if !value.is_finite() || factor == 0.0 || !factor.is_finite() {
        return value;
    }
    let scaled = value / factor;
    let floor = libm::floor(scaled);
    let fraction = scaled - floor;
    let rounded = if fraction < 0.5 {
        floor
    } else if fraction > 0.5 {
        floor + 1.0
    } else if (floor as i64) % 2 == 0 {
        floor
    } else {
        floor + 1.0
    };
    rounded * factor
}
/// Legacy `SimpleRoundTo`: rounds halves away from zero only on the positive path,
/// matching the historical ACBr helper implementation.
pub fn simple_round_to(value: f64, digit: i32) -> f64 {
    let factor = libm::pow(10.0, digit as f64);
    if !value.is_finite() || factor == 0.0 || !factor.is_finite() {
        return value;
    }
    let x = value / factor;
    let y = if x >= 0.0 {
        libm::trunc(x + 0.5)
    } else {
        libm::trunc(x + 0.5)
    };
    y * factor
}
pub fn if_then<T: Copy>(condition: bool, yes: T, no: T) -> T {
    if condition {
        yes
    } else {
        no
    }
}
pub fn pos_ex(needle: &str, haystack: &str, offset: usize) -> usize {
    crate::base::pos_ex_a(needle, haystack, offset)
}
pub fn char_in_set(c: char, set: &[char]) -> bool {
    set.contains(&c)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conditional_and_search() {
        assert_eq!(if_then(true, 7, 3), 7);
        assert_eq!(if_then(false, "a", "b"), "b");
        assert_eq!(pos_ex("x", "abx", 1), 3);
        assert!(char_in_set('x', &['x', 'y']));
    }
    #[test]
    fn legacy_rounding() {
        assert_eq!(round_to(125.0, 1), 120.0);
        assert_eq!(round_to(135.0, 1), 140.0);
        assert_eq!(simple_round_to(1.25, -1), 1.3);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FormatSettings {
    pub decimal_separator: char,
    pub thousand_separator: char,
    pub date_separator: char,
    pub time_separator: char,
}
pub fn create_format_settings() -> FormatSettings {
    FormatSettings {
        decimal_separator: '.',
        thousand_separator: ',',
        date_separator: '/',
        time_separator: ':',
    }
}
#[cfg(feature = "std")]
pub type BytesStream = std::io::Cursor<alloc::vec::Vec<u8>>;
