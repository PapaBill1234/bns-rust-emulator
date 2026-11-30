//! `Pc.cpp` (lift file `pc_cpp_1.cpp`): the experience game-log reason map and the ranking reward list of `Pc`.
//!
//! LIFT: no `SRWLOCK`; one shard owns `Pc` (`_rankingRewardListLock`, R4). `Pc::SendRetrieveRankingRewardListOk`
//! sends [`GameServerMsg::RetrieveRankingRewardListOk`] through [`GameClientSink`] so core code names no client wire
//! command id (R18).

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use contract::wire::MAX_BODY;
use proto::field::FieldSink;
use proto::fragment::FragmentPacket;
use proto::game_client::{GameServerMsg, RankingRewardListItem};

use crate::game_packet_handler::GameClientSink;
use crate::pc_state::PcIds;

/// LIFT: the wire byte count of one `RetrieveRankingRewardListOk` entry (`"ciciqq"`: 1 + 4 + 1 + 4 + 8 + 8 = 26,
/// `Pc::SendRetrieveRankingRewardListOk`, 0x5d7f30).
pub const RANKING_REWARD_ITEM_WIRE_BYTES: usize = 26;

/// LIFT: the `FreeSize() <= 6` reserve threshold in `Pc::FetchRankingRewardListToCache` (0x5d7690).
const CACHE_RANKING_REWARD_RESERVE_BYTES: usize = 7;

/// PDB: `Pc::ExpReason`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ExpReason(pub i32);

impl ExpReason {
    /// PDB: `Pc::EXPREASON_NONE`.
    pub const EXPREASON_NONE: Self = Self(0);
    /// PDB: `Pc::EXPREASON_KILL_NPC`.
    pub const EXPREASON_KILL_NPC: Self = Self(1);
    /// PDB: `Pc::EXPREASON_QUEST`.
    pub const EXPREASON_QUEST: Self = Self(2);
    /// PDB: `Pc::EXPREASON_BUILDER_COMMAND`.
    pub const EXPREASON_BUILDER_COMMAND: Self = Self(3);
    /// PDB: `Pc::EXPREASON_DEBUG_COMMAND`.
    pub const EXPREASON_DEBUG_COMMAND: Self = Self(4);
    /// PDB: `Pc::EXPREASON_DUEL`.
    pub const EXPREASON_DUEL: Self = Self(5);
    /// PDB: `Pc::EXPREASON_PARTY_BATTLE`.
    pub const EXPREASON_PARTY_BATTLE: Self = Self(6);
    /// PDB: `Pc::EXPREASON_SET_MASTERY_LEVEL`.
    pub const EXPREASON_SET_MASTERY_LEVEL: Self = Self(7);
    /// PDB: `Pc::EXPREASON_ITEM`.
    pub const EXPREASON_ITEM: Self = Self(8);
    /// PDB: `Pc::EXPREASON_RANKING_REWARD`.
    pub const EXPREASON_RANKING_REWARD: Self = Self(9);
    /// PDB: `Pc::EXPREASON_DUELBOT_TRAINING_ROOM_REWARD`.
    pub const EXPREASON_DUELBOT_TRAINING_ROOM_REWARD: Self = Self(10);
    /// PDB: `Pc::EXPREASON_DUELBOT_CHALLNEGE_REWARD`. The PDB name has the spelling `CHALLNEGE`.
    pub const EXPREASON_DUELBOT_CHALLNEGE_REWARD: Self = Self(11);
    /// PDB: `Pc::EXPREASON_BATTLE_ROYAL_FIELD_REWARD`.
    pub const EXPREASON_BATTLE_ROYAL_FIELD_REWARD: Self = Self(12);
    /// PDB: `Pc::EXPREASON_JUMPING_CHARACTER2`.
    pub const EXPREASON_JUMPING_CHARACTER2: Self = Self(13);
}

/// PDB: `GameLogExpReasonCode`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct GameLogExpReasonCode(pub i32);

