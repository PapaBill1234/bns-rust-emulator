//! One client session and its presence. C++ file: `CliSession.cpp`.

use crate::character::{Character, CharacterState};
use crate::cli_session_charge::{GradeService, PcCafe, StopPlayTimerEvent};
use crate::cli_session_table::CliSessionIndex;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_predefine::{CliState, get_lobby_gate_kick_reason};
use crate::{Env, Job};
use bloodlib::string_util::Id128;

/// PDB: `LobbyError`. The C++ puts it in the thread-local `TLobbyError`.
///
/// LIFT: the Rust functions return it in `Result::Err`. A thread-local is not necessary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbyError(pub i32);

impl LobbyError {
    /// PDB: `LOBERR_SYSTEM`.
    pub const LOBERR_SYSTEM: Self = Self(1);
    /// PDB: `LOBERR_INVALID_PARAMETER`.
    pub const LOBERR_INVALID_PARAMETER: Self = Self(3);
    /// PDB: `LOBERR_INVALID_SESSION_STATE`.
    pub const LOBERR_INVALID_SESSION_STATE: Self = Self(5);
    /// PDB: `LOBERR_NO_SUCH_CHARACTER`.
    pub const LOBERR_NO_SUCH_CHARACTER: Self = Self(6);
    /// PDB: `LOBERR_GAMEWORLD_NOT_ALIVE`.
    pub const LOBERR_GAMEWORLD_NOT_ALIVE: Self = Self(8);
    /// PDB: `LOBERR_GAMEWORLD_NOT_USABLE`.
    pub const LOBERR_GAMEWORLD_NOT_USABLE: Self = Self(9);
    /// PDB: `LOBERR_GAMEWORLD_ENTRANCE_NOT_ALLOWED`.
    pub const LOBERR_GAMEWORLD_ENTRANCE_NOT_ALLOWED: Self = Self(10);
    /// PDB: `LOBERR_GAMEWORLD_PRE_CHARACTER_CREATION_MODE`.
    pub const LOBERR_GAMEWORLD_PRE_CHARACTER_CREATION_MODE: Self = Self(11);
    /// PDB: `LOBERR_GAMEWORLD_CHARACTER_MANAGEMENT_NOT_ALLOWED`.
    pub const LOBERR_GAMEWORLD_CHARACTER_MANAGEMENT_NOT_ALLOWED: Self = Self(13);
    /// PDB: `LOBERR_GAMEWORLD_NEW_ACCOUNT_CHARACTER_CREATION_NOT_ALLOWED`.
    pub const LOBERR_GAMEWORLD_NEW_ACCOUNT_CHARACTER_CREATION_NOT_ALLOWED: Self = Self(14);
    /// PDB: `LOBERR_CHARGE_NOT_STARTED`.
    pub const LOBERR_CHARGE_NOT_STARTED: Self = Self(15);
    /// PDB: `LOBERR_INVALID_STATE`.
    pub const LOBERR_INVALID_STATE: Self = Self(17);
    /// PDB: `LOBERR_STOP_PLAY_ALREADY_RESERVED`.
    pub const LOBERR_STOP_PLAY_ALREADY_RESERVED: Self = Self(25);
    /// PDB: `LOBERR_GAME_TIME_SCHEDULE_NO_NEED_TO_SCHEDULE`.
    pub const LOBERR_GAME_TIME_SCHEDULE_NO_NEED_TO_SCHEDULE: Self = Self(26);
    /// PDB: `LOBERR_GAME_TIME_SCHEDULE_IN_SCHEDULED_BLOCK_TIME`.
    pub const LOBERR_GAME_TIME_SCHEDULE_IN_SCHEDULED_BLOCK_TIME: Self = Self(27);
}

/// PDB: `CliSession::ErrCode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ErrCode(pub i32);

impl ErrCode {
    /// PDB: `ERR_SYSTEM`.
    pub const ERR_SYSTEM: Self = Self(2);
    /// PDB: `ERR_INVALID_STATE`.
    pub const ERR_INVALID_STATE: Self = Self(3);
}

/// PDB: `Presence::Kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresenceKind(pub i32);

