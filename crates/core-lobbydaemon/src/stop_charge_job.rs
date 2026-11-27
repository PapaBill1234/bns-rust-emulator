//! The stop of a charge for a game world. C++ file: `StopChargeJob.cpp`.

use crate::Env;
use crate::cli_session::CliSession;
use crate::gamed_channel_stub::{GamedChannelStub, GamedSend};
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::np_service_channel::NpLobbyJobTransaction;

/// PDB: `StopChargeJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct StopChargeJob {
    /// PDB: `_gamed`.
    gamed: GamedChannelStub,
    /// PDB: `_gametid`.
    gametid: u64,
    /// PDB: `_pcid`.
    pcid: u64,
    /// PDB: `_chargeKey` (`wchar_t[65]`).
    charge_key: String,
}

impl StopChargeJob {
    /// PDB: `StopChargeJob::_def` (LobbyDaemon 0x201990).
    /// PDB: `StopChargeJob::GetDefinition` (LobbyDaemon 0x77c90) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 17,
        fin: Self::FIN,
        desc: "StopChargeJob",
    };

    /// PDB: `StopChargeJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `StopChargeJob::STOP_CHARGE`.
    pub const STOP_CHARGE: i32 = 1;
    /// PDB: `StopChargeJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task of the job. The literal 121 is in `StopChargeJob::work` (0x77f50).
    pub const TASK_INIT: i32 = 121;
    /// LIFT: the task "the NP side answered". The literal 56 is in `work` and in `Handle_SrvCharge_Stop`.
    pub const TASK_RESPONSE: i32 = 56;
    /// LIFT: the task "the NP side did not answer". The literal 57 is in `work` and in `requestChargeStop`.
    pub const TASK_EXPIRE: i32 = 57;

    /// PDB: `StopChargeJob::Initialize` (LobbyDaemon 0x77dc0).
    ///
    /// LIFT: the C++ constructor (inlined in the gamed packet handler, 0x8b9b0) and `Initialize` are one
    /// function. The function gives no job when `Initialize` gives false.
    ///
    /// BUG(fixed): 0x77dc0: `wcscpy_s(_chargeKey, 65, ..)` stops the process when the key has more than 64
    /// characters. Fix: the job keeps the first 64 characters. Client sees: same (the key has at most 64).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller LobbyGamePacketHandler (0x8b9b0) not ported")
    )]
    pub(crate) fn initialize(
        owner: &CliSession,
        gamed: Option<GamedChannelStub>,
        tid: u64,
        pcid: u64,
        charge_key: Option<&str>,
    ) -> Option<Self> {
        match (gamed, charge_key) {
            (Some(gamed), Some(key)) if !key.is_empty() => Some(Self {
                gamed,
                gametid: tid,
                pcid,
                charge_key: key.chars().take(64).collect(),
            }),
            _ => {
                tracing::error!(
                    job_type = Self::DEF.r#type,
                    cli_key = owner.clikey,
                    cli_state = %owner.state,
                    gamed_channel = ?gamed,
                    tid,
                    pcid,
                    charge_key = charge_key.unwrap_or(""),
                    "[job], init fail; invalid parameter"
                );
                None
            }
        }
    }

    /// PDB: `StopChargeJob::work` (LobbyDaemon 0x77f50).
    pub fn work(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        task: i32,
        param: TaskParam<'_>,
    ) -> bool {
        let mut result = false;
        let mut task = task;
        if job.state == Self::INIT && task == Self::TASK_INIT {
            result = self.init(job, owner);
            task = 0;
        }
        if job.state == Self::STOP_CHARGE {
            match task {
                0 => return self.request_charge_stop(job, owner, env),
                Self::TASK_RESPONSE => return self.response_charge_stop(job, owner, env, param),
                Self::TASK_EXPIRE => return self.expire_charge_stop(job, owner, env),
                _ => {}
            }
        }
        result
    }

    /// PDB: `StopChargeJob::init` (LobbyDaemon 0x77fd0).
    fn init(&mut self, job: &mut LobbyJob, owner: &mut CliSession) -> bool {
        job_log!(
            debug,
            job,
            owner,
            "[job], init param",
            wid = self.gamed.wid,
            game_tid = self.gametid,
            pcid = self.pcid,
            charge_key = self.charge_key.as_str()
        );
        let next = if let Some(owner_key) = owner.charge_key.clone() {
            if owner_key != self.charge_key {
                job_log!(
                    debug,
                    job,
                    owner,
                    "[job], charge-key changed",
                    owner = owner_key.as_str(),
                    requested = self.charge_key.as_str()
                );
                self.charge_key = owner_key;
            }
            owner.set_charge_key(None);
            if owner.pc_cafe_charged {
                owner.on_pc_cafe_charge_stop();
            }
            Self::STOP_CHARGE
        } else {
            job_log!(error, job, owner, "[job], cli-session not charged");
            self.send_fail(42);
            Self::FIN
        };
        job.transit(next);
        true
    }

    // LIFT: no PDB name. `_gamed->SendStopChargeFail(_gametid, error)`.
    fn send_fail(&self, error: i16) {
        self.gamed.send(GamedSend::StopChargeFail {
            tid: self.gametid,
            error,
        });
    }

    /// PDB: `StopChargeJob::requestChargeStop` (LobbyDaemon 0x78290).
    ///
    /// BUG(fixed): 0x78290: the C++ does not test `_gameServChannel` for null, so a daemon with no NP link
    /// crashes. Fix: with no NP link the send fails and the job takes the "unsent" path. Client sees: a stop
    /// charge fail (error 2), not a lost world link.
    fn request_charge_stop(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        let tran = Some(NpLobbyJobTransaction::set(job, Self::TASK_EXPIRE));
        if !env
            .np
            .send_request_charge_stop(env.cx, tran, owner.acb.user_id, owner.ipv4, &self.charge_key)
        {
            job_log!(error, job, owner, "[job], req charge stop fail; unsent");
            self.send_fail(2);
            job.transit(Self::FIN);
        }
        true
    }

    /// PDB: `StopChargeJob::responseChargeStop` (LobbyDaemon 0x78430).
    fn response_charge_stop(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        let TaskParam::Np(msg) = param else {
            job_log!(error, job, owner, "[job], null param");
            self.send_fail(2);
            job.transit(Self::FIN);
            return true;
        };
        if msg.is_success() {
            owner.complete_request_charge_stop(env, true);
            self.gamed.send(GamedSend::StopChargeOk { tid: self.gametid });
            job_log!(debug, job, owner, "[job], stop charge ok");
        } else {
            job_log!(
                error,
                job,
                owner,
                "[job], stop charge fail",
                np_tid = msg.txn_id,
                cmd = msg.command.0,
                msg_type = tracing::field::debug(msg.message_type),
                status_code = msg.status_code,
                reason = msg.reason_text(),
                error_code = msg.error_code
            );
            owner.complete_request_charge_stop(env, false);
            let error = match msg.error_code {
                4100 => 43,
                4104 => 44,
                _ => 1,
            };
            self.send_fail(error);
        }
        job.transit(Self::FIN);
        true
    }

    /// PDB: `StopChargeJob::expireChargeStop` (LobbyDaemon 0x78790).
    fn expire_charge_stop(&self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], stop charge expired");
        owner.complete_request_charge_stop(env, false);
        self.send_fail(2);
        job.transit(Self::FIN);
        true
    }
}
