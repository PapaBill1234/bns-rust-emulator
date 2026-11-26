//! Text packets of the management port.
//!
//! C++ source: `TextPacket::ComposeText` and `TextPacket::DecomposeText`.
//!
//! Wire form: `[size: u16][units: i16][UTF-16LE text]`. The contract frame
//! puts `units` in `Frame::cmd` and the text in `Frame::body`. The text is a
//! list of tokens with one space between them.
//!
// ❓ The C++ string token rules (for example quotes) are not verified. The
// port splits at spaces only.

use contract::{EncodeError, Writer};

/// Decodes the text of a frame into `out`. Returns `false` when the body is
/// shorter than the unit count.
///
/// PDB: `TextPacket::DecomposeText`.
pub fn decompose_text(units: u16, body: &[u8], out: &mut String) -> bool {
    out.clear();
    let Some(text) = body.get(..usize::from(units) * 2) else {
        return false;
    };
    let iter = text.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c));
    out.extend(char::decode_utf16(iter).map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER)));
    true
}

/// The tokens of a text.
pub fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(' ').filter(|t| !t.is_empty())
}

/// Reads a `q` token: a decimal number or a hex number with `0x`.
#[must_use]
pub fn parse_i64(token: &str) -> Option<i64> {
    if let Some(hex) = token.strip_prefix("0x").or_else(|| token.strip_prefix("0X")) {
        // Hex is the bit pattern, as `%I64X` prints it.
        return u64::from_str_radix(hex, 16).ok().map(u64::cast_signed);
    }
    token.parse().ok()
}

/// The unit count of a reply text. It goes into the command field.
#[must_use]
pub fn text_units(text: &str) -> Option<u16> {
    u16::try_from(text.encode_utf16().count())
        .ok()
        .filter(|n| *n <= i16::MAX as u16)
}

/// Writes the text as UTF-16LE with no length prefix.
///
/// PDB: `TextPacket::ComposeText`.
pub fn compose_text(w: &mut Writer<'_>, text: &str) -> Result<(), EncodeError> {
    for unit in text.encode_utf16() {
        w.u16(unit)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decompose_text_and_tokens() {
        let src = "ResetPostStatus 0x10  5 -3";
        let mut body = Vec::new();
        compose_text(&mut Writer::new(&mut body, 4096), src).unwrap();
        let units = text_units(src).unwrap();
        let mut s = String::new();
        assert!(decompose_text(units, &body, &mut s));
        assert_eq!(s, src);
        let t: Vec<&str> = tokens(&s).collect();
        assert_eq!(t, ["ResetPostStatus", "0x10", "5", "-3"]);
        assert_eq!(parse_i64(t[1]), Some(16));
        assert_eq!(parse_i64(t[3]), Some(-3));
        assert_eq!(parse_i64("0xFFFFFFFFFFFFFFFF"), Some(-1));
        assert_eq!(parse_i64("x"), None);
        assert!(!decompose_text(units + 1, &body, &mut s));
    }
}