impl PresenceKind {
    /// PDB: `Presence::AnonymousLobbyGate`.
    pub const ANONYMOUS_LOBBY_GATE: Self = Self(1);
    /// PDB: `Presence::LobbyGate`.
    pub const LOBBY_GATE: Self = Self(2);
    /// PDB: `Presence::GameWorld`.
    pub const GAME_WORLD: Self = Self(3);
}

/// PDB: `Presence` and its three classes. It tells where the client is now.
///
/// LIFT: the C++ has a base class with virtual functions. The Rust form is one enum with one `match` in each
/// function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// PDB: `AnonymousLobbyGatePresence`. The client is at a gate and has no cli-key there yet.
    AnonymousLobbyGate {
        /// PDB: `_lgate`.
        lgate: LobbyGateChannel,
        /// PDB: `_gatekey`.
        gatekey: u64,
    },
    /// PDB: `LobbyGatePresence`. The client is at a gate.
    LobbyGate {
        /// PDB: `_gatewid`.
        gatewid: i16,
        /// PDB: `_node`. LIFT: true if the session is in the gate index.
        node: bool,
    },
    /// PDB: `GameWorldPresence`. The client is in a game world.
    GameWorld {
        /// PDB: `_wid`.
        wid: i16,
        /// PDB: `_pcid`.
        pcid: u64,
        /// PDB: `_gamekey`.
        gamekey: u64,
    },
}

impl Presence {
    /// PDB: `Presence::GetKind` and `AnonymousLobbyGatePresence::GetKind` (LobbyDaemon 0xe3ec0).
    #[must_use]
    pub const fn get_kind(&self) -> PresenceKind {
        match self {
            Self::AnonymousLobbyGate { .. } => PresenceKind::ANONYMOUS_LOBBY_GATE,
            Self::LobbyGate { .. } => PresenceKind::LOBBY_GATE,
            Self::GameWorld { .. } => PresenceKind::GAME_WORLD,
        }
    }

    /// PDB: `AnonymousLobbyGatePresence::OnSet` (0x3a530), `LobbyGatePresence::OnSet` (0x3a7d0).
    /// PDB: `GameWorldPresence::OnSet` (LobbyDaemon 0x3ae90).
    fn on_set(&mut self, index: &mut CliSessionIndex, clikey: u64, state: CliState) -> bool {
        match self {
            Self::AnonymousLobbyGate { lgate, gatekey } => {
                index.insert_index_gatekey(lgate.wid, *gatekey, clikey)
            }
            Self::LobbyGate { gatewid, node } => {
                if *node {
                    tracing::error!(
                        gate_wid = *gatewid, cli_key = clikey, cli_state = %state,
                        "[cs], on set lobby-gate presence fail; already set into gate-index table"
                    );
                    return false;
                }
                if *gatewid == 0 {
                    tracing::error!(
                        cli_key = clikey, cli_state = %state,
                        "[cs], on set lobby-gate presence fail; invalid lobby-gate wid"
                    );
                    return false;
                }
                if !index.insert_index_gate(*gatewid, clikey) {
                    tracing::error!(
                        gate_wid = *gatewid, cli_key = clikey, cli_state = %state,
                        "[cs], on set lobby-gate presence fail; insert index on gate fail"
                    );
                    return false;
                }
                *node = true;
                true
            }
            Self::GameWorld { wid, pcid, .. } => {
                if *wid == 0 {
                    tracing::error!(
                        cli_key = clikey, cli_state = %state,
                        "== CRASH == [cs], on set game-world presence fail; invalid game-world wid"
                    );
                    return false;
                }
                if !index.insert_index_pcid(*wid, *pcid, clikey) {
                    tracing::error!(
                        cli_key = clikey, cli_state = %state,
                        "[cs], on set game-world presence exception; insert pc-id index fail"
                    );
                    return false;
                }
                true
            }
        }
    }

