//! Stand-ins for the CRT text functions that the C++ config code calls.
//!
// LIFT: stand-in for msvcr100 `_wtoi`, `_wtoi64`, `_wcsicmp`. They have no PDB
// name in the server exes (imports).

/// Reads a decimal number as `_wtoi64` does.
///
/// It skips leading white space, reads one sign and then digits. It stops at
/// the first other character. No digits give 0. A value outside `i64` gives
/// the nearest limit.
#[must_use]
pub fn wtoi64(text: &str) -> i64 {
    let mut chars = text.chars().skip_while(|c| c.is_whitespace()).peekable();
    let negative = match chars.peek() {
        Some('-') => {
            chars.next();
            true
        }
        Some('+') => {
            chars.next();
            false
        }
        _ => false,
    };
    let mut value: i64 = 0;
    for c in chars {
        let Some(digit) = c.to_digit(10) else { break };
        let digit = i64::from(digit);
        value = if negative {
            value.saturating_mul(10).saturating_sub(digit)
        } else {
            value.saturating_mul(10).saturating_add(digit)
        };
    }
    value
}

/// Reads a decimal number as `_wtoi` does. See [`wtoi64`]. A value outside
/// `i32` gives the nearest limit.
#[must_use]
pub fn wtoi(text: &str) -> i32 {
    let v = wtoi64(text);
    i32::try_from(v).unwrap_or(if v < 0 { i32::MIN } else { i32::MAX })
}

/// Compares two texts with no regard to ASCII case, as `_wcsicmp(a, b) == 0`.
#[must_use]
pub fn wcsieq(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wtoi_reads_sign_and_stops_at_text() {
        assert_eq!(wtoi("42"), 42);
        assert_eq!(wtoi("  -17abc"), -17);
        assert_eq!(wtoi("+5"), 5);
        assert_eq!(wtoi("abc"), 0);
        assert_eq!(wtoi(""), 0);
    }

    #[test]
    fn wtoi_clamps_overflow() {
        assert_eq!(wtoi("99999999999"), i32::MAX);
        assert_eq!(wtoi("-99999999999"), i32::MIN);
        assert_eq!(wtoi64("99999999999999999999999"), i64::MAX);
        assert_eq!(wtoi64("-99999999999999999999999"), i64::MIN);
    }

    #[test]
    fn wcsieq_ignores_ascii_case() {
        assert!(wcsieq("GameD", "gamed"));
        assert!(!wcsieq("gamed", "game"));
    }
}
