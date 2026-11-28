//! `EnvObj.cpp` (lift file `envobj_h.cpp`): the manipulate check of the air dash object.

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_to_manipulate_always_fails() {
        let mut reason = 0;
        assert!(!AirDash.check_to_manipulate(&mut reason));
        assert_eq!(reason, 641);
    }
}
