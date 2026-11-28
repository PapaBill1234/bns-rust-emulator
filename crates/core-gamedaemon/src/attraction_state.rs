//! `AttractionState.cpp` and `AttractionState.h` (lift files `attractionstate_cpp.cpp` and
//! `attractionstate_h.cpp`): the attraction states of a zone (boss challenge, tendency field, duel and party
//! battle field).
//!
//! LIFT: R15 asks for one module for each C++ file. The two lift files hold the same classes, thus they share
//! this module.
//!
//! LIFT: a game object (`Pc`, `Creature`, `ControlledCreature`, `Env`, `FieldItem`) goes in as its
//! `GameObject::Id` (a shard handle). The high 16 bits of the id are the object type (1 is a pc). A null
//! pointer is `None`.

use crate::env_obj::ZoneEnv2Record;

/// LIFT: the object type of a pc in the high 16 bits of `GameObject::Id`. The C++ inlines `HIWORD(Id) == 1`.
const OBJECT_TYPE_PC: u64 = 1;

/// LIFT: the inline `HIWORD(GameObject::Id) == 1` test of the lift (no PDB name).
fn is_pc(object_id: u64) -> bool {
    object_id >> 48 == OBJECT_TYPE_PC
}

/// LIFT: the low 16 bits of a value, as a `static_cast<short>` gives them.
// PARITY: the C++ cuts the value to 16 bits.
fn low_i16(v: i64) -> i16 {
    let b = v.to_le_bytes();
    i16::from_le_bytes([b[0], b[1]])
}

/// PDB: `GameType`. The lift enum has no enumerators yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct GameType(pub i32);

impl GameType {
    /// PDB: `GAMETYPE_INVALID` (0). The name is from the lift comment.
    pub const INVALID: Self = Self(0);
}

/// PDB: `AttractionState`. The base class.
///
/// LIFT: the ported function uses no field. The fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttractionState;

/// LIFT: the error that `AttractionState::CanChangeChannel` writes for channel 0.
// ❓ The lift has no PDB enum name for the error code 1189.
pub const CAN_CHANGE_CHANNEL_ERROR: i16 = 1189;

impl AttractionState {
    /// PDB: `AttractionState::CanChangeChannel` (GameDaemon 0x35ea0).
    ///
    /// Channel 0 writes the error 1189 and gives false. Any other channel gives true and writes nothing.
    pub fn can_change_channel(&self, channel: i16, error: &mut i16) -> bool {
        if channel == 0 {
            *error = CAN_CHANGE_CHANNEL_ERROR;
            return false;
        }
        true
    }
}

/// PDB: `BossChallengeAttractionState`.
///
/// LIFT: only the fields that the ported functions use. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BossChallengeAttractionState {
    /// PDB: `BossChallengeAttractionState::_requireScore` (+0xC).
    pub require_score: i16,
    /// PDB: `BossChallengeAttractionState::_isInfiniteHyperEnergyZone` (+0x10).
    pub is_infinite_hyper_energy_zone: bool,
    /// PDB: `BossChallengeAttractionState::_currentBossNpc` (+0x18).
    pub current_boss_npc: i64,
    /// PDB: `BossChallengeAttractionState::_currentScore` (+0x36).
    pub current_score: i16,
}

impl BossChallengeAttractionState {
    /// PDB: `BossChallengeAttractionState::GetTypeName` (GameDaemon 0x35ec0).
    pub fn get_type_name(&self) -> &'static str {
        "BossChallenge"
    }

    /// PDB: `BossChallengeAttractionState::AvailableNextStep` (GameDaemon 0x4d840).
    ///
    /// - Step 0 gives true.
    /// - Step 1 adds `value` (cut to a `short`) to the score. It inlines
    ///   `BossChallengeAttractionState::accumulateScore`. The score stops at the required score, and a value of
    ///   0 or less adds nothing. It gives true when the score is at the required score.
    /// - Step 2 gives true when `value` is the current boss npc.
    /// - Any other step gives false.
    pub fn available_next_step(&mut self, step: i32, value: i64) -> bool {
        match step {
            0 => true,
            1 => {
                let mut score = low_i16(value);
                if i32::from(self.current_score) + i32::from(score) > i32::from(self.require_score) {
                    score = low_i16(i64::from(self.require_score) - i64::from(self.current_score));
                }
                if score > 0 {
                    self.current_score = low_i16(i64::from(self.current_score) + i64::from(score));
                }
                self.current_score >= self.require_score
            }
            2 => value == self.current_boss_npc,
            _ => false,
        }
    }

    /// PDB: `BossChallengeAttractionState::EnableInfiniteHyperEnergy` (GameDaemon 0x4dbd0).
    pub fn enable_infinite_hyper_energy(&self) -> bool {
        self.is_infinite_hyper_energy_zone
    }
}

