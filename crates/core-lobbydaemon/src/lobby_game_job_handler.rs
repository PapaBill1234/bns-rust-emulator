//! PDB: the `HandleLobbyGame_*` handlers that only give a gamed response to a waiting job (LobbyGamePacketHandler.cpp):
//! the kick, the character create, delete, restore, rename and the appearance, sex and race changes.
//!
//! Each handler decodes the packet, calls `LobbyJobManager::ExecuteW` and returns true. A fail gives only a log.
//!
//! Shard model: the shard that owns the gamed session runs the handler. A response for a job of another shard goes
//! to that shard as [`Msg::GamedExecute`].
//!
//! ❓ `ChangeCharacterAppearanceJob`, `ChangeCharacterSexJob`, `ChangeCharacterRaceJob` and `RenameCharacterJob`
//! are not ported. So the execute of tasks 123, 124, 126, 127, 136, 137, 139 and 140 finds no job, and the handler
//! logs "execute job fail".

use contract::{Address, Cx, DecodeError, Reader};
use proto::lobby_game::LobbyGameMainPacketCommand as C;

use crate::create_character_job::{CreateCharacterJob, CreateCharacterOkParam};
use crate::delete_character_job::{DeleteCharacterJob, DeleteCharacterOkParam};
use crate::gamed_channel::GamedChannel;
use crate::kick_job::KickJob;
use crate::lobby_job::{TaskParam, shard_of_key};
use crate::recover_pc_job::RecoverPcJob;
use crate::{Job, LobbyDaemon, Msg};

/// PDB: `JOB_TASK_CHANGE_APPEARANCE_OK` (LobbyGamePacketHandler.cpp).
pub const TASK_CHANGE_APPEARANCE_OK: i32 = 123;
/// PDB: `JOB_TASK_CHANGE_APPEARANCE_FAIL`.
pub const TASK_CHANGE_APPEARANCE_FAIL: i32 = 124;
/// PDB: `JOB_TASK_RENAME_CHARACTER_OK`.
pub const TASK_RENAME_CHARACTER_OK: i32 = 126;
/// PDB: `JOB_TASK_RENAME_CHARACTER_FAIL`.
pub const TASK_RENAME_CHARACTER_FAIL: i32 = 127;
/// PDB: `JOB_TASK_CHANGE_SEX_OK`.
pub const TASK_CHANGE_SEX_OK: i32 = 136;
/// PDB: `JOB_TASK_CHANGE_SEX_FAIL`.
pub const TASK_CHANGE_SEX_FAIL: i32 = 137;
/// PDB: `JOB_TASK_CHANGE_RACE_OK`.
pub const TASK_CHANGE_RACE_OK: i32 = 139;
/// PDB: `JOB_TASK_CHANGE_RACE_FAIL`.
pub const TASK_CHANGE_RACE_FAIL: i32 = 140;

/// PDB: the `showcaseDataSize = 512` limit of `HandleLobbyGame_CreateCharacterOk` (0x8a7c0).
const CREATE_CHARACTER_SHOWCASE_MAX: usize = 512;

/// LIFT: the param of an `ExecuteW` call of a gamed handler, as an owned value. It can go to another shard. The
/// C++ gives a pointer to a stack value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GamedAck {
    /// PDB: `nullptr`.
    None,
    /// PDB: a `short*` reason, or `WorldKickFailParam*`.
    Short(i16),
    /// PDB: `CreateCharacterOkParam*`.
    CreateCharacterOk(Box<CreateCharacterOkParam>),
    /// PDB: `DeleteCharacterOkParam*`.
    DeleteCharacterOk(DeleteCharacterOkParam),
    /// PDB: `ChangeCharacterAppearanceOkParam*`, `ChangeCharacterSexOkParam*` or `ChangeCharacterRaceOkParam*`.
    Showcase(Vec<u8>),
    /// PDB: `RenameCharacterOkParam*`.
    RenameCharacterOk(u64),
}

