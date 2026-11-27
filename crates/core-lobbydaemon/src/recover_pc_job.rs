//! The recovery of a stuck character. C++ file: `RecoverPcJob.cpp`.
//!
//! LIFT: the C++ calls `LobbyDB` in a step and waits. The Rust job sends the call as a job and waits for the
//! result in a LIFT task (1000). The result comes as `TaskParam::Db`.
//!
//! PARITY: the C++ step waits for the database, so no other event comes between the call and its result. In
//! Rust, other events can come between the two halves.
//!
//! LIFT: the gate send functions (`SendRecoverCharacterOk`, `SendRecoverCharacterFail`) are in the scope of the
//! card ld-session. This module makes the `proto::lobby_lobby_gate` packets and calls [`LobbyGateChannel::send`].

use bloodlib::string_util::Id128;
use proto::lobby_lobby_gate::{
    LobbyLobbyGateFailReason as Reason, LobbyLobbyGateRecoverCharacterFail, LobbyLobbyGateRecoverCharacterOk,
};

use crate::Env;
use crate::character::{CharacterState, ClientState};
use crate::character_ops::ErrCode;
use crate::character_seam::{
    CharacterSeam, GamedChannel, call_lobby_db, client_state_code, find_character, get_character_in_slot,
};
use crate::cli_session::{CliSession, LobbyError};
use crate::lobby_db_call::DbOutcome;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;

/// LIFT: the `LobbyDB` call that the job waits for. `__restoreStuckPc` makes one of the two calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pending {
    /// `Character::CancelDeletion` (the character is in `IN_TRY_DELETE`).
    CancelDeletion,
    /// `Character::FinishRestore` (the character is in `IN_TRY_RESTORE`).
    FinishRestore,
}

/// PDB: `RecoverPcJob`.
///
/// LIFT: the job has no `_tran`. The gamed stand-in has no transaction timer (card ld-world).
#[derive(Debug, PartialEq, Eq)]
pub struct RecoverPcJob {
    /// LIFT: the parts of the daemon that are not ported. See [`CharacterSeam`].
    seam: CharacterSeam,
    /// PDB: `_lgate`.
    lgate: LobbyGateChannel,
    /// PDB: `_gamed`.
    gamed: Option<GamedChannel>,
    /// PDB: `_slotid`.
    slotid: Id128,
    /// PDB: `_pcid`.
    pcid: u64,
    /// LIFT: the `LobbyDB` call that the job waits for.
    pending: Option<Pending>,
}

