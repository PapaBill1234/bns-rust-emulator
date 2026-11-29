//! `base64.cpp`: the base 64 text decoder of the GameDaemon (`Bin2TextBase64`).
//!
//! The decoder is loose. It skips each byte that is not in the alphabet. It does not check the `=` padding.
//! Thus the result for a bad text is part of the contract: the tests keep it.

/// LIFT: the value of one alphabet byte (`A-Za-z0-9+/`). `None` is a byte that the decoder skips.
fn sextet(c: u8) -> Option<i32> {
    match c {
        b'A'..=b'Z' => Some(i32::from(c - b'A')),
        b'a'..=b'z' => Some(i32::from(c - b'a') + 26),
        b'0'..=b'9' => Some(i32::from(c - b'0') + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// PDB: `Bin2TextBase64::Decode` (GameDaemon 0x6df0c0).
///
/// `src_len` is the C++ `srcLen`. The decoder reads at most `src_len` bytes of `src`. A 0 byte at the start of a
/// group of 4 ends the text. A 0 byte inside a group is a skipped byte. `dst` is the output buffer. `dst_len` is
/// the C++ `int *`. On entry it is the size of `dst`. On exit it is the byte count that the text needs. A `None`
/// `dst_len` gives `false`.
///
/// The result is `false` when `dst` is `None` or when the bytes do not fit in `*dst_len`. In that case the
/// decoder still counts the bytes. Thus a call with `dst = None` gives the needed size. After a group that does
/// not fit, the decoder writes no more bytes. The bytes of the groups before it stay in `dst`.
// PARITY: the C++ writes through a raw pointer and it trusts `*dstLen`. The port writes only inside `dst`. A
// `dst` that is shorter than `*dst_len` gives `false`, as for a group that does not fit.
pub fn decode(src: &[u8], src_len: i32, dst: Option<&mut [u8]>, dst_len: Option<&mut i32>) -> bool {
    let Some(dst_len) = dst_len else {
        return false;
    };
    let end = usize::try_from(src_len).map_or(0, |n| n.min(src.len()));
    let text = src.get(..end).unwrap_or(&[]);
    let mut overflow = dst.is_none();
    let dst = dst.unwrap_or_default();
    let mut at = 0usize;
    let mut written: i32 = 0;
    let mut pos = 0usize;
    while let Some(&first) = text.get(pos) {
        if first == 0 {
            break;
        }
        // One group: the next 4 bytes of the alphabet. A byte outside the alphabet does not count.
        let mut acc: i32 = 0;
        let mut bits: i32 = 0;
        let mut taken = 0;
        while taken < 4 {
            let Some(&c) = text.get(pos) else {
                break;
            };
            pos += 1;
            if let Some(v) = sextet(c) {
                acc = v | (acc << 6);
                bits += 6;
                taken += 1;
            }
        }
        let count = bits / 8;
        if !overflow && written.saturating_add(count) > *dst_len {
            overflow = true;
        }
        let mut shifted = acc << (24 - bits);
        for _ in 0..count {
            written = written.saturating_add(1);
            if !overflow {
                let [_, _, byte, _] = shifted.to_le_bytes();
                match dst.get_mut(at) {
                    Some(slot) => *slot = byte,
                    None => overflow = true,
                }
                at += 1;
            }
            shifted <<= 8;
        }
    }
    *dst_len = written;
    !overflow
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decode with a big buffer.
    fn run(text: &[u8]) -> Option<Vec<u8>> {
        let mut out = vec![0xEEu8; 64];
        let mut n = 64;
        decode(
            text,
            i32::try_from(text.len()).ok()?,
            Some(&mut out),
            Some(&mut n),
        )
        .then(|| {
            out.truncate(usize::try_from(n).unwrap_or(0));
            out
        })
    }

    #[test]
    fn rfc4648_vectors() {
        for (text, plain) in [
            ("", ""),
            ("Zg==", "f"),
            ("Zm8=", "fo"),
            ("Zm9v", "foo"),
            ("Zm9vYg==", "foob"),
            ("Zm9vYmE=", "fooba"),
            ("Zm9vYmFy", "foobar"),
        ] {
            assert_eq!(run(text.as_bytes()).as_deref(), Some(plain.as_bytes()), "{text}");
        }
    }

    #[test]
    fn all_alphabet_values() {
        // the values 0, 1, 2, 3 give 000000 000001 000010 000011 = 00 10 83.
        assert_eq!(run(b"ABCD"), Some(vec![0x00, 0x10, 0x83]));
        assert_eq!(run(b"+/+/"), Some(vec![0xFB, 0xFF, 0xBF]));
        assert_eq!(run(b"abyz"), Some(vec![0x69, 0xBC, 0xB3]));
        assert_eq!(run(b"0189"), Some(vec![0xD3, 0x5F, 0x3D]));
    }

    #[test]
    fn skips_bytes_outside_the_alphabet() {
        assert_eq!(run(b"Zm 9v\r\nYg=="), Some(b"foob".to_vec()));
        assert_eq!(run(b"Z-m-8"), Some(b"fo".to_vec()));
        // A 0 byte inside a group is skipped. A 0 byte at a group start ends the text.
        assert_eq!(run(b"Zm\x009v"), Some(b"foo".to_vec()));
        assert_eq!(run(b"Zm9v\x00YmFy"), Some(b"foo".to_vec()));
        // The padding does not end the text. The 4 bytes after it join the first group.
        assert_eq!(run(b"Zg==Zm9v"), Some(vec![0x66, 0x06, 0x66, 0xF6]));
    }

    #[test]
    fn partial_group_bytes() {
        // 1 char gives 6 bits: no byte. 2 chars: 1 byte. 3 chars: 2 bytes.
        assert_eq!(run(b"Z"), Some(vec![]));
        assert_eq!(run(b"Zg"), Some(b"f".to_vec()));
        assert_eq!(run(b"Zm8"), Some(b"fo".to_vec()));
    }

    #[test]
    fn size_query_and_overflow() {
        // `dst` is None: the size comes back and the result is false.
        let mut n = 0;
        assert!(!decode(b"Zm9vYmFy", 8, None, Some(&mut n)));
        assert_eq!(n, 6);
        // A buffer of 4: the first group fits (3 bytes). The second does not fit. The count is 6.
        let mut out = [0xEEu8; 8];
        let mut n = 4;
        assert!(!decode(b"Zm9vYmFy", 8, Some(&mut out), Some(&mut n)));
        assert_eq!((n, &out[..4]), (6, &b"foo\xEE"[..]));
        // An exact fit.
        let mut out = [0u8; 6];
        let mut n = 6;
        assert!(decode(b"Zm9vYmFy", 8, Some(&mut out), Some(&mut n)));
        assert_eq!((n, &out), (6, b"foobar"));
        // A negative size: nothing fits.
        let mut out = [0u8; 6];
        let mut n = -1;
        assert!(!decode(b"Zm9v", 4, Some(&mut out), Some(&mut n)));
        assert_eq!((n, out[0]), (3, 0));
        // A buffer shorter than `*dst_len` is a refused write.
        let mut out = [0u8; 2];
        let mut n = 99;
        assert!(!decode(b"Zm9v", 4, Some(&mut out), Some(&mut n)));
        assert_eq!((n, out), (3, *b"fo"));
    }

    #[test]
    fn null_length_and_source_length() {
        let mut out = [0u8; 8];
        assert!(!decode(b"Zm9v", 4, Some(&mut out), None));
        // `src_len` cuts the text. A negative length is an empty text.
        let mut n = 8;
        assert!(decode(b"Zm9vYmFy", 4, Some(&mut out), Some(&mut n)));
        assert_eq!((n, &out[..3]), (3, &b"foo"[..]));
        let mut n = 8;
        assert!(decode(b"Zm9v", -5, Some(&mut out), Some(&mut n)));
        assert_eq!(n, 0);
        // `src_len` above the slice length reads the slice only.
        let mut n = 8;
        assert!(decode(b"Zm9v", 100, Some(&mut out), Some(&mut n)));
        assert_eq!(n, 3);
    }
}
