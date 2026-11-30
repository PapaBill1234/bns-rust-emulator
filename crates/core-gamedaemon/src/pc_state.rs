//! `Pc.cpp` (lift files `pc_cpp_*.cpp`, `pc1_cpp.cpp`): the arena session, the skill score, the craft,
//! the contribution, the grade and the lock flags of `Pc`, and the `Pc::Send*Fail` messages.
//!
//! LIFT: [`crate::pc::Pc`] is `Copy`. These parts of `Pc` have their own structs, so that `Pc` stays `Copy`.
//! Each struct has only the fields that the ported functions use.
//!
//! LIFT: the C++ holds `Pc::_arenaLock` (a critical section) or an SRW lock around the reads and the writes.
//! The core has no lock: the caller holds `&mut`.
//!
//! The `Send*` calls give a version-neutral [`GameServerMsg`] to a [`GameClientSink`]. The game dialect seam
//! (`proto::game_client`) gives the wire id and the format of each client build. The core names no wire id.

use contract::wire::EncodeError;
use proto::field::FieldSink;
use proto::fragment::FragmentPacket;
use proto::game_client::GameServerMsg;

use crate::contribution::PcContribution;
use crate::game_packet_handler::GameClientSink;
use crate::summoned::Summoned;

/// The ids of a `Pc` for the log lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PcIds {
    /// PDB: `GameObject::Id`.
    pub id: u64,
    /// PDB: `Pc::_pcDbId`.
    pub pc_db_id: u64,
}

impl PcIds {
    /// PDB: `Pc::SendInitializeSeasonContentsRecordFail` (GameDaemon 0x60b880).
    ///
    /// The C++ does not read the reason argument. It logs and sends the constant 2.
    pub fn send_initialize_season_contents_record_fail(&self, sink: &mut dyn GameClientSink) {
        tracing::error!(
            "[pc], fail to initialize season contents record, pcid:0x{:X}, pcdbid:0x{:X}, reason:2",
            self.id,
            self.pc_db_id
        );
        sink.send(GameServerMsg::InitializeSeasonContentsInfoFail { fail_reason: 2 });
    }

    /// PDB: `Pc::SendRegisterCraftFail` (GameDaemon 0x5d8500).
    pub fn send_register_craft_fail(&self, sink: &mut dyn GameClientSink, recipe_id: i32, fail_reason: i16) {
        tracing::error!(
            "send register craft fail ok, pc:{:#x}, pcdbid:{:#x}, recipeId:{recipe_id}, failReason:{fail_reason}",
            self.id,
            self.pc_db_id
        );
        sink.send(GameServerMsg::RegisterCraftFail {
            fail_reason,
            recipe_id,
        });
    }

    /// PDB: `Pc::SendTakeCraftFail` (GameDaemon 0x5d8590).
    pub fn send_take_craft_fail(&self, sink: &mut dyn GameClientSink, craft_id: u64, fail_reason: i16) {
        tracing::error!(
            "send take craft fail ok, pc:{:#x}, pcdbid:{:#x}, craftId:{craft_id:#x}, failReason:{fail_reason}",
            self.id,
            self.pc_db_id
        );
        sink.send(GameServerMsg::TakeCraftFail {
            fail_reason,
            craft_id,
        });
    }

    /// PDB: `Pc::SendAbortCraftFail` (GameDaemon 0x5d8620).
    // ❓ The C++ logs and sends the constant 3, not `failReason`. The source name of the constant is not known.
    pub fn send_abort_craft_fail(&self, sink: &mut dyn GameClientSink, craft_id: u64, fail_reason: i16) {
        let _ = fail_reason;
        tracing::error!(
            "send abort craft fail ok, pc:{:#x}, pcdbid:{:#x}, craftId:{craft_id:#x}, failReason:3",
            self.id,
            self.pc_db_id
        );
        sink.send(GameServerMsg::AbortCraftFail {
            fail_reason: 3,
            craft_id,
        });
    }

    /// PDB: `Pc::SendJoinCraftUnionFail` (GameDaemon 0x5d86a0).
    pub fn send_join_craft_union_fail(
        &self,
        sink: &mut dyn GameClientSink,
        union_type: i8,
        fail_reason: i16,
    ) {
        tracing::error!(
            "send join craft union fail ok, pc:{:#x}, pcdbid:{:#x}, unionType:{union_type}, failReason:{fail_reason}",
            self.id,
            self.pc_db_id
        );
        sink.send(GameServerMsg::JoinCraftUnionFail {
            fail_reason,
            union_type,
        });
    }

    /// PDB: `Pc::SendLeaveCraftUnionFail` (GameDaemon 0x5d8730).
    pub fn send_leave_craft_union_fail(
        &self,
        sink: &mut dyn GameClientSink,
        union_type: i8,
        fail_reason: i16,
    ) {
        tracing::error!(
            "send leave craft union fail ok, pc:{:#x}, pcdbid:{:#x}, unionType:{union_type}, failReason:{fail_reason}",
            self.id,
            self.pc_db_id
        );
        sink.send(GameServerMsg::LeaveCraftUnionFail {
            fail_reason,
            union_type,
        });
    }

    /// PDB: `Pc::SendRetrieveGuildRankingInfoFail` (GameDaemon 0x5d8390).
    pub fn send_retrieve_guild_ranking_info_fail(&self, sink: &mut dyn GameClientSink, fail_reason: i16) {
        tracing::error!(
            "send retrieve guild ranking info fail ok, pc:{:#x}, pcdbid:{:#x}, failReason:{fail_reason}",
            self.id,
            self.pc_db_id
        );
        sink.send(GameServerMsg::RetrieveGuildRankingInfoFail { fail_reason });
    }

    /// PDB: `Pc::SendRetrieveRankingRewardListFail` (GameDaemon 0x5d8320).
    pub fn send_retrieve_ranking_reward_list_fail(&self, sink: &mut dyn GameClientSink, fail_reason: i16) {
        tracing::error!(
            "send retrieve ranking reward list fail ok, pcdbid:{:#x}, failReason:{fail_reason}",
            self.pc_db_id
        );
        sink.send(GameServerMsg::RetrieveRankingRewardListFail { fail_reason });
    }

    /// PDB: `Pc::SendTakeRankingRewardFail` (GameDaemon 0x5d8490).
    pub fn send_take_ranking_reward_fail(&self, sink: &mut dyn GameClientSink, fail_reason: i16) {
        tracing::error!(
            "send take ranking reward fail ok, pc:{:#x}, pcdbid:{:#x}, failReason:{fail_reason}",
            self.id,
            self.pc_db_id
        );
        sink.send(GameServerMsg::TakeRankingRewardFail { fail_reason });
    }

    /// PDB: `Pc::SendRetrieveChallengePartyRankingInfoFail` (GameDaemon 0x5d8400).
    pub fn send_retrieve_challenge_party_ranking_info_fail(
        &self,
        sink: &mut dyn GameClientSink,
        fail_reason: i16,
    ) {
        tracing::error!(
            "[challenge-party], Pc::SendRetrieveChallengePartyRankingInfoFail; pcid:{:#x}, pcdbid:{:#x}, failReason:{fail_reason}",
            self.id,
            self.pc_db_id
        );
        sink.send(GameServerMsg::RetrieveChallengePartyRankingInfoFail { fail_reason });
    }
}

