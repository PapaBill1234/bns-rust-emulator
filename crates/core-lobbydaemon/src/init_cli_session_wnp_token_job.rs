//! The job that takes a new session from a gate with an NP token. C++ file: `InitCliSessionWnpTokenJob.cpp`.

use crate::cli_session::CliSession;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, job_log};

/// PDB: `InitCliSessionWnpTokenJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct InitCliSessionWnpTokenJob {
    /// LIFT: the gate of the request. The C++ class (0x58 bytes) has no field after the `CliSessionJob` base. ❓
    /// `init` is `LIFT_STUB`, so the place of the gate in the C++ is not known.
    pub lgate: LobbyGateChannel,
}

impl InitCliSessionWnpTokenJob {
    /// PDB: `InitCliSessionWnpTokenJob::_def` (LobbyDaemon 0x2017b0).
    /// PDB: `InitCliSessionWnpTokenJob::GetDefinition` (LobbyDaemon 0x3c080) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 1,
        fin: Self::FIN,
        desc: "InitCliSessionWnpTokenJob",
    };

    /// PDB: `InitCliSessionWnpTokenJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `InitCliSessionWnpTokenJob::FIN`.
    pub const FIN: i32 = 1;

    /// LIFT: the first task of the job. The literal 7 is in `InitCliSessionWnpTokenJob::work` (0x981a0).
    pub const TASK_INIT: i32 = 7;

    /// LIFT: makes the job. PDB: the constructor is inline.
    #[must_use]
    pub const fn new(lgate: LobbyGateChannel) -> Self {
        Self { lgate }
    }

    /// PDB: `InitCliSessionWnpTokenJob::work` (LobbyDaemon 0x981a0).
    pub fn work(&mut self, job: &LobbyJob, owner: &CliSession, task: i32) -> bool {
        job.state == Self::INIT && task == Self::TASK_INIT && self.init(job, owner)
    }

    /// PDB: `InitCliSessionWnpTokenJob::init` (LobbyDaemon 0x981c0).
    ///
    /// ❓ `LIFT_STUB` in the lift. The body builds an `AnonymousLobbyGatePresence`.
    fn init(&mut self, job: &LobbyJob, owner: &CliSession) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], init not lifted",
            gate_wid = self.lgate.wid
        );
        false
    }
}