    /// PDB: `AnonymousLobbyGatePresence::OnUnset`, `LobbyGatePresence::OnUnset` (0x3aa30).
    /// PDB: `GameWorldPresence::OnUnset` (LobbyDaemon 0x3aff0).
    fn on_unset(&mut self, index: &mut CliSessionIndex, clikey: u64, state: CliState) {
        match self {
            Self::AnonymousLobbyGate { lgate, gatekey } => index.delete_index_gatekey(lgate.wid, *gatekey),
            Self::LobbyGate { gatewid, node } => {
                if !*node {
                    tracing::error!(
                        cli_key = clikey, cli_state = %state,
                        "== CRASH == [cs], on unset lobby-gate presence fail; not ever set into gate-index table"
                    );
                    return;
                }
                if *gatewid == 0 {
                    tracing::error!(
                        cli_key = clikey, cli_state = %state,
                        "== CRASH == [cs], on unset lobby-gate presence fail; invalid lobby-gate wid"
                    );
                    return;
                }
                index.delete_index_gate(*gatewid, clikey);
                *node = false;
            }
            Self::GameWorld { wid, pcid, .. } => {
                if *wid == 0 {
                    tracing::error!(
                        cli_key = clikey, cli_state = %state,
                        "== CRASH == [cs], on unset game-world presence fail; invalid game-world wid"
                    );
                    return;
                }
                index.delete_index_pcid(*wid, *pcid);
            }
        }
    }

    /// PDB: `AnonymousLobbyGatePresence::Close` (0x3a650), `LobbyGatePresence::Close` (0x3abc0),
    /// `GameWorldPresence::Close` (0x3b0c0).
    fn close(&self, env: &mut Env<'_, '_>, clikey: u64) {
        match self {
            Self::AnonymousLobbyGate { lgate, gatekey } => {
                lgate.send_close_anonymous_session_notify(env.cx, *gatekey);
            }
            Self::LobbyGate { gatewid, .. } => {
                if let Some(lgate) = env.gates.acquire(*gatewid) {
                    lgate.send_close_session_notify(env.cx, clikey);
                }
            }
            Self::GameWorld { wid, .. } => {
                // LIFT: `GamedChannel::SendCloseSessionNotify`. The gamed link is not ported.
                tracing::debug!(
                    wid = *wid,
                    cli_key = clikey,
                    "[cs], close game-world presence; gamed link not ported"
                );
            }
        }
    }

    /// PDB: `AnonymousLobbyGatePresence::Kick` (0x3a670), `LobbyGatePresence::Kick` (0x3ac20).
    /// PDB: `GameWorldPresence::Kick` (LobbyDaemon 0x3b120).
    fn kick(&self, env: &mut Env<'_, '_>, clikey: u64, state: CliState, reason: i32) {
        match self {
            Self::AnonymousLobbyGate { .. } => tracing::error!(
                cli_key = clikey, cli_state = %state,
                "== CRASH == [cs], kick anonymous lobby-gate presence is forbidden"
            ),
            Self::LobbyGate { gatewid, .. } => {
                if let Some(lgate) = env.gates.acquire(*gatewid) {
                    lgate.send_kick_notify(env.cx, clikey, get_lobby_gate_kick_reason(reason));
                }
            }
            Self::GameWorld { .. } => tracing::error!(
                cli_key = clikey, cli_state = %state,
                "== CRASH == [cs], kick world presence is forbidden"
            ),
        }
    }
}

/// PDB: `ServiceLocation`. The place whose user count holds this session.
///
/// LIFT: `GameWorld` is not ported. `ServiceLocation::Leave` changes only the counts of the game world, so the
/// Rust `leave` only removes the location.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServiceLocation {
    /// PDB: `ServiceLocation::GetKind`. 0 = `KIND_GAMEWORLD`.
    pub kind: i32,
    /// PDB: `ServiceLocation::_wid`.
    pub wid: i16,
    /// PDB: `GameServiceLocation::_pcid`. LIFT: the member of the game world class, in the one Rust struct.
    pub pcid: u64,
    /// PDB: `GameServiceLocation::_reservedStopPlay`. LIFT: the member of the game world class.
    pub reserved_stop_play: Option<StopPlayTimerEvent>,
}

/// PDB: `GameAccountExpInfo::ExpInfo`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExpInfo {
    /// PDB: `exp`.
    pub exp: i64,
    /// PDB: `expQuotaPerDay`.
    pub exp_quota_per_day: i32,
    /// PDB: `lastUpdateTime`.
    pub last_update_time: i64,
}

