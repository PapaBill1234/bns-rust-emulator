//! `WorldListManager.cpp`: the cached world list packet.

use std::sync::Arc;

use contract::wire::DecodeErrorKind;
use contract::{Decode, DecodeError, Reader};

use proto::lobby_lobby_gate::LobbyLobbyGateWorldInfo;

/// Reads a repeat count (format `C`). A count less than 0 is an error.
pub(crate) fn repeat_count(r: &mut Reader<'_>) -> Result<usize, DecodeError> {
    let count = r.i16()?;
    usize::try_from(count).map_err(|_| r.error(DecodeErrorKind::BadLength))
}

/// The decode loop of `HandleLobbyLobbyGate_HelloOk` (LobbyGate 0xaf20) and
/// `_UpdateWorldInfoListNotify` (0xb890): the world records of LobbyD (C++
/// format `"ChhsQQiihhiQQQQQQQ;"`).
///
/// Gives the world count and the size of the records in bytes. The client
/// dialect makes the client packet from the same bytes (PDB: `WorldList::Set`,
/// LobbyGate 0x16280).
pub(crate) fn world_info_list_size(payload: &[u8]) -> Result<(usize, usize), DecodeError> {
    let mut r = Reader::new(payload);
    let world_count = repeat_count(&mut r)?;
    for _ in 0..world_count {
        LobbyLobbyGateWorldInfo::decode(&mut r)?;
    }
    Ok((world_count, payload.len() - r.remaining()))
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