impl RecoverPcJob {
    /// PDB: `RecoverPcJob::_def` (LobbyDaemon 0x201a98).
    ///
    /// PDB: `RecoverPcJob::GetDefinition` (LobbyDaemon 0x64e50).
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 20,
        fin: Self::FIN,
        desc: "RecoverPcJob",
    };

    /// PDB: `RecoverPcJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `RecoverPcJob::RESTORE_GAMEWORLD_PC`.
    pub const RESTORE_GAMEWORLD_PC: i32 = 1;
    /// PDB: `RecoverPcJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task of the job. The literal 18 is in `RecoverPcJob::work` (0x65260).
    pub const TASK_INIT: i32 = 18;
    /// LIFT: `TASK_RESTORE_CHARACTER_OK`. The literal 111 is in `work`.
    pub const TASK_RESTORE_CHARACTER_OK: i32 = 111;
    /// LIFT: `TASK_RESTORE_CHARACTER_FAIL`. The literal 112 is in `work`.
    pub const TASK_RESTORE_CHARACTER_FAIL: i32 = 112;
    /// LIFT: `TASK_RESTORE_CHARACTER_EXPIRE`. The literal 113 is in `work` and `restoreGameWorldPcReq`.
    pub const TASK_RESTORE_CHARACTER_EXPIRE: i32 = 113;
    /// LIFT: the result of `LobbyDB::CancelCharacterDeletion` or `LobbyDB::FinishCharacterRestoration` in
    /// `__restoreStuckPc`. No C++ task.
    pub const TASK_RESTORE_STUCK_PC_DONE: i32 = 1000;

    /// The value of `failReason` that `__restoreStuckPc` sets on each fail.
    const STUCK_PC_FAIL_REASON: Reason = Reason::LOBBYLOBBYGATE_SYSTEM_ERROR;

    /// PDB: `RecoverPcJob::Initialize` (LobbyDaemon 0x65040).
    ///
    /// LIFT: the function also does the work of the constructor `RecoverPcJob::RecoverPcJob` (0x64f30). The gate
    /// is not a pointer, so only the slot id can be bad. The job has no id yet, so the log has no job fields.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "caller HandleLobbyLobbyGate_RecoverCharacterReq not ported"
        )
    )]
    pub(crate) fn initialize(seam: CharacterSeam, lgate: LobbyGateChannel, slotid: Id128) -> Option<Self> {
        if slotid.is_zero() {
            tracing::error!(
                job_type = Self::DEF.r#type,
                gate_wid = lgate.wid,
                slot_id = %slotid,
                "[job], invalid parameter"
            );
            return None;
        }
        Some(Self {
            seam,
            lgate,
            gamed: None,
            slotid,
            pcid: 0,
            pending: None,
        })
    }

    /// PDB: `RecoverPcJob::work` (LobbyDaemon 0x65260).
    ///
    /// LIFT: a C++ task with a wrong parameter type reads the wrong memory. A Rust task with a wrong parameter
    /// type does nothing, and `LobbyJob::execute` ends the job.
    pub fn work(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        mut task: i32,
        param: TaskParam<'_>,
    ) -> bool {
        let mut result = false;
        if job.state == Self::INIT && task == Self::TASK_INIT {
            result = self.init(job, owner, env);
            task = 0;
        }
        if job.state == Self::RESTORE_GAMEWORLD_PC {
            return match (task, param) {
                (0, _) => self.restore_game_world_pc_req(job, owner, env),
                (Self::TASK_RESTORE_CHARACTER_OK, _) => self.restore_game_world_pc_ok(job, owner, env),
                (Self::TASK_RESTORE_CHARACTER_FAIL, TaskParam::Short(reason)) => {
                    self.restore_game_world_pc_fail(job, owner, env, Some(reason))
                }
                (Self::TASK_RESTORE_CHARACTER_FAIL, _) => {
                    self.restore_game_world_pc_fail(job, owner, env, None)
                }
                (Self::TASK_RESTORE_CHARACTER_EXPIRE, _) => {
                    self.restore_game_world_pc_expired(job, owner, env)
                }
                (Self::TASK_RESTORE_STUCK_PC_DONE, TaskParam::Db(outcome)) if self.pending.is_some() => {
                    self.restore_stuck_pc_done(job, owner, env, outcome)
                }
                _ => result,
            };
        }
        result
    }

    /// PDB: `RecoverPcJob::init` (LobbyDaemon 0x652f0).
    ///
    /// LIFT: the C++ makes `_tran` here. The job has no `_tran`.
    fn init(&mut self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        if owner.state != CliState::S2_0 {
            job_log!(error, job, owner, "[job], cli-session is not in lobby");
            return self.fail_fin(
                job,
                owner,
                env,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
            );
        }
        let Some(pc) = get_character_in_slot(owner, &self.slotid) else {
            job_log!(
                error,
                job,
                owner,
                "[job], no such character",
                slot_id = tracing::field::display(self.slotid)
            );
            return self.fail_fin(
                job,
                owner,
                env,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_NO_SUCH_CHARACTER,
            );
        };
        let (wid, pcid) = (pc.db.belonging_world, pc.db.pcid);
        if pc.db.state != CharacterState::IN_TRY_DELETE && pc.db.state != CharacterState::IN_TRY_RESTORE {
            job_log!(error, job, owner, "[job], not stuck", pcid = pcid);
            let state = pc.get_client_state();
            return self.fail_fin(
                job,
                owner,
                env,
                state,
                Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_NOT_STUCK,
            );
        }
        let Some(world) = self.seam.game_world_registry.get(wid) else {
            job_log!(
                error,
                job,
                owner,
                "[job], world not registered",
                wid = wid,
                pcid = pcid
            );
            return self.fail_fin(
                job,
                owner,
                env,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_WORLD_NOT_AVAILABLE,
            );
        };
        if let Err(error) = world.permit_character_management(owner, false) {
            job_log!(
                error,
                job,
                owner,
                "[job], world denied",
                error = error.0,
                wid = wid,
                pcid = pcid
            );
            return self.fail_fin(
                job,
                owner,
                env,
                ClientState::CLIENTSTATE_UNKNOWN,
                permit_fail_reason(error),
            );
        }
        self.gamed = self.seam.gamedchmgr.acquire(wid);
        if self.gamed.is_none() {
            job_log!(
                error,
                job,
                owner,
                "[job], gamed channel not available",
                wid = wid,
                pcid = pcid
            );
            return self.fail_fin(
                job,
                owner,
                env,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_WORLD_NOT_AVAILABLE,
            );
        }
        self.pcid = pcid;
        job_log!(
            debug,
            job,
            owner,
            "[job], init ok",
            request_gate_wid = self.lgate.wid,
            slot_id = tracing::field::display(self.slotid),
            pcid = pcid,
            pc_belonging_wid = wid
        );
        job.transit(Self::RESTORE_GAMEWORLD_PC);
        true
    }

    /// PDB: `RecoverPcJob::restoreGameWorldPcReq` (LobbyDaemon 0x65b40).
    ///
    /// LIFT: `init` sets `_gamed` before the job comes to this state, so `None` does not occur. The Rust code
    /// takes the "send req fail" branch for `None`.
    fn restore_game_world_pc_req(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        let wid = self.gamed.map_or(0, |g| g.wid);
        if !self
            .gamed
            .is_some_and(|g| g.send_restore_character_req(job.id, self.pcid))
        {
            job_log!(
                error,
                job,
                owner,
                "[job], req restore pc fail; send req fail",
                wid = wid
            );
            return self.fail_fin(
                job,
                owner,
                env,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_WORLD_NOT_AVAILABLE,
            );
        }
        job_log!(debug, job, owner, "[job], restore req sent", wid = wid);
        true
    }

    /// PDB: `RecoverPcJob::restoreGameWorldPcOk` (LobbyDaemon 0x65d30).
    ///
    /// LIFT: the C++ calls `_gamed->TRecv(_tran)` to stop the transaction timer. The stand-in has no timer.
    fn restore_game_world_pc_ok(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(debug, job, owner, "[job], restore ok recv");
        self.recover(job, owner, env)
    }

    /// PDB: `RecoverPcJob::restoreGameWorldPcFail` (LobbyDaemon 0x66070).
    ///
    /// LIFT: the C++ calls `_gamed->TRecv(_tran)` to stop the transaction timer. The stand-in has no timer.
    fn restore_game_world_pc_fail(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        reason: Option<i16>,
    ) -> bool {
        let Some(reason) = reason else {
            job_log!(error, job, owner, "[job], invalid parameter");
            return self.fail_fin(
                job,
                owner,
                env,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            );
        };
        job_log!(debug, job, owner, "[job], restore fail recv", reason = reason);
        if reason != GAMED_PC_ALREADY_RESTORED {
            return self.fail_fin(
                job,
                owner,
                env,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            );
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], pc already restored in game-world",
            pcid = self.pcid
        );
        self.recover(job, owner, env)
    }

    /// LIFT: the shared tail of `restoreGameWorldPcOk` (0x65d30) and `restoreGameWorldPcFail` (0x66070): the
    /// session check, the pcid search and the call of `__restoreStuckPc`. The C++ repeats it.
    fn recover(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        if owner.state == CliState::S6_0 {
            job_log!(error, job, owner, "[job], cli-session already fin");
            return self.fail_fin(
                job,
                owner,
                env,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
            );
        }
        let Some(pc) = find_character(owner, self.pcid) else {
            return self.pc_disappeared(job, owner, env);
        };
        let call = match pc.db.state {
            CharacterState::IN_TRY_DELETE => pc.cancel_deletion().map(|c| (Pending::CancelDeletion, c)),
            CharacterState::IN_TRY_RESTORE => pc.finish_restore().map(|c| (Pending::FinishRestore, c)),
            _ => {
                let (state, pcid, client_state) = (pc.db.state.0, pc.db.pcid, pc.get_client_state());
                job_log!(
                    error,
                    job,
                    owner,
                    "[job], invalid character state",
                    pc_state = state,
                    pcid = pcid
                );
                return self.fail_fin(job, owner, env, client_state, Self::STUCK_PC_FAIL_REASON);
            }
        };
        match call {
            Ok((pending, call)) => {
                call_lobby_db(job, owner, env, Self::TASK_RESTORE_STUCK_PC_DONE, call);
                self.pending = Some(pending);
                true
            }
            Err(err) => {
                // LIFT: `Character::CancelDeletion` and `Character::FinishRestore` check the state that the match
                // above checks, so this branch does not occur.
                let (pending, pcid, client_state) = (
                    if pc.db.state == CharacterState::IN_TRY_DELETE {
                        Pending::CancelDeletion
                    } else {
                        Pending::FinishRestore
                    },
                    pc.db.pcid,
                    pc.get_client_state(),
                );
                Self::log_stuck_pc_fail(job, owner, pending, err, pcid);
                self.fail_fin(job, owner, env, client_state, Self::STUCK_PC_FAIL_REASON)
            }
        }
    }

    /// PDB: `RecoverPcJob::__restoreStuckPc` (LobbyDaemon 0x66600). The part after the `LobbyDB` call, and the
    /// send of the caller.
    ///
    /// LIFT: the `pc == nullptr` branch ("[job], recover fail; invalid parameter") does not occur. Both callers
    /// give a character.
    fn restore_stuck_pc_done(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        let Some(pending) = self.pending.take() else {
            return false;
        };
        let Some(pc) = find_character(owner, self.pcid) else {
            // PARITY: the C++ step waits, so the character cannot go away. In Rust another event can remove it.
            // The job then takes the "pc disappeared" path.
            return self.pc_disappeared(job, owner, env);
        };
        let pcid = pc.db.pcid;
        let err = match pending {
            Pending::CancelDeletion => pc.cancel_deletion_done(outcome),
            Pending::FinishRestore => pc.finish_restore_done(outcome),
        };
        let client_state = pc.get_client_state();
        if err != ErrCode::ERR_OK {
            Self::log_stuck_pc_fail(job, owner, pending, err, pcid);
            return self.fail_fin(job, owner, env, client_state, Self::STUCK_PC_FAIL_REASON);
        }
        match pending {
            Pending::CancelDeletion => {
                job_log!(
                    debug,
                    job,
                    owner,
                    "[job], recover from try deletion ok",
                    pcid = pcid
                );
            }
            Pending::FinishRestore => {
                job_log!(
                    debug,
                    job,
                    owner,
                    "[job], recover from try restore ok",
                    pcid = self.pcid
                );
            }
        }
        self.lgate.send(
            env.cx,
            &LobbyLobbyGateRecoverCharacterOk {
                cli_key: owner.clikey,
                slot: self.slotid.0,
            },
        );
        job.transit(Self::FIN);
        true
    }

    /// LIFT: the fail logs of `RecoverPcJob::__restoreStuckPc` (0x66600).
    fn log_stuck_pc_fail(job: &LobbyJob, owner: &CliSession, pending: Pending, err: ErrCode, pcid: u64) {
        match pending {
            Pending::CancelDeletion => job_log!(
                debug,
                job,
                owner,
                "[job], recover from try deletion fail",
                error = err.0,
                pcid = pcid
            ),
            Pending::FinishRestore => job_log!(
                debug,
                job,
                owner,
                "[job], recover from try restore fail",
                error = err.0,
                pcid = pcid
            ),
        }
    }

    /// PDB: `RecoverPcJob::restoreGameWorldPcExpired` (LobbyDaemon 0x664f0).
    fn restore_game_world_pc_expired(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], restore pc req expired");
        self.fail_fin(
            job,
            owner,
            env,
            ClientState::CLIENTSTATE_UNKNOWN,
            Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
        )
    }

    /// LIFT: the "pc disappeared" branch of `restoreGameWorldPcOk` (0x65d30) and `restoreGameWorldPcFail`
    /// (0x66070).
    fn pc_disappeared(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], pc disappeared", pcid = self.pcid);
        self.fail_fin(
            job,
            owner,
            env,
            ClientState::CLIENTSTATE_UNKNOWN,
            Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_NO_SUCH_CHARACTER,
        )
    }

    /// LIFT: `_lgate->SendRecoverCharacterFail(_owner->_clikey, _slotid, state, reason)` and `transit(FIN)`.
    fn fail_fin(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        state: ClientState,
        reason: Reason,
    ) -> bool {
        self.lgate.send(
            env.cx,
            &LobbyLobbyGateRecoverCharacterFail {
                cli_key: owner.clikey,
                slot: self.slotid.0,
                state_code: client_state_code(state),
                reason,
            },
        );
        job.transit(Self::FIN);
        true
    }
}

