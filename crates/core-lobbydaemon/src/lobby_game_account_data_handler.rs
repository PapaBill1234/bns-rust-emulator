//! PDB: `HandleLobbyGame_UpdateAccountDataReq` (LobbyDaemon 0x8c660) and the four `CliSession` updates that it
//! calls: `UpdateAccountData`, `UpdateAccountExp`, `UpdateAccountContentQuota` and `UpdateAccountRecycleTime`.
//!
//! LIFT: the C++ updates call `LobbyDB` on the handler thread, one after the other. The port gives each call to the
//! job pool as [`Job::GamedDbReply`] with [`GamedDbReply::AccountData`]. The result starts the next update. The
//! reply goes to the gamed after the last update.

use contract::{Cx, Reader};
use proto::lobby_game::LobbyGameFailReason as R;

use crate::cli_session::{CliSession, ExpInfo, LobbyError};
use crate::gamed_channel::GamedChannel;
use crate::lobby_db_call::{
    AccountContentQuota, DbOutcome, LobbyDbCall, TimeBasedPlayInfo, TimeBasedPlayInfoList,
};
use crate::lobby_game_data_handler::GamedDbReply;
use crate::lobby_game_job_handler::Fields;
use crate::lobby_game_other_handler::{OtherPcidReq, push_repeat_count};
use crate::logout_in_game_world_job::hex;
use crate::{Job, LobbyDaemon, Msg};

/// PDB: `AccountRecycleTime`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountRecycleTime {
    /// PDB: `groupId`.
    pub group_id: i16,
    /// PDB: `time`.
    pub time: i64,
}

/// LIFT: the decoded fields of `HandleLobbyGame_UpdateAccountDataReq` (0x8c660). No PDB name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountDataReq {
    /// The gamed. The reply goes to it.
    pub channel: GamedChannel,
    /// PDB: `gametid`.
    pub gametid: u64,
    /// PDB: `pcid`.
    pub pcid: u64,
    /// PDB: `clikey`.
    pub clikey: u64,
    /// PDB: `botScore`.
    pub bot_score: i32,
    /// PDB: `playInfo`.
    pub play_info: TimeBasedPlayInfoList,
    /// PDB: `accExpInfo`.
    pub exp: ExpInfo,
    /// PDB: `quotaList`.
    pub quota_list: Vec<AccountContentQuota>,
    /// PDB: `recycleTimeList`.
    pub recycle_time_list: Vec<AccountRecycleTime>,
}

impl AccountDataReq {
    /// LIFT: the log of the branches that have only the request fields. No PDB name.
    fn log_error(&self, msg: &'static str) {
        tracing::error!(
            channel_id = self.channel.wid,
            game_tid = hex(self.gametid),
            pcid = hex(self.pcid),
            cli_key = hex(self.clikey),
            bot_score = self.bot_score,
            "{msg}"
        );
    }

    /// PDB: the "no such cli-session" branch of `HandleLobbyGame_UpdateAccountDataReq` (0x8c660).
    pub(crate) fn no_session(&self, cx: &mut Cx<'_, Msg, Job>) {
        self.log_error("[gamed], handle update account-data fail; no such cli-session");
        self.channel
            .send_update_account_data_fail(cx, self.gametid, R::LOBBYGAME_NO_SUCH_SESSION);
    }
}

/// LIFT: the `CliSession` update that runs. No PDB name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountDataStep {
    /// PDB: `CliSession::UpdateAccountData` (0x38500).
    Data,
    /// PDB: `CliSession::UpdateAccountExp` (0x38930).
    Exp,
    /// PDB: `CliSession::UpdateAccountContentQuota` (0x38b50).
    Quota,
}

impl AccountDataStep {
    /// The update after this one. `None` after the content quota: the recycle time update has no `LobbyDB` call.
    const fn next(self) -> Option<Self> {
        match self {
            Self::Data => Some(Self::Exp),
            Self::Exp => Some(Self::Quota),
            Self::Quota => None,
        }
    }

    /// The "update fail" log text of the handler for this update.
    const fn fail_text(self) -> &'static str {
        match self {
            Self::Data => "[gamed], handle update account-data fail; update fail",
            Self::Exp => "[gamed], handle update account-exp fail; update fail",
            Self::Quota => "[gamed], handle update account-content-quota fail; update fail",
        }
    }
}