/// PDB: `Pc::ArenaSession`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum ArenaSession {
    /// PDB: `ARENA_SESSION_NONE`.
    #[default]
    None = 0,
    /// PDB: `ARENA_SESSION_IN_WORLD`.
    InWorld = 1,
    /// PDB: `ARENA_SESSION_MOVE_TO_ARENA_LOBBY`.
    MoveToArenaLobby = 2,
    /// PDB: `ARENA_SESSION_IN_ARENA_LOBBY`.
    InArenaLobby = 3,
    /// PDB: `ARENA_SESSION_RETURN_TO_GAME`.
    ReturnToGame = 4,
    /// PDB: `ARENA_SESSION_MOVE_TO_ARENA`.
    MoveToArena = 5,
    /// PDB: `ARENA_SESSION_IN_ARENA`.
    InArena = 6,
}

/// PDB: `ArenaLobbyEnterParam`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArenaLobbyEnterParam {
    /// PDB: `ArenaLobbyEnterParam::_roomId` (+0).
    pub room_id: u64,
    /// PDB: `ArenaLobbyEnterParam::_pcArenaLobbyId` (+8).
    pub pc_arena_lobby_id: u64,
    /// PDB: `ArenaLobbyEnterParam::_portalKey` (+0x10).
    pub portal_key: u64,
    /// PDB: `ArenaLobbyEnterParam::_attraction` (+0x18).
    pub attraction: i8,
}

/// PDB: `ReserveArenaParam`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReserveArenaParam {
    /// PDB: `ReserveArenaParam::_arenaId`.
    pub arena_id: i32,
    /// PDB: `ReserveArenaParam::_reserveKey`.
    pub reserve_key: i64,
    /// PDB: `ReserveArenaParam::_roomOtp`.
    pub room_otp: i64,
    /// PDB: `ReserveArenaParam::_ticketId`.
    pub ticket_id: u64,
    /// PDB: `ReserveArenaParam::_ticketNum`.
    pub ticket_num: i32,
    /// PDB: `ReserveArenaParam::_lastTicketNumReq`.
    pub last_ticket_num_req: i64,
    /// PDB: `ReserveArenaParam::_guildRankingWeekRewardDataKey`.
    pub guild_ranking_week_reward_data_key: u64,
    /// PDB: `ReserveArenaParam::_guildRankingWeekRewardExpirationTime`.
    pub guild_ranking_week_reward_expiration_time: i64,
    /// PDB: `ReserveArenaParam::_guildRankingSeasonRewardDataKey`.
    pub guild_ranking_season_reward_data_key: u64,
    /// PDB: `ReserveArenaParam::_guildRankingSeasonRewardExpirationTime`.
    pub guild_ranking_season_reward_expiration_time: i64,
}

/// The arena part of `Pc` (PDB fields `Pc::_arenaSession` .. `Pc::_arenaGameGameMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PcArena {
    /// PDB: `Pc::_arenaSession` (+0x8EE8).
    pub arena_session: ArenaSession,
    /// PDB: `Pc::_arenaLobbyEnterParam` (+0x8EF0).
    pub arena_lobby_enter_param: ArenaLobbyEnterParam,
    /// PDB: `Pc::_reserveArenaParam` (+0x8F28).
    pub reserve_arena_param: ReserveArenaParam,
    /// PDB: `Pc::_isReturningToArenaLobby` (+0x9054).
    pub is_returning_to_arena_lobby: bool,
    /// PDB: `Pc::_arenaGameGameMode` (+0x9055).
    pub arena_game_game_mode: i8,
}

impl PcArena {
    /// PDB: `Pc::IsInArenaOrArenaLobby` (GameDaemon 0x601020).
    ///
    /// True in the sessions `MOVE_TO_ARENA_LOBBY`, `IN_ARENA_LOBBY`, `MOVE_TO_ARENA` and `IN_ARENA`.
    pub fn is_in_arena_or_arena_lobby(&self) -> bool {
        matches!(
            self.arena_session,
            ArenaSession::MoveToArenaLobby
                | ArenaSession::InArenaLobby
                | ArenaSession::MoveToArena
                | ArenaSession::InArena
        )
    }

    /// PDB: `Pc::BeginArenaLobbyReservation` (GameDaemon 0x5fc9f0).
    ///
    /// Only a pc in the world can start. It returns false in all other states.
    pub fn begin_arena_lobby_reservation(&mut self, arena_portal_key: u64, arena_attraction: i8) -> bool {
        if self.arena_session != ArenaSession::InWorld {
            return false;
        }
        self.arena_session = ArenaSession::MoveToArenaLobby;
        self.arena_lobby_enter_param.portal_key = arena_portal_key;
        self.arena_lobby_enter_param.pc_arena_lobby_id = 0;
        self.arena_lobby_enter_param.room_id = 0;
        self.arena_lobby_enter_param.attraction = arena_attraction;
        true
    }

    /// PDB: `Pc::RollbackArenaLobbyReservation` (GameDaemon 0x5fca90).
    pub fn rollback_arena_lobby_reservation(&mut self) {
        if self.arena_session == ArenaSession::MoveToArenaLobby {
            self.arena_session = ArenaSession::InWorld;
        }
    }

    /// PDB: `Pc::LeaveArenaLobbyOk` (GameDaemon 0x5fdc40).
    ///
    /// Only a pc in the arena lobby can leave. It returns false in all other states.
    pub fn leave_arena_lobby_ok(&mut self) -> bool {
        if self.arena_session != ArenaSession::InArenaLobby {
            return false;
        }
        self.arena_session = ArenaSession::ReturnToGame;
        self.arena_lobby_enter_param.portal_key = 0;
        self.arena_lobby_enter_param.room_id = 0;
        self.arena_game_game_mode = 0;
        true
    }

    /// PDB: `Pc::ReturnToGameByEnterFail` (GameDaemon 0x600e20).
    ///
    /// It clears the reserve and the enter parameters in all states and sends `LeaveArenaLobbyOk` with the
    /// constant 3.
    pub fn return_to_game_by_enter_fail(&mut self, sink: &mut dyn GameClientSink) {
        self.arena_session = ArenaSession::ReturnToGame;
        self.reserve_arena_param = ReserveArenaParam::default();
        // LIFT: the C++ writes 8 bytes at `_attraction`. That clears the attraction and the pad.
        self.arena_lobby_enter_param = ArenaLobbyEnterParam::default();
        sink.send(GameServerMsg::LeaveArenaLobbyOk { value: 3 });
    }

    /// PDB: `Pc::ReturningToArenaLobby` (GameDaemon 0x5ed820).
    ///
    /// It sets the flag. It returns false when the flag was set already.
    pub fn returning_to_arena_lobby(&mut self) -> bool {
        if self.is_returning_to_arena_lobby {
            return false;
        }
        self.is_returning_to_arena_lobby = true;
        true
    }

