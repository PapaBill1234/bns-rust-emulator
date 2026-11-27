//! The abandon of a charge for a game world. C++ file: `AbandonChargeJob.cpp`.

use crate::Env;
use crate::cli_session::CliSession;
use crate::lobby_job::{LobbyJob, LobbyJobDef, job_log};
use crate::lobby_predefine::CliState;
use crate::np_service_channel::NpLobbyJobTransaction;

/// PDB: `AbandonChargeJob`.
///
/// LIFT: the member `_clikey` is not in the Rust struct. The inlined constructor (0x8be60) does not set it, and
/// no ported code reads it.
#[derive(Debug, PartialEq, Eq)]
pub struct AbandonChargeJob {
    /// PDB: `_pcid`.
    pcid: u64,
    /// PDB: `_chargeKey` (`wchar_t[65]`).
    charge_key: String,
}

impl AbandonChargeJob {
    /// PDB: `AbandonChargeJob::_def` (LobbyDaemon 0x2020e0).
    /// PDB: `AbandonChargeJob::GetDefinition` (LobbyDaemon 0x4f70) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 18,
        fin: Self::FIN,
        desc: "AbandonChargeJob",
    };

    /// PDB: `AbandonChargeJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `AbandonChargeJob::ABANDON_CHARGE`.
    pub const ABANDON_CHARGE: i32 = 1;
    /// PDB: `AbandonChargeJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task of the job. The literal 122 is in `AbandonChargeJob::work` (0x5220).
    pub const TASK_INIT: i32 = 122;
    /// LIFT: the task "the NP side answered". The literal 58 is in `work` and in `Handle_SrvCharge_Abandon`.
    pub const TASK_RESPONSE: i32 = 58;
    /// LIFT: the task "the NP side did not answer". The literal 59 is in `work`.
    pub const TASK_EXPIRE: i32 = 59;
    /// LIFT: the task that `requestChargeAbandon` gives to the transaction. The literal 57 is in 0x54a0.
    ///
    /// PARITY: 57 is the expire task of `StopChargeJob`, not of this job. An expiry of the abandon request
    /// matches no task in `work`. So `work` gives false and the job ends with no log.
    pub const TASK_TRANSACTION: i32 = 57;

    /// PDB: `AbandonChargeJob::Initialize` (LobbyDaemon 0x50d0).
    ///
    /// LIFT: the C++ constructor (inlined in the gamed packet handler, 0x8be60) and `Initialize` are one
    /// function. The function gives no job when `Initialize` gives false.
    ///
    /// BUG(fixed): 0x50d0: `wcscpy_s(_chargeKey, 65, ..)` stops the process when the key has more than 64
    /// characters. Fix: the job keeps the first 64 characters. Client sees: same (the key has at most 64).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller LobbyGamePacketHandler (0x8be60) not ported")
    )]
    pub(crate) fn initialize(owner: &CliSession, pcid: u64, charge_key: Option<&str>) -> Option<Self> {
        match charge_key {
            Some(key) if !key.is_empty() => Some(Self {
                pcid,
                charge_key: key.chars().take(64).collect(),
            }),
            _ => {
                tracing::error!(
                    job_type = Self::DEF.r#type,
                    cli_key = owner.clikey,
                    cli_state = %owner.state,
                    pcid,
                    charge_key = charge_key.unwrap_or("null"),
                    "[job], init fail; invalid parameter"
                );
                None
            }
        }
    }

    /// PDB: `AbandonChargeJob::work` (LobbyDaemon 0x5220).
    pub fn work(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        task: i32,
    ) -> bool {
        let mut result = false;
        let mut task = task;
        if job.state == Self::INIT && task == Self::TASK_INIT {
            result = self.init(job, owner);
            task = 0;
        }
        if job.state == Self::ABANDON_CHARGE {
            match task {
                0 => return self.request_charge_abandon(job, owner, env),
                // ❓ `responseChargeAbandon` (0x5690) and `expireChargeAbandon` (0x5b10) are LIFT_STUBs in the
                // lift. Their bodies start a `KickJob`. Only IDA can give the bodies. The stand-in gives false,
                // so the job ends.
                Self::TASK_RESPONSE | Self::TASK_EXPIRE => {
                    job_log!(
                        error,
                        job,
                        owner,
                        "[job], abandon charge response; not ported",
                        task = task
                    );
                    return false;
                }
                _ => {}
            }
        }
        result
    }

    /// PDB: `AbandonChargeJob::init` (LobbyDaemon 0x52a0).
    fn init(&self, job: &mut LobbyJob, owner: &CliSession) -> bool {
        job_log!(
            debug,
            job,
            owner,
            "[job], init param",
            pcid = self.pcid,
            charge_key = self.charge_key.as_str()
        );
        let next = if owner.state == CliState::S4_0 {
            job_log!(debug, job, owner, "[job], init ok");
            Self::ABANDON_CHARGE
        } else {
            job_log!(error, job, owner, "[job], init fail; state not in world");
            Self::FIN
        };
        job.transit(next);
        true
    }

    /// PDB: `AbandonChargeJob::requestChargeAbandon` (LobbyDaemon 0x54a0).
    ///
    /// BUG(fixed): 0x54a0: the C++ does not test `_gameServChannel` for null, so a daemon with no NP link
    /// crashes. Fix: with no NP link the send fails and the job takes the "unsent" path. Client sees: no
    /// abandon, not a lost world link.
    fn request_charge_abandon(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        let tran = Some(NpLobbyJobTransaction::set(job, Self::TASK_TRANSACTION));
        if env
            .np
            .send_request_charge_abandon(env.cx, tran, owner.acb.user_id, &self.charge_key)
        {
            job_log!(debug, job, owner, "[job], req charge abandon ok");
        } else {
            job_log!(error, job, owner, "[job], req charge abandon fail; unsent");
            job.transit(Self::FIN);
        }
        true
    }
}