/// LIFT: the gamed fail reason 35 in `RecoverPcJob::restoreGameWorldPcFail` (0x66070): the game world restored
/// the character before.
// ❓ The PDB has no name for the gamed reason 35. Only IDA of the GameDaemon can name it.
const GAMED_PC_ALREADY_RESTORED: i16 = 35;

/// LIFT: the reason of the "world denied" branch of `RecoverPcJob::init` (0x652f0).
const fn permit_fail_reason(error: LobbyError) -> Reason {
    match error {
        LobbyError::LOBERR_GAMEWORLD_NOT_USABLE => {
            Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_WORLD_NOT_AVAILABLE
        }
        LobbyError::LOBERR_GAMEWORLD_CHARACTER_MANAGEMENT_NOT_ALLOWED => {
            Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_RECOVER_NOT_AVAILABLE
        }
        _ => Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
    }
}

#[cfg(test)]
mod tests {
    use bloodlib::string_util::Id128;
    use proto::lobby_lobby_gate::LobbyLobbyGateFailReason as Reason;

    use super::*;
    use crate::character_seam::testing::{db, exec, owner, seam, start};
    use crate::lobby_db_call::{DbOut, LobbyDbCall};
    use crate::lobby_job::CliSessionJobKind;
    use crate::tests::{H, Rec, at_gate, config, daemon, gate, lgate, seed, send};

