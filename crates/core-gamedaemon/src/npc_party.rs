//! `NpcParty.h` (lift file `npcparty_h.cpp`): the timer of an npc party.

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

#[cfg(test)]
mod tests {
    use super::*;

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
