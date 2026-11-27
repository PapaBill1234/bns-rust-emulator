//! The cancel of a wait for a character deletion. C++ file: `CancelWaitCharacterDeletionJob.cpp`.
//!
//! LIFT: the C++ calls `LobbyDB` in a step and waits. The Rust job sends the call as a job and waits for the
//! result in a LIFT task (1000 and up). The result comes as `TaskParam::Db`.
//!
//! PARITY: the C++ step waits for the database, so no other event comes between the call and its result. In
//! Rust, other events can come between the two halves.
//!
//! LIFT: the gate send functions (`SendCancelWaitCharacterDeletionOk`, `SendCancelWaitCharacterDeletionFail`) are
//! in the scope of the card ld-session. This module makes the `proto::lobby_lobby_gate` packets and calls
//! [`LobbyGateChannel::send`].

use bloodlib::string_util::Id128;
use proto::lobby_lobby_gate::{
    LobbyLobbyGateCancelWaitCharacterDeletionFail, LobbyLobbyGateCancelWaitCharacterDeletionOk,
    LobbyLobbyGateFailReason as Reason,
};

use crate::Env;
use crate::character::ClientState;
use crate::character_ops::ErrCode;
use crate::character_seam::{
    CharacterSeam, GamedChannel, call_lobby_db, client_state_code, get_character_in_slot,
};
use crate::cli_session::{CliSession, LobbyError};
use crate::lobby_db_call::DbOutcome;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;

/// PDB: `CancelWaitCharacterDeletionReqParam`. The parameter of task 12.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CancelWaitCharacterDeletionReqParam {
    /// PDB: `lgate`.
    pub lgate: Option<LobbyGateChannel>,
    /// PDB: `slotid`.
    pub slotid: Id128,
}

/// LIFT: the `LobbyDB` call that the job waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pending {
    /// `Character::TryRestore` in `restore`.
    TryRestore,
    /// `Character::FinishRestore` in `restoreCharacterOk`.
    FinishRestore,
}

/// PDB: `CancelWaitCharacterDeletionJob`.
///
/// LIFT: the job has no `_tran`. The gamed stand-in has no transaction timer (card ld-world).
#[derive(Debug, PartialEq, Eq)]
pub struct CancelWaitCharacterDeletionJob {
    /// LIFT: the parts of the daemon that are not ported. See [`CharacterSeam`].
    seam: CharacterSeam,
    /// PDB: `_lgate`.
    lgate: Option<LobbyGateChannel>,
    /// PDB: `_gamed`.
    gamed: Option<GamedChannel>,
    /// PDB: `_slotid`.
    slotid: Id128,
    /// LIFT: the `LobbyDB` call that the job waits for.
    pending: Option<Pending>,
}