/// LIFT: the number of entries of `TendencyFieldAttractionState::_tendencyScore` (PDB `int [4]`).
pub const TENDENCY_SCORE_COUNT: usize = 4;

/// LIFT: by-value copy of the `Data::TendencyFieldRecord` fields that the ported code reads. The C++ keeps a
/// `Data::TendencyFieldRecordPtr` and reads it with no null check. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TendencyFieldRecord {
    /// PDB: `Data::TendencyFieldRecord::enable_infinite_hyper_energy` (+0x200).
    pub enable_infinite_hyper_energy: bool,
    /// PDB: `Data::TendencyFieldRecord::disable_move_to_arena` (+0x201).
    pub disable_move_to_arena: bool,
    /// PDB: `Data::TendencyFieldRecord::disable_move_to_skill_training_room` (+0x202).
    pub disable_move_to_skill_training_room: bool,
    /// PDB: `Data::TendencyFieldRecord::enable_change_faction_costume` (+0x203).
    pub enable_change_faction_costume: bool,
    /// PDB: `Data::TendencyFieldRecord::enable_set_guild_meeting_place` (+0x204).
    pub enable_set_guild_meeting_place: bool,
    /// PDB: `Data::TendencyFieldRecord::enable_warp_to_guild_member` (+0x205).
    pub enable_warp_to_guild_member: bool,
}

/// PDB: `TendencyFieldTargetType`. The value that the ported code uses.
pub mod tendency_field_target_type {
    /// PDB: `TENDENCYFIELDTARGETTYPE_UNKNOWN`. The name is from the lift comment.
    pub const UNKNOWN: i32 = 0;
}

/// PDB: `TendencyFieldAttractionState`.
///
/// LIFT: only the fields that the ported functions use. The other fields come with later cards. The C++
/// guards `_tendencyScore` with the SRW lock `_tendencyScoreLock`. One shard owns the state, thus the port has
/// no lock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TendencyFieldAttractionState {
    /// PDB: `TendencyFieldAttractionState::_tendencyScore` (+0x10).
    pub tendency_score: [i32; TENDENCY_SCORE_COUNT],
    /// PDB: `TendencyFieldAttractionState::_tendencyFieldRecord` (+0x50).
    pub tendency_field_record: TendencyFieldRecord,
    /// PDB: `TendencyFieldAttractionState::_targetType` (+0x218, `TendencyFieldTargetType`).
    pub target_type: i32,
    /// PDB: `TendencyFieldAttractionState::_gameType` (+0x220).
    pub game_type: GameType,
}

impl TendencyFieldAttractionState {
    /// PDB: `TendencyFieldAttractionState::GetTypeName` (GameDaemon 0x35ed0).
    pub fn get_type_name(&self) -> &'static str {
        "TendencyField"
    }

    /// PDB: `TendencyFieldAttractionState::GetGameType` (GameDaemon 0x35ee0).
    pub fn get_game_type(&self) -> GameType {
        self.game_type
    }

    /// PDB: `TendencyFieldAttractionState::DrainTendencyScores` (GameDaemon 0x4dd80).
    ///
    /// It copies the 4 scores to `scores` and sets them to 0. It gives true when a score is more than 0.
    pub fn drain_tendency_scores(&mut self, scores: &mut [i32; TENDENCY_SCORE_COUNT]) -> bool {
        let mut drained = false;
        for (out, score) in scores.iter_mut().zip(self.tendency_score.iter_mut()) {
            *out = *score;
            drained |= *score > 0;
            *score = 0;
        }
        drained
    }

    /// PDB: `TendencyFieldAttractionState::EnableInfiniteHyperEnergy` (GameDaemon 0x50120).
    ///
    /// The unknown target type gives false. Else it gives the record flag.
    pub fn enable_infinite_hyper_energy(&self) -> bool {
        if self.target_type == tendency_field_target_type::UNKNOWN {
            return false;
        }
        self.tendency_field_record.enable_infinite_hyper_energy
    }

    /// PDB: `TendencyFieldAttractionState::DisableMoveToArena` (GameDaemon 0x501f0).
    pub fn disable_move_to_arena(&self) -> bool {
        self.tendency_field_record.disable_move_to_arena
    }

    /// PDB: `TendencyFieldAttractionState::DisableMoveToSkillTrainingRoom` (GameDaemon 0x50200).
    pub fn disable_move_to_skill_training_room(&self) -> bool {
        self.tendency_field_record.disable_move_to_skill_training_room
    }

    /// PDB: `TendencyFieldAttractionState::EnableChangeFactionCostume` (GameDaemon 0x50210).
    pub fn enable_change_faction_costume(&self) -> bool {
        self.tendency_field_record.enable_change_faction_costume
    }

    /// PDB: `TendencyFieldAttractionState::EnableSetGuildMeetingPlace` (GameDaemon 0x50220).
    pub fn enable_set_guild_meeting_place(&self) -> bool {
        self.tendency_field_record.enable_set_guild_meeting_place
    }

    /// PDB: `TendencyFieldAttractionState::EnableWarpToGuildMember` (GameDaemon 0x50230).
    pub fn enable_warp_to_guild_member(&self) -> bool {
        self.tendency_field_record.enable_warp_to_guild_member
    }
}