/// LIFT: the state of `HandleLobbyGame_UpdateAccountDataReq` (0x8c660) between two `LobbyDB` calls. No PDB name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountDataRun {
    /// The cli key of the session that `Select_index_pcid` found.
    pub found: u64,
    /// The request.
    pub req: AccountDataReq,
    /// The update that runs.
    pub step: AccountDataStep,
    /// PDB: `dataCode`.
    pub data_code: R,
    /// PDB: `expCode`, `quotaCode` or `recycleCode` is not 0.
    pub other_fail: bool,
}

impl AccountDataRun {
    /// PDB: the "update fail" branch of each update: the log and `UpdateFailCode`.
    fn fail(&mut self, error: LobbyError) {
        // ❓ The port has no `LobbyErrorDesc` table. The log gives the number.
        tracing::error!(
            error = error.0,
            channel_id = self.req.channel.wid,
            game_tid = hex(self.req.gametid),
            pcid = hex(self.req.pcid),
            cli_key = hex(self.req.clikey),
            bot_score = self.req.bot_score,
            "{}",
            self.step.fail_text()
        );
        if self.step == AccountDataStep::Data {
            self.data_code = update_fail_code(error);
        } else {
            self.other_fail = true;
        }
    }
}

/// PDB: `UpdateFailCode` (inlined in 0x8c660). `LOBERR_DB_FAIL` gives 3, `LOBERR_INVALID_PARAMETER` gives 4, all
/// other errors give 2.
// LIFT: inlined in 0x8c660; the lift gives it a name.
#[must_use]
pub const fn update_fail_code(error: LobbyError) -> R {
    match error.0 {
        2 => R::LOBBYGAME_DB_ERROR,
        3 => R::LOBBYGAME_INVALID_PARAMETER,
        _ => R::LOBBYGAME_SYSTEM_ERROR,
    }
}

/// LIFT: the result of a `LobbyDB` call in the `CliSession` updates: `LOBERR_DB_FAIL` if `dbrtn` is not 0, else
/// `LOBERR_SYSTEM`. No PDB name.
const fn db_result(outcome: &DbOutcome) -> Result<(), LobbyError> {
    match outcome {
        Ok(_) => Ok(()),
        Err(0) => Err(LobbyError::LOBERR_SYSTEM),
        Err(_) => Err(LobbyError::LOBERR_DB_FAIL),
    }
}

impl TimeBasedPlayInfoList {
    /// PDB: `TimeBasedPlayInfoList::SetPlayInfoFromGame` (LobbyDaemon 0x32e20).
    pub fn set_play_info_from_game(&mut self, info_list: &Self) {
        for (info, src) in self
            .time_based_play_info
            .iter_mut()
            .zip(&info_list.time_based_play_info)
        {
            info.schedule_number = src.schedule_number;
            info.duration = src.duration;
            info.expire_time_utc = src.expire_time_utc;
            info.acknowledged_play_time = src.acknowledged_play_time;
            info.reward_list = src.reward_list;
            // The old update time stays when the game sends no update time for a set schedule.
            if info.schedule_number == 0 || src.last_update_time_utc != 0 {
                info.last_update_time_utc = src.last_update_time_utc;
            }
        }
    }

    /// PDB: `TimeBasedPlayInfoList::Decompose(RepeatPacketDecomposer&, Packet const*)` (LobbyDaemon 0x331e0).
    /// The format is `CQiqqihcccc;`.
    ///
    /// ❓ The lift body is `LIFT_STUB`. Only IDA can give the field order and the check of the target type. The
    /// port reads the count, then for each entry the target type (`Q`), `scheduleNumber` (`i`), `expireTimeUTC`
    /// (`q`), `lastUpdateTimeUTC` (`q`), `duration` (`i`), `acknowledgedPlayTime` (`h`) and `rewardList`
    /// (`cccc`). An entry with a target type that is not 0 or 1 fails.
    #[must_use]
    pub fn decompose(r: &mut Reader<'_>) -> Option<Self> {
        let mut list = Self::default();
        let count = push_repeat_count(r);
        for _ in 0..count {
            let target_type = r.i8().ok()?;
            let entry = TimeBasedPlayInfo {
                schedule_number: r.i32().ok()?,
                expire_time_utc: r.i64().ok()?,
                last_update_time_utc: r.i64().ok()?,
                duration: r.i32().ok()?,
                acknowledged_play_time: r.i16().ok()?,
                reward_list: [r.u8().ok()?, r.u8().ok()?, r.u8().ok()?, r.u8().ok()?],
            };
            *list
                .time_based_play_info
                .get_mut(usize::try_from(target_type).ok()?)? = entry;
        }
        Some(list)
    }
}

