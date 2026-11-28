//! `EnvObj.cpp` (lift file `envobj_h.cpp`): the env object getters and the manipulate check of the air dash object.

/// PDB: `GameFailReason`. The values that the ported code uses.
// LIFT: the lift enum `GameFailReason` has no values yet. The value comes from the exe (0x281).
pub mod game_fail_reason {
    /// PDB: `GAME_MANIPULATEFAIL_FAILED_TO_CHECK_MANIPULATE`.
    pub const MANIPULATEFAIL_FAILED_TO_CHECK_MANIPULATE: i16 = 641;
}

/// PDB: `AirDash`. The air dash env object has no own state in the ported code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AirDash;

impl AirDash {
    /// PDB: `AirDash::CheckToManipulate` (GameDaemon 0x455430).
    ///
    /// The C++ ignores the pc, the item, the quest items and the char argument. It always fails.
    pub fn check_to_manipulate(&self, fail_reason: &mut i16) -> bool {
        *fail_reason = game_fail_reason::MANIPULATEFAIL_FAILED_TO_CHECK_MANIPULATE;
        false
    }
}

/// LIFT: by-value copy of the `Data::ZoneEnv2Record` field that the ported code reads. The C++ keeps a
/// `Data::ZoneEnv2RecordPtr`. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ZoneEnv2Record {
    /// PDB: `Data::ZoneEnv2Record::manipulate_duration` (`long`).
    pub manipulate_duration: i32,
}

/// LIFT: by-value copy of the `Data::ZoneEnv2PlaceRecord` field that the ported code reads. The C++ keeps a
/// `Data::ZoneEnv2PlaceRecordPtr`. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ZoneEnv2PlaceRecord {
    /// PDB: `Data::ZoneEnv2PlaceRecord::action_radius`.
    pub action_radius: i16,
}

/// PDB: `Env`.
///
/// LIFT: only the fields that the ported functions use. The other fields come with later cards. The C++ reads
/// the two records with no null check, thus the port keeps them by value (not `Option`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Env {
    /// PDB: `Env::_env2` (+48).
    pub env2: ZoneEnv2Record,
    /// PDB: `Env::_env2place` (+64).
    pub env2place: ZoneEnv2PlaceRecord,
    /// PDB: `Env::_ownerId` (+128).
    pub owner_id: u64,
}

impl Env {
    /// PDB: `Env::GetActionRadius` (GameDaemon 0x4553f0).
    pub fn get_action_radius(&self) -> i16 {
        self.env2place.action_radius
    }

    /// PDB: `Env::GetManipulateDuration` (GameDaemon 0x455400). The C++ ignores the `char` argument.
    pub fn get_manipulate_duration(&self, _arg: i8) -> i32 {
        self.env2.manipulate_duration
    }

    /// PDB: `Env::GetOwnerId` (GameDaemon 0x455410).
    pub fn get_owner_id(&self) -> u64 {
        self.owner_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_to_manipulate_always_fails() {
        let mut reason = 0;
        assert!(!AirDash.check_to_manipulate(&mut reason));
        assert_eq!(reason, 641);
    }

    #[test]
    fn env_getters_read_records_and_owner() {
        let env = Env {
            env2: ZoneEnv2Record {
                manipulate_duration: 3000,
            },
            env2place: ZoneEnv2PlaceRecord { action_radius: 250 },
            owner_id: 0x0001_0000_0000_0042,
        };
        assert_eq!(env.get_action_radius(), 250);
        assert_eq!(env.get_manipulate_duration(1), 3000);
        assert_eq!(env.get_manipulate_duration(-1), 3000);
        assert_eq!(env.get_owner_id(), 0x0001_0000_0000_0042);
    }
}