    /// PDB: `Pc::RollbackReturnToArenaLobby` (GameDaemon 0x5ed880).
    pub fn rollback_return_to_arena_lobby(&mut self) {
        self.is_returning_to_arena_lobby = false;
    }

    /// PDB: `Pc::GetGameGameMode` (GameDaemon 0x5edb30).
    pub fn get_game_game_mode(&self) -> i8 {
        self.arena_game_game_mode
    }

    /// PDB: `Pc::SetGameGameMode` (GameDaemon 0x5edae0).
    pub fn set_game_game_mode(&mut self, game_game_mode: i8) {
        self.arena_game_game_mode = game_game_mode;
    }

    /// PDB: `Pc::GetArenaAttraction` (GameDaemon 0x5ee6b0).
    pub fn get_arena_attraction(&self) -> i8 {
        self.arena_lobby_enter_param.attraction
    }

    /// PDB: `Pc::GetArenaSessionState` (GameDaemon 0x600fe0).
    pub fn get_arena_session_state(&self) -> ArenaSession {
        self.arena_session
    }
}

/// The skill score part of `Pc` (PDB fields `Pc::_activatedSkillScore` .. `Pc::_lastSkillScoreLimitTime`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PcSkillScore {
    /// PDB: `Pc::_activatedSkillScore` (+0x8E80).
    pub activated_skill_score: bool,
    /// PDB: `Pc::_bonusSkillScoreRate`.
    pub bonus_skill_score_rate: i32,
    /// PDB: `Pc::_skillScoreUseHeartCount`.
    pub skill_score_use_heart_count: i16,
    /// PDB: `Pc::_skillScoreUseItemPoint`.
    pub skill_score_use_item_point: i16,
    /// PDB: `Pc::_skillScoreBossNpcKillCount`.
    pub skill_score_boss_npc_kill_count: i16,
    /// PDB: `Pc::_skillScoreStartTime`.
    pub skill_score_start_time: i64,
    /// PDB: `Pc::_baseSkillScore`.
    pub base_skill_score: i32,
    /// PDB: `Pc::_skillScoreRate`.
    pub skill_score_rate: i32,
    /// PDB: `Pc::_skillScoreComboCount`.
    pub skill_score_combo_count: i32,
    /// PDB: `Pc::_skillScoreMaxComboCount`.
    pub skill_score_max_combo_count: i32,
    /// PDB: `Pc::_skillScoreKillCount`.
    pub skill_score_kill_count: i16,
    /// PDB: `Pc::_lastSkillScoreLimitTime`.
    pub last_skill_score_limit_time: i64,
}

impl PcSkillScore {
    /// PDB: `Pc::DeactivateSkillScore` (GameDaemon 0x5e5510).
    ///
    /// It clears all values. A positive combo count becomes the max combo count.
    pub fn deactivate_skill_score(&mut self) {
        let combo = self.skill_score_combo_count;
        *self = Self::default();
        if combo > 0 {
            self.skill_score_max_combo_count = combo;
        }
    }
}

/// The style score fields of `RuleConfig` that `Pc::CalculateStyleScoreBonus` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StyleScoreRule {
    /// PDB: `RuleConfig::_styleScoreExpStep1` (+0x21C).
    pub style_score_exp_step1: i32,
    /// PDB: `RuleConfig::_styleScoreExpStep2`.
    pub style_score_exp_step2: i32,
    /// PDB: `RuleConfig::_styleScoreExpBonus1`.
    pub style_score_exp_bonus1: i32,
    /// PDB: `RuleConfig::_styleScoreExpBonus2`.
    pub style_score_exp_bonus2: i32,
}

/// PDB: `Pc::CalculateStyleScoreBonus` (GameDaemon 0x5e51b0).
///
/// `style_score` is `CreatureProperty::__state__::style_score`. The bonus is `exp * rate / 1000`.
pub fn calculate_style_score_bonus(style_score: i16, rule: &StyleScoreRule, exp: i64) -> i64 {
    if style_score <= 0 {
        return 0;
    }
    let score = i32::from(style_score);
    let bonus_rate = if score >= rule.style_score_exp_step2 {
        rule.style_score_exp_bonus2
    } else if score >= rule.style_score_exp_step1 {
        rule.style_score_exp_bonus1
    } else {
        0
    };
    if bonus_rate > 0 {
        // PARITY: the C++ product wraps on overflow.
        exp.wrapping_mul(i64::from(bonus_rate)) / 1000
    } else {
        0
    }
}

/// PDB: `CraftUnion`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CraftUnion {
    /// PDB: `CraftUnion::unionType`.
    pub union_type: i8,
    /// PDB: `CraftUnion::unionExp`.
    pub union_exp: i16,
}

/// PDB: `CraftInfo`. Only the fields that the ported functions use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CraftInfo {
    /// PDB: `CraftInfo::recipeId` (+0x20).
    pub recipe_id: i32,
    /// PDB: `CraftInfo::groupAlias` (+0x28).
    pub group_alias: u64,
    /// PDB: `CraftInfo::unionType` (+0x30).
    pub union_type: i8,
}

/// The craft part of `Pc`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PcCraft {
    /// PDB: `Pc::_craftList` (+0x9550). `None` is a null entry.
    pub craft_list: Vec<Option<CraftInfo>>,
    /// PDB: `Pc::_craftUnion` (+0x9570).
    pub craft_union: [CraftUnion; 2],
    /// PDB: `Pc::_craftUnionCount` (+0x9578).
    pub craft_union_count: i8,
}

impl PcCraft {
    /// PDB: `Pc::IsJoinedCraftUnion` (GameDaemon 0x6083a0).
    ///
    /// False when the union count is 0. Else true when a union slot has the type.
    // BUG: the C++ does not skip an empty slot, thus union type 0 matches an empty slot. The port keeps it.
    pub fn is_joined_craft_union(&self, union_type: i8) -> bool {
        if self.craft_union_count == 0 {
            return false;
        }
        self.craft_union
            .iter()
            .any(|union| union.union_type == union_type)
    }

    /// PDB: `Pc::GetCraftUnionExp` (GameDaemon 0x6084c0).
    ///
    /// The exp of the first non-empty union slot with the type, or -1.
    pub fn get_craft_union_exp(&self, union_type: i8) -> i16 {
        self.craft_union
            .iter()
            .find(|union| union.union_type != 0 && union.union_type == union_type)
            .map_or(-1, |union| union.union_exp)
    }

    /// PDB: `Pc::IsRegisteredCraftRecipe` (GameDaemon 0x608720).
    ///
    /// True when a craft entry has the recipe id or the group alias. Null entries are skipped.
    pub fn is_registered_craft_recipe(&self, recipe_id: i32, group_alias: u64) -> bool {
        self.craft_list
            .iter()
            .flatten()
            .any(|craft| craft.recipe_id == recipe_id || craft.group_alias == group_alias)
    }

