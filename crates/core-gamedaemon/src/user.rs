//! `User.h` (lift file `user_h.cpp`): the id of a user.

/// PDB: `User`.
///
/// LIFT: only the field that the ported function uses. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct User {
    /// PDB: `User::PcDbId` (+0xD8).
    pub pc_db_id: u64,
}

impl User {
    /// PDB: `User::GetId` (GameDaemon 0x3502e0).
    pub fn get_id(&self) -> u64 {
        self.pc_db_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_id_reads_pc_db_id() {
        assert_eq!(
            User {
                pc_db_id: 0xDEAD_BEEF_0001
            }
            .get_id(),
            0xDEAD_BEEF_0001
        );
    }
}
