//! `PartyMatchMaker.h` (lift file `partymatchmaker_h.cpp`): the name of the party match maker.

/// PDB: `PartyMatchMaker`.
///
/// LIFT: the ported function uses no field. The fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartyMatchMaker;

impl PartyMatchMaker {
    /// PDB: `PartyMatchMaker::Name` (GameDaemon 0x180b90).
    pub fn name(&self) -> &'static str {
        "PartyMatchMaker"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_value() {
        assert_eq!(PartyMatchMaker.name(), "PartyMatchMaker");
    }
}
