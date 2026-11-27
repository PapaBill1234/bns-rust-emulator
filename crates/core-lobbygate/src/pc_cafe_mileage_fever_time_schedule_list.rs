//! `PcCafeMileageFeverTimeScheduleList.cpp`: the cached schedule list packet.

use std::sync::Arc;

use contract::{Decode, DecodeError, Reader};
use proto::lobby_lobby_gate::{LobbyLobbyGateHelloOkFeverTimeSchedule, LobbyLobbyGateHelloOkPcCafeMileage};

use crate::world_list_manager::repeat_count;

/// The decode loop of `HandleLobbyLobbyGate_HelloOk` (LobbyGate 0xaf20): the
/// schedule records of LobbyD (C++ format `"QQqCqqiQiic;"`).
///
/// Gives the schedule count. The client dialect makes the client packet from
/// the same bytes (PDB: `PcCafeMileageFeverTimeScheduleList::Set`, LobbyGate 0x15e80).
pub(crate) fn pc_cafe_mileage_fever_time_schedule_count(payload: &[u8]) -> Result<usize, DecodeError> {
    let mut r = Reader::new(payload);
    LobbyLobbyGateHelloOkPcCafeMileage::decode(&mut r)?;
    let schedule_count = repeat_count(&mut r)?;
    for _ in 0..schedule_count {
        LobbyLobbyGateHelloOkFeverTimeSchedule::decode(&mut r)?;
    }
    Ok(schedule_count)
}

/// PDB: `PcCafeMileageFeverTimeScheduleListManager`. Each shard has a copy of the list.
#[derive(Clone, Debug, Default)]
pub(crate) struct PcCafeMileageFeverTimeScheduleListManager {
    /// PDB: `PcCafeMileageFeverTimeScheduleListManager::_scheduleList`. A frame list.
    schedule_list: Option<Arc<[u8]>>,
}

impl PcCafeMileageFeverTimeScheduleListManager {
    /// PDB: `PcCafeMileageFeverTimeScheduleListManager::SetPcCafeMileageFeverTimeScheduleList` (LobbyGate 0x16080).
    ///
    /// The new list takes the place of the old list. The C++ fail branches
    /// (a bad count, a `Set` fail) are in `handle_lobby_lobby_gate_hello_ok`: a
    /// decode or encode error gives no list.
    pub(crate) fn set_schedule_list(&mut self, list: Arc<[u8]>) {
        self.schedule_list = Some(list);
    }

    /// PDB: `PcCafeMileageFeverTimeScheduleListManager::AcquireScheduleList`.
    pub(crate) fn acquire_schedule_list(&self) -> Option<&[u8]> {
        self.schedule_list.as_deref()
    }
}