impl GameLogExpReasonCode {
    /// PDB: `EXPREASONCODE_NONE`.
    pub const EXPREASONCODE_NONE: Self = Self(0);
    /// PDB: `EXPREASONCODE_KILL_NPC`.
    pub const EXPREASONCODE_KILL_NPC: Self = Self(1);
    /// PDB: `EXPREASONCODE_QUEST`.
    pub const EXPREASONCODE_QUEST: Self = Self(2);
    /// PDB: `EXPREASONCODE_BUILDER_COMMAND`.
    pub const EXPREASONCODE_BUILDER_COMMAND: Self = Self(3);
    /// PDB: `EXPREASONCODE_DEBUG_COMMAND`.
    pub const EXPREASONCODE_DEBUG_COMMAND: Self = Self(4);
    /// PDB: `EXPREASONCODE_DUEL`.
    pub const EXPREASONCODE_DUEL: Self = Self(5);
    /// PDB: `EXPREASONCODE_PARTY_BATTLE`.
    pub const EXPREASONCODE_PARTY_BATTLE: Self = Self(6);
    /// PDB: `EXPREASONCODE_ITEM`.
    pub const EXPREASONCODE_ITEM: Self = Self(7);
    /// PDB: `EXPREASONCODE_RANKING_REWARD`.
    pub const EXPREASONCODE_RANKING_REWARD: Self = Self(8);
    /// PDB: `EXPREASONCODE_DUELBOT_TRAINING_ROOM_REWARD`.
    pub const EXPREASONCODE_DUELBOT_TRAINING_ROOM_REWARD: Self = Self(9);
    /// PDB: `EXPREASONCODE_DUELBOT_CHALLENGE_REWARD`.
    pub const EXPREASONCODE_DUELBOT_CHALLENGE_REWARD: Self = Self(10);
    /// PDB: `EXPREASONCODE_BATTLE_ROYAL_FIELD_REWARD`.
    pub const EXPREASONCODE_BATTLE_ROYAL_FIELD_REWARD: Self = Self(11);
    /// PDB: `EXPREASONCODE_JUMPING_CHARACTER_2_REWARD`.
    pub const EXPREASONCODE_JUMPING_CHARACTER_2_REWARD: Self = Self(12);
}

/// PDB: `Pc::GetGameLogExpReasonCode` (GameDaemon 0x5d5de0).
///
/// Maps an [`ExpReason`] to its [`GameLogExpReasonCode`]. `EXPREASON_SET_MASTERY_LEVEL` (7) and unknown values give
/// `EXPREASONCODE_NONE` (0).
pub const fn get_game_log_exp_reason_code(reason: ExpReason) -> GameLogExpReasonCode {
    match reason {
        ExpReason::EXPREASON_NONE | ExpReason::EXPREASON_SET_MASTERY_LEVEL => {
            GameLogExpReasonCode::EXPREASONCODE_NONE
        }
        ExpReason::EXPREASON_KILL_NPC => GameLogExpReasonCode::EXPREASONCODE_KILL_NPC,
        ExpReason::EXPREASON_QUEST => GameLogExpReasonCode::EXPREASONCODE_QUEST,
        ExpReason::EXPREASON_BUILDER_COMMAND => GameLogExpReasonCode::EXPREASONCODE_BUILDER_COMMAND,
        ExpReason::EXPREASON_DEBUG_COMMAND => GameLogExpReasonCode::EXPREASONCODE_DEBUG_COMMAND,
        ExpReason::EXPREASON_DUEL => GameLogExpReasonCode::EXPREASONCODE_DUEL,
        ExpReason::EXPREASON_PARTY_BATTLE => GameLogExpReasonCode::EXPREASONCODE_PARTY_BATTLE,
        ExpReason::EXPREASON_ITEM => GameLogExpReasonCode::EXPREASONCODE_ITEM,
        ExpReason::EXPREASON_RANKING_REWARD => GameLogExpReasonCode::EXPREASONCODE_RANKING_REWARD,
        ExpReason::EXPREASON_DUELBOT_TRAINING_ROOM_REWARD => {
            GameLogExpReasonCode::EXPREASONCODE_DUELBOT_TRAINING_ROOM_REWARD
        }
        ExpReason::EXPREASON_DUELBOT_CHALLNEGE_REWARD => {
            GameLogExpReasonCode::EXPREASONCODE_DUELBOT_CHALLENGE_REWARD
        }
        ExpReason::EXPREASON_BATTLE_ROYAL_FIELD_REWARD => {
            GameLogExpReasonCode::EXPREASONCODE_BATTLE_ROYAL_FIELD_REWARD
        }
        ExpReason::EXPREASON_JUMPING_CHARACTER2 => {
            GameLogExpReasonCode::EXPREASONCODE_JUMPING_CHARACTER_2_REWARD
        }
        _ => GameLogExpReasonCode::EXPREASONCODE_NONE,
    }
}