impl GamedAck {
    /// LIFT: the task param view of the value.
    #[must_use]
    pub fn param(&self) -> TaskParam<'_> {
        match self {
            Self::None => TaskParam::None,
            Self::Short(reason) => TaskParam::Short(*reason),
            Self::CreateCharacterOk(p) => TaskParam::CreateCharacterOk(p.clone()),
            Self::DeleteCharacterOk(p) => TaskParam::DeleteCharacterOk(*p),
            Self::Showcase(data) => TaskParam::Showcase(data),
            Self::RenameCharacterOk(pcid) => TaskParam::RenameCharacterOk { pcid: *pcid },
        }
    }
}

/// LIFT: the C++ `Packet::Decompose` sets the fields in turn and stops at the first fail. A field after the fail
/// keeps its start value (0). No PDB name.
pub(crate) struct Fields<'a> {
    r: Reader<'a>,
    pub(crate) ok: bool,
}

impl<'a> Fields<'a> {
    pub(crate) const fn new(body: &'a [u8]) -> Self {
        Self {
            r: Reader::new(body),
            ok: true,
        }
    }

    pub(crate) fn get<T: Default>(&mut self, f: impl FnOnce(&mut Reader<'a>) -> Result<T, DecodeError>) -> T {
        if !self.ok {
            return T::default();
        }
        f(&mut self.r).unwrap_or_else(|_| {
            self.ok = false;
            T::default()
        })
    }

    /// Format `q` (a tid or a pcid).
    pub(crate) fn q(&mut self) -> u64 {
        self.get(Reader::u64)
    }

    /// Format `E` or `h` (a `short`).
    pub(crate) fn h(&mut self) -> i16 {
        self.get(Reader::i16)
    }

    /// Format `i` (an `int`).
    pub(crate) fn i(&mut self) -> i32 {
        self.get(Reader::i32)
    }
}

/// LIFT: one gamed handler of this module. No PDB name.
pub(crate) type Handler = fn(&mut LobbyDaemon, &mut Cx<'_, Msg, Job>, GamedChannel, &[u8]) -> bool;

/// LIFT: the handler of the command, if this module has it. The entries of
/// `LobbyGamePacketLobbySideHandlerList` (null placeholder in the lift, ld-18).
#[must_use]
pub(crate) fn job_handler(cmd: u16) -> Option<Handler> {
    let h: Handler = match C(cmd) {
        C::LOBBY_GAME_KICK_OK_CMD => LobbyDaemon::handle_lobby_game_kick_ok,
        C::LOBBY_GAME_KICK_FAIL_CMD => LobbyDaemon::handle_lobby_game_kick_fail,
        C::LOBBY_GAME_CREATE_CHARACTER_OK_CMD => LobbyDaemon::handle_lobby_game_create_character_ok,
        C::LOBBY_GAME_CREATE_CHARACTER_FAIL_CMD => LobbyDaemon::handle_lobby_game_create_character_fail,
        C::LOBBY_GAME_DELETE_CHARACTER_OK_CMD => LobbyDaemon::handle_lobby_game_delete_character_ok,
        C::LOBBY_GAME_DELETE_CHARACTER_FAIL_CMD => LobbyDaemon::handle_lobby_game_delete_character_fail,
        C::LOBBY_GAME_RESTORE_CHARACTER_OK_CMD => LobbyDaemon::handle_lobby_game_restore_character_ok,
        C::LOBBY_GAME_RESTORE_CHARACTER_FAIL_CMD => LobbyDaemon::handle_lobby_game_restore_character_fail,
        C::LOBBY_GAME_CHANGE_CHARACTER_APPEARANCE_OK_CMD => {
            LobbyDaemon::handle_lobby_game_change_character_appearance_ok
        }
        C::LOBBY_GAME_CHANGE_CHARACTER_APPEARANCE_FAIL_CMD => {
            LobbyDaemon::handle_lobby_game_change_character_appearance_fail
        }
        C::LOBBY_GAME_CHANGE_CHARACTER_SEX_OK_CMD => LobbyDaemon::handle_lobby_game_change_character_sex_ok,
        C::LOBBY_GAME_CHANGE_CHARACTER_SEX_FAIL_CMD => {
            LobbyDaemon::handle_lobby_game_change_character_sex_fail
        }
        C::LOBBY_GAME_CHANGE_CHARACTER_RACE_OK_CMD => LobbyDaemon::handle_lobby_game_change_character_race_ok,
        C::LOBBY_GAME_CHANGE_CHARACTER_RACE_FAIL_CMD => {
            LobbyDaemon::handle_lobby_game_change_character_race_fail
        }
        C::LOBBY_GAME_RENAME_CHARACTER_OK_CMD => LobbyDaemon::handle_lobby_game_rename_character_ok,
        C::LOBBY_GAME_RENAME_CHARACTER_FAIL_CMD => LobbyDaemon::handle_lobby_game_rename_character_fail,
        _ => return None,
    };
    Some(h)
}

impl LobbyDaemon {
    /// PDB: `HandleLobbyGame_KickOk` (LobbyDaemon 0x8a400). Task 114.
    pub(crate) fn handle_lobby_game_kick_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let tid = f.q();
        let wid = ch.wid;
        if !f.ok {
            tracing::error!(
                wid,
                tid = format_args!("0x{tid:X}"),
                "[gamed], handle kick ok fail; decompose fail"
            );
        } else if !self.gamed_execute(cx, tid, KickJob::TASK_WORLD_KICK_OK, GamedAck::None) {
            tracing::error!(
                wid,
                tid = format_args!("0x{tid:X}"),
                "[gamed], handle kick ok fail; execute task fail"
            );
        } else {
            tracing::debug!(wid, tid = format_args!("0x{tid:X}"), "[gamed], handle kick ok ok");
        }
        true
    }

    /// PDB: `HandleLobbyGame_KickFail` (LobbyDaemon 0x8a560). Task 115.
    pub(crate) fn handle_lobby_game_kick_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let tid = f.q();
        let reason = f.h();
        let wid = ch.wid;
        if !f.ok {
            tracing::error!(
                wid,
                tid = format_args!("0x{tid:X}"),
                reason,
                "[gamed], handle kick fail fail; decompose fail"
            );
        } else if !self.gamed_execute(cx, tid, KickJob::TASK_WORLD_KICK_FAIL, GamedAck::Short(reason)) {
            tracing::error!(
                wid,
                tid = format_args!("0x{tid:X}"),
                reason,
                "[gamed], handle kick fail fail; execute task fail"
            );
        } else {
            tracing::debug!(
                wid,
                tid = format_args!("0x{tid:X}"),
                reason,
                "[gamed], handle kick fail ok"
            );
        }
        true
    }

