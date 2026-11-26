//! `WorldListManager.cpp`: the cached world list packet.

use std::sync::Arc;

use contract::wire::DecodeErrorKind;
use contract::{Command, Decode, DecodeError, Reader};

use proto::FragmentPacket;
use proto::lobby_gate::{LobbyGateGetWorldInfoListOk, LobbyGateGetWorldInfoListOkItem};
use proto::lobby_lobby_gate::LobbyLobbyGateWorldInfo;

use crate::error::HandlerError;
use crate::frame_list::push_fragment_packet;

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
///
/// The name limit is 16 units: the C++ buffer is `wchar_t worldName[17]` and
/// `Decompose` refuses a string when `destSize < len + 1`
/// (`BloodLib/source/PacketBuffer.cpp`, case `'s'`). The reserve of 0x3D bytes
/// for each record is in `proto` (`LobbyGateGetWorldInfoListOkItem`).
pub(crate) fn world_list_set(
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket,
) -> Result<(usize, Arc<[u8]>), HandlerError> {
    fp.reset(LobbyGateGetWorldInfoListOk::CMD);
    fp.start_repeat()?;
    let world_count = repeat_count(r)?;
    for _ in 0..world_count {
        let w = LobbyLobbyGateWorldInfo::decode(r)?;
        fp.compose(&LobbyGateGetWorldInfoListOkItem {
            world_id: w.world_id,
            world_cluster_id: w.world_cluster_id,
            world_name: w.world_name,
            world_type: w.world_type,
            play_type: w.play_type,
            public_address: w.public_address,
            public_port: w.public_port,
            world_score: w.world_score,
            world_live: w.world_live,
            entrance: w.entrance,
            character_creation: w.character_creation,
            character_creation_limited_on_new_account: w.character_creation_limited_on_new_account,
            recommend: w.recommend,
            brandnew: w.brandnew,
            crowdness: w.crowdness,
        })?;
        fp.inc_repeat_count()?;
    }
    fp.pop_repeat_count()?;
    let mut list = Vec::new();
    push_fragment_packet(&mut list, fp)?;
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
