//! `LogArchiveUtil.cpp` (lift file `logarchiveutil.cpp`): the text helpers of the log archive records.
//!
//! LIFT: `WideCharToMultiByte(CP_UTF8, 0, ...)` is [`utf8_of`]. A lone surrogate becomes U+FFFD, as in Windows
//! (Vista and later) with no flags.

use crate::wide::wcslen;

/// LIFT: the `%p` text of a pointer that can be null.
fn ptr_text<T>(p: Option<&[T]>) -> String {
    p.map_or_else(|| "0000000000000000".to_owned(), |s| format!("{:p}", s.as_ptr()))
}

/// LIFT: the UTF-8 bytes of the wide text up to its first 0 (no 0 at the end).
pub fn utf8_of(src: &[u16]) -> Vec<u8> {
    char::decode_utf16(src[..wcslen(src)].iter().copied())
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect::<String>()
        .into_bytes()
}

/// LIFT: the `strlen` of a byte text.
fn strlen(s: &[u8]) -> usize {
    s.iter().position(|&b| b == 0).unwrap_or(s.len())
}

/// PDB: `LogArchiveUtil::GetUtf8StringSizeToTranslate` (GameDaemon 0x6b8130). The UTF-8 size of the text with
/// its 0, or 0 for a null text.
pub fn get_utf8_string_size_to_translate(unicode_str: Option<&[u16]>) -> i32 {
    let Some(src) = unicode_str else {
        // ❓ The lift has a stand-in for the format text (the exe keeps it in the data section).
        // BUG(fixed): the C++ reads the length of the null pointer for the log line. Fix: the length is 0.
        // Client sees: same (only the log line).
        tracing::error!("pUnicodeStr is null. [{}] len[0]", ptr_text::<u16>(None));
        return 0;
    };
    i32::try_from(utf8_of(src).len() + 1).unwrap_or(0)
}

/// PDB: `LogArchiveUtil::UnicodeToMultibyte` (GameDaemon 0x6b81e0). It writes the UTF-8 text and its 0 to `dst`
/// (the C++ `pDstStr` and `dstStrSize`). A text that does not fit gives `false`.
pub fn unicode_to_multibyte(dst: Option<&mut [u8]>, src: Option<&[u16]>) -> bool {
    let dst_size = dst
        .as_ref()
        .map_or(0, |d| i32::try_from(d.len()).unwrap_or(i32::MAX));
    let (Some(dst), Some(src)) = (dst.filter(|_| dst_size > 0), src) else {
        // BUG(fixed): the C++ reads `wcslen` of a null source for the log line. Fix: the length is 0.
        // Client sees: same (only the log line).
        tracing::error!(
            "invalid argument. pDstStr[{}] dstStrSize[{}] pSrcStr[{}] len[{}]",
            ptr_text::<u8>(None),
            dst_size,
            ptr_text(src),
            src.map_or(0, wcslen)
        );
        return false;
    };
    let mut bytes = utf8_of(src);
    bytes.push(0);
    // ❓ With a small buffer Windows gives 0 (ERROR_INSUFFICIENT_BUFFER). It can write a part of the text first. The
    // port writes nothing.
    let Some(out) = dst.get_mut(..bytes.len()) else {
        return false;
    };
    out.copy_from_slice(&bytes);
    true
}

/// PDB: `LogArchiveUtil::ReplaceOriginCharToSpecialChar` (GameDaemon 0x6b9af0). It changes LF to 19, CR to 18 and
/// `,` to 17 in the text, because the archive record is comma text with one record on each line.
pub fn replace_origin_char_to_special_char(target_str: Option<&mut [u16]>) -> bool {
    let Some(target) = target_str else {
        tracing::error!("pTargetStr is null. [{}]", ptr_text::<u16>(None));
        return false;
    };
    let length = wcslen(target);
    for c in &mut target[..length] {
        *c = match *c {
            10 => 19,
            13 => 18,
            44 => 17,
            other => other,
        };
    }
    true
}

/// PDB: `LogArchiveUtil::GetAlphabetCount` (GameDaemon 0x6b9ba0). The count of the ASCII letters in the text. A
/// null or empty text gives 0 and a log line.
// ❓ The C++ `isalpha` gets a signed `char`. A byte of 0x80 or more is a negative value. The port does not count it
// (the "C" locale has no letters above 0x7F).
pub fn get_alphabet_count(s: Option<&[u8]>) -> u32 {
    let len = s.map_or(0, strlen);
    let Some(text) = s.filter(|_| len != 0) else {
        // BUG(fixed): the C++ reads `strlen` of a null text for the log line. Fix: the length is 0.
        // Client sees: same (only the log line).
        tracing::error!("invalid string. pStr[{}] len[{}]", ptr_text(s), len);
        return 0;
    };
    let count = text[..len].iter().filter(|b| b.is_ascii_alphabetic()).count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wide::utf16;

    #[test]
    fn utf8_size_and_copy() {
        assert_eq!(get_utf8_string_size_to_translate(None), 0);
        assert_eq!(get_utf8_string_size_to_translate(Some(&utf16("a한"))), 5);
        assert_eq!(get_utf8_string_size_to_translate(Some(&[0xD800, 0])), 4);
        let mut dst = [0xFFu8; 6];
        assert!(unicode_to_multibyte(Some(&mut dst), Some(&utf16("a한"))));
        assert_eq!(dst, [b'a', 0xED, 0x95, 0x9C, 0, 0xFF]);
        let mut small = [0u8; 4];
        assert!(!unicode_to_multibyte(Some(&mut small), Some(&utf16("a한"))));
        assert!(!unicode_to_multibyte(Some(&mut []), Some(&utf16("a"))));
        assert!(!unicode_to_multibyte(None, Some(&utf16("a"))));
        assert!(!unicode_to_multibyte(Some(&mut dst), None));
    }

    #[test]
    fn replace_and_count() {
        let mut t = utf16("a,b\r\nc\0,");
        assert!(replace_origin_char_to_special_char(Some(&mut t)));
        assert_eq!(t, [97, 17, 98, 18, 19, 99, 0, 44]);
        assert!(!replace_origin_char_to_special_char(None));
        assert_eq!(get_alphabet_count(Some(b"ab1-Z\xE9\0x")), 3);
        assert_eq!(get_alphabet_count(Some(b"")), 0);
        assert_eq!(get_alphabet_count(None), 0);
    }
}