/// PDB: `GameAccount`. Only the members that ported code reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameAccount {
    /// PDB: `GameAccount::_id`.
    pub id: Id128,
    /// PDB: `GameAccount::_userid`. The NP user id (portal account id).
    pub userid: Id128,
    /// PDB: `GameAccount::DB::botScore`.
    pub bot_score: i32,
    /// PDB: `GameAccount::_accountExp`.
    pub account_exp: ExpInfo,
    /// PDB: `GameAccount::_timeBasedPlayInfoList`.
    pub time_based_play_info_list: crate::lobby_db_call::TimeBasedPlayInfoList,
    /// PDB: `GameAccount::_roles`.
    pub roles: crate::cli_session_ext::Role,
}

/// PDB: `JumpingCharacterCreationQuota::DB`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JumpingCharacterCreationQuota {
    /// PDB: `creationQuota`.
    pub creation_quota: i32,
    /// PDB: `creationCount`.
    pub creation_count: i32,
}

/// PDB: `ContentBan`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContentBan {
    /// PDB: `id`.
    pub id: i32,
    /// PDB: `from`, in Unix seconds.
    pub from: i64,
    /// PDB: `to`, in Unix seconds.
    pub to: i64,
}

/// PDB: `CliSession`. Only the members that ported code reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliSession {
    /// PDB: `_state`.
    pub state: CliState,
    /// PDB: `_clikey`.
    pub clikey: u64,
    /// PDB: `_ipv4`.
    pub ipv4: u32,
    /// PDB: `_acb`.
    pub acb: GameAccount,
    /// PDB: `_jumpingCharacterCreationQuota`.
    pub jumping_character_creation_quota: JumpingCharacterCreationQuota,
    /// PDB: `_jumpingCharacterCreationQuota._reservedCreationCount`.
    pub reserved_creation_count: i32,
    /// PDB: `_externalAccountKey` and `_externalAccountKeySize`.
    pub external_account_key: Vec<u8>,
    /// PDB: `_serviceEntries`.
    pub service_entries: Vec<crate::character_seam::LobbyServiceEntry>,
    /// PDB: `_bans`.
    pub bans: Vec<ContentBan>,
    /// PDB: `_renameUserServiceEntry`. `None` = null.
    pub rename_user_service_entry: Option<crate::lobby_service::RenameUserService>,
    /// PDB: `_characters`.
    pub characters: Vec<Character>,
    /// PDB: `_npLogin`.
    pub np_login: bool,
    /// PDB: `_login`.
    pub login: bool,
    /// PDB: `_presence`.
    pub presence: Option<Presence>,
    /// PDB: `_srvloc`.
    pub srvloc: Option<ServiceLocation>,
    /// LIFT: `finalize` sets it. The owner of the table then removes the session. PDB: `_table->Delete(_clikey)`
    /// in `CliSession::finalize`.
    pub deleted: bool,
    /// PDB: `_auth`.
    pub auth: crate::cli_session_ext::Authority,
    /// PDB: `_reservedStopPlay`. The stop-play event of a logout.
    pub reserved_stop_play: Option<StopPlayTimerEvent>,
    /// PDB: `_chargeKey`. `None` = no charge.
    pub charge_key: Option<String>,
    /// PDB: `_chargeStopRequestTxnId`. The NP request that waits for the charge stop. 0 = none.
    pub charge_stop_request_txn_id: u32,
    /// PDB: `_gradeService`.
    pub grade_service: GradeService,
    /// PDB: `_pcCafeCode`.
    pub pc_cafe_code: Option<String>,
    /// PDB: `_pcCafe`.
    pub pc_cafe: Option<PcCafe>,
    /// PDB: `_pcCafeCharged`.
    pub pc_cafe_charged: bool,
    /// LIFT: the counter that gives each [`StopPlayTimerEvent`] its identity. The C++ compares the pointers.
    pub stop_play_seq: u64,
    /// PDB: `_infoGateToken`. `HandleLobbyInfoGate_AuthTokenReq` (0x57350) compares it.
    ///
    /// ❓ The NP login that writes it (`InitCliSessionWnpTokenJob`) is not lifted. The value stays zero.
    pub info_gate_token: Id128,
    /// PDB: `_isMobile`. `TryEnterGameWorldJob::init` (0x7bcf0) reads it.
    ///
    /// ❓ The ctor (0x33490) sets false. No lifted code sets it to true.
    pub is_mobile: bool,
    /// PDB: `_scheduledEndTime`. `None` = null.
    pub scheduled_end_time: Option<crate::game_time_schedule::GameTimeScheduleNode>,
}

