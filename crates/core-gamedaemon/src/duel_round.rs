//! `DuelManager.cpp`, `DuelManager.h`, `TagMatchDuelManager.cpp` and `DeathMatchDuelManager.cpp`: the round reset, the ready test,
//! the duel type tests and the game result choice.

/// PDB: `DuelGameResult`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum DuelGameResult {
    /// PDB: `DUELGAMERESULT_NO_GAME`.
    #[default]
    NoGame = 0,
    /// PDB: `DUELGAMERESULT_FORFEITED_GAME`.
    ForfeitedGame = 1,
    /// PDB: `DUELGAMERESULT_DRAW`.
    Draw = 2,
    /// PDB: `DUELGAMERESULT_ALPHA_WIN`.
    AlphaWin = 3,
    /// PDB: `DUELGAMERESULT_BETA_WIN`.
    BetaWin = 4,
}

/// PDB: `DuelMember::ArenaPosition`. Only the value that the ported functions use.
pub const ARENAPOSITION_WAITING: i32 = 1;

/// The fail reason of `DuelMember::ReadyRound` for a member that is ready already.
// ❓ The PDB enumerator name is not known. The value is 2 (lift duelmanager_cpp.cpp).
pub const DUEL_READY_FAIL_ALREADY_READIED: i16 = 2;

/// PDB: `DuelMember`. Only the fields that the ported functions use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelMember {
    /// PDB: `DuelMember::_arenaPosition`.
    pub arena_position: i32,
    /// PDB: `DuelMember::_roundReady`.
    pub round_ready: bool,
    /// PDB: `DuelMember::_roundEntrance`.
    pub round_entrance: bool,
    /// PDB: `DuelMember::_isDeported`.
    pub is_deported: bool,
    /// PDB: `DuelMember::_attackDamage`.
    pub attack_damage: i64,
    /// LIFT: the `dead` flag of `DuelMember::_pc` (the C++ reads it through the pointer).
    pub pc_dead: bool,
}

impl DuelMember {
    /// PDB: `DuelMember::ReadyRound` (GameDaemon 0xb1750).
    ///
    /// # Errors
    ///
    /// [`DUEL_READY_FAIL_ALREADY_READIED`] when the member is ready already.
    pub fn ready_round(&mut self) -> Result<(), i16> {
        if self.round_ready {
            tracing::error!("[duel], DuelMember::ReadyRound; already readied");
            return Err(DUEL_READY_FAIL_ALREADY_READIED);
        }
        self.round_ready = true;
        Ok(())
    }

    /// PDB: `DuelMember::ResetRound` (GameDaemon 0xb17c0).
    pub fn reset_round(&mut self) {
        self.arena_position = ARENAPOSITION_WAITING;
        self.round_ready = false;
        self.round_entrance = false;
        self.is_deported = false;
        self.attack_damage = 0;
    }
}

/// PDB: `DuelTeam`. Only the fields that the ported functions use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelTeam {
    /// PDB: `DuelTeam::_teamIndex` (+0x8).
    pub team_index: i32,
    /// PDB: `DuelTeam::_reserveKey` (+0x28).
    pub reserve_key: i64,
    /// PDB: `DuelTeam::_maxMemberCount` (+0x30).
    pub max_member_count: i32,
    /// PDB: `DuelTeam::_ratingScore` (+0x34).
    pub rating_score: i32,
    /// PDB: `DuelTeam::_maxRatingScore` (+0x38).
    pub max_rating_score: i32,
    /// PDB: `DuelTeam::_totalRatingScore` (+0x3C).
    pub total_rating_score: i32,
    /// PDB: `DuelTeam::_teamAttackDamage` (+0x40).
    pub team_attack_damage: i64,
    /// LIFT: `DuelTeam::_members.size()` (`DuelTeam::IsTeamEmpty` is inline).
    pub member_count: usize,
}

impl DuelTeam {
    /// PDB: `DuelTeam::DuelTeam` (GameDaemon 0x27bb0).
    ///
    /// The team has no member. All other fields are 0.
    pub fn new(team_index: i32, max_member_count: i32) -> Self {
        Self {
            team_index,
            max_member_count,
            ..Self::default()
        }
    }

