//! `BattleRoyalField.h` (lift file `battleroyalfield_h.cpp`): the type name of the battle royal field.

/// PDB: `BattleRoyalField`.
///
/// LIFT: the ported function uses no field. The fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BattleRoyalField;

impl BattleRoyalField {
    /// PDB: `BattleRoyalField::GetTypeName` (GameDaemon 0x35f60).
    pub fn get_type_name(&self) -> &'static str {
        "BattleRoyalField"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_type_name_value() {
        assert_eq!(BattleRoyalField.get_type_name(), "BattleRoyalField");
    }
}
