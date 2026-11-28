//! `WarFieldAttractionState.h` (lift file `warfieldattractionstate_h.cpp`): the type name of the war field
//! attraction state.

/// PDB: `WarFieldAttractionState`.
///
/// LIFT: the ported function uses no field. The fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WarFieldAttractionState;

impl WarFieldAttractionState {
    /// PDB: `WarFieldAttractionState::GetTypeName` (GameDaemon 0x1ee750).
    pub fn get_type_name(&self) -> &'static str {
        "WarField"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_type_name_value() {
        assert_eq!(WarFieldAttractionState.get_type_name(), "WarField");
    }
}
