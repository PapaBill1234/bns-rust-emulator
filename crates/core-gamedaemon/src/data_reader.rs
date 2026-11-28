//! `DataReader.cpp` (lift file `datareader.cpp`): the exported entry points of the data reader library.
//!
//! `Logger` (0x6eb320) gives the `DrLog` of the reader. The port uses `tracing` (override `replaced`).

/// PDB: `GetDataReaderInterfaceVersion` (GameDaemon 0x6eb2a0). The interface version of the data reader.
pub const DATA_READER_INTERFACE_VERSION: &str = "34";

/// PDB: `GetDataReaderInterfaceVersion` (GameDaemon 0x6eb2a0).
pub fn get_data_reader_interface_version() -> &'static str {
    DATA_READER_INTERFACE_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_data_reader_interface_version_value() {
        assert_eq!(get_data_reader_interface_version(), "34");
    }
}