impl CliSession {
    /// PDB: `CliSession::CliSession` (LobbyDaemon 0x33490).
    #[must_use]
    pub fn new(clikey: u64) -> Self {
        Self {
            state: CliState(0),
            clikey,
            ipv4: 0,
            acb: GameAccount::default(),
            jumping_character_creation_quota: JumpingCharacterCreationQuota::default(),
            reserved_creation_count: 0,
            external_account_key: Vec::new(),
            service_entries: Vec::new(),
            bans: Vec::new(),
            rename_user_service_entry: None,
            characters: Vec::new(),
            np_login: false,
            login: false,
            presence: None,
            srvloc: None,
            deleted: false,
            auth: crate::cli_session_ext::Authority::default(),
            reserved_stop_play: None,
            charge_key: None,
            charge_stop_request_txn_id: 0,
            grade_service: GradeService::default(),
            pc_cafe_code: None,
            pc_cafe: None,
            pc_cafe_charged: false,
            stop_play_seq: 0,
            info_gate_token: Id128::ZERO,
            is_mobile: false,
            scheduled_end_time: None,
        }
    }

    /// PDB: `CliSession::finalize` (LobbyDaemon 0x33cc0).
    pub fn finalize(&mut self, env: &mut Env<'_, '_>) {
        self.cleanup_charge(env);
        self.leave();
        self.set_presence(env.index, None);
        self.logout(env);
        self.deleted = true;
    }

    /// PDB: `CliSession::logout` (LobbyDaemon 0x34750).
    ///
    /// LIFT: the stop-play timer is not ported. The logout notify to the account inventory and the presence logout
    /// to NP are not ported (no link).
    pub fn logout(&mut self, env: &mut Env<'_, '_>) {
        self.release_scheduled_end_time(env.world.game_time_scheduler.as_mut());
        if self.login {
            // PDB: `LobbyDB::UpdateLastLogout`. The C++ does not use the result.
            env.cx.job(Job::UpdateLastLogout {
                game_account_id: self.acb.id,
                bot_score: self.acb.bot_score,
            });
            env.index.delete_index_account(&self.acb.id);
            self.login = false;
            tracing::debug!(cli_key = self.clikey, cli_state = %self.state, "[cs], logout ok");
        }
        if self.np_login {
            self.np_login = false;
            tracing::debug!(cli_key = self.clikey, cli_state = %self.state, "[cs], logout from np");
        }
    }

    /// PDB: `CliSession::setScheduledEndTime` (LobbyDaemon 0x37890).
    ///
    /// LIFT: `scheduler` is `LobbyDaemon::_instance->_gameTimeScheduler` of `releaseScheduledEndTime`.
    pub fn set_scheduled_end_time(
        &mut self,
        node: crate::game_time_schedule::GameTimeScheduleNode,
        scheduler: Option<&mut crate::game_time_schedule::GameTimeScheduler>,
    ) {
        if self.scheduled_end_time.is_some() {
            tracing::error!(
                cli_key = self.clikey, cli_state = %self.state,
                "== CRASH == [cs], set scheduled end time exception; already exists"
            );
            self.release_scheduled_end_time(scheduler);
        }
        self.scheduled_end_time = Some(node);
    }

    /// PDB: `CliSession::releaseScheduledEndTime` (LobbyDaemon 0x37950).
    ///
    /// LIFT: `scheduler` is `LobbyDaemon::_instance->_gameTimeScheduler`.
    pub fn release_scheduled_end_time(
        &mut self,
        scheduler: Option<&mut crate::game_time_schedule::GameTimeScheduler>,
    ) {
        if let Some(node) = self.scheduled_end_time.take()
            && let Some(scheduler) = scheduler
        {
            scheduler.unschedule(self, &node);
        }
    }

    /// PDB: `CliSession::setPresence` (LobbyDaemon 0x35730).
    ///
    /// PARITY: if `OnSet` fails, the session has no presence. The old presence is gone at that time.
    pub fn set_presence(&mut self, index: &mut CliSessionIndex, presence: Option<Presence>) -> bool {
        if let Some(mut old) = self.presence.take() {
            old.on_unset(index, self.clikey, self.state);
        }
        if let Some(mut new) = presence {
            if !new.on_set(index, self.clikey, self.state) {
                tracing::error!(
                    cli_key = self.clikey, cli_state = %self.state,
                    "[cs], set presence fail; on set fail"
                );
                return false;
            }
            self.presence = Some(new);
        }
        true
    }

