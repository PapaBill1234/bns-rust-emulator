//! The start of a charge for a game world. C++ file: `StartChargeJob.cpp`.

use crate::Env;
use crate::cli_session::CliSession;
use crate::gamed_channel_stub::{GamedChannelStub, GamedSend, short};
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;
use crate::np_service_channel::{NpLobbyJobTransaction, NpMessageBody, ResponseChargeStart};

/// PDB: `StartChargeJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct StartChargeJob {
    /// PDB: `_gamed`.
    gamed: GamedChannelStub,
    /// PDB: `_gametid`.
    gametid: u64,
    /// PDB: `_pcid`.
    pcid: u64,
}

impl StartChargeJob {
    /// PDB: `StartChargeJob::_def` (LobbyDaemon 0x2019d0).
    /// PDB: `StartChargeJob::GetDefinition` (LobbyDaemon 0x75570) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 16,
        fin: Self::FIN,
        desc: "StartChargeJob",
    };

    /// PDB: `StartChargeJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `StartChargeJob::START_CHARGE`.
    pub const START_CHARGE: i32 = 1;
    /// PDB: `StartChargeJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task of the job. The literal 120 is in `StartChargeJob::work` (0x757b0).
    pub const TASK_INIT: i32 = 120;
    /// LIFT: the task "the NP side answered". The literal 54 is in `work` and in `Handle_SrvCharge_Start`.
    pub const TASK_RESPONSE: i32 = 54;
    /// LIFT: the task "the NP side did not answer". The literal 55 is in `work` and in `requestStartCharge`.
    pub const TASK_EXPIRE: i32 = 55;

    /// PDB: `StartChargeJob::Initialize` (LobbyDaemon 0x756a0).
    ///
    /// LIFT: the C++ constructor (inlined in the gamed packet handler, 0x8b5b0) and `Initialize` are one
    /// function. The function gives no job when `Initialize` gives false.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller LobbyGamePacketHandler (0x8b5b0) not ported")
    )]
    pub(crate) fn initialize(
        owner: &CliSession,
        gamed: Option<GamedChannelStub>,
        tid: u64,
        pcid: u64,
    ) -> Option<Self> {
        let Some(gamed) = gamed else {
            tracing::error!(
                job_type = Self::DEF.r#type,
                cli_key = owner.clikey,
                cli_state = %owner.state,
                "[job], init fail; invalid parameter"
            );
            return None;
        };
        Some(Self {
            gamed,
            gametid: tid,
            pcid,
        })
    }

    /// PDB: `StartChargeJob::work` (LobbyDaemon 0x757b0).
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
        if job.state == Self::START_CHARGE {
            match task {
                0 => return self.request_start_charge(job, owner, env),
                Self::TASK_RESPONSE => return self.response_start_charge(job, owner, env, param),
                Self::TASK_EXPIRE => return self.expire_start_charge(job, owner),
                _ => {}
            }
        }
        result
    }

    /// PDB: `StartChargeJob::init` (LobbyDaemon 0x75830).
    fn init(&self, job: &mut LobbyJob, owner: &CliSession) -> bool {
        job_log!(
            debug,
            job,
            owner,
            "[job], init param",
            wid = self.gamed.wid,
            game_tid = self.gametid,
            pcid = self.pcid
        );
        let next = if owner.state == CliState::S4_0 {
            job_log!(debug, job, owner, "[job], init ok");
            Self::START_CHARGE
        } else {
            job_log!(error, job, owner, "[job], cli-session not in game-world");
            self.send_fail(6);
            Self::FIN
        };
        job.transit(next);
        true
    }

    // LIFT: no PDB name. `_gamed->SendStartChargeFail(_gametid, error)`.
    fn send_fail(&self, error: i16) {
        self.gamed.send(GamedSend::StartChargeFail {
            tid: self.gametid,
            error,
        });
    }

    /// PDB: `StartChargeJob::requestStartCharge` (LobbyDaemon 0x75a60).
    ///
    /// BUG(fixed): 0x75a60: the C++ does not test `_gameServChannel` for null, so a daemon with no NP link
    /// crashes. Fix: with no NP link the send fails and the job takes the "unsent" path. Client sees: a start
    /// charge fail (error 2), not a lost world link.
    fn request_start_charge(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        let tran = Some(NpLobbyJobTransaction::set(job, Self::TASK_EXPIRE));
        if !env
            .np
            .send_request_charge_start(env.cx, tran, owner.acb.user_id, owner.ipv4, self.gamed.wid)
        {
            job_log!(error, job, owner, "[job], req charge start fail; unsent");
            self.send_fail(2);
            job.transit(Self::FIN);
        }
        true
    }

    /// PDB: `StartChargeJob::responseStartCharge` (LobbyDaemon 0x75c10).
    ///
    /// LIFT: a response with no `ChargeStart` body (the NP codec gave none) reads as the zero struct.
    fn response_start_charge(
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
        let zero;
        let res: &ResponseChargeStart = if let NpMessageBody::ChargeStart(res) = &msg.body {
            res
        } else {
            zero = ResponseChargeStart::default();
            &zero
        };
        if msg.is_success() {
            if owner.state == CliState::S4_0 {
                owner.set_charge_key(Some(&res.charge_key));
                let base_type = i8::from(res.charge_base_type != 1) + 1;
                if res.charge_base_type != 1 {
                    owner.on_pc_cafe_charge_start();
                }
                self.gamed.send(GamedSend::StartChargeOk {
                    tid: self.gametid,
                    charge_key: res.charge_key.clone(),
                    // PARITY: the C++ gives the `unsigned int` as a `long`.
                    remain_play_time: res.remain_play_time.cast_signed(),
                    base_type,
                    item_id: res.item_id,
                    // PARITY: the C++ cuts the reservations to a `short`.
                    reservations: short(res.reservations.cast_signed()),
                });
                job_log!(
                    debug,
                    job,
                    owner,
                    "[job], start charge ok",
                    charge_key = res.charge_key.as_str(),
                    item_id = res.item_id,
                    base_type = res.charge_base_type,
                    remain_play_time = res.remain_play_time,
                    reservations = res.reservations
                );
            } else {
                job_log!(
                    error,
                    job,
                    owner,
                    "[job], cli-session not in world; force to stop charge",
                    charge_key = res.charge_key.as_str(),
                    item_id = res.item_id,
                    base_type = res.charge_base_type,
                    remain_play_time = res.remain_play_time,
                    reservations = res.reservations
                );
                if env.np.is_available() {
                    let _ = env.np.send_request_charge_stop(
                        env.cx,
                        None,
                        owner.acb.user_id,
                        owner.ipv4,
                        &res.charge_key,
                    );
                }
                self.send_fail(6);
            }
        } else {
            job_log!(
                error,
                job,
                owner,
                "[job], start charge fail",
                np_tid = msg.txn_id,
                cmd = msg.command.0,
                msg_type = tracing::field::debug(msg.message_type),
                status_code = msg.status_code,
                reason = msg.reason_text(),
                error_code = msg.error_code
            );
            let error = match msg.error_code {
                0x1004 => 36,
                0x1005 => 37,
                0x1006 => 38,
                0x1007 => 39,
                0x100B => 40,
                0x100D => 41,
                _ => 1,
            };
            self.send_fail(error);
        }
        job.transit(Self::FIN);
        true
    }

    /// PDB: `StartChargeJob::expireStartCharge` (LobbyDaemon 0x76150).
    fn expire_start_charge(&self, job: &mut LobbyJob, owner: &CliSession) -> bool {
        job_log!(error, job, owner, "[job], start charge expired");
        self.send_fail(2);
        job.transit(Self::FIN);
        true
    }
}