impl CliSession {
    /// PDB: `CliSession::UpdateAccountData` (LobbyDaemon 0x38500). The first half: the code before
    /// `LobbyDB::UpdateGameAccountTimeBasedPlayInfo`. `Ok(None)` = no call (the schedule is off).
    ///
    /// LIFT: no lock; the shard owns the session.
    ///
    /// # Errors
    /// `LOBERR_INVALID_PARAMETER` if `pcid` is 0 or `bot_score` is less than -1.
    pub(crate) fn update_account_data(
        &mut self,
        pcid: u64,
        bot_score: i32,
        play_time: &TimeBasedPlayInfoList,
        use_time_based_play_schedule: bool,
    ) -> Result<Option<LobbyDbCall>, LobbyError> {
        if pcid == 0 || bot_score < -1 {
            tracing::error!(
                pcid = hex(pcid), bot_score, cli_key = hex(self.clikey), cli_state = %self.state,
                "[cs], update account info fail; invalid parameter"
            );
            return Err(LobbyError::LOBERR_INVALID_PARAMETER);
        }
        if bot_score != -1 {
            self.acb.bot_score = bot_score;
        }
        if !use_time_based_play_schedule {
            return Ok(None);
        }
        self.acb
            .time_based_play_info_list
            .set_play_info_from_game(play_time);
        Ok(Some(LobbyDbCall::UpdateGameAccountTimeBasedPlayInfo {
            game_account_id: self.acb.userid,
            info: self.acb.time_based_play_info_list,
        }))
    }

    /// PDB: `CliSession::UpdateAccountExp` (LobbyDaemon 0x38930). The first half: the code before
    /// `LobbyDB::UpdateGameAccountExpInfo`. `Ok(None)` = no call.
    ///
    /// # Errors
    /// `LOBERR_INVALID_PARAMETER` if `pcid` is 0 or a value is less than 0.
    pub(crate) fn update_account_exp(
        &mut self,
        pcid: u64,
        info: &ExpInfo,
        enable_account_contents: bool,
    ) -> Result<Option<LobbyDbCall>, LobbyError> {
        if !enable_account_contents || info.exp == -1 {
            return Ok(None);
        }
        if pcid == 0 || info.exp < 0 || info.exp_quota_per_day < 0 || info.last_update_time < 0 {
            tracing::error!(
                pcid = hex(pcid), exp = info.exp, quota = info.exp_quota_per_day,
                last_update_time = info.last_update_time, cli_key = hex(self.clikey), cli_state = %self.state,
                "[cs], update account-exp fail; invalid parameter"
            );
            return Err(LobbyError::LOBERR_INVALID_PARAMETER);
        }
        self.acb.account_exp = *info;
        Ok(Some(LobbyDbCall::UpdateGameAccountExpInfo {
            game_account_id: self.acb.userid,
            info: self.acb.account_exp,
        }))
    }

    /// PDB: `CliSession::UpdateAccountContentQuota` (LobbyDaemon 0x38b50). The first half: the code before
    /// `LobbyDB::UpdateGameAccountContentQuota`.
    ///
    /// # Errors
    /// `LOBERR_INVALID_PARAMETER` if `pcid` is 0.
    pub(crate) fn update_account_content_quota(
        &self,
        pcid: u64,
        quota_list: &[AccountContentQuota],
    ) -> Result<LobbyDbCall, LobbyError> {
        if pcid == 0 {
            tracing::error!(
                pcid = hex(pcid), cli_key = hex(self.clikey), cli_state = %self.state,
                "[cs], update account-content-quota fail; invalid parameter"
            );
            return Err(LobbyError::LOBERR_INVALID_PARAMETER);
        }
        Ok(LobbyDbCall::UpdateGameAccountContentQuota {
            game_account_id: self.acb.userid,
            quota_list: quota_list.to_vec(),
        })
    }

    /// PDB: `CliSession::UpdateAccountData`, `UpdateAccountExp` or `UpdateAccountContentQuota`. The second half:
    /// the code after the `LobbyDB` call.
    ///
    /// # Errors
    /// `LOBERR_DB_FAIL` (the call fails with a `dbrtn` other than 0) or `LOBERR_SYSTEM` (the call fails with `dbrtn`
    /// 0).
    fn update_account_done(
        &self,
        step: AccountDataStep,
        pcid: u64,
        info: &ExpInfo,
        outcome: &DbOutcome,
    ) -> Result<(), LobbyError> {
        db_result(outcome)?;
        match step {
            AccountDataStep::Data => {}
            AccountDataStep::Exp => tracing::debug!(
                pcid = hex(pcid), exp = info.exp, quota = info.exp_quota_per_day,
                last_update_time = info.last_update_time, cli_key = hex(self.clikey), cli_state = %self.state,
                "[cs], update account-exp"
            ),
            AccountDataStep::Quota => tracing::debug!(
                pcid = hex(pcid), cli_key = hex(self.clikey), cli_state = %self.state,
                "[cs], update account-content-quota"
            ),
        }
        Ok(())
    }

