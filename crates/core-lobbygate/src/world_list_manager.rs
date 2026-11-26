//! `WorldListManager.cpp`: the cached world list packet.

use std::sync::Arc;

use contract::wire::DecodeErrorKind;
use contract::{DecodeError, Reader};

use crate::error::HandlerError;
use crate::fragment_packet::FragmentPacket;
use crate::packets::LobbyGateGetWorldInfoListOk;

// LIFT: no PDB name. `wchar_t worldName[17]` in PDB `WorldInfo`; the last unit is the 0.
// ❓ The C++ `Decompose` limit can be 17 units. The port takes buffer size - 1.
const MAX_WORLD_NAME: usize = 16;

// LIFT: no PDB name. The literal 0x3D is in `WorldList::Set` (LobbyGate 0x16280):
// the largest size of one world record in the client packet.
const WORLD_RECORD_RESERVE: usize = 0x3D;

/// Reads a repeat count (format `C`). A count less than 0 is an error.
pub(crate) fn repeat_count(r: &mut Reader<'_>) -> Result<usize, DecodeError> {
    let count = r.i16()?;
    usize::try_from(count).map_err(|_| r.error(DecodeErrorKind::BadLength))
}

/// PDB: `WorldList::Set` (LobbyGate 0x16280), with the decode loop of
/// `HandleLobbyLobbyGate_HelloOk` (0xaf20) and `_UpdateWorldInfoListNotify` (0xb890).
///
/// Reads the world records of LobbyD (C++ format `"ChhsQQiihhiQQQQQQQ;"`) and
/// gives the frame list of `LobbyGate_GetWorldInfoListOkCmd`
/// (C++ format `"hiChhsQQihiQQQQQQQ;"`). The internal address and the mobile
/// port do not go to the client.
pub(crate) fn world_list_set(r: &mut Reader<'_>) -> Result<(usize, Arc<[u8]>), HandlerError> {
    let mut list = Vec::new();
    let mut fp = FragmentPacket::new::<LobbyGateGetWorldInfoListOk>(&mut list);
    fp.start_repeat()?;
    let world_count = repeat_count(r)?;
    for _ in 0..world_count {
        let world_id = r.i16()?;
        let world_cluster_id = r.i16()?;
        let world_name = r.wstr_max(MAX_WORLD_NAME)?;
        let world_type = r.u8()?;
        let play_type = r.u8()?;
        let public_address = r.i32()?;
        let _internal_address = r.i32()?;
        let public_port = r.i16()?;
        let _mobile_port = r.i16()?;
        let world_score = r.i32()?;
        // worldLive, entrance, characterCreation, characterCreationLimitedOnNewAccount,
        // recommend, brandnew, crowdness.
        let flags = r.take(7)?;
        fp.reserve(WORLD_RECORD_RESERVE);
        fp.i16(world_id)?
            .i16(world_cluster_id)?
            .wstr(world_name)?
            .u8(world_type)?
            .u8(play_type)?;
        fp.i32(public_address)?.i16(public_port)?.i32(world_score)?;
        for flag in flags {
            fp.u8(*flag)?;
        }
        fp.inc_repeat_count()?;
    }
    fp.pop_repeat_count();
    fp.finalize()?;
    Ok((world_count, list.into()))
}

/// PDB: `WorldListManager`. Each shard has a copy of the list.
#[derive(Clone, Debug, Default)]
pub(crate) struct WorldListManager {
    /// PDB: `WorldListManager::_worldList`. A frame list.
    world_list: Option<Arc<[u8]>>,
}

impl WorldListManager {
    /// PDB: `WorldListManager::SetWorldList` (LobbyGate 0x15b20).
    pub(crate) fn set_world_list(&mut self, list: Arc<[u8]>) {
        self.world_list = Some(list);
    }

    /// PDB: `WorldListManager::AcquireWorldList`.
    pub(crate) fn acquire_world_list(&self) -> Option<&[u8]> {
        self.world_list.as_deref()
    }
}