    /// PDB: `HandleLobbyGame_CreateCharacterOk` (LobbyDaemon 0x8a7c0). Task 105. The showcase data has at most 512
    /// bytes.
    pub(crate) fn handle_lobby_game_create_character_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let tid = f.q();
        let job = f.h();
        let level = f.h();
        let showcase = f.get(|r| r.blob_max(CREATE_CHARACTER_SHOWCASE_MAX).map(<[u8]>::to_vec));
        let wid = ch.wid;
        // PARITY: on a decompose fail the C++ logs the size field, which is 512 before the read. The port logs 0.
        let size = showcase.len();
        if !f.ok {
            tracing::error!(
                wid,
                tid = format_args!("0x{tid:X}"),
                job,
                level,
                showcase_size = size,
                "[gamed], handle create character ok fail; decompose fail"
            );
            return true;
        }
        let ack = GamedAck::CreateCharacterOk(Box::new(CreateCharacterOkParam {
            job,
            level,
            showcase_data: showcase,
        }));
        if self.gamed_execute(cx, tid, CreateCharacterJob::TASK_CREATE_CHARACTER_OK, ack) {
            tracing::debug!(
                wid,
                tid = format_args!("0x{tid:X}"),
                job,
                level,
                showcase_size = size,
                "[gamed], handle create character ok ok"
            );
        } else {
            tracing::error!(
                wid,
                tid = format_args!("0x{tid:X}"),
                job,
                level,
                showcase_size = size,
                "[gamed], handle create character ok fail; execute job fail"
            );
        }
        true
    }

    /// LIFT: the body of the `hqE` fail handlers: decode the tid and the reason, then execute the task. No PDB
    /// name. Each caller gives its log text. The logs have the `wid` field.
    #[expect(clippy::too_many_arguments, reason = "one argument for each C++ log text")]
    fn gamed_reason_ack(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
        task: i32,
        decompose_fail: &'static str,
        execute_fail: &'static str,
        ok: &'static str,
    ) -> bool {
        let mut f = Fields::new(body);
        let tid = f.q();
        let reason = f.h();
        let wid = ch.wid;
        if !f.ok {
            tracing::error!(wid, tid = format_args!("0x{tid:X}"), reason, "{decompose_fail}");
        } else if !self.gamed_execute(cx, tid, task, GamedAck::Short(reason)) {
            tracing::error!(wid, tid = format_args!("0x{tid:X}"), reason, "{execute_fail}");
        } else {
            tracing::debug!(wid, tid = format_args!("0x{tid:X}"), reason, "{ok}");
        }
        true
    }

    /// PDB: `HandleLobbyGame_CreateCharacterFail` (LobbyDaemon 0x8aad0). Task 106.
    pub(crate) fn handle_lobby_game_create_character_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        self.gamed_reason_ack(
            cx,
            ch,
            body,
            CreateCharacterJob::TASK_CREATE_CHARACTER_FAIL,
            "[gamed], handle create character fail fail; decompose fail",
            "[gamed], handle create character fail fail; execute job fail",
            "[gamed], handle create character fail ok",
        )
    }

    /// PDB: `HandleLobbyGame_DeleteCharacterOk` (LobbyDaemon 0x8ad30). Task 108.
    pub(crate) fn handle_lobby_game_delete_character_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let tid = f.q();
        let level = f.h();
        let wid = ch.wid;
        let ack = GamedAck::DeleteCharacterOk(DeleteCharacterOkParam { level });
        if !f.ok {
            tracing::error!(
                wid,
                tid = format_args!("0x{tid:X}"),
                level,
                "[gamed], handle delete character ok fail; decompose fail"
            );
        } else if !self.gamed_execute(cx, tid, DeleteCharacterJob::TASK_DELETE_CHARACTER_OK, ack) {
            tracing::error!(
                wid,
                tid = format_args!("0x{tid:X}"),
                level,
                "[gamed], handle delete character ok fail; execute job fail"
            );
        } else {
            tracing::debug!(
                wid,
                tid = format_args!("0x{tid:X}"),
                level,
                "[gamed], handle delete character ok ok"
            );
        }
        true
    }

    /// PDB: `HandleLobbyGame_DeleteCharacterFail` (LobbyDaemon 0x8af90). Task 109.
    pub(crate) fn handle_lobby_game_delete_character_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        self.gamed_reason_ack(
            cx,
            ch,
            body,
            DeleteCharacterJob::TASK_DELETE_CHARACTER_FAIL,
            "[gamed], handle delete character fail fail; decompose fail",
            "[gamed], handle delete character fail fail; execute job fail",
            "[gamed], handle delete character fail ok",
        )
    }

    /// PDB: `HandleLobbyGame_RestoreCharacterOk` (LobbyDaemon 0x8b1f0). Task 111.
    pub(crate) fn handle_lobby_game_restore_character_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let tid = f.q();
        let wid = ch.wid;
        if !f.ok {
            tracing::error!(
                wid,
                tid = format_args!("0x{tid:X}"),
                "[gamed], handle restore character ok fail; decompose fail"
            );
        } else if !self.gamed_execute(cx, tid, RecoverPcJob::TASK_RESTORE_CHARACTER_OK, GamedAck::None) {
            tracing::error!(
                wid,
                tid = format_args!("0x{tid:X}"),
                "[gamed], handle restore character ok fail; execute job fail"
            );
        } else {
            tracing::debug!(
                wid,
                tid = format_args!("0x{tid:X}"),
                "[gamed], handle restore character ok ok"
            );
        }
        true
    }

    /// PDB: `HandleLobbyGame_RestoreCharacterFail` (LobbyDaemon 0x8b350). Task 112.
    pub(crate) fn handle_lobby_game_restore_character_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        self.gamed_reason_ack(
            cx,
            ch,
            body,
            RecoverPcJob::TASK_RESTORE_CHARACTER_FAIL,
            "[gamed], handle restore character fail fail; decompose fail",
            "[gamed], handle restore character fail fail; execute job fail",
            "[gamed], handle restore character fail ok",
        )
    }

    /// LIFT: `HandleShowcaseOk` (a `__forceinline` template, no PDB symbol). It is inlined in 0x8e520, 0x8eab0 and
    /// 0x8f040. The `hqb` decode is in two steps: the tid, then the showcase data. `name` is the C++ log name.
    ///
    /// PARITY: on a fail of the second step the C++ logs the size of the data when the size field was read. The
    /// port logs 0.
    fn gamed_showcase_ack(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
        task: i32,
        name: &'static str,
    ) -> bool {
        let mut f = Fields::new(body);
        let tid = f.q();
        let showcase = f.get(|r| r.blob().map(<[u8]>::to_vec));
        let channel_id = ch.wid;
        let size = showcase.len();
        if !f.ok {
            tracing::error!(
                channel_id,
                tid = format_args!("0x{tid:X}"),
                showcase_data_size = size,
                "[gamed], handle {name} fail; decompose fail"
            );
        } else if !self.gamed_execute(cx, tid, task, GamedAck::Showcase(showcase)) {
            tracing::error!(
                channel_id,
                tid = format_args!("0x{tid:X}"),
                showcase_data_size = size,
                "[gamed], handle {name} fail; execute job fail"
            );
        } else {
            tracing::debug!(
                channel_id,
                tid = format_args!("0x{tid:X}"),
                showcase_data_size = size,
                "[gamed], handle {name} ok"
            );
        }
        true
    }

    /// LIFT: the body of the `hqE` fail handlers that log the `channel-id`. No PDB name. `name` is the C++ log
    /// name; `execute_name` is the name in the execute fail log.
    fn gamed_channel_reason_ack(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
        task: i32,
        name: &'static str,
        execute_name: &'static str,
    ) -> bool {
        let mut f = Fields::new(body);
        let tid = f.q();
        let reason = f.h();
        let channel_id = ch.wid;
        if !f.ok {
            tracing::error!(
                channel_id,
                tid = format_args!("0x{tid:X}"),
                reason,
                "[gamed], handle {name} fail; decompose fail"
            );
        } else if !self.gamed_execute(cx, tid, task, GamedAck::Short(reason)) {
            tracing::error!(
                channel_id,
                tid = format_args!("0x{tid:X}"),
                reason,
                "[gamed], handle {execute_name} fail; execute job fail"
            );
        } else {
            tracing::debug!(
                channel_id,
                tid = format_args!("0x{tid:X}"),
                reason,
                "[gamed], handle {name} ok"
            );
        }
        true
    }

    /// PDB: `HandleLobbyGame_ChangeCharacterAppearanceOk` (LobbyDaemon 0x8e520). Task 123.
    pub(crate) fn handle_lobby_game_change_character_appearance_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        self.gamed_showcase_ack(
            cx,
            ch,
            body,
            TASK_CHANGE_APPEARANCE_OK,
            "change-character-appearance-ok",
        )
    }

    /// PDB: `HandleLobbyGame_ChangeCharacterAppearanceFail` (LobbyDaemon 0x8e820). Task 124.
    ///
    /// BUG: the C++ execute fail log says "change-character-appearance-ok". The port keeps the text.
    pub(crate) fn handle_lobby_game_change_character_appearance_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        self.gamed_channel_reason_ack(
            cx,
            ch,
            body,
            TASK_CHANGE_APPEARANCE_FAIL,
            "change-character-appearance-fail",
            "change-character-appearance-ok",
        )
    }

    /// PDB: `HandleLobbyGame_ChangeCharacterSexOk` (LobbyDaemon 0x8eab0). Task 136.
    pub(crate) fn handle_lobby_game_change_character_sex_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        self.gamed_showcase_ack(cx, ch, body, TASK_CHANGE_SEX_OK, "change-character-sex-ok")
    }

    /// PDB: `HandleLobbyGame_ChangeCharacterSexFail` (LobbyDaemon 0x8edb0). Task 137.
    pub(crate) fn handle_lobby_game_change_character_sex_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        self.gamed_channel_reason_ack(
            cx,
            ch,
            body,
            TASK_CHANGE_SEX_FAIL,
            "change-character-sex-fail",
            "change-character-sex-fail",
        )
    }

    /// PDB: `HandleLobbyGame_ChangeCharacterRaceOk` (LobbyDaemon 0x8f040). Task 139.
    pub(crate) fn handle_lobby_game_change_character_race_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        self.gamed_showcase_ack(cx, ch, body, TASK_CHANGE_RACE_OK, "change-character-race-ok")
    }

    /// PDB: `HandleLobbyGame_ChangeCharacterRaceFail` (LobbyDaemon 0x8f340). Task 140.
    pub(crate) fn handle_lobby_game_change_character_race_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        self.gamed_channel_reason_ack(
            cx,
            ch,
            body,
            TASK_CHANGE_RACE_FAIL,
            "change-character-race-fail",
            "change-character-race-fail",
        )
    }

    /// PDB: `HandleLobbyGame_RenameCharacterOk` (LobbyDaemon 0x8f5d0). Task 126.
    pub(crate) fn handle_lobby_game_rename_character_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let tid = f.q();
        let pcid = f.q();
        let channel_id = ch.wid;
        if !f.ok {
            tracing::error!(
                channel_id,
                tid = format_args!("0x{tid:X}"),
                pcid = format_args!("0x{pcid:X}"),
                "[gamed], handle rename-character-ok fail; decompose fail"
            );
        } else if !self.gamed_execute(
            cx,
            tid,
            TASK_RENAME_CHARACTER_OK,
            GamedAck::RenameCharacterOk(pcid),
        ) {
            tracing::error!(
                channel_id,
                tid = format_args!("0x{tid:X}"),
                pcid = format_args!("0x{pcid:X}"),
                "[gamed], handle rename-character-ok fail; execute job fail"
            );
        } else {
            tracing::debug!(
                channel_id,
                tid = format_args!("0x{tid:X}"),
                pcid = format_args!("0x{pcid:X}"),
                "[gamed], handle rename-character-ok ok"
            );
        }
        true
    }

    /// PDB: `HandleLobbyGame_RenameCharacterFail` (LobbyDaemon 0x8f870). Task 127.
    pub(crate) fn handle_lobby_game_rename_character_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        self.gamed_channel_reason_ack(
            cx,
            ch,
            body,
            TASK_RENAME_CHARACTER_FAIL,
            "rename-character-fail",
            "rename-character-fail",
        )
    }

    /// LIFT: `LobbyJobManager::ExecuteW` for a job of any shard.
    ///
    /// PARITY: for a job of another shard, the function posts the response and returns true, also when that shard
    /// has no such job. That shard logs the fail.
    pub(crate) fn gamed_execute(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        task: i32,
        ack: GamedAck,
    ) -> bool {
        let owner = shard_of_key(tid);
        if owner != self.shard.id && owner.0 < self.shard.count {
            cx.post(Address::Shard(owner), Msg::GamedExecute { tid, task, ack });
            return true;
        }
        self.execute_job(cx, tid, task, ack.param())
    }

    /// LIFT: a gamed response of another shard for a job of this shard.
    pub(crate) fn on_gamed_execute(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        task: i32,
        ack: &GamedAck,
    ) {
        if !self.execute_job(cx, tid, task, ack.param()) {
            tracing::error!(
                tid = format_args!("0x{tid:X}"),
                task,
                "[gamed], handle ack fail; execute job fail"
            );
        }
    }
}
