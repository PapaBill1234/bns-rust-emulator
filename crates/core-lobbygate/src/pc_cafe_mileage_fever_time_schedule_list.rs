//! `PcCafeMileageFeverTimeScheduleList.cpp`: the cached schedule list packet.

use std::sync::Arc;

use contract::Reader;

use crate::error::HandlerError;
use crate::fragment_packet::FragmentPacket;
use crate::packets::LobbyGateGetPcCafeMileageFeverTimeScheduleListOk;
use crate::world_list_manager::repeat_count;

// LIFT: no PDB name. The size of `"QQq"`: enablePcCafeMileage,
// enablePcCafeMileageDeposit, pcCafeMileageSeasonExpireTime.
const HEAD_SIZE: usize = 10;

// LIFT: no PDB name. The literal 0x1E is in `PcCafeMileageFeverTimeScheduleList::Set`
// (LobbyGate 0x15e80): the size of one record `"qqiQiic"` (startTime, endTime,
// feverPoints, repeatType, repeatStartTime, repeatDuration, daysOfWeek).
const SCHEDULE_RECORD_SIZE: usize = 0x1E;

/// PDB: `PcCafeMileageFeverTimeScheduleList::Set` (LobbyGate 0x15e80), with the
/// decode loop of `HandleLobbyLobbyGate_HelloOk` (0xaf20).
///
/// Reads `"QQqCqqiQiic;"` of LobbyD and gives the frame list of
/// `LobbyGate_GetPcCafeMileageFeverTimeScheduleListOkCmd`. The client packet
/// has the same fields.
pub(crate) fn pc_cafe_mileage_fever_time_schedule_list_set(
    r: &mut Reader<'_>,
) -> Result<(usize, Arc<[u8]>), HandlerError> {
    let mut list = Vec::new();
    let mut fp = FragmentPacket::new::<LobbyGateGetPcCafeMileageFeverTimeScheduleListOk>(&mut list);
    fp.put(r.take(HEAD_SIZE)?)?;
    fp.start_repeat()?;
    let schedule_count = repeat_count(r)?;
    for _ in 0..schedule_count {
        fp.put(r.take(SCHEDULE_RECORD_SIZE)?)?.inc_repeat_count()?;
    }
    fp.pop_repeat_count();
    fp.finalize()?;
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