    /// PDB: `Pc::HasCraft` (GameDaemon 0x608300).
    pub fn has_craft(&self, union_type: i8) -> bool {
        self.craft_list
            .iter()
            .flatten()
            .any(|craft| craft.union_type == union_type)
    }

    /// PDB: `Pc::FetchCraftUnionList` (GameDaemon 0x608630).
    ///
    /// A repeat block with one `union type, union exp` item for each union with a type of 1..=14.
    // ❓ This is a part of a client packet body (the 2019 layout). It has no wire id. The C++ caller (the packet
    // that holds the block) is not lifted, so the game dialect seam does not wrap it yet.
    ///
    /// # Errors
    ///
    /// A field that does not fit. The C++ returns at once and does not close the repeat block.
    pub fn fetch_craft_union_list(&self, packet: &mut FragmentPacket) -> Result<(), EncodeError> {
        packet.start_repeat()?;
        for union in &self.craft_union {
            if union.union_type.cast_unsigned().wrapping_sub(1) <= 0xD {
                packet.reserve(3);
                packet.field(&union.union_type)?;
                packet.field(&union.union_exp)?;
                packet.inc_repeat_count()?;
            }
        }
        packet.pop_repeat_count()
    }
}

/// LIFT: the number of entries of `Pc::_rankingRetrieveTime` (PDB `__int64 [16]`).
pub const RANKING_RETRIEVE_TIME_COUNT: usize = 16;

/// The ranking part of `Pc` (PDB `Pc::_rankingRetrieveTime`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PcRanking {
    /// PDB: `Pc::_rankingRetrieveTime` (+0x4EB0). One time for each season contents type.
    pub ranking_retrieve_time: [i64; RANKING_RETRIEVE_TIME_COUNT],
}

impl PcRanking {
    /// PDB: `Pc::EnableToRetrieveMyRanking` (GameDaemon 0x607550).
    ///
    /// False for a type that is not in 1..=15. Else true when more than `my_ranking_refresh_interval`
    /// (`ContentsRuleConfig::_myRankingRefreshInterval`) seconds went by since the last retrieve. `now` is
    /// `_time64(nullptr)` (R5).
    pub fn enable_to_retrieve_my_ranking(
        &self,
        season_contents_type: i8,
        now: i64,
        my_ranking_refresh_interval: i64,
    ) -> bool {
        if !(1..=15).contains(&season_contents_type) {
            return false;
        }
        let last = usize::try_from(season_contents_type)
            .ok()
            .and_then(|i| self.ranking_retrieve_time.get(i))
            .copied()
            .unwrap_or(0);
        my_ranking_refresh_interval < now.wrapping_sub(last)
    }
}

/// PDB: `GradeInfo`. Only the fields that the ported functions use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GradeInfo {
    /// PDB: `GradeInfo::gameGradeKey`.
    pub game_grade_key: i32,
    /// PDB: `GradeInfo::activation`.
    pub activation: i8,
}

/// PDB: `Pc::isActivatedGrade` (GameDaemon 0x5f7d50).
///
/// `grade_list` is `Pc::_gradeList` up to `Pc::_gradeCount`.
// LIFT: the slice holds the count. A negative C++ count gives an empty slice.
pub fn is_activated_grade(grade_list: &[GradeInfo], grade_key: i32) -> bool {
    grade_list
        .iter()
        .any(|grade| grade.activation != 0 && grade.game_grade_key == grade_key)
}

/// PDB: `Pc::GetRewardContribution` (GameDaemon 0x5f8590).
///
/// `contribution_list` is `Pc::_contributionList` up to `Pc::_contributionCount`. It gives the second
/// damage value of the entry for the npc and the combat start time, or 0.
pub fn get_reward_contribution(
    contribution_list: &[PcContribution],
    npc_id: u64,
    combat_start_time: i64,
) -> i64 {
    contribution_list
        .iter()
        .find(|c| c.npc_id == npc_id && c.combat_start_time == combat_start_time)
        .map_or(0, |c| c.damage[1])
}

/// PDB: `AttractionReward`.
// LIFT: the fields come with a later card. `Pc::ClearAttractionReward` only deletes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttractionReward {}

/// The other `Pc` fields that the ported functions use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PcMisc {
    /// PDB: `Pc::_attractionReward` (+0x2FB8).
    pub attraction_reward: Option<Box<AttractionReward>>,
    /// PDB: `Pc::_transformItemRetryRecipeId` (+0x9588).
    pub transform_item_retry_recipe_id: u64,
    /// PDB: `Pc::_transformItemRetryMainIngredientDbId` (+0x9590).
    pub transform_item_retry_main_ingredient_db_id: u64,
    /// PDB: `Pc::_targetedCountByNpc` (+0x4E38).
    pub targeted_count_by_npc: i16,
    /// PDB: `Pc::_enterPortalFailStamp` (+0x4E98). A tick from the daemon start.
    pub enter_portal_fail_stamp: i64,
    /// PDB: `Pc::_summoned` (+0x8C80).
    pub summoned: Option<Summoned>,
    /// PDB: `Pc::_accountExpNextChargeTime` (+0x3040).
    pub account_exp_next_charge_time: i64,
    /// PDB: `CreatureProperty::__state__::account_exp_last_update_time`.
    pub account_exp_last_update_time: i64,
}

/// The time of the turn back portal after a portal fail. PDB: the constant 30000 in `Pc::AvailableTurnBack`.
pub const TURN_BACK_LIMIT_MS: i64 = 30_000;

/// The local time parts that `Pc::isAccountExpCharged` reads (PDB `tm`).
// ❓ The C++ uses `_localtime64_s` (the host time zone). The caller gives the parts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocalTm {
    /// `tm::tm_hour`.
    pub hour: i32,
    /// `tm::tm_min`.
    pub min: i32,
    /// `tm::tm_sec`.
    pub sec: i32,
}

impl PcMisc {
    /// PDB: `Pc::ClearAttractionReward` (GameDaemon 0x60af20).
    pub fn clear_attraction_reward(&mut self) {
        self.attraction_reward = None;
    }

    /// PDB: `Pc::ClearTransformItemRetry` (GameDaemon 0x60ac30).
    pub fn clear_transform_item_retry(&mut self, pc_id: u64) {
        self.transform_item_retry_recipe_id = 0;
        self.transform_item_retry_main_ingredient_db_id = 0;
        tracing::debug!("[pc], transform retry, clear, pc:{pc_id:#x}");
    }

    /// PDB: `Pc::SetCombatModeByTargeted` (GameDaemon 0x5e2dc0).
    pub fn set_combat_mode_by_targeted(&mut self) {
        // PARITY: the C++ short wraps.
        self.targeted_count_by_npc = self.targeted_count_by_npc.wrapping_add(1);
    }

