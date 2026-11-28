//! `TableImpl.cpp` (lift files `tableimpl_cpp.cpp`, `tableimpl_h.cpp`, `pcattractionstate_h.cpp`): the base state of
//! a data table.

/// PDB: `DrDataTableImpl`. The table def is generic: the lift has an empty placeholder for `DrTableDef`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrDataTableImpl<'a, D> {
    /// PDB: `DrDataTableImpl::_tabledef` (+8). `None` is the null pointer.
    tabledef: Option<&'a D>,
    /// PDB: `DrDataTableImpl::_uselowmemory` (+16).
    uselowmemory: bool,
    /// PDB: `DrDataTableImpl::_useLegacyElHeader` (+17).
    use_legacy_el_header: bool,
}

impl<D> Default for DrDataTableImpl<'_, D> {
    /// PDB: `DrDataTableImpl::DrDataTableImpl` (GameDaemon 0x6fefa0).
    fn default() -> Self {
        Self {
            tabledef: None,
            uselowmemory: false,
            use_legacy_el_header: false,
        }
    }
}

impl<'a, D> DrDataTableImpl<'a, D> {
    /// PDB: `DrDataTableImpl::Setup` (GameDaemon 0x6fd280).
    // LIFT: the exe shares the body with `PcPublicRaidState::SetResetCombatModeCoolTime`. The body writes the 8 bytes
    // at +8, and +8 is `_tabledef`.
    pub fn setup(&mut self, tabledef: &'a D) {
        self.tabledef = Some(tabledef);
    }

    /// PDB: `DrDataTableImpl::UseLegacyElHeader` (GameDaemon 0x6fd290).
    pub fn use_legacy_el_header(&mut self, use_legacy_el_header: bool) {
        self.use_legacy_el_header = use_legacy_el_header;
    }

    /// PDB: `DrDataTableImpl::ReferenceCopiedEl` (GameDaemon 0x6feec0). The base gives the element back.
    pub fn reference_copied_el<T>(&self, el: T) -> T {
        el
    }

    /// PDB: `DrDataTableImpl::_tabledef`.
    pub fn tabledef(&self) -> Option<&'a D> {
        self.tabledef
    }

    /// PDB: `DrDataTableImpl::_uselowmemory`.
    pub fn uselowmemory(&self) -> bool {
        self.uselowmemory
    }

    /// PDB: `DrDataTableImpl::_useLegacyElHeader`.
    pub fn is_legacy_el_header(&self) -> bool {
        self.use_legacy_el_header
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state() {
        let t = DrDataTableImpl::<u32>::default();
        assert!(t.tabledef().is_none());
        assert!(!t.uselowmemory());
        assert!(!t.is_legacy_el_header());
    }

    #[test]
    fn setup_stores_tabledef() {
        let def = 7u32;
        let mut t = DrDataTableImpl::default();
        t.setup(&def);
        assert_eq!(t.tabledef(), Some(&7));
    }

    #[test]
    fn use_legacy_el_header_sets_flag() {
        let mut t = DrDataTableImpl::<u32>::default();
        t.use_legacy_el_header(true);
        assert!(t.is_legacy_el_header());
        t.use_legacy_el_header(false);
        assert!(!t.is_legacy_el_header());
    }

    #[test]
    fn reference_copied_el_identity() {
        let t = DrDataTableImpl::<u32>::default();
        assert_eq!(t.reference_copied_el(42), 42);
    }
}