    /// PDB: `CliSession::closePresence` (LobbyDaemon 0x35810).
    pub fn close_presence(&self, env: &mut Env<'_, '_>) {
        match &self.presence {
            Some(p) => {
                p.close(env, self.clikey);
                tracing::debug!(
                    presence = p.get_kind().0, cli_key = self.clikey, cli_state = %self.state,
                    "[cs], close cli-session presence"
                );
            }
            None => tracing::error!(
                cli_key = self.clikey, cli_state = %self.state,
                "[cs], close cli-session presence fail; no presence exists"
            ),
        }
    }

    /// PDB: `CliSession::kickPresence` (LobbyDaemon 0x358e0).
    pub fn kick_presence(&self, env: &mut Env<'_, '_>, reason: i32) {
        match &self.presence {
            Some(p) => {
                p.kick(env, self.clikey, self.state, reason);
                tracing::debug!(
                    presence = p.get_kind().0, reason, cli_key = self.clikey, cli_state = %self.state,
                    "[cs], kick cli-session presence"
                );
            }
            None => tracing::error!(
                reason, cli_key = self.clikey, cli_state = %self.state,
                "[cs], kick cli-session presence fail; no presence exists"
            ),
        }
    }

    /// PDB: `CliSession::leave` (LobbyDaemon 0x35c10).
    pub fn leave(&mut self) {
        if let Some(srvloc) = self.srvloc.take() {
            tracing::debug!(
                kind = srvloc.kind, wid = srvloc.wid, cli_key = self.clikey, cli_state = %self.state,
                "[cs], leave service location ok"
            );
        }
    }

    /// LIFT: true if the session has the anonymous presence at this gate. No PDB name; the handlers use it as
    /// a safety check.
    #[must_use]
    pub fn is_anonymous_at(&self, gatewid: i16) -> bool {
        matches!(self.presence, Some(Presence::AnonymousLobbyGate { lgate, .. }) if lgate.wid == gatewid)
    }

    /// LIFT: true if the session has a presence (anonymous or not) at this gate. No PDB name; the handlers
    /// use it as a safety check.
    #[must_use]
    pub fn is_at_gate(&self, gatewid: i16) -> bool {
        self.is_anonymous_at(gatewid)
            || matches!(self.presence, Some(Presence::LobbyGate { gatewid: wid, .. }) if wid == gatewid)
    }

    /// PDB: `CliSession::getCharacter` (LobbyDaemon 0x35cf0).
    #[must_use]
    pub fn get_character(&self, pcid: u64) -> Option<&Character> {
        if pcid == 0 {
            return None;
        }
        self.characters.iter().find(|c| c.db.pcid == pcid)
    }

    /// PDB: `CliSession::getPlayingCharacter`. The character of the game-world presence.
    #[must_use]
    pub fn get_playing_character(&self) -> Option<&Character> {
        match self.presence {
            Some(Presence::GameWorld { pcid, .. }) => self.get_character(pcid),
            _ => None,
        }
    }

    // LIFT: no PDB name. The state test is in FetchCharacterInfoList (0x379b0) and FetchCharacterInfo (0x37af0).
    const fn can_fetch_character(&self) -> bool {
        self.state.group() == 2 || self.state.0 == CliState::S1_3.0
    }

    /// PDB: `CliSession::FetchCharacterInfoList` (LobbyDaemon 0x379b0).
    ///
    /// LIFT: the C++ writes to the packet. This function gives the characters to write. `ERR_SYSTEM` (a compose
    /// failure) comes from the encode step of the caller.
    ///
    /// # Errors
    /// `ERR_INVALID_STATE` if the session is not in the lobby.
    pub fn fetch_character_info_list(&self) -> Result<impl Iterator<Item = &Character> + Clone, ErrCode> {
        if !self.can_fetch_character() {
            return Err(ErrCode::ERR_INVALID_STATE);
        }
        Ok(self.characters.iter().filter(|c| {
            matches!(
                c.db.state,
                CharacterState::IN_NORMAL
                    | CharacterState::IN_TRY_DELETE
                    | CharacterState::IN_WAIT_DELETE
                    | CharacterState::IN_TRY_RESTORE
            )
        }))
    }