    /// PDB: `DuelTeam::IsTeamMemberAllDead` (GameDaemon 0xb1860).
    ///
    /// False when a member that entered the round is not dead. Else true (also with no member).
    // LIFT: the team keeps only the member count. The caller gives the members (`DuelTeam::_members`).
    pub fn is_team_member_all_dead(members: &[DuelMember]) -> bool {
        !members.iter().any(|m| m.round_entrance && !m.pc_dead)
    }

    /// PDB: `DuelTeam::ResetRound` (GameDaemon 0xb1cf0).
    pub fn reset_round(&mut self) {
        self.team_attack_damage = 0;
    }
}

/// PDB: `TagMatchDuelMember`. Only the fields that the ported functions use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TagMatchDuelMember {
    /// PDB: `DuelMember` (the base).
    pub base: DuelMember,
    /// PDB: `TagMatchDuelMember::_duelOrder` (+40).
    pub duel_order: i8,
    /// PDB: `TagMatchDuelMember::_spawnIndex` (+44).
    pub spawn_index: i32,
    /// PDB: `TagMatchDuelMember::_takeTagTokenLimitTime` (+48).
    pub take_tag_token_limit_time: i64,
    /// PDB: `TagMatchDuelMember::_duelSkillCount` (+56).
    pub duel_skill_count: [i32; 2],
}

impl TagMatchDuelMember {
    /// PDB: `TagMatchDuelMember::ResetRound` (GameDaemon 0x1d0560).
    ///
    /// The `DuelMember` round fields go back to the start values. The skill counts come from the rule config
    /// (`RuleConfig::_duelMaxTagSkillUsageCount`, `RuleConfig::_duelMaxInterferenceSkillUsageCount`).
    pub fn reset_round(
        &mut self,
        duel_max_tag_skill_usage_count: i32,
        duel_max_interference_skill_usage_count: i32,
    ) {
        self.base.arena_position = ARENAPOSITION_WAITING;
        self.base.round_ready = false;
        self.base.round_entrance = false;
        self.base.is_deported = false;
        self.base.attack_damage = 0;
        self.duel_order = 0;
        self.spawn_index = -1;
        self.take_tag_token_limit_time = 0;
        self.duel_skill_count = [
            duel_max_tag_skill_usage_count,
            duel_max_interference_skill_usage_count,
        ];
    }
}

/// PDB: `TagMatchDuelTeam`. Only the fields that the ported functions use. `M` is a member handle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TagMatchDuelTeam<M> {
    /// PDB: `DuelTeam` (the base).
    pub base: DuelTeam,
    /// PDB: `TagMatchDuelTeam::_fightMember` (+0x48).
    pub fight_member: Option<M>,
    /// PDB: `TagMatchDuelTeam::_tagTokenOwnerMember` (+0x50).
    pub tag_token_owner_member: Option<M>,
    /// PDB: `TagMatchDuelTeam::_interferenceMember` (+0x58).
    pub interference_member: Option<M>,
}

impl<M> TagMatchDuelTeam<M> {
    /// PDB: `TagMatchDuelTeam::ResetRound` (GameDaemon 0x1d0ae0).
    pub fn reset_round(&mut self) {
        self.base.team_attack_damage = 0;
        self.fight_member = None;
        self.tag_token_owner_member = None;
        self.interference_member = None;
    }
}

/// PDB: `DuelManager`. Only the fields that the ported functions use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelManager {
    /// PDB: `DuelRecord::is_unrated_match` (through `DuelManager::_data`).
    pub is_unrated_match: bool,
    /// PDB: `DuelRecord::duel_type` (through `DuelManager::_data`).
    pub duel_type: i8,
    /// PDB: `DuelManager::_calcRatingScore`.
    pub calc_rating_score: bool,
    /// PDB: `DuelManager::_lastAttackTeam`.
    pub last_attack_team: i8,
}

impl DuelManager {
    /// PDB: `DuelManager::isSaveGameResult` (GameDaemon 0x97070).
    pub fn is_save_game_result(&self) -> bool {
        !self.is_unrated_match && self.calc_rating_score
    }

    /// PDB: `DuelManager::resetRound` (GameDaemon 0xb84d0).
    pub fn reset_round(&mut self) {
        self.last_attack_team = -1;
    }

