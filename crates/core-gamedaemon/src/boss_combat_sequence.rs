//! `BossCombatSequence.cpp` (lift file `bosscombatsequence.cpp`): the berserk reserve of the boss combat sequence.

/// PDB: `BossCombatSequence`. Only the berserk reserve state is ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BossCombatSequence {
    /// PDB: `BossCombatSequence::_reservedBerserkSeqId`. 0 is "no reserve".
    pub reserved_berserk_seq_id: u64,
}

impl BossCombatSequence {
    /// PDB: `BossCombatSequence::ReserveTransitBerserk` (GameDaemon 0x77d70).
    ///
    /// It gives `false` and keeps the old value when a reserve is set.
    pub fn reserve_transit_berserk(&mut self, seq: u64) -> bool {
        if self.reserved_berserk_seq_id != 0 {
            return false;
        }
        self.reserved_berserk_seq_id = seq;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserve_transit_berserk_empty() {
        let mut s = BossCombatSequence::default();
        assert!(s.reserve_transit_berserk(7));
        assert_eq!(s.reserved_berserk_seq_id, 7);
    }

    #[test]
    fn reserve_transit_berserk_already_set() {
        let mut s = BossCombatSequence {
            reserved_berserk_seq_id: 7,
        };
        assert!(!s.reserve_transit_berserk(9));
        assert_eq!(s.reserved_berserk_seq_id, 7);
    }
}
