//! The charge information for a client at a lobby gate. C++ file: `GetChargeInfoJob.cpp`.

use proto::lobby_lobby_gate::LobbyLobbyGateFailReason;

use crate::Env;
use crate::cli_session::CliSession;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, job_log};
use crate::lobby_predefine::CliState;
use crate::np_service_channel::NpLobbyJobTransaction;

/// PDB: `GetChargeInfoJob`.
///
/// LIFT: the member `_clikey` is not in the Rust struct. The constructor does not set it, and no ported code
/// reads it.
#[derive(Debug, PartialEq, Eq)]
pub struct GetChargeInfoJob {
    /// PDB: `_lgate`.
    lgate: Option<LobbyGateChannel>,
}

impl GetChargeInfoJob {
    /// PDB: `GetChargeInfoJob::_def` (LobbyDaemon 0x201cd0).
    /// PDB: `GetChargeInfoJob::GetDefinition` (LobbyDaemon 0x50550) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 19,
        fin: Self::FIN,
        desc: "GetChargeInfoJob",
    };

    /// PDB: `GetChargeInfoJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `GetChargeInfoJob::GET_CHARGE_INFO`.
    pub const GET_CHARGE_INFO: i32 = 1;
    /// PDB: `GetChargeInfoJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task of the job. The literal 17 is in `GetChargeInfoJob::work` (0x506e0).
    pub const TASK_INIT: i32 = 17;
    /// LIFT: the task "the NP side answered". The literal 52 is in `work` and in `Handle_SrvCharge_GetInfo`.
    pub const TASK_RESPONSE: i32 = 52;
    /// LIFT: the task "the NP side did not answer". The literal 53 is in `work` and in `requestChargeGetInfo`.
    pub const TASK_EXPIRE: i32 = 53;

    /// LIFT: the C++ constructor `GetChargeInfoJob::GetChargeInfoJob` (0x50630). It is not in this card.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller LobbyLobbyGatePacketHandler not ported")
    )]
    pub(crate) const fn new(lgate: Option<LobbyGateChannel>) -> Self {
        Self { lgate }
    }

    /// PDB: `GetChargeInfoJob::work` (LobbyDaemon 0x506e0).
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
        if job.state == Self::GET_CHARGE_INFO {
            match task {
                0 => return self.request_charge_get_info(job, owner, env),
                // ❓ `responseChargeGetInfo` (0x50c30) is a LIFT_STUB in the lift. Its body builds the charge
                // information packet for the gate. Only IDA can give the body. The stand-in gives false, so the
                // job ends.
                Self::TASK_RESPONSE => {
                    job_log!(error, job, owner, "[job], charge get info response; not ported");
                    return false;
                }
                Self::TASK_EXPIRE => return self.expire_charge_get_info(job, owner, env),
                _ => {}
            }
        }
        result
    }

    /// PDB: `GetChargeInfoJob::init` (LobbyDaemon 0x50760).
    fn init(&self, job: &mut LobbyJob, owner: &CliSession) -> bool {
        if owner.state != CliState::S2_0 {
            job_log!(error, job, owner, "[job], init fail; cli-session not in lobby");
            job.transit(Self::FIN);
            return true;
        }
        let Some(lgate) = self.lgate else {
            job_log!(error, job, owner, "[job], init fail; invalid parameter");
            job.transit(Self::FIN);
            return true;
        };
        job_log!(debug, job, owner, "[job], init ok", wid = lgate.get_wid());
        job.transit(Self::GET_CHARGE_INFO);
        true
    }

    // LIFT: no PDB name. `_lgate->SendGetChargeInfoFail(_owner->_clikey, 2)`. The job is in `GET_CHARGE_INFO`,
    // so `_lgate` is not null.
    fn send_fail(&self, env: &mut Env<'_, '_>, clikey: u64) {
        if let Some(lgate) = self.lgate {
            lgate.send_get_charge_info_fail(
                env.cx,
                clikey,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            );
        }
    }

    /// PDB: `GetChargeInfoJob::requestChargeGetInfo` (LobbyDaemon 0x50970).
    fn request_charge_get_info(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        if !env.np.is_available() {
            job_log!(
                error,
                job,
                owner,
                "[job], req charge get info fail; np game-service channel not available"
            );
            self.send_fail(env, owner.clikey);
            return false;
        }
        let tran = Some(NpLobbyJobTransaction::set(job, Self::TASK_EXPIRE));
        if !env
            .np
            .send_request_charge_get_info(env.cx, tran, owner.acb.user_id, owner.ipv4)
        {
            job_log!(error, job, owner, "[job], req charge get info fail; send fail");
            self.send_fail(env, owner.clikey);
            return false;
        }
        job_log!(debug, job, owner, "[job], request charge get info sent");
        true
    }

    /// PDB: `GetChargeInfoJob::expireChargeGetInfo` (LobbyDaemon 0x51360).
    fn expire_charge_get_info(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], charge get info expired");
        self.send_fail(env, owner.clikey);
        job.transit(Self::FIN);
        true
    }
}
