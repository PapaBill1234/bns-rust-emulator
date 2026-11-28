//! `DataPacker.cpp` (lift file `datapacker.cpp`): the file list iterator of the packed data reader.
//!
//! Only `Next` and `Close` have a lifted body. The zip open, read and verify parts are stubs in the lift.

/// PDB: `XmlReaderIO::ErrCode`. The values that `Next` gives.
// ❓ The PDB has no enumerators for `XmlReaderIO::ErrCode`. The names here are LIFT names.
pub mod err_code {
    /// LIFT: 0. The call is a success.
    pub const SUCCESS: i32 = 0;
    /// LIFT: 3. The list has no next file.
    pub const END_OF_LIST: i32 = 3;
}

/// PDB: `ZipPackedReaderIO` (size 0x50). Only the open file list state is ported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZipPackedReaderIO<T> {
    /// PDB: `ZipPackedReaderIO::_openFileArray` (+0x28). The C++ type is a vector of file list iterators.
    open_file_array: Vec<T>,
    /// PDB: `ZipPackedReaderIO::_openFileIdx` (+0x48). -1 is "no open file".
    open_file_idx: i32,
}

impl<T> Default for ZipPackedReaderIO<T> {
    fn default() -> Self {
        Self {
            open_file_array: Vec::new(),
            open_file_idx: -1,
        }
    }
}

impl<T> ZipPackedReaderIO<T> {
    /// LIFT: test and host helper. It sets the open file list and the index. `Open` sets them in C++.
    pub fn with_open_files(open_file_array: Vec<T>, open_file_idx: i32) -> Self {
        Self {
            open_file_array,
            open_file_idx,
        }
    }

    /// LIFT: getter for `_openFileIdx`.
    pub fn open_file_idx(&self) -> i32 {
        self.open_file_idx
    }

    /// LIFT: getter for the current file. It gives `None` when no file is open.
    pub fn current(&self) -> Option<&T> {
        usize::try_from(self.open_file_idx)
            .ok()
            .and_then(|i| self.open_file_array.get(i))
    }

    /// PDB: `ZipPackedReaderIO::Next` (GameDaemon 0x16c40).
    ///
    /// It gives `END_OF_LIST` when no file is open or the current file is the last one.
    /// Else it goes to the next file and gives `SUCCESS`.
    #[allow(
        clippy::should_implement_trait,
        reason = "PDB name `Next`: the C++ fn gives an ErrCode"
    )]
    pub fn next(&mut self) -> i32 {
        let Ok(idx) = u64::try_from(self.open_file_idx) else {
            return err_code::END_OF_LIST;
        };
        let size = u64::try_from(self.open_file_array.len()).unwrap_or(u64::MAX);
        if size <= idx + 1 {
            return err_code::END_OF_LIST;
        }
        self.open_file_idx += 1;
        err_code::SUCCESS
    }

    /// PDB: `ZipPackedReaderIO::Close` (GameDaemon 0x16c70).
    pub fn close(&mut self) {
        self.open_file_idx = -1;
        self.open_file_array.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_walks_to_end() {
        let mut io = ZipPackedReaderIO::with_open_files(vec![10, 20, 30], 0);
        assert_eq!(io.current(), Some(&10));
        assert_eq!(io.next(), err_code::SUCCESS);
        assert_eq!(io.next(), err_code::SUCCESS);
        assert_eq!(io.current(), Some(&30));
        assert_eq!(io.next(), err_code::END_OF_LIST);
        assert_eq!(io.open_file_idx(), 2);
    }

    #[test]
    fn next_no_open_file() {
        let mut io: ZipPackedReaderIO<u8> = ZipPackedReaderIO::default();
        assert_eq!(io.next(), err_code::END_OF_LIST);
        assert_eq!(io.open_file_idx(), -1);
        assert_eq!(io.current(), None);
    }

    #[test]
    fn close_resets_state() {
        let mut io = ZipPackedReaderIO::with_open_files(vec![1, 2], 1);
        io.close();
        assert_eq!(io, ZipPackedReaderIO::default());
        assert_eq!(io.next(), err_code::END_OF_LIST);
    }
}
