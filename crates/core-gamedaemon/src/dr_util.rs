//! `Util.cpp` of the data reader (lift file `util.cpp`): the wide string length.

/// LIFT: the `cchMax` of the inline `StringCchLengthW` (`STRSAFE_MAX_CCH`).
const STRSAFE_MAX_CCH: usize = 0x7FFF_FFFF;

/// PDB: `DrUtil::Length` (GameDaemon 0x6fee60).
///
/// The length of the C wide string (to the first 0 or the slice end). `None` (the C++ null) gives 0. A length
/// of `STRSAFE_MAX_CCH` or more gives 0 (the `StringCchLengthW` error).
pub fn length(s: Option<&[u16]>) -> i32 {
    let Some(s) = s else {
        return 0;
    };
    let len = crate::wide::wcslen(s);
    if len >= STRSAFE_MAX_CCH {
        return 0;
    }
    i32::try_from(len).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_branches() {
        assert_eq!(length(None), 0);
        assert_eq!(length(Some(&[])), 0);
        assert_eq!(length(Some(&[65, 66, 0, 67])), 2);
        assert_eq!(length(Some(&[65, 66, 67])), 3);
    }
}