    /// PDB: `Pc::AvailableTurnBack` (GameDaemon 0x5fa2a0).
    ///
    /// `now_tick` is `GetTickCount64() - Daemon::StartSystemTick64`. It sends 1186 when the pc has no
    /// portal fail, and 1185 when the portal fail is older than 30 s.
    pub fn available_turn_back(&self, now_tick: i64, pc_id: u64, sink: &mut dyn GameClientSink) -> bool {
        if self.enter_portal_fail_stamp == 0 {
            sink.send(GameServerMsg::TurnBackFromPortalFail { fail_reason: 1186 });
            tracing::debug!("[turn back portal], fail to turn back for not portal fail, pc:{pc_id:x}");
            return false;
        }
        if now_tick.wrapping_sub(self.enter_portal_fail_stamp) > TURN_BACK_LIMIT_MS {
            sink.send(GameServerMsg::TurnBackFromPortalFail { fail_reason: 1185 });
            tracing::debug!("[turn back portal], fail to turn back for too late, pc:{pc_id:x}");
            return false;
        }
        true
    }

    /// PDB: `Pc::GetActiveSummoned` (GameDaemon 0x5ea0d0).
    ///
    /// The summoned of the pc when it is spawning or spawned.
    pub fn get_active_summoned(&self) -> Option<&Summoned> {
        self.summoned.as_ref().filter(|s| {
            s.summoned_state == SUMMONED_STATE_SPAWNING || s.summoned_state == SUMMONED_STATE_SPAWNED
        })
    }

    /// PDB: `Pc::isAccountExpCharged` (GameDaemon 0x60d880).
    ///
    /// `reset_hour` is `ContentsRuleConfig::_accountExpQuotaResetTime`. `local` is the local time of `now`.
    /// It gives true when the next charge time is in the future. Else it computes the last reset time,
    /// and with `is_charge_check` it sets the next charge time to 1 day after it.
    pub fn is_account_exp_charged(
        &mut self,
        now: i64,
        is_charge_check: bool,
        reset_hour: i32,
        local: LocalTm,
    ) -> bool {
        if self.account_exp_next_charge_time > 0 && now < self.account_exp_next_charge_time {
            return true;
        }
        let day = if local.hour < reset_hour { -1 } else { 0 };
        let hours = i64::from(reset_hour) - i64::from(local.hour) + 24 * day;
        let last_reset = now + 60 * (60 * hours - i64::from(local.min)) - i64::from(local.sec);
        if is_charge_check {
            self.account_exp_next_charge_time = last_reset + 86_400;
        }
        self.account_exp_last_update_time >= last_reset
    }
}

/// PDB: `Summoned::SUMMONED_STATE_SPAWNING`.
pub const SUMMONED_STATE_SPAWNING: i32 = 1;
/// PDB: `Summoned::SUMMONED_STATE_SPAWNED`.
pub const SUMMONED_STATE_SPAWNED: i32 = 2;

/// The lock flags of `Pc`.
// LIFT: the C++ reads and writes each flag under its own SRW lock. The core has no lock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PcLockFlags {
    /// PDB: `Pc::_isTakingAchievementReward` (+0x4F48).
    pub is_taking_achievement_reward: bool,
    /// PDB: `Pc::_isTryingInstantPayment` (+0x4F38).
    pub is_trying_instant_payment: bool,
    /// PDB: `Pc::_isUsingJumpingCharacter2Ticket` (+0x3478).
    pub is_using_jumping_character2_ticket: bool,
}

impl PcLockFlags {
    /// PDB: `Pc::IsTakingAchievementReward` (GameDaemon 0x606910).
    pub fn is_taking_achievement_reward(&self) -> bool {
        self.is_taking_achievement_reward
    }

    /// PDB: `Pc::SetTakingAchievementReward` (GameDaemon 0x6068c0).
    pub fn set_taking_achievement_reward(&mut self, is_taking_achievement_reward: bool) {
        self.is_taking_achievement_reward = is_taking_achievement_reward;
    }

    /// PDB: `Pc::IsTryingInstantPayment` (GameDaemon 0x5d7180).
    pub fn is_trying_instant_payment(&self) -> bool {
        self.is_trying_instant_payment
    }

    /// PDB: `Pc::IsUsingJumpingCharacter2Ticket` (GameDaemon 0x60a3c0).
    pub fn is_using_jumping_character2_ticket(&self) -> bool {
        self.is_using_jumping_character2_ticket
    }
}

/// The two short and int pairs that `Pc::GetPowerInfoForGameLog` reads.
// LIFT: the Pc members at these offsets have no PDB name in the lift (offsets +0x530 .. +0x640).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PcPowerParts {
    /// The shorts at +0x550 and +0x558.
    pub a: [i16; 2],
    /// The ints at +0x530 and +0x540.
    pub b: [i32; 2],
    /// The shorts at +0x638 and +0x640.
    pub c: [i16; 2],
    /// The shorts at +0x628 and +0x630.
    pub d: [i16; 2],
}

/// PDB: `Pc::GetPowerInfoForGameLog` (GameDaemon 0x606d10).
///
/// The text `"<a+b>/<a+b+c+d>"` for `PcInfoForGameLog::power` (+0x570). Each part is the mean of a pair.
pub fn get_power_info_for_game_log(parts: &PcPowerParts) -> String {
    let mean16 = |p: [i16; 2]| i64::from((i32::from(p[0]) + i32::from(p[1])) / 2);
    let a = mean16(parts.a);
    // PARITY: the C++ adds the two ints as int. The sum wraps.
    let b = i64::from(parts.b[0].wrapping_add(parts.b[1]) / 2);
    let c = mean16(parts.c);
    let d = mean16(parts.d);
    let p1 = a + b;
    format!("{p1}/{}", d + (p1 + c))
}

/// The zone data that the `Pc` zone checks read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PcZoneView {
    /// The zone identity. The C++ compares the zone pointers.
    pub zone_key: u64,
    /// PDB: `Zone::GeoZoneData`. `None` is a null pointer. The inner value is
    /// `GeoZone::zoneData_record->sharable_combatmode`, `None` for a null record.
    pub geo_zone_data: Option<Option<bool>>,
    /// PDB: `Zone::_guildBattleFieldMgr` is not null.
    pub has_guild_battle_field_mgr: bool,
}

/// PDB: `Pc::IsSharableCombatModeZone` (GameDaemon 0x5e6a90).
pub fn is_sharable_combat_mode_zone(zone: Option<&PcZoneView>) -> bool {
    zone.and_then(|z| z.geo_zone_data).flatten().unwrap_or(false)
}