/// PDB: `RankingRewardInfo` (size 0x20).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RankingRewardInfo {
    /// PDB: `RankingRewardInfo::resultRewardDataGroupId` (+0x00).
    pub result_reward_data_group_id: i16,
    /// PDB: `RankingRewardInfo::rankingPerJob` (+0x04).
    pub ranking_per_job: i32,
    /// PDB: `RankingRewardInfo::lastAccumulationRequestTime` (+0x08).
    pub last_accumulation_request_time: i64,
    /// PDB: `RankingRewardInfo::accumulatedPrimaryScore` (+0x10).
    pub accumulated_primary_score: i64,
    /// PDB: `RankingRewardInfo::isTake` (+0x18).
    pub is_take: bool,
}

/// LIFT: packs `(season_contents_type, season_contents_schedule_number, season_contents_result_schedule_number)` into
/// the signed 64-bit `Pc::RankingRewardList` key (`0x5d7310`, `0x5d7d70`, `0x5d7e80`).
pub fn ranking_reward_key(
    season_contents_type: i8,
    season_contents_schedule_number: i32,
    season_contents_result_schedule_number: i8,
) -> i64 {
    let top = i64::from(season_contents_type) << 32;
    let mid = top.wrapping_add(i64::from(season_contents_schedule_number.cast_unsigned())) << 8;
    mid.wrapping_add(i64::from(season_contents_result_schedule_number.cast_unsigned())) << 16
}

/// LIFT: unpacks a `Pc::RankingRewardList` key (`0x5d7690`, `0x5d7f30`).
const fn unpack_ranking_reward_key(key: i64) -> (i8, i32, i8) {
    let b = key.to_le_bytes();
    let season_contents_type = b[7].cast_signed();
    let season_contents_schedule_number = i32::from_le_bytes([b[3], b[4], b[5], b[6]]);
    let season_contents_result_schedule_number = b[2].cast_signed();
    (
        season_contents_type,
        season_contents_schedule_number,
        season_contents_result_schedule_number,
    )
}

/// LIFT: the C++ `static_cast<short>` of an `int`.
const fn low_i16(value: i32) -> i16 {
    let b = value.to_le_bytes();
    i16::from_le_bytes([b[0], b[1]])
}

/// The ranking reward part of `Pc` (PDB `Pc::_rankingRewardList`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PcRankingReward {
    /// The `Pc` ids for log messages.
    pub ids: PcIds,
    /// PDB: `Pc::_rankingRewardList` (+0x94C0, `std::map<__int64, RankingRewardInfo *>`). `None` is a null entry
    /// pointer.
    pub ranking_reward_list: BTreeMap<i64, Option<RankingRewardInfo>>,
}

impl PcRankingReward {
    /// PDB: `Pc::clearRankingRewardList` (GameDaemon 0x5d71c0).
    ///
    /// Frees and clears all entries in the ranking reward map.
    // LIFT: no lock; the shard owns `Pc` (`_rankingRewardListLock`, 0x5d71c0). `BTreeMap::clear` drops the entries.
    pub fn clear_ranking_reward_list(&mut self) {
        self.ranking_reward_list.clear();
    }

