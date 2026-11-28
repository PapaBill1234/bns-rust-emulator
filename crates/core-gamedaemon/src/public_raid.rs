//! `PublicRaid.h` (lift file `publicraid_h.cpp`): the public raid attraction getters.

/// LIFT: by-value copy of the `Data::PublicRaidRecord` field that the ported code reads. The C++ keeps a
/// `Data::PublicRaidRecordPtr`. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PublicRaidRecord {
    /// PDB: `Data::PublicRaidRecord::max_pc_count` (+0x20, `char`).
    pub max_pc_count: i8,
}

/// PDB: `PublicRaid`.
///
/// LIFT: only the field that the ported functions use. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PublicRaid {
    /// PDB: `PublicRaid::_data` (+0xD348). `None` is a null record pointer.
    pub data: Option<PublicRaidRecord>,
}

impl PublicRaid {
    /// PDB: `PublicRaid::GetTypeName` (GameDaemon 0x180e50).
    pub fn get_type_name(&self) -> &'static str {
        "PublicRaid"
    }

    /// PDB: `PublicRaid::GetMaxPcCount` (GameDaemon 0x180e60). A null record gives 0.
    pub fn get_max_pc_count(&self) -> i32 {
        match &self.data {
            Some(record) => i32::from(record.max_pc_count),
            None => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_type_name_value() {
        assert_eq!(PublicRaid::default().get_type_name(), "PublicRaid");
    }

    #[test]
    fn get_max_pc_count_null_record() {
        assert_eq!(PublicRaid::default().get_max_pc_count(), 0);
    }

    #[test]
    fn get_max_pc_count_record() {
        let raid = PublicRaid {
            data: Some(PublicRaidRecord { max_pc_count: 40 }),
        };
        assert_eq!(raid.get_max_pc_count(), 40);
        let raid = PublicRaid {
            data: Some(PublicRaidRecord { max_pc_count: -1 }),
        };
        assert_eq!(raid.get_max_pc_count(), -1);
    }
}