/// PDB: `DuelGameState`. The value that the ported code uses.
pub mod duel_game_state {
    /// PDB: `DUELGAMESTATE_FINISHED`. The name is from the lift comment.
    pub const FINISHED: i32 = 3;
}

/// PDB: `DuelManager`. The seam for the slots and the fields that `DuelAttractionState` uses.
// ❓ The called bodies are not lifted: `DuelManager::GetGameType` is a pure slot (slot 1, derived bodies),
// `DuelManager::OnEventTimer` (slot 7) is a stub at 0x1d36d0, and `DuelRule::CanResurrect` (slot 4) is a stub
// at 0xbae10.
pub trait DuelManager {
    /// PDB: `DuelManager::GetGameType` (slot 1).
    fn get_game_type(&self) -> GameType;
    /// PDB: `DuelManager::OnEventTimer` (slot 7).
    fn on_event_timer(&mut self);
    /// PDB: `DuelRule::CanResurrect` (slot 4) of `DuelManager::_rule`. `pc` is the pc id.
    fn rule_can_resurrect(&self, pc: u64) -> bool;
    /// PDB: `DuelManager::_gameState` (+0x40, `DuelGameState`).
    fn game_state(&self) -> i32;
}

/// PDB: `DuelAttractionState`.
///
/// LIFT: only the field that the ported functions use. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelAttractionState<M> {
    /// PDB: `DuelAttractionState::_duelMgr` (+8). `None` is a null pointer.
    pub duel_mgr: Option<M>,
}

impl<M: DuelManager> DuelAttractionState<M> {
    /// PDB: `DuelAttractionState::GetTypeName` (GameDaemon 0x35ef0).
    pub fn get_type_name(&self) -> &'static str {
        "Duel"
    }

    /// PDB: `DuelAttractionState::GetGameType` (GameDaemon 0x50a70). A null manager gives `GAMETYPE_INVALID`.
    pub fn get_game_type(&self) -> GameType {
        match &self.duel_mgr {
            Some(mgr) => mgr.get_game_type(),
            None => GameType::INVALID,
        }
    }

    /// PDB: `DuelAttractionState::OnZoneAttractionEventTimer` (GameDaemon 0x50dd0).
    ///
    /// It calls `DuelManager::OnEventTimer`. The C++ ignores the zone.
    /// LIFT: the C++ has no null check. A null manager does nothing (R3).
    pub fn on_zone_attraction_event_timer(&mut self) {
        if let Some(mgr) = &mut self.duel_mgr {
            mgr.on_event_timer();
        }
    }

    /// PDB: `DuelAttractionState::CanResurrect` (GameDaemon 0x50de0).
    ///
    /// A null creature or a creature that is not a pc gives false. Else the duel rule decides. It inlines
    /// `DuelManager::CanResurrect`.
    /// LIFT: the C++ has no null check of the manager. A null manager gives false (R3).
    pub fn can_resurrect(&self, creature: Option<u64>) -> bool {
        let Some(id) = creature else {
            return false;
        };
        if !is_pc(id) {
            return false;
        }
        self.duel_mgr
            .as_ref()
            .is_some_and(|mgr| mgr.rule_can_resurrect(id))
    }

    /// PDB: `DuelAttractionState::CanTakeAchievementReward` (GameDaemon 0x50e10).
    ///
    /// It gives true when the duel is not finished.
    /// LIFT: the C++ has no null check. A null manager gives false (R3).
    pub fn can_take_achievement_reward(&self) -> bool {
        self.duel_mgr
            .as_ref()
            .is_some_and(|mgr| mgr.game_state() != duel_game_state::FINISHED)
    }
}

/// LIFT: by-value copy of the `Data::PartyBattleFieldZoneRecord` field that the ported code reads. The other
/// fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartyBattleFieldZoneRecord {
    /// PDB: `Data::PartyBattleFieldZoneRecord::enable_infinite_hyper_energy` (+0x104).
    pub enable_infinite_hyper_energy: bool,
}

/// PDB: `ArenaLobbyRoomInfo`.
///
/// LIFT: only the field that the ported code reads. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArenaLobbyRoomInfo {
    /// PDB: `ArenaLobbyRoomInfo::_detailRule` (+0x28, `Data::ArenaMatchingRuleDetailType`).
    pub detail_rule: i32,
}