    /// PDB: `Pc::AddRankingRewardList` (GameDaemon 0x5d7310).
    ///
    /// Rejects any zero parameter. Inserts a new [`RankingRewardInfo`] with `is_take = false` when the packed key is
    /// not in the map yet.
    #[expect(
        clippy::too_many_arguments,
        reason = "PDB signature of Pc::AddRankingRewardList"
    )]
    pub fn add_ranking_reward_list(
        &mut self,
        season_contents_type: i8,
        season_contents_schedule_number: i32,
        season_contents_result_schedule_number: i8,
        reward_group_id: i16,
        ranking_per_job: i32,
        last_accumulation_request_time: i64,
        accumulated_primary_score: i64,
    ) -> bool {
        if season_contents_type == 0
            || season_contents_schedule_number == 0
            || season_contents_result_schedule_number == 0
            || reward_group_id == 0
            || ranking_per_job == 0
            || last_accumulation_request_time == 0
            || accumulated_primary_score == 0
        {
            tracing::error!(
                pcid = self.ids.id,
                pcdbid = self.ids.pc_db_id,
                season_contents_type,
                season_contents_schedule_number,
                season_contents_result_schedule_number,
                reward_group_id,
                ranking_per_job,
                last_accumulation_request_time,
                accumulated_primary_score,
                "[pc], AddRankingRewardList, invalid param"
            );
            return false;
        }

        let info = RankingRewardInfo {
            result_reward_data_group_id: reward_group_id,
            ranking_per_job,
            last_accumulation_request_time,
            accumulated_primary_score,
            is_take: false,
        };
        let key = ranking_reward_key(
            season_contents_type,
            season_contents_schedule_number,
            season_contents_result_schedule_number,
        );
        let ret = match self.ranking_reward_list.entry(key) {
            Entry::Vacant(slot) => {
                slot.insert(Some(info));
                true
            }
            Entry::Occupied(_) => false,
        };
        // BUG(fixed): 0x5d7310: the original reads `info->lastAccumulationRequestTime` after freeing `info` on a
        // duplicate key (use-after-free). Fix: log from `last_accumulation_request_time`. Client sees: same.
        tracing::debug!(
            pcid = self.ids.id,
            pcdbid = self.ids.pc_db_id,
            ret,
            season_contents_type,
            season_contents_schedule_number,
            season_contents_result_schedule_number,
            reward_group_id,
            ranking_per_job,
            last_accumulation_request_time,
            "[pc], AddRankingRewardList"
        );
        ret
    }

    /// PDB: `Pc::FetchRankingRewardListToCache` (GameDaemon 0x5d7690).
    ///
    /// Composes the `(season_contents_type, season_contents_schedule_number, season_contents_result_schedule_number)`
    /// repeat group for `CacheDaemon`. Null map entries log an error and are skipped.
    pub fn fetch_ranking_reward_list_to_cache(&self, packet: Option<&mut FragmentPacket>) -> bool {
        let Some(packet) = packet else {
            return false;
        };
        if packet.start_repeat().is_err() {
            return false;
        }
        for (&key, entry) in &self.ranking_reward_list {
            let (
                season_contents_type,
                season_contents_schedule_number,
                season_contents_result_schedule_number,
            ) = unpack_ranking_reward_key(key);
            if entry.is_some() {
                // PARITY: 0x5d7690: `if (packet->FreeSize() <= 6) packet->Allocate();`.
                packet.reserve(CACHE_RANKING_REWARD_RESERVE_BYTES);
                if packet
                    .field(&season_contents_type)
                    .and_then(|()| packet.field(&season_contents_schedule_number))
                    .and_then(|()| packet.field(&season_contents_result_schedule_number))
                    .and_then(|()| packet.inc_repeat_count())
                    .is_err()
                {
                    tracing::error!(
                        pcid = self.ids.id,
                        pcdbid = self.ids.pc_db_id,
                        season_contents_type,
                        season_contents_schedule_number,
                        season_contents_result_schedule_number,
                        "[pc], FetchRankingRewardListToCache, failed to compose"
                    );
                    return false;
                }
                tracing::debug!(
                    pcid = self.ids.id,
                    pcdbid = self.ids.pc_db_id,
                    season_contents_type,
                    season_contents_schedule_number,
                    season_contents_result_schedule_number,
                    "[pc], FetchRankingRewardListToCache"
                );
            } else {
                tracing::error!(
                    pcid = self.ids.id,
                    pcdbid = self.ids.pc_db_id,
                    season_contents_type,
                    season_contents_schedule_number,
                    season_contents_result_schedule_number,
                    "[pc], FetchRankingRewardListToCache, invalid ranking reward info"
                );
            }
        }
        packet.pop_repeat_count().is_ok()
    }

    /// PDB: `Pc::GetRankingRewardInfo` (GameDaemon 0x5d7d70).
    ///
    /// Copies the entry for the three key parts to `reward` and returns `true` when found and non-null.
    // ❓ 0x5d7d70: the original sign-extends `seasonContentsResultScheduleNumber` before the lock and zero-extends
    // its low byte in the key formula. The result bits in the key are the same.
    pub fn get_ranking_reward_info(
        &self,
        season_contents_type: i8,
        season_contents_schedule_number: i32,
        season_contents_result_schedule_number: i8,
        reward: &mut RankingRewardInfo,
    ) -> bool {
        let key = ranking_reward_key(
            season_contents_type,
            season_contents_schedule_number,
            season_contents_result_schedule_number,
        );
        if let Some(Some(info)) = self.ranking_reward_list.get(&key) {
            *reward = *info;
            true
        } else {
            false
        }
    }

    /// PDB: `Pc::TakeRankingRewardOkFromCache` (GameDaemon 0x5d7e80).
    ///
    /// Calls `update_ranking_reward_info` (`Pc::updateRankingRewardInfo`, `0x5d8bc0`, `LIFT_STUB`) with the packed
    /// key and the zero-extended result schedule number, logs on `false`, and returns the low 16 bits of
    /// `season_contents_schedule_number`.
    // ❓ 0x5d7e80: the original calls `_time64(nullptr)`, discards the return value, passes the zero-extended
    // `seasonContentsResultScheduleNumber` as the second argument of `updateRankingRewardInfo`, and returns
    // `static_cast<short>(seasonContentsScheduleNumber)`.
    pub fn take_ranking_reward_ok_from_cache(
        &mut self,
        season_contents_type: i8,
        season_contents_schedule_number: i32,
        season_contents_result_schedule_number: i8,
        update_ranking_reward_info: impl FnOnce(&mut Self, u64, i64) -> bool,
    ) -> i16 {
        let key = ranking_reward_key(
            season_contents_type,
            season_contents_schedule_number,
            season_contents_result_schedule_number,
        )
        .cast_unsigned();
        let arg2 = i64::from(season_contents_result_schedule_number.cast_unsigned());
        if !update_ranking_reward_info(self, key, arg2) {
            tracing::error!(
                pcid = self.ids.id,
                pcdbid = self.ids.pc_db_id,
                season_contents_type,
                season_contents_schedule_number,
                season_contents_result_schedule_number,
                "failed to take ranking reward ok from cache"
            );
        }
        // PARITY: 0x5d7e80: `movzx eax, bx` returns the low 16 bits of `seasonContentsScheduleNumber`.
        low_i16(season_contents_schedule_number)
    }

    /// PDB: `Pc::SendRetrieveRankingRewardListOk` (GameDaemon 0x5d7f30).
    ///
    /// Sends [`GameServerMsg::RetrieveRankingRewardListOk`] with all non-null, untaken entries. Returns `false` and
    /// sends nothing when the single-frame body exceeds [`MAX_BODY`].
    pub fn send_retrieve_ranking_reward_list_ok(&self, sink: &mut dyn GameClientSink) -> bool {
        let mut items = Vec::new();
        // 2 bytes for the `u16` repeat count `C` in `"hCciciqq;"`.
        let mut used_bytes: usize = 2;
        for (&key, entry) in &self.ranking_reward_list {
            let Some(info) = entry.as_ref() else {
                continue;
            };
            if info.is_take {
                continue;
            }
            let (
                season_contents_type,
                season_contents_schedule_number,
                season_contents_result_schedule_number,
            ) = unpack_ranking_reward_key(key);
            if used_bytes + RANKING_REWARD_ITEM_WIRE_BYTES > MAX_BODY {
                tracing::error!(
                    pcid = self.ids.id,
                    pcdbid = self.ids.pc_db_id,
                    "[pc], SendRetrieveRankingRewardListOk"
                );
                return false;
            }
            used_bytes += RANKING_REWARD_ITEM_WIRE_BYTES;
            items.push(RankingRewardListItem {
                season_contents_type,
                season_contents_schedule_number,
                season_contents_result_schedule_number,
                ranking_per_job: info.ranking_per_job,
                last_accumulation_request_time: info.last_accumulation_request_time,
                accumulated_primary_score: info.accumulated_primary_score,
            });
            // BUG(fixed): 0x5d7f30: the C++ format string has 11 `%d` fields (`index:%d` included) while the call
            // passes 10 values, shifting the logged fields. Fix: structured `tracing` fields log the values cleanly.
            // Client sees: same.
            tracing::debug!(
                pcid = self.ids.id,
                pcdbid = self.ids.pc_db_id,
                season_contents_type,
                season_contents_schedule_number,
                season_contents_result_schedule_number,
                ranking_per_job = info.ranking_per_job,
                last_accumulation_request_time = info.last_accumulation_request_time,
                "[pc], SendRetrieveRankingRewardListOk"
            );
        }
        sink.send(GameServerMsg::RetrieveRankingRewardListOk { items });
        tracing::debug!(
            pcid = self.ids.id,
            pcdbid = self.ids.pc_db_id,
            "[pc], SendRetrieveRankingRewardListOk"
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use proto::client::DialectId;
    use proto::game_client::{GameEncodeError, GameServerMsgKind, game_dialect};

    use super::*;

    #[derive(Default)]
    struct Sink(Vec<GameServerMsg>);

    impl GameClientSink for Sink {
        fn send(&mut self, msg: GameServerMsg) {
            self.0.push(msg);
        }
    }

    #[test]
    fn get_game_log_exp_reason_code_all_cases() {
        let got: Vec<i32> = (-1..=15)
            .map(|r| get_game_log_exp_reason_code(ExpReason(r)).0)
            .collect();
        assert_eq!(got, [0, 0, 1, 2, 3, 4, 5, 6, 0, 7, 8, 9, 10, 11, 12, 0, 0]);
    }

    #[test]
    fn ranking_reward_key_packs_signed_and_unsigned_parts() {
        let key = ranking_reward_key(-2, -100, -3);
        assert_eq!(unpack_ranking_reward_key(key), (-2, -100, -3));
        let pos = ranking_reward_key(3, 0x1234_5678, 9);
        assert_eq!(unpack_ranking_reward_key(pos), (3, 0x1234_5678, 9));
    }

    #[test]
    fn add_get_and_clear_ranking_reward_list() {
        let mut pc = PcRankingReward {
            ids: PcIds { id: 1, pc_db_id: 2 },
            ..PcRankingReward::default()
        };
        // Zero checks on each of the 7 parameters.
        assert!(!pc.add_ranking_reward_list(0, 1, 1, 1, 1, 1, 1));
        assert!(!pc.add_ranking_reward_list(1, 0, 1, 1, 1, 1, 1));
        assert!(!pc.add_ranking_reward_list(1, 1, 0, 1, 1, 1, 1));
        assert!(!pc.add_ranking_reward_list(1, 1, 1, 0, 1, 1, 1));
        assert!(!pc.add_ranking_reward_list(1, 1, 1, 1, 0, 1, 1));
        assert!(!pc.add_ranking_reward_list(1, 1, 1, 1, 1, 0, 1));
        assert!(!pc.add_ranking_reward_list(1, 1, 1, 1, 1, 1, 0));
        assert!(pc.ranking_reward_list.is_empty());

        assert!(pc.add_ranking_reward_list(2, 100, 3, 10, 5, 1_700_000_000, 999));
        // Duplicate key fails and keeps the original value.
        assert!(!pc.add_ranking_reward_list(2, 100, 3, 20, 9, 1_700_000_001, 888));

        let mut out = RankingRewardInfo::default();
        assert!(pc.get_ranking_reward_info(2, 100, 3, &mut out));
        assert_eq!(
            out,
            RankingRewardInfo {
                result_reward_data_group_id: 10,
                ranking_per_job: 5,
                last_accumulation_request_time: 1_700_000_000,
                accumulated_primary_score: 999,
                is_take: false,
            }
        );
        assert!(!pc.get_ranking_reward_info(2, 101, 3, &mut out));

        // A null map entry returns false.
        let null_key = ranking_reward_key(4, 200, 1);
        pc.ranking_reward_list.insert(null_key, None);
        assert!(!pc.get_ranking_reward_info(4, 200, 1, &mut out));

        pc.clear_ranking_reward_list();
        assert!(pc.ranking_reward_list.is_empty());
    }

    #[test]
    fn fetch_ranking_reward_list_to_cache_branches() {
        let mut pc = PcRankingReward::default();
        assert!(!pc.fetch_ranking_reward_list_to_cache(None));

        assert!(pc.add_ranking_reward_list(1, 0x0102_0304, 5, 10, 2, 100, 200));
        pc.ranking_reward_list.insert(ranking_reward_key(2, 9, 1), None);
        assert!(pc.add_ranking_reward_list(3, 7, -1, 11, 4, 101, 201));

        let mut fp = FragmentPacket::new(0x42);
        assert!(pc.fetch_ranking_reward_list_to_cache(Some(&mut fp)));
        let frame = fp.frames().unwrap().next().unwrap().to_vec();
        // [cmd 2][marker 4][count = 2: u16][(1, 0x01020304, 5)][(3, 7, -1)]
        assert_eq!(&frame[6..], &[2, 0, 1, 4, 3, 2, 1, 5, 3, 7, 0, 0, 0, 0xFF]);
    }

    #[test]
    fn take_ranking_reward_ok_from_cache_passes_key_and_truncates_schedule() {
        let mut pc = PcRankingReward::default();
        let mut seen = (0u64, 0i64);
        let ret = pc.take_ranking_reward_ok_from_cache(2, 0x0001_1234, -2, |_, k, a| {
            seen = (k, a);
            true
        });
        assert_eq!(seen.0, ranking_reward_key(2, 0x0001_1234, -2).cast_unsigned());
        assert_eq!(seen.1, 254, "zero-extended -2i8");
        assert_eq!(ret, 0x1234);

        let ret_fail = pc.take_ranking_reward_ok_from_cache(1, -5, 3, |_, _, _| false);
        assert_eq!(ret_fail, -5);
    }

    #[test]
    fn send_retrieve_ranking_reward_list_ok_skips_taken_and_null_and_checks_max_body() {
        let mut pc = PcRankingReward::default();
        assert!(pc.add_ranking_reward_list(1, 10, 2, 100, 3, 1000, 5000));
        assert!(pc.add_ranking_reward_list(2, 20, 3, 101, 4, 2000, 6000));
        // Mark the first entry taken and insert a null entry.
        if let Some(Some(first)) = pc.ranking_reward_list.get_mut(&ranking_reward_key(1, 10, 2)) {
            first.is_take = true;
        }
        pc.ranking_reward_list.insert(ranking_reward_key(3, 30, 4), None);

        let mut sink = Sink::default();
        assert!(pc.send_retrieve_ranking_reward_list_ok(&mut sink));
        assert_eq!(
            sink.0,
            [GameServerMsg::RetrieveRankingRewardListOk {
                items: vec![RankingRewardListItem {
                    season_contents_type: 2,
                    season_contents_schedule_number: 20,
                    season_contents_result_schedule_number: 3,
                    ranking_per_job: 4,
                    last_accumulation_request_time: 2000,
                    accumulated_primary_score: 6000,
                }],
            }]
        );
        // Dialect check: r2019 encodes, kr167 returns NoPath.
        assert_eq!(
            game_dialect(DialectId::R2019).encode(&sink.0[0], &mut Vec::new()),
            Ok(())
        );
        assert_eq!(
            game_dialect(DialectId::Kr167).encode(&sink.0[0], &mut Vec::new()),
            Err(GameEncodeError::NoPath(
                GameServerMsgKind::RetrieveRankingRewardListOk
            ))
        );

        // Overflow check: 154 untaken items exceed MAX_BODY (2 + 154 * 26 = 4006 > 3996).
        let mut full = PcRankingReward::default();
        for idx in 1..=154 {
            assert!(full.add_ranking_reward_list(1, idx, 1, 1, 1, 1, 1));
        }
        let mut sink_full = Sink::default();
        assert!(!full.send_retrieve_ranking_reward_list_ok(&mut sink_full));
        assert!(sink_full.0.is_empty());
    }
}