    /// PDB: `DuelManager::finishGame` (the form with no argument, GameDaemon 0xb7c40).
    ///
    /// An empty alpha team gives a beta win. An empty beta team gives an alpha win. Else the rule gives the
    /// result (`DuelRule::CalcGameResult`). The caller gives the result to `finishGame(DuelGameResult)`.
    pub fn finish_game(
        teams: [&DuelTeam; 2],
        calc_game_result: impl FnOnce() -> DuelGameResult,
    ) -> DuelGameResult {
        if teams[0].member_count == 0 {
            DuelGameResult::BetaWin
        } else if teams[1].member_count == 0 {
            DuelGameResult::AlphaWin
        } else {
            calc_game_result()
        }
    }
}

/// PDB: `DeathMatchDuelManager::verifyDuelType` (GameDaemon 0x4c180). The duel type must be 1.
pub fn death_match_duel_manager_verify_duel_type(manager: &DuelManager) -> bool {
    manager.duel_type == 1
}

/// PDB: `TagMatchDuelManager`. Only the fields that the ported functions use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TagMatchDuelManager {
    /// PDB: `DuelManager` (the base).
    pub base: DuelManager,
    /// PDB: `TagMatchDuelRecord::duel_type` (through `TagMatchDuelManager::_data`).
    pub tag_match_duel_type: i8,
    /// PDB: `TagMatchDuelManager::_interferenceBonusIndex`.
    pub interference_bonus_index: i32,
}

impl TagMatchDuelManager {
    /// PDB: `TagMatchDuelManager::verifyDuelType` (GameDaemon 0x4c390). The duel type must be 2.
    pub fn verify_duel_type(&self) -> bool {
        self.tag_match_duel_type == 2
    }

    /// PDB: `TagMatchDuelManager::resetRound` (GameDaemon 0x1d5570).
    pub fn reset_round(&mut self) {
        self.base.last_attack_team = -1;
        self.interference_bonus_index = 0;
    }