    /// PDB: `CliSession::UpdateAccountRecycleTime` (LobbyDaemon 0x38cc0).
    ///
    /// ❓ The lift body is `LIFT_STUB`. Only IDA can give the body. The port changes nothing and gives true.
    #[expect(
        clippy::unused_self,
        reason = "the C++ member function; the body is not known"
    )]
    const fn update_account_recycle_time(
        &self,
        _pcid: u64,
        _recycle_time_list: &[AccountRecycleTime],
    ) -> bool {
        true
    }
}

/// LIFT: the decode of the two repeat lists of `HandleLobbyGame_UpdateAccountDataReq` (0x8c660). The C++ inlines
/// the repeat loops. No PDB name.
fn decompose_quota_list(r: &mut Reader<'_>) -> Option<Vec<AccountContentQuota>> {
    // BUG: 0x8c660 converts the 16-bit count to an unsigned 64-bit reserve size. A negative count gives a very
    // large reserve, so the C++ fails at `reserve`. The port reads no entry.
    let count = push_repeat_count(r);
    let mut list = Vec::new();
    for _ in 0..count {
        list.push(AccountContentQuota {
            data_id: r.i32().ok()?,
            version: r.i16().ok()?,
            quantity: r.i64().ok()?,
            last_update_time: r.i64().ok()?,
        });
    }
    Some(list)
}

/// LIFT: see [`decompose_quota_list`]. No PDB name.
fn decompose_recycle_time_list(r: &mut Reader<'_>) -> Option<Vec<AccountRecycleTime>> {
    let count = push_repeat_count(r);
    let mut list = Vec::new();
    for _ in 0..count {
        list.push(AccountRecycleTime {
            group_id: r.i16().ok()?,
            time: r.i64().ok()?,
        });
    }
    Some(list)
}

