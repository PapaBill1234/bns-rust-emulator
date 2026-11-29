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

/// LIFT: the CRT `towupper` in the "C" locale. Only `a`..=`z` change.
// ❓ The exe can run with another locale. The C++ calls no `setlocale` in the lifted code.
pub fn towupper(c: u16) -> u16 {
    if (u16::from(b'a')..=u16::from(b'z')).contains(&c) {
        c - 32
    } else {
        c
    }
}

/// LIFT: the CRT `towlower` in the "C" locale. Only `A`..=`Z` change.
pub fn towlower(c: u16) -> u16 {
    if (u16::from(b'A')..=u16::from(b'Z')).contains(&c) {
        c + 32
    } else {
        c
    }
}

/// LIFT: the CRT `_wcsicmp` in the "C" locale. A string ends at its first 0 or at the end of the slice. The
/// result is the sign of the first difference after `towlower`.
pub fn wcsicmp(a: &[u16], b: &[u16]) -> i32 {
    let mut i = 0;
    loop {
        let ca = towlower(a.get(i).copied().unwrap_or(0));
        let cb = towlower(b.get(i).copied().unwrap_or(0));
        if ca != cb {
            return if ca < cb { -1 } else { 1 };
        }
        if ca == 0 {
            return 0;
        }
        i += 1;
    }
}

/// LIFT: the length of a C wide string in a slice: the index of the first 0, or the slice length.
pub fn wcslen(s: &[u16]) -> usize {
    s.iter().position(|&c| c == 0).unwrap_or(s.len())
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
    fn wcsicmp_folds_ascii_only() {
        assert_eq!(wcsicmp(&utf16("AbC"), &utf16("aBc")), 0);
        assert_eq!(wcsicmp(&utf16("ab"), &utf16("abc")), -1);
        assert_eq!(wcsicmp(&utf16("b"), &utf16("A")), 1);
        assert_eq!(wcsicmp(&[97, 0, 1], &utf16("A")), 0);
        assert_eq!((towupper(0xE9), towlower(0xC9)), (0xE9, 0xC9));
        assert_eq!(wcslen(&[1, 2, 0, 3]), 2);
    }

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