    const PCID: u64 = 0x100;
    const UNKNOWN: u8 = 0;
    const STUCK: u8 = 3;

    fn slot() -> Id128 {
        Id128::from_halves(PCID, 0x51)
    }

    fn kind(s: CharacterSeam, slotid: Id128) -> CliSessionJobKind {
        let job = RecoverPcJob::initialize(s, lgate(), slotid);
        CliSessionJobKind::RecoverPc(Box::new(job.unwrap_or_else(|| unreachable!("the slot is valid"))))
    }

    fn fail(clikey: u64, slotid: Id128, state_code: u8, reason: Reason) -> Rec {
        send(
            gate(),
            &LobbyLobbyGateRecoverCharacterFail {
                cli_key: clikey,
                slot: slotid.0,
                state_code,
                reason,
            },
        )
    }

    fn ok(clikey: u64) -> Rec {
        send(
            gate(),
            &LobbyLobbyGateRecoverCharacterOk {
                cli_key: clikey,
                slot: slot().0,
            },
        )
    }

    fn waits(h: &H, jobid: u64) -> Option<i32> {
        h.service.job_mgr.find(jobid).map(|j| j.base.state)
    }

    fn pc_state(h: &mut H, clikey: u64) -> Option<CharacterState> {
        owner(h, clikey)
            .characters
            .iter()
            .find(|c| c.db.pcid == PCID)
            .map(|c| c.db.state)
    }

