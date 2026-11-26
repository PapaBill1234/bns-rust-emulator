//! PDB: `ManagerChannel` (ManagerChannel.obj).

/// PDB: `ManagerChannel`. The state of a manager session after the hello.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManagerChannel {
    /// PDB: `_managerWid`.
    pub manager_wid: u16,
}
