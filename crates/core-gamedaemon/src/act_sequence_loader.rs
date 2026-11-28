//! `ActSequenceLoader.cpp` (lift files `actsequenceloader_h.cpp`, `winserviceconsole_h.cpp`): the constant slots of
//! the act sequence table loader.

/// PDB: `TableType`. The values that the ported code uses.
// LIFT: the lift has no enumerators for `TableType` yet. The value comes from the PDB.
pub mod table_type {
    /// PDB: `TABLE_TYPE_CUSTOM`.
    pub const CUSTOM: i32 = 10;
}

/// PDB: `ActSequenceLoader`. Only the constant slots are ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActSequenceLoader;

impl ActSequenceLoader {
    /// PDB: `ActSequenceLoader::GetTableType` (GameDaemon 0x35f50).
    pub fn get_table_type(&self) -> i32 {
        table_type::CUSTOM
    }

    /// PDB: `ActSequenceLoader::ReadFromBuffer` (GameDaemon 0x455420). The loader cannot read a binary buffer.
    pub fn read_from_buffer(&self, _buffer: &[u8]) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_table_type_custom() {
        assert_eq!(ActSequenceLoader.get_table_type(), 10);
    }

    #[test]
    fn read_from_buffer_false() {
        assert!(!ActSequenceLoader.read_from_buffer(&[1, 2, 3]));
    }
}