    fn set_pc_state(h: &mut H, clikey: u64, state: CharacterState) {
        for c in &mut owner(h, clikey).characters {
            if c.db.pcid == PCID {
                c.db.state = state;
            }
        }
    }

    fn remove_pc(h: &mut H, clikey: u64) {
        owner(h, clikey).characters.retain(|c| c.db.pcid != PCID);
    }

    /// A daemon and a session in the given state with the character 0x100 in `pc`. Starts the job for `slotid`.
    fn begin_at(
        s: CharacterSeam,
        cli: CliState,
        pc: CharacterState,
        slotid: Id128,
    ) -> (H, u64, u64, Vec<Rec>) {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, cli, at_gate());
        set_pc_state(&mut h, clikey, pc);
        let (jobid, rec) = start(
            &mut h,
            clikey,
            kind(s, slotid),
            RecoverPcJob::TASK_INIT,
            TaskParam::None,
        );
        (h, clikey, jobid, rec)
    }

    fn begin(s: CharacterSeam, pc: CharacterState) -> (H, u64, u64, Vec<Rec>) {
        begin_at(s, CliState::S2_0, pc, slot())
    }

    /// A job that sent the restore req to the game world.
    fn at_gamed(pc: CharacterState) -> (H, u64, u64) {
        let (h, clikey, jobid, rec) = begin(seam(), pc);
        assert_eq!(rec, vec![]);
        assert_eq!(waits(&h, jobid), Some(RecoverPcJob::RESTORE_GAMEWORLD_PC));
        (h, clikey, jobid)
    }

    fn stuck_call(pc: CharacterState) -> LobbyDbCall {
        if pc == CharacterState::IN_TRY_DELETE {
            LobbyDbCall::CancelCharacterDeletion { pcid: PCID }
        } else {
            LobbyDbCall::FinishCharacterRestoration { pcid: PCID }
        }
    }

    /// A job that waits for the `LobbyDB` call of `__restoreStuckPc`. `task` and `param` are the gamed reply.
    fn at_stuck_pc_db(pc: CharacterState, task: i32, param: TaskParam<'_>) -> (H, u64, u64) {
        let (mut h, clikey, jobid) = at_gamed(pc);
        let rec = exec(&mut h, jobid, task, param);
        assert_eq!(
            rec,
            vec![db(
                clikey,
                jobid,
                RecoverPcJob::TASK_RESTORE_STUCK_PC_DONE,
                stuck_call(pc)
            )]
        );
        assert_eq!(waits(&h, jobid), Some(RecoverPcJob::RESTORE_GAMEWORLD_PC));
        (h, clikey, jobid)
    }

    const STUCK_STATES: [CharacterState; 2] = [CharacterState::IN_TRY_DELETE, CharacterState::IN_TRY_RESTORE];

    // Initialize

    #[test]
    fn initialize_zero_slot_fails() {
        assert!(RecoverPcJob::initialize(seam(), lgate(), Id128::ZERO).is_none());
        let job = RecoverPcJob::initialize(seam(), lgate(), slot()).map(|j| (j.slotid, j.pcid, j.gamed));
        assert_eq!(job, Some((slot(), 0, None)));
    }

    // init

    #[test]
    fn init_session_not_in_lobby_sends_invalid_session_state() {
        let (h, clikey, jobid, rec) = begin_at(seam(), CliState::S3_1, CharacterState::IN_TRY_DELETE, slot());
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                slot(),
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_no_such_character_sends_no_such_character() {
        let other = Id128::from_halves(0x999, 0x51);
        let (h, clikey, jobid, rec) = begin_at(seam(), CliState::S2_0, CharacterState::IN_TRY_DELETE, other);
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                other,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_NO_SUCH_CHARACTER
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_not_stuck_sends_not_stuck_with_client_state() {
        for (pc, code) in [
            (CharacterState::IN_NORMAL, 1),
            (CharacterState::IN_WAIT_DELETE, 2),
        ] {
            let (h, clikey, jobid, rec) = begin(seam(), pc);
            assert_eq!(
                rec,
                vec![fail(
                    clikey,
                    slot(),
                    code,
                    Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_NOT_STUCK
                )]
            );
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn init_world_not_registered_sends_world_not_available() {
        let mut s = seam();
        s.game_world_registry.worlds.clear();
        let (h, clikey, jobid, rec) = begin(s, CharacterState::IN_TRY_DELETE);
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                slot(),
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_WORLD_NOT_AVAILABLE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_world_denied_maps_each_error() {
        for (error, reason) in [
            (
                LobbyError::LOBERR_GAMEWORLD_NOT_USABLE,
                Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_WORLD_NOT_AVAILABLE,
            ),
            (
                LobbyError::LOBERR_GAMEWORLD_CHARACTER_MANAGEMENT_NOT_ALLOWED,
                Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_RECOVER_NOT_AVAILABLE,
            ),
            (LobbyError::LOBERR_SYSTEM, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
        ] {
            let mut s = seam();
            s.game_world_registry.worlds[0].deny = Some(error);
            let (h, clikey, jobid, rec) = begin(s, CharacterState::IN_TRY_DELETE);
            assert_eq!(rec, vec![fail(clikey, slot(), UNKNOWN, reason)], "{error:?}");
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn init_no_gamed_channel_sends_world_not_available() {
        let mut s = seam();
        s.gamedchmgr.channels.clear();
        let (h, clikey, jobid, rec) = begin(s, CharacterState::IN_TRY_DELETE);
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                slot(),
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_WORLD_NOT_AVAILABLE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    // restoreGameWorldPcReq

    #[test]
    fn restore_req_send_fail_sends_world_not_available() {
        let mut s = seam();
        s.gamedchmgr.channels[0].send_ok = false;
        let (mut h, clikey, jobid, rec) = begin(s, CharacterState::IN_TRY_DELETE);
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                slot(),
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_WORLD_NOT_AVAILABLE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
        assert_eq!(pc_state(&mut h, clikey), Some(CharacterState::IN_TRY_DELETE));
    }

    // restoreGameWorldPcOk and __restoreStuckPc

    #[test]
    fn restore_ok_recovers_each_stuck_state() {
        for pc in STUCK_STATES {
            let (mut h, clikey, jobid) =
                at_stuck_pc_db(pc, RecoverPcJob::TASK_RESTORE_CHARACTER_OK, TaskParam::None);
            let rec = exec(
                &mut h,
                jobid,
                RecoverPcJob::TASK_RESTORE_STUCK_PC_DONE,
                TaskParam::Db(Ok(DbOut::None)),
            );
            assert_eq!(rec, vec![ok(clikey)], "{pc:?}");
            assert_eq!(waits(&h, jobid), None);
            assert_eq!(pc_state(&mut h, clikey), Some(CharacterState::IN_NORMAL));
        }
    }

    #[test]
    fn restore_stuck_pc_db_fail_sends_system_error() {
        for pc in STUCK_STATES {
            let (mut h, clikey, jobid) =
                at_stuck_pc_db(pc, RecoverPcJob::TASK_RESTORE_CHARACTER_OK, TaskParam::None);
            let rec = exec(
                &mut h,
                jobid,
                RecoverPcJob::TASK_RESTORE_STUCK_PC_DONE,
                TaskParam::Db(Err(-1)),
            );
            assert_eq!(
                rec,
                vec![fail(clikey, slot(), STUCK, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)],
                "{pc:?}"
            );
            assert_eq!(waits(&h, jobid), None);
            assert_eq!(pc_state(&mut h, clikey), Some(pc));
        }
    }

    #[test]
    fn restore_stuck_pc_done_pc_gone_sends_no_such_character() {
        let (mut h, clikey, jobid) = at_stuck_pc_db(
            CharacterState::IN_TRY_DELETE,
            RecoverPcJob::TASK_RESTORE_CHARACTER_OK,
            TaskParam::None,
        );
        remove_pc(&mut h, clikey);
        let rec = exec(
            &mut h,
            jobid,
            RecoverPcJob::TASK_RESTORE_STUCK_PC_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                slot(),
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_NO_SUCH_CHARACTER
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn restore_stuck_pc_invalid_state_sends_system_error() {
        let (mut h, clikey, jobid) = at_gamed(CharacterState::IN_TRY_DELETE);
        set_pc_state(&mut h, clikey, CharacterState::IN_NORMAL);
        let rec = exec(
            &mut h,
            jobid,
            RecoverPcJob::TASK_RESTORE_CHARACTER_OK,
            TaskParam::None,
        );
        assert_eq!(
            rec,
            vec![fail(clikey, slot(), 1, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    /// The "cli-session already fin" and "pc disappeared" branches of `restoreGameWorldPcOk` and of the reason 35
    /// branch of `restoreGameWorldPcFail`.
    #[test]
    fn recover_session_fin_or_pc_gone_sends_fail() {
        for (task, param) in [
            (RecoverPcJob::TASK_RESTORE_CHARACTER_OK, TaskParam::None),
            (RecoverPcJob::TASK_RESTORE_CHARACTER_FAIL, TaskParam::Short(35)),
        ] {
            let (mut h, clikey, jobid) = at_gamed(CharacterState::IN_TRY_DELETE);
            owner(&mut h, clikey).state = CliState::S6_0;
            let rec = exec(&mut h, jobid, task, param.clone());
            assert_eq!(
                rec,
                vec![fail(
                    clikey,
                    slot(),
                    UNKNOWN,
                    Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
                )],
                "task {task}"
            );
            assert_eq!(waits(&h, jobid), None);

            let (mut h, clikey, jobid) = at_gamed(CharacterState::IN_TRY_DELETE);
            remove_pc(&mut h, clikey);
            let rec = exec(&mut h, jobid, task, param);
            assert_eq!(
                rec,
                vec![fail(
                    clikey,
                    slot(),
                    UNKNOWN,
                    Reason::LOBBYLOBBYGATE_RECOVERCHARACTERFAILREASON_NO_SUCH_CHARACTER
                )],
                "task {task}"
            );
            assert_eq!(waits(&h, jobid), None);
        }
    }

    // restoreGameWorldPcFail

    #[test]
    fn restore_fail_already_restored_recovers() {
        for pc in STUCK_STATES {
            let (mut h, clikey, jobid) = at_stuck_pc_db(
                pc,
                RecoverPcJob::TASK_RESTORE_CHARACTER_FAIL,
                TaskParam::Short(35),
            );
            let rec = exec(
                &mut h,
                jobid,
                RecoverPcJob::TASK_RESTORE_STUCK_PC_DONE,
                TaskParam::Db(Ok(DbOut::None)),
            );
            assert_eq!(rec, vec![ok(clikey)], "{pc:?}");
            assert_eq!(pc_state(&mut h, clikey), Some(CharacterState::IN_NORMAL));
        }
    }

    #[test]
    fn restore_fail_other_reason_or_no_parameter_sends_system_error() {
        for param in [TaskParam::Short(5), TaskParam::None] {
            let (mut h, clikey, jobid) = at_gamed(CharacterState::IN_TRY_DELETE);
            let rec = exec(&mut h, jobid, RecoverPcJob::TASK_RESTORE_CHARACTER_FAIL, param);
            assert_eq!(
                rec,
                vec![fail(clikey, slot(), UNKNOWN, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
            );
            assert_eq!(waits(&h, jobid), None);
            assert_eq!(pc_state(&mut h, clikey), Some(CharacterState::IN_TRY_DELETE));
        }
    }

    // restoreGameWorldPcExpired

    #[test]
    fn restore_expired_sends_system_error() {
        let (mut h, clikey, jobid) = at_gamed(CharacterState::IN_TRY_RESTORE);
        let rec = exec(
            &mut h,
            jobid,
            RecoverPcJob::TASK_RESTORE_CHARACTER_EXPIRE,
            TaskParam::None,
        );
        assert_eq!(
            rec,
            vec![fail(clikey, slot(), UNKNOWN, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    // work

    #[test]
    fn work_db_result_with_no_call_ends_with_no_send() {
        let (mut h, _, jobid) = at_gamed(CharacterState::IN_TRY_DELETE);
        let rec = exec(
            &mut h,
            jobid,
            RecoverPcJob::TASK_RESTORE_STUCK_PC_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(rec, vec![]);
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn work_wrong_first_task_ends_with_no_send() {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, CliState::S2_0, at_gate());
        let (jobid, rec) = start(
            &mut h,
            clikey,
            kind(seam(), slot()),
            RecoverPcJob::TASK_RESTORE_CHARACTER_OK,
            TaskParam::None,
        );
        assert_eq!(rec, vec![]);
        assert_eq!(waits(&h, jobid), None);
    }
}