    /// PDB: `CliSession::FetchCharacterInfo` (LobbyDaemon 0x37af0).
    ///
    /// # Errors
    /// `LOBERR_INVALID_SESSION_STATE` or `LOBERR_NO_SUCH_CHARACTER`.
    pub fn fetch_character_info(&self, slotid: &Id128) -> Result<&Character, LobbyError> {
        if !self.can_fetch_character() {
            return Err(LobbyError::LOBERR_INVALID_SESSION_STATE);
        }
        if slotid.is_zero() {
            return Err(LobbyError::LOBERR_NO_SUCH_CHARACTER);
        }
        self.characters
            .iter()
            .find(|c| c.db.slotid == *slotid)
            .ok_or(LobbyError::LOBERR_NO_SUCH_CHARACTER)
    }

    /// PDB: `CliSession::FetchServiceEntryList` (LobbyDaemon 0x37c70).
    ///
    /// LIFT: `LobbyService` is not ported and `_serviceEntries` is always empty. The function does only the
    /// state test.
    ///
    /// # Errors
    /// `LOBERR_INVALID_SESSION_STATE`.
    pub fn fetch_service_entry_list(&self) -> Result<(), LobbyError> {
        if self.state != CliState::S2_0 && self.state != CliState::S1_3 {
            return Err(LobbyError::LOBERR_INVALID_SESSION_STATE);
        }
        Ok(())
    }

    /// PDB: `CliSession::UpdateBotScore` (LobbyDaemon 0x37de0).
    ///
    /// Sets the bot score of the game account. The C++ caller is `HandleLobbyGame_UpdateBotScoreNotify`
    /// (0x89d90). That handler is not ported.
    ///
    /// LIFT: the C++ holds `_lock` while it writes the score. The shard owns the session, so the Rust function
    /// has no lock (R4).
    ///
    /// # Errors
    /// `LOBERR_INVALID_PARAMETER` if `pcid` is 0 or `bot_score` is less than 0.
    pub(crate) fn update_bot_score(&mut self, pcid: u64, bot_score: i32) -> Result<(), LobbyError> {
        if pcid != 0 && bot_score >= 0 {
            self.acb.bot_score = bot_score;
            return Ok(());
        }
        // LIFT: the C++ also tests `this != nullptr` for the log (0x37de0). `self` is never null.
        tracing::error!(
            pcid, bot_score, cli_key = self.clikey, cli_state = %self.state,
            "[cs], update bot-score fail; invalid parameter"
        );
        Err(LobbyError::LOBERR_INVALID_PARAMETER)
    }
}

#[cfg(test)]
mod tests {
    use super::{CliSession, LobbyError};

    fn cli_session_with_bot_score(bot_score: i32) -> CliSession {
        let mut cs = CliSession::new(0x77);
        cs.acb.bot_score = bot_score;
        cs
    }

    #[test]
    fn update_bot_score_ok_sets_score() {
        let mut cs = cli_session_with_bot_score(5);
        assert_eq!(cs.update_bot_score(0x10, 42), Ok(()));
        assert_eq!(cs.acb.bot_score, 42);
    }

    #[test]
    fn update_bot_score_zero_score_is_valid() {
        let mut cs = cli_session_with_bot_score(5);
        assert_eq!(cs.update_bot_score(0x10, 0), Ok(()));
        assert_eq!(cs.acb.bot_score, 0);
    }

    #[test]
    fn update_bot_score_zero_pcid_fails() {
        let mut cs = cli_session_with_bot_score(5);
        assert_eq!(
            cs.update_bot_score(0, 42),
            Err(LobbyError::LOBERR_INVALID_PARAMETER)
        );
        assert_eq!(cs.acb.bot_score, 5);
    }

    #[test]
    fn update_bot_score_negative_score_fails() {
        let mut cs = cli_session_with_bot_score(5);
        assert_eq!(
            cs.update_bot_score(0x10, -1),
            Err(LobbyError::LOBERR_INVALID_PARAMETER)
        );
        assert_eq!(cs.acb.bot_score, 5);
    }
}