/// PDB: `Pc::checkTeamGuildBattleFieldWithTarget` (GameDaemon 0x604430).
///
/// In a guild battle field zone that the target shares, the pc and the target must have the same guild.
/// In all other cases it gives true.
pub fn check_team_guild_battle_field_with_target(
    zone: Option<&PcZoneView>,
    guild_id: i64,
    target_zone_key: Option<u64>,
    target_guild_id: i64,
) -> bool {
    let Some(zone) = zone else {
        return true;
    };
    if zone.geo_zone_data.is_some()
        && Some(zone.zone_key) == target_zone_key
        && zone.has_guild_battle_field_mgr
    {
        tracing::debug!("[pc], checkTeamGuildBattleFieldWithTarget");
        if guild_id != target_guild_id {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Sink(Vec<GameServerMsg>);

    impl GameClientSink for Sink {
        fn send(&mut self, msg: GameServerMsg) {
            self.0.push(msg);
        }
    }

    const IDS: PcIds = PcIds { id: 7, pc_db_id: 9 };

    #[test]
    fn send_fail_messages_carry_the_fields() {
        let mut s = Sink::default();
        IDS.send_initialize_season_contents_record_fail(&mut s);
        IDS.send_register_craft_fail(&mut s, 11, 4);
        IDS.send_take_craft_fail(&mut s, 12, 5);
        IDS.send_abort_craft_fail(&mut s, 13, 6);
        IDS.send_join_craft_union_fail(&mut s, 2, 7);
        IDS.send_leave_craft_union_fail(&mut s, 3, 8);
        IDS.send_retrieve_guild_ranking_info_fail(&mut s, 9);
        IDS.send_retrieve_ranking_reward_list_fail(&mut s, 10);
        IDS.send_take_ranking_reward_fail(&mut s, 11);
        IDS.send_retrieve_challenge_party_ranking_info_fail(&mut s, 12);
        assert_eq!(
            s.0,
            vec![
                GameServerMsg::InitializeSeasonContentsInfoFail { fail_reason: 2 },
                GameServerMsg::RegisterCraftFail {
                    fail_reason: 4,
                    recipe_id: 11
                },
                GameServerMsg::TakeCraftFail {
                    fail_reason: 5,
                    craft_id: 12
                },
                GameServerMsg::AbortCraftFail {
                    fail_reason: 3,
                    craft_id: 13
                },
                GameServerMsg::JoinCraftUnionFail {
                    fail_reason: 7,
                    union_type: 2
                },
                GameServerMsg::LeaveCraftUnionFail {
                    fail_reason: 8,
                    union_type: 3
                },
                GameServerMsg::RetrieveGuildRankingInfoFail { fail_reason: 9 },
                GameServerMsg::RetrieveRankingRewardListFail { fail_reason: 10 },
                GameServerMsg::TakeRankingRewardFail { fail_reason: 11 },
                GameServerMsg::RetrieveChallengePartyRankingInfoFail { fail_reason: 12 },
            ]
        );
    }

    /// Each `Pc` send goes through both game dialects. The `kr167` dialect has a path only for the commands with
    /// a 167 row (turn back, leave arena lobby, ranking reward list, take ranking reward).
    #[test]
    fn pc_sends_go_through_each_dialect() {
        use proto::client::DialectId;
        use proto::game_client::{GameEncodeError, game_dialect};

        let mut s = Sink::default();
        IDS.send_initialize_season_contents_record_fail(&mut s);
        IDS.send_register_craft_fail(&mut s, 11, 4);
        IDS.send_take_craft_fail(&mut s, 12, 5);
        IDS.send_abort_craft_fail(&mut s, 13, 6);
        IDS.send_join_craft_union_fail(&mut s, 2, 7);
        IDS.send_leave_craft_union_fail(&mut s, 3, 8);
        IDS.send_retrieve_guild_ranking_info_fail(&mut s, 9);
        IDS.send_retrieve_ranking_reward_list_fail(&mut s, 10);
        IDS.send_take_ranking_reward_fail(&mut s, 11);
        IDS.send_retrieve_challenge_party_ranking_info_fail(&mut s, 12);
        PcArena::default().return_to_game_by_enter_fail(&mut s);
        PcMisc::default().available_turn_back(0, 1, &mut s);
        let r = game_dialect(DialectId::R2019);
        let k = game_dialect(DialectId::Kr167);
        let mut k_ok = Vec::new();
        for msg in &s.0 {
            assert_eq!(r.encode(msg, &mut Vec::new()), Ok(()), "{msg:?}");
            match k.encode(msg, &mut Vec::new()) {
                Ok(()) => k_ok.push(msg.clone()),
                Err(e) => assert_eq!(e, GameEncodeError::NoPath(msg.kind()), "{msg:?}"),
            }
        }
        assert_eq!(
            k_ok,
            [
                GameServerMsg::RetrieveRankingRewardListFail { fail_reason: 10 },
                GameServerMsg::TakeRankingRewardFail { fail_reason: 11 },
                GameServerMsg::LeaveArenaLobbyOk { value: 3 },
                GameServerMsg::TurnBackFromPortalFail { fail_reason: 1186 },
            ]
        );
    }

    #[test]
    fn begin_arena_lobby_reservation_only_in_world() {
        let mut a = PcArena {
            arena_session: ArenaSession::InWorld,
            arena_lobby_enter_param: ArenaLobbyEnterParam {
                room_id: 5,
                pc_arena_lobby_id: 6,
                portal_key: 0,
                attraction: 0,
            },
            ..PcArena::default()
        };
        assert!(a.begin_arena_lobby_reservation(77, 3));
        assert_eq!(a.arena_session, ArenaSession::MoveToArenaLobby);
        assert_eq!(
            a.arena_lobby_enter_param,
            ArenaLobbyEnterParam {
                room_id: 0,
                pc_arena_lobby_id: 0,
                portal_key: 77,
                attraction: 3
            }
        );
        assert_eq!(a.get_arena_attraction(), 3);
        let before = a;
        assert!(!a.begin_arena_lobby_reservation(1, 1));
        assert_eq!(a, before);
    }

    #[test]
    fn rollback_arena_lobby_reservation_only_from_move() {
        let mut a = PcArena {
            arena_session: ArenaSession::MoveToArenaLobby,
            ..PcArena::default()
        };
        a.rollback_arena_lobby_reservation();
        assert_eq!(a.get_arena_session_state(), ArenaSession::InWorld);
        let mut b = PcArena {
            arena_session: ArenaSession::InArena,
            ..PcArena::default()
        };
        b.rollback_arena_lobby_reservation();
        assert_eq!(b.get_arena_session_state(), ArenaSession::InArena);
    }

    #[test]
    fn leave_arena_lobby_ok_only_in_lobby() {
        let mut a = PcArena {
            arena_session: ArenaSession::InArenaLobby,
            arena_lobby_enter_param: ArenaLobbyEnterParam {
                room_id: 5,
                pc_arena_lobby_id: 6,
                portal_key: 7,
                attraction: 8,
            },
            arena_game_game_mode: 2,
            ..PcArena::default()
        };
        assert!(a.leave_arena_lobby_ok());
        assert_eq!(a.arena_session, ArenaSession::ReturnToGame);
        assert_eq!(
            a.arena_lobby_enter_param,
            ArenaLobbyEnterParam {
                room_id: 0,
                pc_arena_lobby_id: 6,
                portal_key: 0,
                attraction: 8
            }
        );
        assert_eq!(a.get_game_game_mode(), 0);
        assert!(!a.leave_arena_lobby_ok());
    }

    #[test]
    fn return_to_game_by_enter_fail_clears_and_sends() {
        let mut a = PcArena {
            arena_session: ArenaSession::InArena,
            arena_lobby_enter_param: ArenaLobbyEnterParam {
                room_id: 5,
                pc_arena_lobby_id: 6,
                portal_key: 7,
                attraction: 8,
            },
            reserve_arena_param: ReserveArenaParam {
                arena_id: 4,
                ticket_id: 9,
                ..ReserveArenaParam::default()
            },
            arena_game_game_mode: 2,
            ..PcArena::default()
        };
        let mut s = Sink::default();
        a.return_to_game_by_enter_fail(&mut s);
        assert_eq!(a.arena_session, ArenaSession::ReturnToGame);
        assert_eq!(a.arena_lobby_enter_param, ArenaLobbyEnterParam::default());
        assert_eq!(a.reserve_arena_param, ReserveArenaParam::default());
        assert_eq!(a.arena_game_game_mode, 2);
        assert_eq!(s.0, vec![GameServerMsg::LeaveArenaLobbyOk { value: 3 }]);
    }

    #[test]
    fn returning_to_arena_lobby_sets_once_and_rolls_back() {
        let mut a = PcArena::default();
        assert!(a.returning_to_arena_lobby());
        assert!(!a.returning_to_arena_lobby());
        a.rollback_return_to_arena_lobby();
        assert!(a.returning_to_arena_lobby());
    }

    #[test]
    fn game_game_mode_round_trip() {
        let mut a = PcArena::default();
        a.set_game_game_mode(-3);
        assert_eq!(a.get_game_game_mode(), -3);
    }

    #[test]
    fn deactivate_skill_score_keeps_positive_combo_as_max() {
        let mut s = PcSkillScore {
            activated_skill_score: true,
            bonus_skill_score_rate: 1,
            skill_score_use_heart_count: 2,
            skill_score_use_item_point: 3,
            skill_score_boss_npc_kill_count: 4,
            skill_score_start_time: 5,
            base_skill_score: 6,
            skill_score_rate: 7,
            skill_score_combo_count: 8,
            skill_score_max_combo_count: 99,
            skill_score_kill_count: 10,
            last_skill_score_limit_time: 11,
        };
        s.deactivate_skill_score();
        assert_eq!(
            s,
            PcSkillScore {
                skill_score_max_combo_count: 8,
                ..PcSkillScore::default()
            }
        );
        let mut z = PcSkillScore {
            skill_score_combo_count: 0,
            skill_score_max_combo_count: 5,
            ..PcSkillScore::default()
        };
        z.deactivate_skill_score();
        assert_eq!(z, PcSkillScore::default());
    }

    #[test]
    fn calculate_style_score_bonus_branches() {
        let rule = StyleScoreRule {
            style_score_exp_step1: 10,
            style_score_exp_step2: 20,
            style_score_exp_bonus1: 100,
            style_score_exp_bonus2: 200,
        };
        assert_eq!(calculate_style_score_bonus(0, &rule, 1000), 0);
        assert_eq!(calculate_style_score_bonus(-1, &rule, 1000), 0);
        assert_eq!(calculate_style_score_bonus(5, &rule, 1000), 0);
        assert_eq!(calculate_style_score_bonus(10, &rule, 1000), 100);
        assert_eq!(calculate_style_score_bonus(25, &rule, 1000), 200);
        let zero = StyleScoreRule {
            style_score_exp_bonus2: 0,
            ..rule
        };
        assert_eq!(calculate_style_score_bonus(25, &zero, 1000), 0);
    }

    #[test]
    fn is_in_arena_or_arena_lobby_sessions() {
        let mut a = PcArena::default();
        for (session, expect) in [
            (ArenaSession::None, false),
            (ArenaSession::InWorld, false),
            (ArenaSession::MoveToArenaLobby, true),
            (ArenaSession::InArenaLobby, true),
            (ArenaSession::ReturnToGame, false),
            (ArenaSession::MoveToArena, true),
            (ArenaSession::InArena, true),
        ] {
            a.arena_session = session;
            assert_eq!(a.is_in_arena_or_arena_lobby(), expect, "{session:?}");
        }
    }

    #[test]
    fn is_joined_craft_union_branches() {
        let mut c = PcCraft::default();
        c.craft_union[1].union_type = 3;
        assert!(!c.is_joined_craft_union(3), "count 0");
        c.craft_union_count = 1;
        assert!(c.is_joined_craft_union(3));
        assert!(!c.is_joined_craft_union(4));
        assert!(c.is_joined_craft_union(0), "BUG: type 0 matches the empty slot 0");
    }

    #[test]
    fn get_craft_union_exp_branches() {
        let mut c = PcCraft::default();
        c.craft_union[1] = CraftUnion {
            union_type: 3,
            union_exp: 70,
        };
        assert_eq!(c.get_craft_union_exp(3), 70);
        assert_eq!(c.get_craft_union_exp(0), -1, "empty slots are skipped");
        assert_eq!(c.get_craft_union_exp(5), -1);
    }

    #[test]
    fn is_registered_craft_recipe_branches() {
        let c = PcCraft {
            craft_list: vec![
                None,
                Some(CraftInfo {
                    recipe_id: 10,
                    group_alias: 20,
                    ..CraftInfo::default()
                }),
            ],
            ..PcCraft::default()
        };
        assert!(c.is_registered_craft_recipe(10, 0), "recipe id");
        assert!(c.is_registered_craft_recipe(0, 20), "group alias");
        assert!(!c.is_registered_craft_recipe(11, 21));
    }

    #[test]
    fn enable_to_retrieve_my_ranking_branches() {
        let mut r = PcRanking::default();
        r.ranking_retrieve_time[3] = 1000;
        assert!(!r.enable_to_retrieve_my_ranking(0, 5000, 60), "type 0");
        assert!(!r.enable_to_retrieve_my_ranking(16, 5000, 60), "type 16");
        assert!(r.enable_to_retrieve_my_ranking(3, 1061, 60));
        assert!(
            !r.enable_to_retrieve_my_ranking(3, 1060, 60),
            "interval not passed"
        );
    }

    #[test]
    fn has_craft_skips_null_entries() {
        let c = PcCraft {
            craft_list: vec![
                None,
                Some(CraftInfo {
                    union_type: 4,
                    ..CraftInfo::default()
                }),
            ],
            ..PcCraft::default()
        };
        assert!(c.has_craft(4));
        assert!(!c.has_craft(5));
        assert!(!PcCraft::default().has_craft(0));
    }

    #[test]
    fn fetch_craft_union_list_writes_valid_unions() {
        let c = PcCraft {
            craft_union: [
                CraftUnion {
                    union_type: 0,
                    union_exp: 1,
                },
                CraftUnion {
                    union_type: 14,
                    union_exp: 300,
                },
            ],
            ..PcCraft::default()
        };
        let mut p = FragmentPacket::new(1);
        c.fetch_craft_union_list(&mut p).unwrap();
        let frame = p.frames().unwrap().next().unwrap().to_vec();
        // [cmd 2][marker 4][count 2][type 1][exp 2]
        assert_eq!(&frame[6..], &[1, 0, 14, 44, 1]);
        let e = PcCraft {
            craft_union: [
                CraftUnion {
                    union_type: 15,
                    union_exp: 1,
                },
                CraftUnion {
                    union_type: -1,
                    union_exp: 1,
                },
            ],
            ..PcCraft::default()
        };
        let mut q = FragmentPacket::new(1);
        e.fetch_craft_union_list(&mut q).unwrap();
        let frame = q.frames().unwrap().next().unwrap().to_vec();
        assert_eq!(&frame[6..], &[0, 0]);
    }

    #[test]
    fn is_activated_grade_needs_activation_and_key() {
        let list = [
            GradeInfo {
                game_grade_key: 3,
                activation: 0,
            },
            GradeInfo {
                game_grade_key: 4,
                activation: 1,
            },
        ];
        assert!(is_activated_grade(&list, 4));
        assert!(!is_activated_grade(&list, 3));
        assert!(!is_activated_grade(&[], 4));
    }

    #[test]
    fn get_reward_contribution_finds_npc_and_time() {
        let list = [
            PcContribution {
                npc_id: 1,
                combat_start_time: 2,
                contribution_type: 0,
                damage: [5, 6],
            },
            PcContribution {
                npc_id: 1,
                combat_start_time: 3,
                contribution_type: 0,
                damage: [7, 8],
            },
        ];
        assert_eq!(get_reward_contribution(&list, 1, 3), 8);
        assert_eq!(get_reward_contribution(&list, 1, 4), 0);
        assert_eq!(get_reward_contribution(&[], 1, 2), 0);
    }

    #[test]
    fn misc_clear_and_count() {
        let mut m = PcMisc {
            attraction_reward: Some(Box::default()),
            transform_item_retry_recipe_id: 1,
            transform_item_retry_main_ingredient_db_id: 2,
            targeted_count_by_npc: i16::MAX,
            ..PcMisc::default()
        };
        m.clear_attraction_reward();
        m.clear_transform_item_retry(7);
        m.set_combat_mode_by_targeted();
        assert_eq!(m.attraction_reward, None);
        assert_eq!(m.transform_item_retry_recipe_id, 0);
        assert_eq!(m.transform_item_retry_main_ingredient_db_id, 0);
        assert_eq!(m.targeted_count_by_npc, i16::MIN);
    }

    #[test]
    fn available_turn_back_branches() {
        let mut s = Sink::default();
        let none = PcMisc::default();
        assert!(!none.available_turn_back(100, 1, &mut s));
        let late = PcMisc {
            enter_portal_fail_stamp: 100,
            ..PcMisc::default()
        };
        assert!(!late.available_turn_back(30_101, 1, &mut s));
        assert!(late.available_turn_back(30_100, 1, &mut s));
        assert_eq!(
            s.0,
            vec![
                GameServerMsg::TurnBackFromPortalFail { fail_reason: 1186 },
                GameServerMsg::TurnBackFromPortalFail { fail_reason: 1185 },
            ]
        );
    }

    #[test]
    fn get_active_summoned_checks_state() {
        let mut m = PcMisc::default();
        assert!(m.get_active_summoned().is_none());
        for (state, active) in [(0, false), (1, true), (2, true), (3, false)] {
            m.summoned = Some(Summoned {
                summoned_state: state,
                ..Summoned::default()
            });
            assert_eq!(m.get_active_summoned().is_some(), active, "state {state}");
        }
    }

    #[test]
    fn is_account_exp_charged_branches() {
        // Next charge in the future.
        let mut m = PcMisc {
            account_exp_next_charge_time: 1000,
            ..PcMisc::default()
        };
        assert!(m.is_account_exp_charged(999, true, 6, LocalTm::default()));
        assert_eq!(m.account_exp_next_charge_time, 1000);
        // 08:30:15 local, reset at 06:00: last reset is 2h30m15s before now.
        let now = 100_000;
        let local = LocalTm {
            hour: 8,
            min: 30,
            sec: 15,
        };
        let last = now - (2 * 3600 + 30 * 60 + 15);
        let mut a = PcMisc {
            account_exp_last_update_time: last,
            ..PcMisc::default()
        };
        assert!(a.is_account_exp_charged(now, true, 6, local));
        assert_eq!(a.account_exp_next_charge_time, last + 86_400);
        let mut b = PcMisc {
            account_exp_last_update_time: last - 1,
            ..PcMisc::default()
        };
        assert!(!b.is_account_exp_charged(now, false, 6, local));
        assert_eq!(b.account_exp_next_charge_time, 0);
        // 04:00:00 local, reset at 06:00: the last reset was yesterday (22 h ago).
        let early = LocalTm {
            hour: 4,
            min: 0,
            sec: 0,
        };
        let mut c = PcMisc {
            account_exp_last_update_time: now - 22 * 3600,
            ..PcMisc::default()
        };
        assert!(c.is_account_exp_charged(now, false, 6, early));
    }

    #[test]
    fn lock_flags_round_trip() {
        let mut f = PcLockFlags {
            is_trying_instant_payment: true,
            is_using_jumping_character2_ticket: true,
            ..PcLockFlags::default()
        };
        assert!(!f.is_taking_achievement_reward());
        f.set_taking_achievement_reward(true);
        assert!(f.is_taking_achievement_reward());
        assert!(f.is_trying_instant_payment());
        assert!(f.is_using_jumping_character2_ticket());
    }

    #[test]
    fn power_info_text() {
        let p = PcPowerParts {
            a: [10, 20],
            b: [100, 300],
            c: [4, 6],
            d: [1, 2],
        };
        // a=15, b=200, c=5, d=1: p1=215, total=221.
        assert_eq!(get_power_info_for_game_log(&p), "215/221");
    }

    #[test]
    fn sharable_combat_mode_zone_branches() {
        assert!(!is_sharable_combat_mode_zone(None));
        let mut z = PcZoneView::default();
        assert!(!is_sharable_combat_mode_zone(Some(&z)));
        z.geo_zone_data = Some(None);
        assert!(!is_sharable_combat_mode_zone(Some(&z)));
        z.geo_zone_data = Some(Some(true));
        assert!(is_sharable_combat_mode_zone(Some(&z)));
    }

    #[test]
    fn team_guild_battle_field_branches() {
        let z = PcZoneView {
            zone_key: 1,
            geo_zone_data: Some(None),
            has_guild_battle_field_mgr: true,
        };
        assert!(check_team_guild_battle_field_with_target(None, 1, Some(1), 2));
        assert!(!check_team_guild_battle_field_with_target(
            Some(&z),
            1,
            Some(1),
            2
        ));
        assert!(check_team_guild_battle_field_with_target(Some(&z), 1, Some(1), 1));
        assert!(check_team_guild_battle_field_with_target(Some(&z), 1, Some(2), 2));
        let no_mgr = PcZoneView {
            has_guild_battle_field_mgr: false,
            ..z
        };
        assert!(check_team_guild_battle_field_with_target(
            Some(&no_mgr),
            1,
            Some(1),
            2
        ));
        let no_geo = PcZoneView {
            geo_zone_data: None,
            ..z
        };
        assert!(check_team_guild_battle_field_with_target(
            Some(&no_geo),
            1,
            Some(1),
            2
        ));
    }
}