/// PDB: `PartyBattleManager`. The seam for the slots and the fields that `PartyBattleFieldAttractionState`
/// uses. A game object is its id (see the module doc).
// ❓ The called bodies are not lifted: `PartyBattleManager::Leave` (0x1839d0), `CanResurrect` (0x184370),
// `CanTakeAchievementReward` (0x1843d0), `DisposeFieldItem` (0x1844f0) and `OnDamaged` (0x184510) are stubs.
// The slots 16 to 18 and 21 to 23 have no body in the lift.
pub trait PartyBattleManager {
    /// PDB: `PartyBattleManager::Leave` (slot 5).
    fn leave(&mut self, pc: u64) -> bool;
    /// PDB: `PartyBattleManager::CanResurrect` (slot 13).
    fn can_resurrect(&mut self, pc: u64) -> bool;
    /// PDB: `PartyBattleManager::CanTakeAchievementReward` (slot 14).
    fn can_take_achievement_reward(&mut self) -> bool;
    /// PDB: `PartyBattleManager::CheckToManipulateEnv` (slot 16).
    fn check_to_manipulate_env(&mut self, pc: u64, env: u64, env_data: &ZoneEnv2Record) -> bool;
    /// PDB: `PartyBattleManager::TryToManipulateEnv` (slot 17).
    fn try_to_manipulate_env(&mut self, pc: u64, env: u64, env_data: &mut ZoneEnv2Record) -> bool;
    /// PDB: `PartyBattleManager::OnEnterFootSwitch` (slot 18).
    fn on_enter_foot_switch(&mut self, creature: u64, env: u64, env_data: &ZoneEnv2Record);
    /// PDB: `PartyBattleManager::DisposeFieldItem` (slot 19).
    fn dispose_field_item(&mut self, pc: u64, field_item: u64);
    /// PDB: `PartyBattleManager::OnDamaged` (slot 20).
    fn on_damaged(&mut self, attacker_id: u64, victim: u64, damage: i64);
    /// PDB: `PartyBattleManager::OnDead` (slot 21).
    fn on_dead(&mut self, attacker_id: u64, pc: u64);
    /// PDB: `PartyBattleManager::OnEnvManipulated` (slot 22).
    fn on_env_manipulated(&mut self, pc: u64, env: u64, env_data: &ZoneEnv2Record, pre_state: i8, state: i8);
    /// PDB: `PartyBattleManager::OnCanceledEnvManipulation` (slot 23).
    fn on_canceled_env_manipulation(
        &mut self,
        env: u64,
        env_data: &mut ZoneEnv2Record,
        pre_state: i8,
        state: i8,
    );
    /// PDB: `PartyBattleManager::_data` (+8). The record of the zone.
    fn data(&self) -> &PartyBattleFieldZoneRecord;
    /// PDB: `PartyBattleManager::_roomInfo` (+0x50).
    fn room_info(&self) -> &ArenaLobbyRoomInfo;
}

/// PDB: `PartyBattleFieldAttractionState`.
///
/// LIFT: only the field that the ported functions use. The other fields come with later cards. The C++ never
/// checks the manager for null, thus the port keeps it by value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartyBattleFieldAttractionState<M> {
    /// PDB: `PartyBattleFieldAttractionState::_partyBattleMgr` (+8).
    pub party_battle_mgr: M,
}