impl LobbyDaemon {
    /// PDB: `HandleLobbyGame_UpdateAccountDataReq` (LobbyDaemon 0x8c660). The result is always true.
    pub(crate) fn handle_lobby_game_update_account_data_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let mut req = AccountDataReq {
            channel: ch,
            gametid: f.q(),
            pcid: f.q(),
            clikey: f.q(),
            bot_score: f.i(),
            play_info: TimeBasedPlayInfoList::default(),
            exp: ExpInfo::default(),
            quota_list: Vec::new(),
            recycle_time_list: Vec::new(),
        };
        if !f.ok {
            req.log_error("[gamed], handle update account-data fail; decompose fail");
            return true;
        }
        let mut r = Reader::new(body);
        let _ = r.take(28);
        let Some(play_info) = TimeBasedPlayInfoList::decompose(&mut r) else {
            req.log_error("[gamed], handle update account-data fail; decompose(TimeBasedPlayInfoList) fail");
            return true;
        };
        req.play_info = play_info;
        let exp = (|| {
            Some(ExpInfo {
                exp: r.i64().ok()?,
                exp_quota_per_day: r.i32().ok()?,
                last_update_time: r.i64().ok()?,
            })
        })();
        let Some(exp) = exp else {
            req.log_error("[gamed], handle update account-data fail; decompose(AccountExpInfo) fail");
            return true;
        };
        req.exp = exp;
        let Some(quota_list) = decompose_quota_list(&mut r) else {
            req.log_error(
                "[gamed], handle update account-data fail; decompose(AccountContentQuotaList) fail",
            );
            return true;
        };
        req.quota_list = quota_list;
        let Some(recycle_time_list) = decompose_recycle_time_list(&mut r) else {
            req.log_error("[gamed], handle update account-data fail; decompose(AccountRecycleTimeList) fail");
            return true;
        };
        req.recycle_time_list = recycle_time_list;
        let (wid, pcid) = (ch.wid, req.pcid);
        self.gamed_pcid_route(cx, wid, pcid, 1, OtherPcidReq::AccountData(Box::new(req)).into());
        true
    }

    /// PDB: the part of `HandleLobbyGame_UpdateAccountDataReq` (0x8c660) after `Select_index_pcid`.
    pub(crate) fn account_data_run(&mut self, cx: &mut Cx<'_, Msg, Job>, found: u64, req: AccountDataReq) {
        let Some(cs) = self.clisessions.select(found) else {
            req.no_session(cx);
            return;
        };
        if cs.clikey != req.clikey {
            tracing::error!(
                found_cli_key = hex(cs.clikey),
                channel_id = req.channel.wid,
                game_tid = hex(req.gametid),
                pcid = hex(req.pcid),
                cli_key = hex(req.clikey),
                bot_score = req.bot_score,
                "[gamed], handle update account-data fail; cli-key mismatch"
            );
            req.channel
                .send_update_account_data_fail(cx, req.gametid, R::LOBBYGAME_NO_SUCH_SESSION);
            return;
        }
        let run = AccountDataRun {
            found,
            req,
            step: AccountDataStep::Data,
            data_code: R::LOBBYGAME_NO_ERROR,
            other_fail: false,
        };
        self.account_data_next(cx, run);
    }

    /// LIFT: runs the updates from `run.step` until one gives a `LobbyDB` call. After the last update it sends the
    /// reply. No PDB name.
    fn account_data_next(&mut self, cx: &mut Cx<'_, Msg, Job>, mut run: AccountDataRun) {
        loop {
            let Some(cs) = self.clisessions.sessions.get_mut(&run.found) else {
                // LIFT: the C++ holds a reference to the session, so the session cannot go. In the port the session
                // can close during a call. The port gives the "no such cli-session" branch.
                run.req.no_session(cx);
                return;
            };
            let req = &run.req;
            let call = match run.step {
                AccountDataStep::Data => cs.update_account_data(
                    req.pcid,
                    req.bot_score,
                    &req.play_info,
                    self.gamed_seam.use_time_based_play_schedule,
                ),
                AccountDataStep::Exp => {
                    cs.update_account_exp(req.pcid, &req.exp, self.gamed_seam.enable_account_contents)
                }
                AccountDataStep::Quota => cs
                    .update_account_content_quota(req.pcid, &req.quota_list)
                    .map(Some),
            };
            match call {
                Ok(Some(call)) => {
                    cx.job(Job::GamedDbReply {
                        call,
                        reply: Box::new(GamedDbReply::AccountData(Box::new(run))),
                    });
                    return;
                }
                Ok(None) => {}
                Err(error) => run.fail(error),
            }
            match run.step.next() {
                Some(step) => run.step = step,
                None => break,
            }
        }
        self.account_data_end(cx, run);
    }

    /// LIFT: the step of `HandleLobbyGame_UpdateAccountDataReq` (0x8c660) after one `LobbyDB` call. No PDB name.
    pub(crate) fn account_data_done(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        mut run: AccountDataRun,
        outcome: DbOutcome,
    ) {
        let Some(cs) = self.clisessions.select(run.found) else {
            // LIFT: see `account_data_next`.
            run.req.no_session(cx);
            return;
        };
        if let Err(error) = cs.update_account_done(run.step, run.req.pcid, &run.req.exp, &outcome) {
            run.fail(error);
        }
        match run.step.next() {
            Some(step) => {
                run.step = step;
                self.account_data_next(cx, run);
            }
            None => self.account_data_end(cx, run),
        }
    }

    /// PDB: the end of `HandleLobbyGame_UpdateAccountDataReq` (0x8c660): the recycle time update and the reply.
    fn account_data_end(&mut self, cx: &mut Cx<'_, Msg, Job>, mut run: AccountDataRun) {
        let Some(cs) = self.clisessions.select(run.found) else {
            run.req.no_session(cx);
            return;
        };
        if !cs.update_account_recycle_time(run.req.pcid, &run.req.recycle_time_list) {
            tracing::error!(
                error = LobbyError::LOBERR_SYSTEM.0,
                channel_id = run.req.channel.wid,
                game_tid = hex(run.req.gametid),
                pcid = hex(run.req.pcid),
                cli_key = hex(run.req.clikey),
                bot_score = run.req.bot_score,
                "[gamed], handle update account-recycle-time fail; update fail"
            );
            run.other_fail = true;
        }
        let req = &run.req;
        if run.data_code != R::LOBBYGAME_NO_ERROR || run.other_fail {
            // BUG: 0x8c660 sends only the `UpdateAccountData` code. The code is 0 when only a later update fails.
            req.channel
                .send_update_account_data_fail(cx, req.gametid, run.data_code);
            return;
        }
        req.channel.send_update_account_data_ok(cx, req.gametid);
        tracing::debug!(
            channel_id = req.channel.wid,
            game_tid = hex(req.gametid),
            pcid = hex(req.pcid),
            cli_key = hex(req.clikey),
            bot_score = req.bot_score,
            "[gamed], handle update account-data ok"
        );
    }
}