    /// PDB: `TagMatchDuelManager::getOppositeFightMember` (GameDaemon 0x1d46d0).
    ///
    /// The fight member of the other team. A team index outside 0..=1 gives `None` and a crash log.
    pub fn get_opposite_fight_member<M: Copy>(
        teams: [&TagMatchDuelTeam<M>; 2],
        my_team_index: i32,
    ) -> Option<M> {
        match my_team_index {
            0 => teams[1].fight_member,
            1 => teams[0].fight_member,
            _ => {
                tracing::error!(
                    "== CRASH == [duel], TagMatchDuelManager::getOppositeFightMember; invalid parameter, myTeamIndex:{my_team_index}"
                );
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_round_once() {
        let mut m = DuelMember::default();
        assert_eq!(m.ready_round(), Ok(()));
        assert!(m.round_ready);
        assert_eq!(m.ready_round(), Err(DUEL_READY_FAIL_ALREADY_READIED));
    }

    #[test]
    fn member_and_team_reset_round() {
        let mut m = DuelMember {
            arena_position: 3,
            round_ready: true,
            round_entrance: true,
            is_deported: true,
            attack_damage: 9,
            pc_dead: false,
        };
        m.reset_round();
        assert_eq!(
            m,
            DuelMember {
                arena_position: ARENAPOSITION_WAITING,
                ..DuelMember::default()
            }
        );
        let mut t = DuelTeam {
            team_attack_damage: 5,
            member_count: 2,
            ..DuelTeam::default()
        };
        t.reset_round();
        assert_eq!(
            t,
            DuelTeam {
                team_attack_damage: 0,
                member_count: 2,
                ..DuelTeam::default()
            }
        );
        let mut tt = TagMatchDuelTeam {
            base: t,
            fight_member: Some(1),
            tag_token_owner_member: Some(2),
            interference_member: Some(3),
        };
        tt.base.team_attack_damage = 4;
        tt.reset_round();
        assert_eq!(
            tt,
            TagMatchDuelTeam {
                base: DuelTeam {
                    team_attack_damage: 0,
                    member_count: 2,
                    ..DuelTeam::default()
                },
                ..TagMatchDuelTeam::default()
            }
        );
    }

    #[test]
    fn duel_team_new_sets_index_and_max() {
        let t = DuelTeam::new(1, 3);
        assert_eq!((t.team_index, t.max_member_count), (1, 3));
        assert_eq!(
            DuelTeam {
                team_index: 0,
                max_member_count: 0,
                ..t
            },
            DuelTeam::default()
        );
    }

    #[test]
    fn is_team_member_all_dead_branches() {
        let alive_in = DuelMember {
            round_entrance: true,
            ..DuelMember::default()
        };
        let dead_in = DuelMember {
            round_entrance: true,
            pc_dead: true,
            ..DuelMember::default()
        };
        let alive_out = DuelMember::default();
        assert!(DuelTeam::is_team_member_all_dead(&[]), "no member");
        assert!(DuelTeam::is_team_member_all_dead(&[dead_in, alive_out]));
        assert!(!DuelTeam::is_team_member_all_dead(&[dead_in, alive_in]));
    }

    #[test]
    fn tag_match_duel_member_reset_round() {
        let mut m = TagMatchDuelMember {
            base: DuelMember {
                arena_position: 3,
                round_ready: true,
                round_entrance: true,
                is_deported: true,
                attack_damage: 9,
                pc_dead: true,
            },
            duel_order: 2,
            spawn_index: 4,
            take_tag_token_limit_time: 8,
            duel_skill_count: [0, 0],
        };
        m.reset_round(3, 1);
        assert_eq!(
            m,
            TagMatchDuelMember {
                base: DuelMember {
                    arena_position: ARENAPOSITION_WAITING,
                    pc_dead: true,
                    ..DuelMember::default()
                },
                duel_order: 0,
                spawn_index: -1,
                take_tag_token_limit_time: 0,
                duel_skill_count: [3, 1],
            }
        );
    }

    #[test]
    fn save_game_result_needs_rated_and_calc() {
        let rated = DuelManager {
            calc_rating_score: true,
            ..DuelManager::default()
        };
        assert!(rated.is_save_game_result());
        assert!(
            !DuelManager {
                is_unrated_match: true,
                ..rated
            }
            .is_save_game_result()
        );
        assert!(!DuelManager::default().is_save_game_result());
    }

    #[test]
    fn manager_reset_round() {
        let mut d = DuelManager {
            last_attack_team: 1,
            ..DuelManager::default()
        };
        d.reset_round();
        assert_eq!(d.last_attack_team, -1);
        let mut t = TagMatchDuelManager {
            base: d,
            tag_match_duel_type: 2,
            interference_bonus_index: 7,
        };
        t.base.last_attack_team = 0;
        t.reset_round();
        assert_eq!((t.base.last_attack_team, t.interference_bonus_index), (-1, 0));
    }

    #[test]
    fn finish_game_branches() {
        let empty = DuelTeam::default();
        let full = DuelTeam {
            member_count: 1,
            ..DuelTeam::default()
        };
        assert_eq!(
            DuelManager::finish_game([&empty, &full], || DuelGameResult::Draw),
            DuelGameResult::BetaWin
        );
        assert_eq!(
            DuelManager::finish_game([&full, &empty], || DuelGameResult::Draw),
            DuelGameResult::AlphaWin
        );
        assert_eq!(
            DuelManager::finish_game([&full, &full], || DuelGameResult::Draw),
            DuelGameResult::Draw
        );
    }

    #[test]
    fn verify_duel_types() {
        assert!(death_match_duel_manager_verify_duel_type(&DuelManager {
            duel_type: 1,
            ..DuelManager::default()
        }));
        assert!(!death_match_duel_manager_verify_duel_type(&DuelManager {
            duel_type: 2,
            ..DuelManager::default()
        }));
        assert!(
            TagMatchDuelManager {
                tag_match_duel_type: 2,
                ..TagMatchDuelManager::default()
            }
            .verify_duel_type()
        );
        assert!(
            !TagMatchDuelManager {
                tag_match_duel_type: 1,
                ..TagMatchDuelManager::default()
            }
            .verify_duel_type()
        );
    }

    #[test]
    fn opposite_fight_member_branches() {
        let a = TagMatchDuelTeam {
            fight_member: Some(10),
            ..TagMatchDuelTeam::default()
        };
        let b = TagMatchDuelTeam {
            fight_member: Some(20),
            ..TagMatchDuelTeam::default()
        };
        assert_eq!(
            TagMatchDuelManager::get_opposite_fight_member([&a, &b], 0),
            Some(20)
        );
        assert_eq!(
            TagMatchDuelManager::get_opposite_fight_member([&a, &b], 1),
            Some(10)
        );
        assert_eq!(TagMatchDuelManager::get_opposite_fight_member([&a, &b], 2), None);
        assert_eq!(TagMatchDuelManager::get_opposite_fight_member([&a, &b], -1), None);
    }
}
