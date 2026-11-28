//! `PetitionManager.cpp` and `PetitionPacketBufferHandler.cpp`: the petition constructor, the accept step and the
//! send buffer size of a petition packet.

/// PDB: `Petition::State`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum PetitionState {
    /// The value 0. The PDB enum has no name for it.
    #[default]
    None = 0,
    /// PDB: `Petition::STATE_INIT`.
    Init = 1,
    /// PDB: `Petition::STATE_WAIT_PROCESS`.
    WaitProcess = 2,
    /// PDB: `Petition::STATE_WAIT_FEEDBACK`.
    WaitFeedback = 3,
}

/// LIFT: the tag value that the constructor stores (6666).
// ❓ The original stores this tag after the vtable store. The source name of the constant is not known.
pub const PETITION_TAG: i32 = 6666;

/// PDB: `Petition`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Petition {
    /// The tag that the constructor stores. ❓ Not in the PDB layout of `Petition`.
    pub tag: i32,
    /// PDB: `Petition::_id`.
    pub id: i32,
    /// PDB: `Petition::_state`.
    pub state: PetitionState,
    /// PDB: `Petition::_pcDbId`.
    pub pc_db_id: i64,
    /// PDB: `Petition::_pcName`.
    pub pc_name: [u16; 33],
    /// PDB: `Petition::_reqPcDbId`.
    pub req_pc_db_id: i64,
    /// PDB: `Petition::_reqPcName`.
    pub req_pc_name: [u16; 33],
    /// PDB: `Petition::_gmPcDbId`.
    pub gm_pc_db_id: i64,
    /// PDB: `Petition::_gmPcName`.
    pub gm_pc_name: [u16; 33],
    /// PDB: `Petition::_forced`.
    pub forced: bool,
}

impl Petition {
    /// PDB: `Petition::Petition` (GameDaemon 0x18f8d0).
    ///
    /// The init state, the tag and empty names (`Petition::INVALID_NAME`).
    pub const fn new() -> Self {
        Self {
            tag: PETITION_TAG,
            id: 0,
            state: PetitionState::Init,
            pc_db_id: 0,
            pc_name: [0; 33],
            req_pc_db_id: 0,
            req_pc_name: [0; 33],
            gm_pc_db_id: 0,
            gm_pc_name: [0; 33],
            forced: false,
        }
    }

    /// PDB: `Petition::Accept` (GameDaemon 0x18fa50).
    ///
    /// Only a petition that waits for the process takes the id.
    pub fn accept(&mut self, id: i32) -> bool {
        if self.state != PetitionState::WaitProcess {
            tracing::debug!("[petition], Accept() invald state, state:{}", self.state as i32);
            return false;
        }
        self.id = id;
        true
    }
}

impl Default for Petition {
    fn default() -> Self {
        Self::new()
    }
}

/// PDB: `PetitionPacketBufferHandler::ToBuffer` (GameDaemon 0x190a90).
///
/// The send buffer is the packet. The header size (`Packet::Header::size`, a short at +0) goes down by 3 in
/// place. The result is the old size. The C++ does not read the session, the buffer and the buffer size.
// LIFT: a packet with no full header gives 0 and changes nothing.
pub fn petition_packet_buffer_handler_to_buffer(packet: &mut [u8]) -> i32 {
    let Some(head) = packet.get_mut(..2) else {
        return 0;
    };
    let size = i16::from_le_bytes([head[0], head[1]]);
    head.copy_from_slice(&size.wrapping_sub(3).to_le_bytes());
    i32::from(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_values() {
        let p = Petition::new();
        assert_eq!((p.tag, p.id, p.state), (6666, 0, PetitionState::Init));
        assert!(
            p.pc_name
                .iter()
                .chain(&p.req_pc_name)
                .chain(&p.gm_pc_name)
                .all(|&c| c == 0)
        );
        assert!(!p.forced);
        assert_eq!(Petition::default(), p);
    }

    #[test]
    fn accept_branches() {
        let mut p = Petition::new();
        assert!(!p.accept(7));
        assert_eq!(p.id, 0);
        p.state = PetitionState::WaitProcess;
        assert!(p.accept(7));
        assert_eq!(p.id, 7);
    }

    #[test]
    fn to_buffer_cuts_three() {
        let mut packet = [10, 0, 0xAA];
        assert_eq!(petition_packet_buffer_handler_to_buffer(&mut packet), 10);
        assert_eq!(packet, [7, 0, 0xAA]);
        let mut short = [1];
        assert_eq!(petition_packet_buffer_handler_to_buffer(&mut short), 0);
        assert_eq!(short, [1]);
    }
}
