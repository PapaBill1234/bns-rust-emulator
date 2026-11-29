//! `NpcParty.h` and `NpcParty.cpp` (lift files `npcparty_h.cpp`, `npcparty_cpp.cpp`): the timer and the
//! variables of an npc party.

use crate::zone_serialized_object::ZoneSerializedObject;

/// PDB: `NpcParty`. The seam for the timer slot that `NpcPartyTimer` calls.
// ❓ `NpcParty::OnTimer` (PDB slot 1) is a pure placeholder in the lift. Its body is not lifted. The caller is
// `NpcPartyTimer::TimerExpired` (GameDaemon 0x34f360).
pub trait NpcParty<Z> {
    /// PDB: `NpcParty::OnTimer`. The zone is the zone of the timer.
    fn on_timer(&mut self, zone: Z);
}

/// PDB: `NpcPartyTimer`.
///
/// LIFT: only the fields that the ported function uses. `Z` is the zone handle of the shard (the C++
/// `ZoneSerializedObject::_zoneInstance`, a `Zone *`). `H` is the party (the C++ `NpcParty *`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NpcPartyTimer<H, Z> {
    /// PDB: `NpcPartyTimer::_handler` (+128).
    pub handler: H,
    /// PDB: `ZoneSerializedObject::_zoneInstance`. `GetZone` gives it.
    pub zone_instance: Z,
}

impl<H: NpcParty<Z>, Z: Copy> ZoneSerializedObject for NpcPartyTimer<H, Z> {
    /// PDB: `NpcPartyTimer::TimerExpired` (GameDaemon 0x34f360).
    ///
    /// The C++ ignores the timer id and the elapsed time. It calls `_handler->OnTimer(GetZone())`.
    fn timer_expired_id(&mut self, _timer_id: u32, _elapsed: i32) {
        self.handler.on_timer(self.zone_instance);
    }
}

/// LIFT: the number of entries of `NpcParty::_var` (PDB `__int64 [4]`).
pub const NPC_PARTY_VAR_COUNT: usize = 4;

/// PDB: `NpcParty` (the variables).
// LIFT: the name `NpcParty` is the timer seam trait in this module. The variables have their own struct.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NpcPartyVar {
    /// PDB: `NpcParty::_var` (+56).
    pub var: [i64; NPC_PARTY_VAR_COUNT],
}

impl NpcPartyVar {
    /// PDB: `NpcParty::SetVar` (GameDaemon 0x428d10).
    ///
    /// An index that is not in 0..=3 logs an error and changes nothing.
    pub fn set_var(&mut self, index: i32, val: i64) {
        match usize::try_from(index).ok().and_then(|i| self.var.get_mut(i)) {
            Some(slot) => *slot = val,
            None => tracing::error!("[NpcParty], SetVar invalid index : {index}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_var_branches() {
        let mut p = NpcPartyVar::default();
        p.set_var(3, 7);
        assert_eq!(p.var, [0, 0, 0, 7]);
        p.set_var(4, 9);
        p.set_var(-1, 9);
        assert_eq!(p.var, [0, 0, 0, 7], "bad index");
    }

    #[derive(Default)]
    struct Probe(Vec<u32>);

    impl NpcParty<u32> for Probe {
        fn on_timer(&mut self, zone: u32) {
            self.0.push(zone);
        }
    }

    #[test]
    fn timer_expired_calls_on_timer_with_zone() {
        let mut t = NpcPartyTimer {
            handler: Probe::default(),
            zone_instance: 9,
        };
        t.timer_expired_id(5, 100);
        t.timer_expired(200);
        assert_eq!(t.handler.0, vec![9, 9]);
    }
}