impl CancelWaitCharacterDeletionJob {
    /// PDB: `CancelWaitCharacterDeletionJob::_def` (LobbyDaemon 0x201fe0).
    ///
    /// PDB: `CancelWaitCharacterDeletionJob::GetDefinition` (LobbyDaemon 0x18890).
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 7,
        fin: Self::FIN,
        desc: "CancelWaitCharacterDeletionJob",
    };

    /// PDB: `CancelWaitCharacterDeletionJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `CancelWaitCharacterDeletionJob::RESTORE_LOBBY`.
    pub const RESTORE_LOBBY: i32 = 1;
    /// PDB: `CancelWaitCharacterDeletionJob::RESTORE_GAMEWORLD`.
    pub const RESTORE_GAMEWORLD: i32 = 2;
    /// PDB: `CancelWaitCharacterDeletionJob::FIN`.
    pub const FIN: i32 = 3;

    /// LIFT: `TASK_CANCEL_WAIT_CHARACTER_DELETION_REQ`. The literal 12 is in `work` (0x18a80).
    pub const TASK_INIT: i32 = 12;
    /// LIFT: `TASK_RESTORE_CHARACTER_OK`. The literal 111 is in `work`.
    pub const TASK_RESTORE_CHARACTER_OK: i32 = 111;
    /// LIFT: `TASK_RESTORE_CHARACTER_FAIL`. The literal 112 is in `work`.
    pub const TASK_RESTORE_CHARACTER_FAIL: i32 = 112;
    /// LIFT: `TASK_RESTORE_CHARACTER_EXPIRE`. The literal 113 is in `work` and `restoreCharacterReq`.
    pub const TASK_RESTORE_CHARACTER_EXPIRE: i32 = 113;
    /// LIFT: the result of `LobbyDB::TryCharacterRestoration`. No C++ task.
    pub const TASK_TRY_RESTORE_DONE: i32 = 1000;
    /// LIFT: the result of `LobbyDB::FinishCharacterRestoration`. No C++ task.
    pub const TASK_FINISH_RESTORE_DONE: i32 = 1001;

    /// PDB: `CancelWaitCharacterDeletionJob::CancelWaitCharacterDeletionJob` (LobbyDaemon 0x18970).
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "caller HandleLobbyLobbyGate_CancelWaitCharacterDeletionReq not ported"
        )
    )]
    pub(crate) const fn new(seam: CharacterSeam) -> Self {
        Self {
            seam,
            lgate: None,
            gamed: None,
            slotid: Id128::ZERO,
            pending: None,
        }
    }

    /// PDB: `CancelWaitCharacterDeletionJob::work` (LobbyDaemon 0x18a80).
    ///
    /// LIFT: a C++ task with a wrong parameter type reads the wrong memory. A Rust task with a wrong parameter
    /// type does nothing, and `LobbyJob::execute` ends the job.
    pub fn work(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        mut task: i32,
        mut param: TaskParam<'_>,
    ) -> bool {
        let mut result = false;
        if job.state == Self::INIT && task == Self::TASK_INIT {
            let req = match std::mem::replace(&mut param, TaskParam::None) {
                TaskParam::CancelWaitCharacterDeletionReq(req) => Some(req),
                _ => None,
            };
            result = self.init(job, owner, env, req);
            task = 0;
        }
        if job.state == Self::RESTORE_LOBBY {
            if task == 0 {
                result = self.restore(job, owner, env);
            } else if task == Self::TASK_TRY_RESTORE_DONE
                && self.pending == Some(Pending::TryRestore)
                && let TaskParam::Db(outcome) = std::mem::replace(&mut param, TaskParam::None)
            {
                result = self.restore_done(job, owner, env, outcome);
                task = 0;
            }
        }
        if job.state == Self::RESTORE_GAMEWORLD {
            return match (task, param) {
                (0, _) => self.restore_character_req(job, owner, env),
                (Self::TASK_RESTORE_CHARACTER_OK, _) => self.restore_character_ok(job, owner, env),
                (Self::TASK_FINISH_RESTORE_DONE, TaskParam::Db(outcome))
                    if self.pending == Some(Pending::FinishRestore) =>
                {
                    self.restore_character_ok_done(job, owner, env, outcome)
                }
                (Self::TASK_RESTORE_CHARACTER_FAIL, TaskParam::Short(reason)) => {
                    self.restore_character_fail(job, owner, env, Some(reason))
                }
                (Self::TASK_RESTORE_CHARACTER_FAIL, _) => self.restore_character_fail(job, owner, env, None),
                (Self::TASK_RESTORE_CHARACTER_EXPIRE, _) => self.restore_character_expire(job, owner, env),
                _ => result,
            };
        }
        result
    }

    /// PDB: `CancelWaitCharacterDeletionJob::init` (LobbyDaemon 0x18b40).
    fn init(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        param: Option<Box<CancelWaitCharacterDeletionReqParam>>,
    ) -> bool {
        if owner.state != CliState::S2_0 {
            job_log!(error, job, owner, "[job], cli-session not in lobby");
            job.transit(Self::FIN);
            return true;
        }
        let Some(req) = param else {
            job_log!(error, job, owner, "== CRASH == [job], invalid task parameter");
            job.transit(Self::FIN);
            return true;
        };
        let gate_wid = req.lgate.map_or(0, |g| g.wid);
        if req.lgate.is_none() || req.slotid.is_zero() {
            job_log!(
                error,
                job,
                owner,
                "[job], invalid parameter",
                gate_wid = gate_wid,
                slot_id = tracing::field::display(req.slotid)
            );
            return Self::init_fail(job, owner, env, &req, Reason::LOBBYLOBBYGATE_INVALID_PARAMETER);
        }
        let Some(pc) = get_character_in_slot(owner, &req.slotid) else {
            job_log!(
                error,
                job,
                owner,
                "[job], no such character",
                gate_wid = gate_wid,
                slot_id = tracing::field::display(req.slotid)
            );
            return Self::init_fail(
                job,
                owner,
                env,
                &req,
                Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_INVALID_SLOT,
            );
        };
        let wid = pc.db.belonging_world;
        let Some(world) = self.seam.game_world_registry.get(wid) else {
            job_log!(
                error,
                job,
                owner,
                "[job], world not registered",
                wid = wid,
                gate_wid = gate_wid,
                slot_id = tracing::field::display(req.slotid)
            );
            return Self::init_fail(
                job,
                owner,
                env,
                &req,
                Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_WORLD_NOT_AVAILABLE,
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
                gate_wid = gate_wid,
                slot_id = tracing::field::display(req.slotid)
            );
            return Self::init_fail(job, owner, env, &req, permit_fail_reason(error));
        }
        self.lgate = req.lgate;
        self.slotid = req.slotid;
        job_log!(
            debug,
            job,
            owner,
            "[job], init ok",
            gate_wid = gate_wid,
            slot_id = tracing::field::display(req.slotid)
        );
        job.transit(Self::RESTORE_LOBBY);
        true
    }

    /// The fail branches of `CancelWaitCharacterDeletionJob::init` (0x18b40): a fail send with
    /// `CLIENTSTATE_UNKNOWN` and `transit(FIN)`.
    fn init_fail(
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        req: &CancelWaitCharacterDeletionReqParam,
        reason: Reason,
    ) -> bool {
        send_fail(
            req.lgate,
            env,
            owner.clikey,
            &req.slotid,
            ClientState::CLIENTSTATE_UNKNOWN,
            reason,
        );
        job.transit(Self::FIN);
        true
    }

    /// PDB: `CancelWaitCharacterDeletionJob::restore` (LobbyDaemon 0x196f0). The part up to
    /// `LobbyDB::TryCharacterRestoration`.
    fn restore(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        let Some(pc) = get_character_in_slot(owner, &self.slotid) else {
            return self.no_such_character(job, owner, env, false);
        };
        match pc.try_restore() {
            Ok(call) => {
                call_lobby_db(job, owner, env, Self::TASK_TRY_RESTORE_DONE, call);
                self.pending = Some(Pending::TryRestore);
                true
            }
            Err(err) => {
                let pcid = pc.db.pcid;
                self.try_restore_fail(job, owner, env, err, pcid)
            }
        }
    }

    /// PDB: `CancelWaitCharacterDeletionJob::restore` (LobbyDaemon 0x196f0). The part after
    /// `LobbyDB::TryCharacterRestoration`.
    fn restore_done(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        self.pending = None;
        let Some(pc) = find_in_slot(owner, &self.slotid) else {
            // PARITY: the C++ step waits, so the character cannot go away. In Rust another event can remove it.
            // The job then takes the "no such character" path.
            return self.no_such_character(job, owner, env, false);
        };
        let pcid = pc.db.pcid;
        let err = pc.try_restore_done(outcome);
        if err != ErrCode::ERR_OK {
            return self.try_restore_fail(job, owner, env, err, pcid);
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], try restore ok",
            pcid = pcid,
            slot_id = tracing::field::display(self.slotid)
        );
        job.transit(Self::RESTORE_GAMEWORLD);
        true
    }

    /// The error path of `CancelWaitCharacterDeletionJob::restore` (LobbyDaemon 0x196f0).
    fn try_restore_fail(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        err: ErrCode,
        pcid: u64,
    ) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], try restore pc fail",
            error = err.0,
            pcid = pcid
        );
        self.send_fail(
            env,
            owner,
            ClientState::CLIENTSTATE_UNKNOWN,
            try_restore_fail_reason(err),
        );
        job.transit(Self::FIN);
        true
    }

    /// PDB: `CancelWaitCharacterDeletionJob::restoreCharacterReq` (LobbyDaemon 0x19ad0).
    fn restore_character_req(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        let Some(pc) = get_character_in_slot(owner, &self.slotid) else {
            return self.no_such_character(job, owner, env, false);
        };
        let (wid, pcid, state) = (pc.db.belonging_world, pc.db.pcid, pc.get_client_state());
        self.gamed = self.seam.gamedchmgr.acquire(wid);
        let Some(gamed) = self.gamed else {
            job_log!(error, job, owner, "[job], world not available", wid = wid);
            self.send_fail(
                env,
                owner,
                state,
                Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_WORLD_NOT_AVAILABLE,
            );
            job.transit(Self::FIN);
            return true;
        };
        if !gamed.send_restore_character_req(env.cx, job.id, pcid) {
            job_log!(
                error,
                job,
                owner,
                "[job], send restore character req fail",
                wid = wid,
                pcid = pcid
            );
            self.send_fail(
                env,
                owner,
                state,
                Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_WORLD_NOT_AVAILABLE,
            );
            job.transit(Self::FIN);
            return true;
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], send restore character req ok",
            wid = wid,
            pcid = pcid
        );
        true
    }

    /// PDB: `CancelWaitCharacterDeletionJob::restoreCharacterOk` (LobbyDaemon 0x19f30). The part up to
    /// `LobbyDB::FinishCharacterRestoration`.
    ///
    /// LIFT: the C++ calls `_gamed->TRecv(_tran)` to stop the transaction timer. The stand-in has no timer.
    fn restore_character_ok(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(debug, job, owner, "[job], restore ok recv");
        let Some(pc) = get_character_in_slot(owner, &self.slotid) else {
            return self.no_such_character(job, owner, env, true);
        };
        match pc.finish_restore() {
            Ok(call) => {
                call_lobby_db(job, owner, env, Self::TASK_FINISH_RESTORE_DONE, call);
                self.pending = Some(Pending::FinishRestore);
                true
            }
            Err(err) => {
                let (pcid, state) = (pc.db.pcid, pc.get_client_state());
                job_log!(
                    error,
                    job,
                    owner,
                    "[job], finish restore fail",
                    error = err.0,
                    pcid = pcid
                );
                self.send_fail(env, owner, state, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
                job.transit(Self::FIN);
                true
            }
        }
    }

    /// PDB: `CancelWaitCharacterDeletionJob::restoreCharacterOk` (LobbyDaemon 0x19f30). The part after
    /// `LobbyDB::FinishCharacterRestoration`.
    fn restore_character_ok_done(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        self.pending = None;
        let Some(pc) = find_in_slot(owner, &self.slotid) else {
            // PARITY: the C++ step waits, so the character cannot go away. In Rust another event can remove it.
            // The job then takes the "pc disappears" path.
            return self.no_such_character(job, owner, env, true);
        };
        let pcid = pc.db.pcid;
        let err = pc.finish_restore_done(outcome);
        let state = pc.get_client_state();
        if err == ErrCode::ERR_OK {
            job_log!(debug, job, owner, "[job], finish restore ok", pcid = pcid);
            if let Some(lgate) = self.lgate {
                lgate.send(
                    env.cx,
                    &LobbyLobbyGateCancelWaitCharacterDeletionOk {
                        cli_key: owner.clikey,
                        slot: self.slotid.0,
                    },
                );
            }
        } else {
            job_log!(
                error,
                job,
                owner,
                "[job], finish restore fail",
                error = err.0,
                pcid = pcid
            );
            self.send_fail(env, owner, state, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        }
        job.transit(Self::FIN);
        true
    }

    /// PDB: `CancelWaitCharacterDeletionJob::restoreCharacterFail` (LobbyDaemon 0x1a3b0).
    ///
    /// LIFT: the C++ calls `_gamed->TRecv(_tran)` to stop the transaction timer. The stand-in has no timer.
    fn restore_character_fail(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        reason: Option<i16>,
    ) -> bool {
        let Some(pc) = get_character_in_slot(owner, &self.slotid) else {
            return self.no_such_character(job, owner, env, true);
        };
        let state = pc.get_client_state();
        match reason {
            None => job_log!(error, job, owner, "== CRASH == [job], invalid parameter"),
            Some(reason) => job_log!(
                debug,
                job,
                owner,
                "[job], restore character fail recv",
                reason = reason
            ),
        }
        self.send_fail(env, owner, state, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `CancelWaitCharacterDeletionJob::restoreCharacterExpire` (LobbyDaemon 0x1a860).
    fn restore_character_expire(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], restore character req expired");
        let Some(pc) = get_character_in_slot(owner, &self.slotid) else {
            return self.no_such_character(job, owner, env, true);
        };
        let state = pc.get_client_state();
        self.send_fail(env, owner, state, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        job.transit(Self::FIN);
        true
    }

    /// LIFT: the "no such character" branch (`disappears` false) and the "pc disappears" branch (`disappears`
    /// true). The C++ repeats them.
    fn no_such_character(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        disappears: bool,
    ) -> bool {
        if disappears {
            job_log!(
                error,
                job,
                owner,
                "[job], pc disappears",
                slot_id = tracing::field::display(self.slotid)
            );
        } else {
            job_log!(
                error,
                job,
                owner,
                "[job], no such character",
                slot_id = tracing::field::display(self.slotid)
            );
        }
        self.send_fail(
            env,
            owner,
            ClientState::CLIENTSTATE_UNKNOWN,
            Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_INVALID_SLOT,
        );
        job.transit(Self::FIN);
        true
    }

    /// LIFT: `_lgate->SendCancelWaitCharacterDeletionFail(_owner->_clikey, _slotid, state, reason)`.
    fn send_fail(&self, env: &mut Env<'_, '_>, owner: &CliSession, state: ClientState, reason: Reason) {
        send_fail(self.lgate, env, owner.clikey, &self.slotid, state, reason);
    }
}

/// LIFT: `CliSession::getCharacterInSlot` (inline in the PDB), for a change of the character.
fn find_in_slot<'a>(
    owner: &'a mut CliSession,
    slotid: &Id128,
) -> Option<&'a mut crate::character::Character> {
    if slotid.is_zero() {
        return None;
    }
    owner.characters.iter_mut().find(|c| c.db.slotid == *slotid)
}

/// LIFT: the reason of the "world denied" branch of `CancelWaitCharacterDeletionJob::init` (0x18b40).
const fn permit_fail_reason(error: LobbyError) -> Reason {
    match error {
        LobbyError::LOBERR_GAMEWORLD_NOT_USABLE => {
            Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_WORLD_NOT_AVAILABLE
        }
        LobbyError::LOBERR_GAMEWORLD_CHARACTER_MANAGEMENT_NOT_ALLOWED => {
            Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_CANCEL_NOT_AVAILABLE
        }
        _ => Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
    }
}

/// LIFT: the reason of the "try restore pc fail" branch of `CancelWaitCharacterDeletionJob::restore` (0x196f0).
const fn try_restore_fail_reason(err: ErrCode) -> Reason {
    match err {
        ErrCode::ERR_BLOCKED => Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_BLOCKED,
        ErrCode::ERR_STUCK => Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_STUCK,
        _ => Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
    }
}

/// LIFT: the body of `LobbyGateChannel::SendCancelWaitCharacterDeletionFail` (card ld-session).
fn send_fail(
    lgate: Option<LobbyGateChannel>,
    env: &mut Env<'_, '_>,
    clikey: u64,
    slotid: &Id128,
    state: ClientState,
    reason: Reason,
) {
    if let Some(lgate) = lgate {
        lgate.send(
            env.cx,
            &LobbyLobbyGateCancelWaitCharacterDeletionFail {
                cli_key: clikey,
                slot: slotid.0,
                state_code: client_state_code(state),
                reason,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use bloodlib::string_util::Id128;
    use proto::lobby_lobby_gate::LobbyLobbyGateFailReason as Reason;

    use super::*;
    use crate::character::CharacterState;
    use crate::character_seam::testing::{assert_gamed_sent, db, deny_world, exec, owner, seam, start};
    use crate::character_seam::{GameWorldRegistry, GamedChannelManager};
    use crate::lobby_db_call::{DbOut, LobbyDbCall};
    use crate::lobby_job::CliSessionJobKind;
    use crate::tests::{H, Rec, at_gate, config, daemon, gate, lgate, seed, send};
    use contract::Command as _;

    const PCID: u64 = 0x100;
    fn slot() -> Id128 {
        Id128::from_halves(PCID, 0x51)
    }

    fn req() -> CancelWaitCharacterDeletionReqParam {
        CancelWaitCharacterDeletionReqParam {
            lgate: Some(lgate()),
            slotid: slot(),
        }
    }

    fn kind(seam: CharacterSeam) -> CliSessionJobKind {
        CliSessionJobKind::CancelWaitCharacterDeletion(Box::new(CancelWaitCharacterDeletionJob::new(seam)))
    }

    fn fail(clikey: u64, slotid: Id128, state_code: u8, reason: Reason) -> Rec {
        send(
            gate(),
            &LobbyLobbyGateCancelWaitCharacterDeletionFail {
                cli_key: clikey,
                slot: slotid.0,
                state_code,
                reason,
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

    /// A daemon and a lobby session with the character 0x100 in the given state. Starts the job with `r`.
    fn begin_with(
        s: CharacterSeam,
        state: CharacterState,
        r: CancelWaitCharacterDeletionReqParam,
    ) -> (H, u64, u64, Vec<Rec>) {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, CliState::S2_0, at_gate());
        set_pc_state(&mut h, clikey, state);
        let (jobid, rec) = start(
            &mut h,
            clikey,
            kind(s),
            CancelWaitCharacterDeletionJob::TASK_INIT,
            TaskParam::CancelWaitCharacterDeletionReq(Box::new(r)),
        );
        (h, clikey, jobid, rec)
    }

    fn begin(s: CharacterSeam, state: CharacterState) -> (H, u64, u64, Vec<Rec>) {
        begin_with(s, state, req())
    }

    /// A job that waits for the result of `TryCharacterRestoration`.
    fn at_try_restore(s: CharacterSeam) -> (H, u64, u64) {
        let (h, clikey, jobid, rec) = begin(s, CharacterState::IN_WAIT_DELETE);
        let call = LobbyDbCall::TryCharacterRestoration { pcid: PCID };
        assert_eq!(
            rec,
            vec![db(
                clikey,
                jobid,
                CancelWaitCharacterDeletionJob::TASK_TRY_RESTORE_DONE,
                call
            )]
        );
        assert_eq!(
            waits(&h, jobid),
            Some(CancelWaitCharacterDeletionJob::RESTORE_LOBBY)
        );
        (h, clikey, jobid)
    }

    /// A job that waits for the game world (the character is in `IN_TRY_RESTORE`).
    fn at_gamed() -> (H, u64, u64) {
        let (mut h, clikey, jobid) = at_try_restore(seam());
        let rec = exec(
            &mut h,
            jobid,
            CancelWaitCharacterDeletionJob::TASK_TRY_RESTORE_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_gamed_sent(&rec, proto::lobby_game::LobbyGameRestoreCharacterReq::CMD);
        assert_eq!(
            waits(&h, jobid),
            Some(CancelWaitCharacterDeletionJob::RESTORE_GAMEWORLD)
        );
        assert_eq!(pc_state(&mut h, clikey), Some(CharacterState::IN_TRY_RESTORE));
        (h, clikey, jobid)
    }

    /// A job that waits for the result of `FinishCharacterRestoration`.
    fn at_finish() -> (H, u64, u64) {
        let (mut h, clikey, jobid) = at_gamed();
        let rec = exec(
            &mut h,
            jobid,
            CancelWaitCharacterDeletionJob::TASK_RESTORE_CHARACTER_OK,
            TaskParam::None,
        );
        let call = LobbyDbCall::FinishCharacterRestoration { pcid: PCID };
        assert_eq!(
            rec,
            vec![db(
                clikey,
                jobid,
                CancelWaitCharacterDeletionJob::TASK_FINISH_RESTORE_DONE,
                call
            )]
        );
        (h, clikey, jobid)
    }

    const STUCK: u8 = 3;

    // init

    #[test]
    fn init_session_not_in_lobby_ends_with_no_send() {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, CliState::S3_1, at_gate());
        let (jobid, rec) = start(
            &mut h,
            clikey,
            kind(seam()),
            CancelWaitCharacterDeletionJob::TASK_INIT,
            TaskParam::CancelWaitCharacterDeletionReq(Box::new(req())),
        );
        assert_eq!(rec, vec![]);
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_invalid_task_parameter_ends_with_no_send() {
        for (task, param) in [
            (CancelWaitCharacterDeletionJob::TASK_INIT, TaskParam::None),
            (
                CancelWaitCharacterDeletionJob::TASK_RESTORE_CHARACTER_OK,
                TaskParam::CancelWaitCharacterDeletionReq(Box::new(req())),
            ),
        ] {
            let mut h = daemon(&config());
            let clikey = seed(&mut h, CliState::S2_0, at_gate());
            let (jobid, rec) = start(&mut h, clikey, kind(seam()), task, param);
            assert_eq!(rec, vec![]);
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn init_zero_slot_sends_invalid_parameter() {
        let r = CancelWaitCharacterDeletionReqParam {
            slotid: Id128::ZERO,
            ..req()
        };
        let (h, clikey, jobid, rec) = begin_with(seam(), CharacterState::IN_WAIT_DELETE, r);
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                Id128::ZERO,
                0,
                Reason::LOBBYLOBBYGATE_INVALID_PARAMETER
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_no_gate_ends_with_no_send() {
        let r = CancelWaitCharacterDeletionReqParam { lgate: None, ..req() };
        let (h, _, jobid, rec) = begin_with(seam(), CharacterState::IN_WAIT_DELETE, r);
        assert_eq!(rec, vec![]);
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_no_such_character_sends_invalid_slot() {
        let other = Id128::from_halves(0x999, 0x51);
        let r = CancelWaitCharacterDeletionReqParam {
            slotid: other,
            ..req()
        };
        let (h, clikey, jobid, rec) = begin_with(seam(), CharacterState::IN_WAIT_DELETE, r);
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                other,
                0,
                Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_INVALID_SLOT
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_world_not_registered_sends_world_not_available() {
        let mut s = seam();
        s.game_world_registry = GameWorldRegistry::new();
        let (mut h, clikey, jobid, rec) = begin(s, CharacterState::IN_WAIT_DELETE);
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                slot(),
                0,
                Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_WORLD_NOT_AVAILABLE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
        assert_eq!(pc_state(&mut h, clikey), Some(CharacterState::IN_WAIT_DELETE));
    }

    #[test]
    fn init_world_denied_maps_each_error() {
        for (error, reason) in [
            (
                LobbyError::LOBERR_GAMEWORLD_NOT_USABLE,
                Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_WORLD_NOT_AVAILABLE,
            ),
            (
                LobbyError::LOBERR_GAMEWORLD_CHARACTER_MANAGEMENT_NOT_ALLOWED,
                Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_CANCEL_NOT_AVAILABLE,
            ),
        ] {
            let mut s = seam();
            deny_world(&mut s, error);
            let (h, clikey, jobid, rec) = begin(s, CharacterState::IN_WAIT_DELETE);
            assert_eq!(rec, vec![fail(clikey, slot(), 0, reason)], "{error:?}");
            assert_eq!(waits(&h, jobid), None);
        }
    }

    // restore

    #[test]
    fn restore_stuck_sends_stuck() {
        for state in [CharacterState::IN_TRY_DELETE, CharacterState::IN_TRY_RESTORE] {
            let (h, clikey, jobid, rec) = begin(seam(), state);
            assert_eq!(
                rec,
                vec![fail(
                    clikey,
                    slot(),
                    0,
                    Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_STUCK
                )]
            );
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn restore_invalid_state_sends_system_error() {
        let (h, clikey, jobid, rec) = begin(seam(), CharacterState::IN_NORMAL);
        assert_eq!(
            rec,
            vec![fail(clikey, slot(), 0, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn try_restore_fail_reason_maps_each_code() {
        assert_eq!(
            try_restore_fail_reason(ErrCode::ERR_BLOCKED),
            Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_BLOCKED
        );
        assert_eq!(
            try_restore_fail_reason(ErrCode::ERR_STUCK),
            Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_STUCK
        );
        assert_eq!(
            try_restore_fail_reason(ErrCode::ERR_DB_ERROR),
            Reason::LOBBYLOBBYGATE_SYSTEM_ERROR
        );
    }

    #[test]
    fn restore_db_fail_sends_system_error() {
        let (mut h, clikey, jobid) = at_try_restore(seam());
        let rec = exec(
            &mut h,
            jobid,
            CancelWaitCharacterDeletionJob::TASK_TRY_RESTORE_DONE,
            TaskParam::Db(Err(-1)),
        );
        assert_eq!(
            rec,
            vec![fail(clikey, slot(), 0, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
        assert_eq!(pc_state(&mut h, clikey), Some(CharacterState::IN_WAIT_DELETE));
    }

    #[test]
    fn restore_db_done_pc_gone_sends_invalid_slot() {
        let (mut h, clikey, jobid) = at_try_restore(seam());
        remove_pc(&mut h, clikey);
        let rec = exec(
            &mut h,
            jobid,
            CancelWaitCharacterDeletionJob::TASK_TRY_RESTORE_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                slot(),
                0,
                Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_INVALID_SLOT
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    // restoreCharacterReq

    #[test]
    fn restore_character_req_no_gamed_sends_world_not_available() {
        // The restore req has a fixed size, so its send does not fail. Only the "no gamed" branch is reachable.
        {
            let mut s = seam();
            s.gamedchmgr = GamedChannelManager::new();
            let (mut h, clikey, jobid) = at_try_restore(s);
            let rec = exec(
                &mut h,
                jobid,
                CancelWaitCharacterDeletionJob::TASK_TRY_RESTORE_DONE,
                TaskParam::Db(Ok(DbOut::None)),
            );
            assert_eq!(
                rec,
                vec![fail(
                    clikey,
                    slot(),
                    STUCK,
                    Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_WORLD_NOT_AVAILABLE
                )]
            );
            assert_eq!(waits(&h, jobid), None);
            // The C++ does not undo `IN_TRY_RESTORE`.
            assert_eq!(pc_state(&mut h, clikey), Some(CharacterState::IN_TRY_RESTORE));
        }
    }

    // restoreCharacterOk

    #[test]
    fn restore_character_ok_finishes_and_sends_ok() {
        let (mut h, clikey, jobid) = at_finish();
        let rec = exec(
            &mut h,
            jobid,
            CancelWaitCharacterDeletionJob::TASK_FINISH_RESTORE_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(
            rec,
            vec![send(
                gate(),
                &LobbyLobbyGateCancelWaitCharacterDeletionOk {
                    cli_key: clikey,
                    slot: slot().0,
                }
            )]
        );
        assert_eq!(waits(&h, jobid), None);
        assert_eq!(pc_state(&mut h, clikey), Some(CharacterState::IN_NORMAL));
    }

    #[test]
    fn restore_character_ok_db_fail_sends_system_error() {
        let (mut h, clikey, jobid) = at_finish();
        let rec = exec(
            &mut h,
            jobid,
            CancelWaitCharacterDeletionJob::TASK_FINISH_RESTORE_DONE,
            TaskParam::Db(Err(-1)),
        );
        assert_eq!(
            rec,
            vec![fail(clikey, slot(), STUCK, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn restore_character_ok_db_done_pc_gone_sends_invalid_slot() {
        let (mut h, clikey, jobid) = at_finish();
        remove_pc(&mut h, clikey);
        let rec = exec(
            &mut h,
            jobid,
            CancelWaitCharacterDeletionJob::TASK_FINISH_RESTORE_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                slot(),
                0,
                Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_INVALID_SLOT
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn restore_character_ok_invalid_state_sends_system_error() {
        let (mut h, clikey, jobid) = at_gamed();
        set_pc_state(&mut h, clikey, CharacterState::IN_NORMAL);
        let rec = exec(
            &mut h,
            jobid,
            CancelWaitCharacterDeletionJob::TASK_RESTORE_CHARACTER_OK,
            TaskParam::None,
        );
        assert_eq!(
            rec,
            vec![fail(clikey, slot(), 1, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    /// The "pc disappears" branch of `restoreCharacterOk`, `restoreCharacterFail` and `restoreCharacterExpire`.
    #[test]
    fn gamed_reply_pc_gone_sends_invalid_slot() {
        for (task, param) in [
            (
                CancelWaitCharacterDeletionJob::TASK_RESTORE_CHARACTER_OK,
                TaskParam::None,
            ),
            (
                CancelWaitCharacterDeletionJob::TASK_RESTORE_CHARACTER_FAIL,
                TaskParam::Short(5),
            ),
            (
                CancelWaitCharacterDeletionJob::TASK_RESTORE_CHARACTER_EXPIRE,
                TaskParam::None,
            ),
        ] {
            let (mut h, clikey, jobid) = at_gamed();
            remove_pc(&mut h, clikey);
            let rec = exec(&mut h, jobid, task, param);
            assert_eq!(
                rec,
                vec![fail(
                    clikey,
                    slot(),
                    0,
                    Reason::LOBBYLOBBYGATE_CANCELWAITCHARACTERDELETIONFAILREASON_INVALID_SLOT
                )],
                "task {task}"
            );
            assert_eq!(waits(&h, jobid), None);
        }
    }

    // restoreCharacterFail and restoreCharacterExpire

    #[test]
    fn restore_character_fail_and_expire_send_system_error() {
        for (task, param) in [
            (
                CancelWaitCharacterDeletionJob::TASK_RESTORE_CHARACTER_FAIL,
                TaskParam::Short(5),
            ),
            (
                CancelWaitCharacterDeletionJob::TASK_RESTORE_CHARACTER_FAIL,
                TaskParam::None,
            ),
            (
                CancelWaitCharacterDeletionJob::TASK_RESTORE_CHARACTER_EXPIRE,
                TaskParam::None,
            ),
        ] {
            let (mut h, clikey, jobid) = at_gamed();
            let rec = exec(&mut h, jobid, task, param);
            assert_eq!(
                rec,
                vec![fail(clikey, slot(), STUCK, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)],
                "task {task}"
            );
            assert_eq!(waits(&h, jobid), None);
            assert_eq!(pc_state(&mut h, clikey), Some(CharacterState::IN_TRY_RESTORE));
        }
    }

    // work

    #[test]
    fn work_unknown_task_ends_with_no_send() {
        let (mut h, _, jobid) = at_gamed();
        let rec = exec(
            &mut h,
            jobid,
            CancelWaitCharacterDeletionJob::TASK_FINISH_RESTORE_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(rec, vec![]);
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn permit_fail_reason_maps_each_error() {
        assert_eq!(
            permit_fail_reason(LobbyError::LOBERR_GAMEWORLD_NEW_ACCOUNT_CHARACTER_CREATION_NOT_ALLOWED),
            Reason::LOBBYLOBBYGATE_SYSTEM_ERROR
        );
    }
}
