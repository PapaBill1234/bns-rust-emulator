//! `PcCafeMileageFeverTimeScheduleList.cpp`: the cached schedule list packet.

use std::sync::Arc;

use contract::{Command, Decode, Reader};
use proto::FragmentPacket;
use proto::lobby_gate::{
    LobbyGateGetPcCafeMileageFeverTimeScheduleListOk, LobbyGateGetPcCafeMileageFeverTimeScheduleListOkItem,
};
use proto::lobby_lobby_gate::{LobbyLobbyGateHelloOkFeverTimeSchedule, LobbyLobbyGateHelloOkPcCafeMileage};

use crate::error::HandlerError;
use crate::frame_list::push_fragment_packet;
use crate::relay::copy_repeat;

/// PDB: `PcCafeMileageFeverTimeScheduleList::Set` (LobbyGate 0x15e80), with the
/// decode loop of `HandleLobbyLobbyGate_HelloOk` (0xaf20).
///
/// Reads `"QQqCqqiQiic;"` of LobbyD and gives the frame list of
/// `LobbyGate_GetPcCafeMileageFeverTimeScheduleListOkCmd`. The client packet
/// has the same fields.
pub(crate) fn pc_cafe_mileage_fever_time_schedule_list_set(
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket,
) -> Result<(usize, Arc<[u8]>), HandlerError> {
    fp.reset(LobbyGateGetPcCafeMileageFeverTimeScheduleListOk::CMD);
    let head = LobbyLobbyGateHelloOkPcCafeMileage::decode(r)?;
    fp.compose(&LobbyGateGetPcCafeMileageFeverTimeScheduleListOk {
        enable_pc_cafe_mileage: head.enable_pc_cafe_mileage,
        enable_pc_cafe_mileage_deposit: head.enable_pc_cafe_mileage_deposit,
        season_expire_time: head.pc_cafe_mileage_season_expire_time,
    })?;
    let schedule_count = copy_repeat(r, fp, |s: LobbyLobbyGateHelloOkFeverTimeSchedule| {
        LobbyGateGetPcCafeMileageFeverTimeScheduleListOkItem {
            start_time: s.start_time,
            end_time: s.end_time,
            fever_points: s.fever_points,
            repeat_type: s.repeat_type,
            repeat_start_time: s.repeat_start_time,
            repeat_duration: s.repeat_duration,
            days_of_week: s.days_of_week,
        }
    })?;
    let mut list = Vec::new();
    push_fragment_packet(&mut list, fp)?;
    Ok((schedule_count, list.into()))
}

/// PDB: `PcCafeMileageFeverTimeScheduleListManager`. Each shard has a copy of the list.
#[derive(Clone, Debug, Default)]
pub(crate) struct PcCafeMileageFeverTimeScheduleListManager {
    /// PDB: `PcCafeMileageFeverTimeScheduleListManager::_scheduleList`. A frame list.
    schedule_list: Option<Arc<[u8]>>,
}

impl PcCafeMileageFeverTimeScheduleListManager {
    /// PDB: `PcCafeMileageFeverTimeScheduleListManager::SetScheduleList`.
    pub(crate) fn set_schedule_list(&mut self, list: Arc<[u8]>) {
        self.schedule_list = Some(list);
    }

    /// PDB: `PcCafeMileageFeverTimeScheduleListManager::AcquireScheduleList`.
    pub(crate) fn acquire_schedule_list(&self) -> Option<&[u8]> {
        self.schedule_list.as_deref()
    }
}