impl<M: PartyBattleManager> PartyBattleFieldAttractionState<M> {
    /// PDB: `PartyBattleFieldAttractionState::GetTypeName` (GameDaemon 0x35f00).
    pub fn get_type_name(&self) -> &'static str {
        "PartyBattleField"
    }

    /// PDB: `PartyBattleFieldAttractionState::CanResurrect` (GameDaemon 0x51260).
    ///
    /// A null creature or a creature that is not a pc gives false. Else the manager decides.
    // ❓ The lift casts the const creature to a non-const `Pc *` for `PartyBattleManager::CanResurrect`. The
    // cast is an assumption of the lift.
    pub fn can_resurrect(&mut self, creature: Option<u64>) -> bool {
        let Some(id) = creature else {
            return false;
        };
        is_pc(id) && self.party_battle_mgr.can_resurrect(id)
    }

    /// PDB: `PartyBattleFieldAttractionState::CanTakeAchievementReward` (GameDaemon 0x51280).
    pub fn can_take_achievement_reward(&mut self) -> bool {
        self.party_battle_mgr.can_take_achievement_reward()
    }

    /// PDB: `PartyBattleFieldAttractionState::CanProgressQuest` (GameDaemon 0x51290).
    ///
    /// The detail rules 3 to 5 give false. Any other rule gives true. The C++ ignores the quest argument. It
    /// tests `(unsigned)(detailRule - 3) > 2`.
    // ❓ The lift does not resolve the `Data::ArenaMatchingRuleDetailType` names of the values 3 to 5.
    pub fn can_progress_quest(&self, _arg: u64) -> bool {
        !(3..=5).contains(&self.party_battle_mgr.room_info().detail_rule)
    }

    /// PDB: `PartyBattleFieldAttractionState::OnDead` (GameDaemon 0x512b0).
    ///
    /// A victim that is a pc goes to `PartyBattleManager::OnDead`. A null victim or a victim that is not a pc
    /// does nothing. The C++ ignores the zone.
    pub fn on_dead(&mut self, attacker_id: u64, victim: Option<u64>) {
        if let Some(id) = victim.filter(|id| is_pc(*id)) {
            self.party_battle_mgr.on_dead(attacker_id, id);
        }
    }

    /// PDB: `PartyBattleFieldAttractionState::OnDamagedEvent` (GameDaemon 0x512e0).
    ///
    /// When the attacker and the victim are not null, it calls `PartyBattleManager::OnDamaged` with the
    /// attacker id. The C++ ignores the zone.
    pub fn on_damaged_event(&mut self, attacker: Option<u64>, victim: Option<u64>, damage: i64) {
        if let (Some(victim), Some(attacker)) = (victim, attacker) {
            self.party_battle_mgr.on_damaged(attacker, victim, damage);
        }
    }

    /// PDB: `PartyBattleFieldAttractionState::OnEnvManipulated` (GameDaemon 0x51320). A plain forward.
    pub fn on_env_manipulated(
        &mut self,
        pc: u64,
        env: u64,
        env_data: &ZoneEnv2Record,
        pre_state: i8,
        state: i8,
    ) {
        self.party_battle_mgr
            .on_env_manipulated(pc, env, env_data, pre_state, state);
    }

    /// PDB: `PartyBattleFieldAttractionState::OnCanceledEnvManipulation` (GameDaemon 0x51350). A plain forward.
    pub fn on_canceled_env_manipulation(
        &mut self,
        env: u64,
        env_data: &mut ZoneEnv2Record,
        pre_state: i8,
        state: i8,
    ) {
        self.party_battle_mgr
            .on_canceled_env_manipulation(env, env_data, pre_state, state);
    }

    /// PDB: `PartyBattleFieldAttractionState::DisposeFieldItem` (GameDaemon 0x51380). It forwards, then gives
    /// true.
    pub fn dispose_field_item(&mut self, pc: u64, field_item: u64) -> bool {
        self.party_battle_mgr.dispose_field_item(pc, field_item);
        true
    }

    /// PDB: `PartyBattleFieldAttractionState::Leave` (GameDaemon 0x513f0). A plain forward.
    pub fn leave(&mut self, pc: u64) -> bool {
        self.party_battle_mgr.leave(pc)
    }

    /// PDB: `PartyBattleFieldAttractionState::EnableInfiniteHyperEnergy` (GameDaemon 0x51400).
    pub fn enable_infinite_hyper_energy(&self) -> bool {
        self.party_battle_mgr.data().enable_infinite_hyper_energy
    }

    /// PDB: `PartyBattleFieldAttractionState::CheckToManipulateEnv` (GameDaemon 0x51410). A plain forward.
    pub fn check_to_manipulate_env(&mut self, pc: u64, env: u64, env_data: &ZoneEnv2Record) -> bool {
        self.party_battle_mgr.check_to_manipulate_env(pc, env, env_data)
    }

    /// PDB: `PartyBattleFieldAttractionState::TryToManipulateEnv` (GameDaemon 0x51420). A plain forward.
    pub fn try_to_manipulate_env(&mut self, pc: u64, env: u64, env_data: &mut ZoneEnv2Record) -> bool {
        self.party_battle_mgr.try_to_manipulate_env(pc, env, env_data)
    }

    /// PDB: `PartyBattleFieldAttractionState::OnEnterFootSwitch` (GameDaemon 0x51430). A plain forward.
    pub fn on_enter_foot_switch(&mut self, creature: u64, env: u64, env_data: &ZoneEnv2Record) {
        self.party_battle_mgr
            .on_enter_foot_switch(creature, env, env_data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PC: u64 = 0x0001_0000_0000_0007;
    const NPC: u64 = 0x0004_0000_0000_0009;

    #[test]
    fn can_change_channel_zero_fails() {
        let mut error = 0;
        assert!(!AttractionState.can_change_channel(0, &mut error));
        assert_eq!(error, 1189);
    }

    #[test]
    fn can_change_channel_other_passes() {
        let mut error = 5;
        assert!(AttractionState.can_change_channel(3, &mut error));
        assert!(AttractionState.can_change_channel(-1, &mut error));
        assert_eq!(error, 5);
    }

    #[test]
    fn get_type_name_values() {
        assert_eq!(
            BossChallengeAttractionState::default().get_type_name(),
            "BossChallenge"
        );
        assert_eq!(
            TendencyFieldAttractionState::default().get_type_name(),
            "TendencyField"
        );
        assert_eq!(DuelAttractionState::<Duel>::default().get_type_name(), "Duel");
        assert_eq!(
            PartyBattleFieldAttractionState::<Battle>::default().get_type_name(),
            "PartyBattleField"
        );
    }

    fn boss(current: i16, require: i16) -> BossChallengeAttractionState {
        BossChallengeAttractionState {
            require_score: require,
            current_score: current,
            current_boss_npc: 42,
            ..BossChallengeAttractionState::default()
        }
    }

    #[test]
    fn available_next_step_step_0() {
        assert!(boss(0, 10).available_next_step(0, 0));
    }

    #[test]
    fn available_next_step_step_1_adds_score() {
        let mut b = boss(2, 10);
        assert!(!b.available_next_step(1, 3));
        assert_eq!(b.current_score, 5);
        assert!(b.available_next_step(1, 5));
        assert_eq!(b.current_score, 10);
    }

    #[test]
    fn available_next_step_step_1_stops_at_require() {
        let mut b = boss(8, 10);
        assert!(b.available_next_step(1, 100));
        assert_eq!(b.current_score, 10);
    }

    #[test]
    fn available_next_step_step_1_non_positive_adds_nothing() {
        let mut b = boss(4, 10);
        assert!(!b.available_next_step(1, 0));
        assert!(!b.available_next_step(1, -3));
        assert_eq!(b.current_score, 4);
        // Over the require score: the cut score is negative, thus nothing changes.
        let mut b = boss(12, 10);
        assert!(b.available_next_step(1, 1));
        assert_eq!(b.current_score, 12);
    }

    #[test]
    fn available_next_step_step_1_cuts_value_to_short() {
        let mut b = boss(0, 10);
        // 0x1_0003 cut to a short is 3.
        assert!(!b.available_next_step(1, 0x1_0003));
        assert_eq!(b.current_score, 3);
    }

    #[test]
    fn available_next_step_step_2_boss_npc() {
        let mut b = boss(0, 10);
        assert!(b.available_next_step(2, 42));
        assert!(!b.available_next_step(2, 43));
    }

    #[test]
    fn available_next_step_other_step() {
        let mut b = boss(10, 10);
        assert!(!b.available_next_step(3, 42));
        assert!(!b.available_next_step(-1, 42));
    }

    #[test]
    fn boss_enable_infinite_hyper_energy_field() {
        let b = BossChallengeAttractionState {
            is_infinite_hyper_energy_zone: true,
            ..boss(0, 0)
        };
        assert!(b.enable_infinite_hyper_energy());
        assert!(!boss(0, 0).enable_infinite_hyper_energy());
    }

    #[test]
    fn drain_tendency_scores_positive() {
        let mut t = TendencyFieldAttractionState {
            tendency_score: [0, 3, -1, 0],
            ..Default::default()
        };
        let mut out = [9; 4];
        assert!(t.drain_tendency_scores(&mut out));
        assert_eq!(out, [0, 3, -1, 0]);
        assert_eq!(t.tendency_score, [0; 4]);
    }

    #[test]
    fn drain_tendency_scores_none_positive() {
        let mut t = TendencyFieldAttractionState {
            tendency_score: [0, -2, 0, 0],
            ..Default::default()
        };
        let mut out = [9; 4];
        assert!(!t.drain_tendency_scores(&mut out));
        assert_eq!(out, [0, -2, 0, 0]);
        assert_eq!(t.tendency_score, [0; 4]);
    }

    fn all_flags() -> TendencyFieldRecord {
        TendencyFieldRecord {
            enable_infinite_hyper_energy: true,
            disable_move_to_arena: true,
            disable_move_to_skill_training_room: true,
            enable_change_faction_costume: true,
            enable_set_guild_meeting_place: true,
            enable_warp_to_guild_member: true,
        }
    }

    #[test]
    fn tendency_enable_infinite_hyper_energy_unknown_target() {
        let t = TendencyFieldAttractionState {
            tendency_field_record: all_flags(),
            ..Default::default()
        };
        assert!(!t.enable_infinite_hyper_energy());
    }

    #[test]
    fn tendency_enable_infinite_hyper_energy_record() {
        let t = TendencyFieldAttractionState {
            tendency_field_record: all_flags(),
            target_type: 2,
            ..Default::default()
        };
        assert!(t.enable_infinite_hyper_energy());
        let t = TendencyFieldAttractionState {
            target_type: 2,
            ..Default::default()
        };
        assert!(!t.enable_infinite_hyper_energy());
    }

    #[test]
    fn tendency_record_getters() {
        let t = TendencyFieldAttractionState {
            tendency_field_record: all_flags(),
            ..Default::default()
        };
        assert!(t.disable_move_to_arena());
        assert!(t.disable_move_to_skill_training_room());
        assert!(t.enable_change_faction_costume());
        assert!(t.enable_set_guild_meeting_place());
        assert!(t.enable_warp_to_guild_member());
        let t = TendencyFieldAttractionState::default();
        assert!(!t.disable_move_to_arena());
        assert!(!t.disable_move_to_skill_training_room());
        assert!(!t.enable_change_faction_costume());
        assert!(!t.enable_set_guild_meeting_place());
        assert!(!t.enable_warp_to_guild_member());
    }

    #[test]
    fn tendency_get_game_type_field() {
        let t = TendencyFieldAttractionState {
            game_type: GameType(7),
            ..Default::default()
        };
        assert_eq!(t.get_game_type(), GameType(7));
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct Duel {
        game_type: i32,
        game_state: i32,
        resurrect: bool,
        timer_calls: u32,
        asked: Vec<u64>,
    }

    impl DuelManager for Duel {
        fn get_game_type(&self) -> GameType {
            GameType(self.game_type)
        }
        fn on_event_timer(&mut self) {
            self.timer_calls += 1;
        }
        fn rule_can_resurrect(&self, _pc: u64) -> bool {
            self.resurrect
        }
        fn game_state(&self) -> i32 {
            self.game_state
        }
    }

    fn duel(mgr: Duel) -> DuelAttractionState<Duel> {
        DuelAttractionState { duel_mgr: Some(mgr) }
    }

    #[test]
    fn duel_get_game_type_null_manager() {
        assert_eq!(
            DuelAttractionState::<Duel>::default().get_game_type(),
            GameType::INVALID
        );
    }

    #[test]
    fn duel_get_game_type_manager() {
        assert_eq!(
            duel(Duel {
                game_type: 4,
                ..Duel::default()
            })
            .get_game_type(),
            GameType(4)
        );
    }

    #[test]
    fn duel_on_zone_attraction_event_timer_calls_manager() {
        let mut d = duel(Duel::default());
        d.on_zone_attraction_event_timer();
        assert_eq!(d.duel_mgr.map(|m| m.timer_calls), Some(1));
        let mut d = DuelAttractionState::<Duel>::default();
        d.on_zone_attraction_event_timer();
        assert_eq!(d.duel_mgr, None);
    }

    #[test]
    fn duel_can_resurrect_null_or_not_pc() {
        let d = duel(Duel {
            resurrect: true,
            ..Duel::default()
        });
        assert!(!d.can_resurrect(None));
        assert!(!d.can_resurrect(Some(NPC)));
    }

    #[test]
    fn duel_can_resurrect_pc_asks_rule() {
        assert!(
            duel(Duel {
                resurrect: true,
                ..Duel::default()
            })
            .can_resurrect(Some(PC))
        );
        assert!(!duel(Duel::default()).can_resurrect(Some(PC)));
        assert!(!DuelAttractionState::<Duel>::default().can_resurrect(Some(PC)));
    }

    #[test]
    fn duel_can_take_achievement_reward_state() {
        assert!(
            duel(Duel {
                game_state: 2,
                ..Duel::default()
            })
            .can_take_achievement_reward()
        );
        assert!(
            !duel(Duel {
                game_state: 3,
                ..Duel::default()
            })
            .can_take_achievement_reward()
        );
        assert!(!DuelAttractionState::<Duel>::default().can_take_achievement_reward());
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct Battle {
        data: PartyBattleFieldZoneRecord,
        room: ArenaLobbyRoomInfo,
        answer: bool,
        calls: Vec<String>,
    }

    impl PartyBattleManager for Battle {
        fn leave(&mut self, pc: u64) -> bool {
            self.calls.push(format!("leave {pc:x}"));
            self.answer
        }
        fn can_resurrect(&mut self, pc: u64) -> bool {
            self.calls.push(format!("can_resurrect {pc:x}"));
            self.answer
        }
        fn can_take_achievement_reward(&mut self) -> bool {
            self.calls.push("can_take_achievement_reward".to_owned());
            self.answer
        }
        fn check_to_manipulate_env(&mut self, pc: u64, env: u64, env_data: &ZoneEnv2Record) -> bool {
            self.calls
                .push(format!("check {pc:x} {env} {}", env_data.manipulate_duration));
            self.answer
        }
        fn try_to_manipulate_env(&mut self, pc: u64, env: u64, env_data: &mut ZoneEnv2Record) -> bool {
            self.calls
                .push(format!("try {pc:x} {env} {}", env_data.manipulate_duration));
            self.answer
        }
        fn on_enter_foot_switch(&mut self, creature: u64, env: u64, env_data: &ZoneEnv2Record) {
            self.calls.push(format!(
                "foot {creature:x} {env} {}",
                env_data.manipulate_duration
            ));
        }
        fn dispose_field_item(&mut self, pc: u64, field_item: u64) {
            self.calls.push(format!("dispose {pc:x} {field_item}"));
        }
        fn on_damaged(&mut self, attacker_id: u64, victim: u64, damage: i64) {
            self.calls
                .push(format!("damaged {attacker_id:x} {victim:x} {damage}"));
        }
        fn on_dead(&mut self, attacker_id: u64, pc: u64) {
            self.calls.push(format!("dead {attacker_id:x} {pc:x}"));
        }
        fn on_env_manipulated(
            &mut self,
            pc: u64,
            env: u64,
            env_data: &ZoneEnv2Record,
            pre_state: i8,
            state: i8,
        ) {
            self.calls.push(format!(
                "manipulated {pc:x} {env} {} {pre_state} {state}",
                env_data.manipulate_duration
            ));
        }
        fn on_canceled_env_manipulation(
            &mut self,
            env: u64,
            env_data: &mut ZoneEnv2Record,
            pre_state: i8,
            state: i8,
        ) {
            self.calls.push(format!(
                "canceled {env} {} {pre_state} {state}",
                env_data.manipulate_duration
            ));
        }
        fn data(&self) -> &PartyBattleFieldZoneRecord {
            &self.data
        }
        fn room_info(&self) -> &ArenaLobbyRoomInfo {
            &self.room
        }
    }

    fn battle(answer: bool) -> PartyBattleFieldAttractionState<Battle> {
        PartyBattleFieldAttractionState {
            party_battle_mgr: Battle {
                answer,
                ..Battle::default()
            },
        }
    }

    #[test]
    fn party_can_resurrect_null_or_not_pc() {
        let mut b = battle(true);
        assert!(!b.can_resurrect(None));
        assert!(!b.can_resurrect(Some(NPC)));
        assert!(b.party_battle_mgr.calls.is_empty());
    }

    #[test]
    fn party_can_resurrect_pc_asks_manager() {
        let mut b = battle(true);
        assert!(b.can_resurrect(Some(PC)));
        assert!(!battle(false).can_resurrect(Some(PC)));
        assert_eq!(b.party_battle_mgr.calls, vec!["can_resurrect 1000000000007"]);
    }

    #[test]
    fn party_can_take_achievement_reward_forwards() {
        assert!(battle(true).can_take_achievement_reward());
        assert!(!battle(false).can_take_achievement_reward());
    }

    #[test]
    fn party_can_progress_quest_detail_rule() {
        let mut b = battle(false);
        for (rule, want) in [
            (2, true),
            (3, false),
            (4, false),
            (5, false),
            (6, true),
            (i32::MIN, true),
            (-1, true),
        ] {
            b.party_battle_mgr.room.detail_rule = rule;
            assert_eq!(b.can_progress_quest(0), want, "rule {rule}");
        }
    }

    #[test]
    fn party_on_dead_pc_victim() {
        let mut b = battle(false);
        b.on_dead(NPC, Some(PC));
        assert_eq!(b.party_battle_mgr.calls, vec!["dead 4000000000009 1000000000007"]);
    }

    #[test]
    fn party_on_dead_null_or_not_pc_victim() {
        let mut b = battle(false);
        b.on_dead(PC, None);
        b.on_dead(PC, Some(NPC));
        assert!(b.party_battle_mgr.calls.is_empty());
    }

    #[test]
    fn party_on_damaged_event_both_set() {
        let mut b = battle(false);
        b.on_damaged_event(Some(PC), Some(NPC), 250);
        assert_eq!(
            b.party_battle_mgr.calls,
            vec!["damaged 1000000000007 4000000000009 250"]
        );
    }

    #[test]
    fn party_on_damaged_event_null_side() {
        let mut b = battle(false);
        b.on_damaged_event(None, Some(NPC), 1);
        b.on_damaged_event(Some(PC), None, 1);
        assert!(b.party_battle_mgr.calls.is_empty());
    }

    #[test]
    fn party_forwards() {
        let mut b = battle(true);
        let mut data = ZoneEnv2Record {
            manipulate_duration: 30,
        };
        b.on_env_manipulated(PC, 5, &data, 1, 2);
        b.on_canceled_env_manipulation(5, &mut data, 2, 1);
        assert!(b.leave(PC));
        assert!(b.check_to_manipulate_env(PC, 5, &data));
        assert!(b.try_to_manipulate_env(PC, 5, &mut data));
        b.on_enter_foot_switch(NPC, 5, &data);
        assert_eq!(
            b.party_battle_mgr.calls,
            vec![
                "manipulated 1000000000007 5 30 1 2",
                "canceled 5 30 2 1",
                "leave 1000000000007",
                "check 1000000000007 5 30",
                "try 1000000000007 5 30",
                "foot 4000000000009 5 30",
            ]
        );
        assert!(!battle(false).leave(PC));
    }

    #[test]
    fn party_dispose_field_item_gives_true() {
        let mut b = battle(false);
        assert!(b.dispose_field_item(PC, 11));
        assert_eq!(b.party_battle_mgr.calls, vec!["dispose 1000000000007 11"]);
    }

    #[test]
    fn party_enable_infinite_hyper_energy_record() {
        let mut b = battle(false);
        assert!(!b.enable_infinite_hyper_energy());
        b.party_battle_mgr.data.enable_infinite_hyper_energy = true;
        assert!(b.enable_infinite_hyper_energy());
    }
}
