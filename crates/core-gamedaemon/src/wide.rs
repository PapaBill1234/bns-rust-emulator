//! The C wide string helpers that the lifted code uses.

/// LIFT: the CRT `wcsncpy(dst, src, dst.len())`. The copy stops at the first 0 of `src` (or at its end) and
/// fills the rest of `dst` with 0. A long `src` fills `dst` with no terminator, as in C.
pub fn wcsncpy(dst: &mut [u16], src: &[u16]) {
    let len = src
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(src.len())
        .min(dst.len());
    let (head, tail) = dst.split_at_mut(len);
    head.copy_from_slice(&src[..len]);
    tail.fill(0);
}

/// LIFT: a test helper. The UTF-16 units of `text`.
#[cfg(test)]
pub(crate) fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wcsncpy_pads_and_truncates() {
        let mut dst = [7u16; 4];
        wcsncpy(&mut dst, &utf16("ab"));
        assert_eq!(dst, [97, 98, 0, 0]);
        wcsncpy(&mut dst, &[99, 0, 100]);
        assert_eq!(dst, [99, 0, 0, 0]);
        wcsncpy(&mut dst, &utf16("abcdef"));
        assert_eq!(dst, [97, 98, 99, 100]);
    }
}
