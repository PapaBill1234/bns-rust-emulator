//! The NP game-service channel of the LobbyDaemon. C++ file: `NPServiceChannel.cpp`.
//!
//! The channel logic is `shared::np_channel2::NpChannel`. This module adds the LobbyDaemon messages, the job
//! transaction and the send functions.
//!
//! LIFT: the C++ has one channel for the process. The Rust channel lives on shard 0. A job on another shard
//! sends through [`NpLink::Remote`]: the request goes to shard 0 as [`crate::Msg::NpSend`]. The response goes
//! back to the shard of the job (the job id holds the shard).

use std::fmt;

use bloodlib::daemon_config::address_string;
use bloodlib::string_util::Id128;
use contract::{Address, Cx, ShardId};
use shared::np_channel2::{
    ECommand, EMessageType, EStsMsgError, IStsMsg, NpChannel, StsBody, StsMessage, StsParse, StsRequest,
};

use crate::lobby_job::LobbyJob;
use crate::{Job, Msg};

// LIFT: the `StsMsgLib::ECommand` values that the LobbyDaemon uses. The values are in
// `DispatchNPLobbyMessageHandler` (LobbyDaemon 0xcb710) and in the send functions.
/// PDB: `COMMAND_COMMON_PRES_USER_INFO`.
pub const COMMON_PRES_USER_INFO: ECommand = ECommand(1201);
/// PDB: `COMMAND_COMMON_SLOT_LIST_SLOTS`.
pub const COMMON_SLOT_LIST_SLOTS: ECommand = ECommand(1501);
/// PDB: `COMMAND_COMMON_SLOT_GET_SLOT`.
pub const COMMON_SLOT_GET_SLOT: ECommand = ECommand(1502);
/// PDB: `COMMAND_SRV_PROMOTIONSTAMP_LIST_CURRENT_PROMOTIONS`.
pub const SRV_PROMOTIONSTAMP_LIST_CURRENT_PROMOTIONS: ECommand = ECommand(1651);
/// PDB: `COMMAND_SRV_PROMOTIONSTAMP_GET_PROMOTION_POLICY`.
pub const SRV_PROMOTIONSTAMP_GET_PROMOTION_POLICY: ECommand = ECommand(1652);
/// PDB: `COMMAND_SRV_PROMOTIONSTAMP_GET_USER_PROMOTION_STATUS`.
pub const SRV_PROMOTIONSTAMP_GET_USER_PROMOTION_STATUS: ECommand = ECommand(1653);
/// PDB: `COMMAND_SRV_PROMOTIONSTAMP_ATTEND_PROMOTION_SECURED`.
pub const SRV_PROMOTIONSTAMP_ATTEND_PROMOTION_SECURED: ECommand = ECommand(1655);
/// PDB: `COMMAND_COMMON_SECONDPWD_GET_STATUS`.
pub const COMMON_SECONDPWD_GET_STATUS: ECommand = ECommand(1711);
/// PDB: `COMMAND_COMMON_GRADE_LIST_GRADES`.
pub const COMMON_GRADE_LIST_GRADES: ECommand = ECommand(1721);
/// PDB: `COMMAND_COMMON_GRADE_GET_LEVEL`.
pub const COMMON_GRADE_GET_LEVEL: ECommand = ECommand(1722);
/// PDB: `COMMAND_COMMON_GRADE_LIST_ALL_GRADES`.
pub const COMMON_GRADE_LIST_ALL_GRADES: ECommand = ECommand(1725);
/// PDB: `COMMAND_SRV_AUTH_CONSUME_GAME_TOKEN`.
pub const SRV_AUTH_CONSUME_GAME_TOKEN: ECommand = ECommand(2101);
/// PDB: `COMMAND_SRV_AUTH_IS_USER_NAME_CHANGEABLE_INCOMPLETE`.
pub const SRV_AUTH_IS_USER_NAME_CHANGEABLE_INCOMPLETE: ECommand = ECommand(2106);
/// PDB: `COMMAND_SRV_AUTH_GET_USER_NAME_CHANGEABLE_INCOMPLETE`.
pub const SRV_AUTH_GET_USER_NAME_CHANGEABLE_INCOMPLETE: ECommand = ECommand(2107);
/// PDB: `COMMAND_SRV_AUTH_CHANGE_MY_USER_NAME_INCOMPLETE`.
pub const SRV_AUTH_CHANGE_MY_USER_NAME_INCOMPLETE: ECommand = ECommand(2108);
/// PDB: `COMMAND_SRV_PRES_LOGIN`.
pub const SRV_PRES_LOGIN: ECommand = ECommand(2201);
/// PDB: `COMMAND_SRV_PRES_LOGOUT`.
pub const SRV_PRES_LOGOUT: ECommand = ECommand(2202);
/// PDB: `COMMAND_SRV_PRES_GET_USER_INFO`.
pub const SRV_PRES_GET_USER_INFO: ECommand = ECommand(2205);
/// PDB: `COMMAND_SRV_PRES_LOGOUT_USER`.
pub const SRV_PRES_LOGOUT_USER: ECommand = ECommand(2207);
/// PDB: `COMMAND_SRV_PRES_SET_APP_DATA`.
pub const SRV_PRES_SET_APP_DATA: ECommand = ECommand(2208);
/// PDB: `COMMAND_SRV_PRES_MESSAGE`.
pub const SRV_PRES_MESSAGE: ECommand = ECommand(2209);
/// PDB: `COMMAND_SRV_PRES_KICK`.
pub const SRV_PRES_KICK: ECommand = ECommand(2210);
/// PDB: `COMMAND_SRV_GAMEACCOUNT_LIST_USER_LAST_PRESENCES`.
pub const SRV_GAMEACCOUNT_LIST_USER_LAST_PRESENCES: ECommand = ECommand(2251);
/// PDB: `COMMAND_SRV_PROFILE_GET_USER_PROFILE`.
pub const SRV_PROFILE_GET_USER_PROFILE: ECommand = ECommand(2261);
/// PDB: `COMMAND_SRV_GAMETIME_GET_GAME_TIME`.
pub const SRV_GAMETIME_GET_GAME_TIME: ECommand = ECommand(2271);
/// PDB: `COMMAND_SRV_SLOT_CREATE_SLOTS`.
pub const SRV_SLOT_CREATE_SLOTS: ECommand = ECommand(2501);
/// PDB: `COMMAND_SRV_SLOT_SET_DATA`.
pub const SRV_SLOT_SET_DATA: ECommand = ECommand(2503);
/// PDB: `COMMAND_SRV_RMS_INQUIRY`.
pub const SRV_RMS_INQUIRY: ECommand = ECommand(2591);
/// PDB: `COMMAND_SRV_GATE_REGISTER_SERVICE`.
pub const SRV_GATE_REGISTER_SERVICE: ECommand = ECommand(2602);
/// PDB: `COMMAND_SRV_SECONDPWD_IS_VERIFIED`.
pub const SRV_SECONDPWD_IS_VERIFIED: ECommand = ECommand(2711);
/// PDB: `COMMAND_SRV_GRADE_ACTIVATE_GRADE`.
pub const SRV_GRADE_ACTIVATE_GRADE: ECommand = ECommand(2721);
/// PDB: `COMMAND_SRV_GRADE_NOTIFY_GRADE_CHANGED`.
pub const SRV_GRADE_NOTIFY_GRADE_CHANGED: ECommand = ECommand(2723);
/// PDB: `COMMAND_SRV_GRADE_NOTIFY_SCORE_CHANGED`.
pub const SRV_GRADE_NOTIFY_SCORE_CHANGED: ECommand = ECommand(2724);
/// PDB: `COMMAND_SRV_FRIEND_SEND_MESSAGE`.
pub const SRV_FRIEND_SEND_MESSAGE: ECommand = ECommand(2751);
/// PDB: `COMMAND_SRV_CONTENTBAN_LIST_USER_BANS`.
pub const SRV_CONTENTBAN_LIST_USER_BANS: ECommand = ECommand(2781);
/// PDB: `COMMAND_SRV_CHARGE_GET_INFO`.
pub const SRV_CHARGE_GET_INFO: ECommand = ECommand(2901);
/// PDB: `COMMAND_SRV_CHARGE_START`.
pub const SRV_CHARGE_START: ECommand = ECommand(2902);
/// PDB: `COMMAND_SRV_CHARGE_STOP`.
pub const SRV_CHARGE_STOP: ECommand = ECommand(2903);
/// PDB: `COMMAND_SRV_CHARGE_REQUEST_STOP`.
pub const SRV_CHARGE_REQUEST_STOP: ECommand = ECommand(2904);
/// PDB: `COMMAND_SRV_CHARGE_ABANDON`.
pub const SRV_CHARGE_ABANDON: ECommand = ECommand(2905);
/// PDB: `COMMAND_SRV_CHARGE_NOTIFY_REMAIN_TIME`.
pub const SRV_CHARGE_NOTIFY_REMAIN_TIME: ECommand = ECommand(2906);
/// PDB: `COMMAND_SRV_CHARGE_NOTIFY_APPLY_NEW_CHARGE_ITEM`.
pub const SRV_CHARGE_NOTIFY_APPLY_NEW_CHARGE_ITEM: ECommand = ECommand(2907);
/// PDB: `COMMAND_SRV_AUCTION_ESCROW`.
pub const SRV_AUCTION_ESCROW: ECommand = ECommand(2961);
/// PDB: `COMMAND_SRV_AUCTION_ROLLBACK_ESCROW`.
pub const SRV_AUCTION_ROLLBACK_ESCROW: ECommand = ECommand(2962);
/// PDB: `COMMAND_SRV_AUCTION_DELIVER`.
pub const SRV_AUCTION_DELIVER: ECommand = ECommand(2963);
/// PDB: `COMMAND_SRV_AUCTION_BID`.
pub const SRV_AUCTION_BID: ECommand = ECommand(2964);
/// PDB: `COMMAND_SRV_VIRTUALCURRENCY_DEPOSIT`.
pub const SRV_VIRTUALCURRENCY_DEPOSIT: ECommand = ECommand(2981);

/// PDB: `StsMsgLib::_StsMsgRequestFriendSendMessage::Contents::Field`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FriendMessageField {
    /// PDB: `pszKey`.
    pub key: String,
    /// PDB: `pwszValue`.
    pub value: String,
}

/// The body of a message that the LobbyDaemon sends. Each variant is one PDB `StsMsgLib` struct.
///
/// LIFT: the C++ structs hold pointers to the caller data. The Rust body owns the data, so that it can go to
/// shard 0 in a message. A `None` text is the C++ null pointer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NpRequestBody {
    /// PDB: `_StsMsgRequestConsumeGameToken`.
    ConsumeGameToken {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `pGameToken`.
        game_token: Id128,
        /// PDB: `pszClientNetAddress`.
        client_net_address: String,
    },
    /// PDB: `_StsMsgRequestSlotListSlots`.
    SlotListSlots {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `pwszSlotType`.
        slot_type: String,
    },
    /// PDB: `_StsMsgRequestSlotGetSlot`.
    SlotGetSlot {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `pSlotId`.
        slot_id: Id128,
    },
    /// PDB: `_StsMsgRequestSlotCreateSlots`.
    SlotCreateSlots {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `pwszSlotType`.
        slot_type: String,
        /// PDB: `slotData.serviceId`.
        service_id: i64,
        /// PDB: `pwszSlotData`.
        slot_data: String,
        /// PDB: `nCount`.
        count: u32,
        /// PDB: `pwszTransactionKey`.
        transaction_key: String,
    },
    /// PDB: `_StsMsgRequestSlotSetData`.
    SlotSetData {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `pSlotId`.
        slot_id: Id128,
        /// PDB: `slotData.serviceId`.
        service_id: i64,
        /// PDB: `pwszSlotData`.
        slot_data: String,
    },
    /// PDB: `_StsMsgRequestPresenceLogIn`.
    PresenceLogIn {
        /// PDB: `pszLoginName`.
        login_name: String,
        /// PDB: `pwszUserName`.
        user_name: String,
        /// PDB: `pGameAccountId`.
        game_account_id: Id128,
        /// PDB: `pwszAlias`.
        alias: String,
        /// PDB: `pszClientNetAddress`.
        client_net_address: String,
    },
    /// PDB: `_StsMsgRequestPresenceLogOut`.
    PresenceLogOut {
        /// PDB: `pUserId`.
        user_id: Id128,
    },
    /// PDB: `_StsMsgRequestPresenceSetAppData`.
    ///
    /// LIFT: `AppData::Field` has the same members as `_StsMsgRequestFriendSendMessage::Contents::Field`. The port
    /// uses [`FriendMessageField`] for both.
    PresenceSetAppData {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `pAppId`.
        app_id: Id128,
        /// PDB: `appData.pFields`, `appData.nFieldCount`.
        fields: Vec<FriendMessageField>,
    },
    /// PDB: `_StsMsgRequestPresenceKick`.
    PresenceKick {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `pAppId`.
        app_id: Id128,
        /// PDB: `bForce`.
        force: bool,
    },
    /// PDB: `_StsMsgRequestFriendSendMessage`.
    FriendSendMessage {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `pAppIds`, `nAppIdCount`.
        app_ids: Vec<Id128>,
        /// PDB: `pwszScope`.
        scope: Option<String>,
        /// PDB: `pScopeId`.
        scope_id: Option<Id128>,
        /// PDB: `pwszMessageName`.
        message_name: Option<String>,
        /// PDB: `contents.pFields`, `contents.nFieldCount`.
        contents: Vec<FriendMessageField>,
    },
    /// PDB: `_StsMsgRequestChargeGetInfo`.
    ChargeGetInfo {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `pszClientNetAddress`.
        client_net_address: String,
    },
    /// PDB: `_StsMsgRequestChargeStart`.
    ChargeStart {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `pszClientNetAddress`.
        client_net_address: String,
        /// PDB: `nWorldCode`.
        world_code: u32,
        /// PDB: `nClientInstanceCount`.
        client_instance_count: u32,
    },
    /// PDB: `_StsMsgRequestChargeStop`.
    ChargeStop {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `pszClientNetAddress`.
        client_net_address: String,
        /// PDB: `ChargeKey` (`wchar_t[65]`).
        charge_key: String,
    },
    /// PDB: `_StsMsgRequestChargeAbandon`.
    ChargeAbandon {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `ChargeKey` (`wchar_t[65]`).
        charge_key: String,
    },
    /// PDB: `_StsMsgResponseChargeRequestStop`. Only the `msgInfo.errInfo` part has values.
    ResponseChargeRequestStop {
        /// PDB: `msgInfo.errInfo.nStatusCode`.
        status_code: u32,
        /// PDB: `msgInfo.errInfo.pwszReason`.
        reason: Option<String>,
        /// PDB: `msgInfo.errInfo.nErrorCode`.
        error_code: i32,
    },
    /// PDB: `_StsMsgRequestGameAccountListUserLastPresences`.
    GameAccountListUserLastPresences {
        /// PDB: `pUserId`.
        user_id: Id128,
    },
    /// PDB: `_StsMsgRequestGradeGetLevel`.
    GradeGetLevel {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `nLevelGroupId`.
        level_group_id: i32,
        /// PDB: `nGradeId`.
        grade_id: i32,
        /// PDB: `nGameGradeKey`.
        game_grade_key: i32,
    },
    /// PDB: `_StsMsgRequestGradeListAllGrades`.
    GradeListAllGrades {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `nDailyRewardInfo`.
        daily_reward_info: i32,
        /// PDB: `AppGroupCode` (`wchar_t[9]`).
        app_group_code: String,
    },
    /// PDB: `_StsMsgRequestProfileGetUserProfile`.
    ProfileGetUserProfile {
        /// PDB: `pUserId`.
        user_id: Id128,
    },
    /// PDB: `_StsMsgRequestRegisterService`.
    RegisterService {
        /// PDB: `pszProtocolName`.
        protocol_name: String,
        /// PDB: `pszWorldCode`.
        world_code: Option<String>,
        /// PDB: `pszGroupOwner`.
        group_owner: Option<String>,
    },
    /// PDB: `_StsMsgRequestSecondPasswordGetStatus`.
    SecondPasswordGetStatus {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `nType`.
        r#type: i32,
    },
    /// PDB: `_StsMsgRequestSecondPasswordIsVerified`.
    SecondPasswordIsVerified {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `nType`.
        r#type: i32,
        /// PDB: `nActionIndex`.
        action_index: u32,
    },
}

/// PDB: `_StsMsgNotifyGradeNotifyGradeChanged` (the copy of `StsMsgGrade.h`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GradeNotifyGradeChanged {
    /// PDB: `UserId`.
    pub user_id: Id128,
    /// PDB: `nGradeId`.
    pub grade_id: i32,
    /// PDB: `AppGroupCode` (`wchar_t[9]`).
    pub app_group_code: String,
    /// PDB: `GameGradeKey` (`wchar_t[51]`).
    pub game_grade_key: String,
    /// PDB: `bActivation`.
    pub activation: bool,
    /// PDB: `nGradeCount`.
    pub grade_count: i32,
    /// PDB: `tTotalEffectiveFrom`.
    pub total_effective_from: i64,
    /// PDB: `tTotalEffectiveTo`.
    pub total_effective_to: i64,
    /// PDB: `nRemainingGradeTimePerSecond`.
    pub remaining_grade_time_per_second: i32,
    /// PDB: `pwszReason`.
    pub reason: Option<String>,
}

/// PDB: `_StsMsgNotifyGradeNotifyScoreChanged::_Grade`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotifyScoreChangedGrade {
    /// PDB: `nGradeId`.
    pub grade_id: i32,
    /// PDB: `AppGroupCode` (`wchar_t[9]`).
    pub app_group_code: String,
    /// PDB: `GameGradeKey` (`wchar_t[51]`).
    pub game_grade_key: String,
}

/// PDB: `_StsMsgNotifyGradeNotifyScoreChanged` (the copy of `StsMsgGrade.h`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GradeNotifyScoreChanged {
    /// PDB: `UserId`.
    pub user_id: Id128,
    /// PDB: `pRelatedGrades`, `nRelatedGradesCount`.
    pub related_grades: Vec<NotifyScoreChangedGrade>,
    /// PDB: `bLevelChanged`.
    pub level_changed: bool,
    /// PDB: `nLevelId`.
    pub level_id: i32,
    /// PDB: `nAccumulateGradeScore`.
    pub accumulate_grade_score: i32,
    /// PDB: `nMinimumLevelScore`.
    pub minimum_level_score: i32,
    /// PDB: `nMaximumLevelScore`.
    pub maximum_level_score: i32,
    /// PDB: `nMaximumGradeScore`.
    pub maximum_grade_score: i32,
}

/// PDB: `_StsMsgResponseChargeStart`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResponseChargeStart {
    /// PDB: `UserId`.
    pub user_id: Id128,
    /// PDB: `pszClientNetAddress`.
    pub client_net_address: Option<String>,
    /// PDB: `ChargeKey` (`wchar_t[65]`).
    pub charge_key: String,
    /// PDB: `nRemainPlayTime`.
    pub remain_play_time: u32,
    /// PDB: `eChargeBaseType`.
    pub charge_base_type: i32,
    /// PDB: `nItemId`.
    pub item_id: u32,
    /// PDB: `nReservations`.
    pub reservations: u32,
}

/// PDB: `_StsMsgResponseSecondPasswordGetStatus`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResponseSecondPasswordGetStatus {
    /// PDB: `eBlockStatus`. 0 = `EBLOCKSTATUS_NOT_BLOCKED`, 1 = `EBLOCKSTATUS_BLOCKED`.
    pub block_status: i32,
    /// PDB: `nAuthFailLimitCount`.
    pub auth_fail_limit_count: u32,
    /// PDB: `nAuthFailCount`.
    pub auth_fail_count: u32,
    /// PDB: `tBlockedUntil`.
    pub blocked_until: i64,
    /// PDB: `tDeleteAt`.
    pub delete_at: i64,
    /// PDB: `nActionMask`.
    pub action_mask: u64,
}

/// PDB: `_StsMsgResponseSlotGetSlot`. The fields that `CreateCharacterJob::responseGetSlot` reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResponseSlotGetSlot {
    /// PDB: `guidSlotId`.
    pub slot_id: Id128,
    /// PDB: `pwszSlotType`. `None` = null.
    pub slot_type: Option<String>,
    /// PDB: `bSystemSlot`.
    pub system_slot: bool,
    /// PDB: `slotData.serviceId`.
    pub service_id: i64,
}

/// The part of a received message after `msgInfo`. Each variant is one PDB `StsMsgLib` struct.
///
/// LIFT: a codec gives only the bodies that the ported code reads. A message with a body that no ported code
/// reads has [`NpMessageBody::None`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum NpMessageBody {
    /// No body, or a body that no ported code reads.
    #[default]
    None,
    /// PDB: `_StsMsgNotifyPresenceUserInfo`.
    PresenceUserInfo {
        /// PDB: `guidPortalAccountId`.
        portal_account_id: Id128,
        /// PDB: `nDataCenter`.
        data_center: u32,
        /// PDB: `pwszUserName`.
        user_name: Option<String>,
        /// PDB: `userStatus`.
        user_status: i32,
        /// PDB: `pwszAlias`.
        alias: Option<String>,
    },
    /// PDB: `_StsMsgNotifyChargeNotifyApplyNewItem`.
    ChargeNotifyApplyNewItem {
        /// PDB: `UserId`.
        user_id: Id128,
        /// PDB: `nRemainPlayTime`.
        remain_play_time: u32,
        /// PDB: `nReservations`.
        reservations: u32,
        /// PDB: `nItemId`.
        item_id: u32,
        /// PDB: `nComputationBasis`.
        computation_basis: u32,
        /// PDB: `ChargeKey` (`wchar_t[68]`).
        charge_key: String,
    },
    /// PDB: `_StsMsgNotifyChargeNotifyRemainTime`.
    ChargeNotifyRemainTime {
        /// PDB: `UserId`.
        user_id: Id128,
        /// PDB: `nRemainPlayTime`.
        remain_play_time: u32,
        /// PDB: `nReservations`.
        reservations: u32,
        /// PDB: `nItemId`.
        item_id: u32,
        /// PDB: `nComputationBasis`.
        computation_basis: u32,
    },
    /// PDB: `_StsMsgNotifyGradeNotifyGradeChanged`.
    GradeNotifyGradeChanged(Box<GradeNotifyGradeChanged>),
    /// PDB: `_StsMsgNotifyGradeNotifyScoreChanged`.
    GradeNotifyScoreChanged(Box<GradeNotifyScoreChanged>),
    /// PDB: `_StsMsgRequestChargeRequestStop`. The NP side sends this request.
    ChargeRequestStop {
        /// PDB: `UserId`.
        user_id: Id128,
        /// PDB: `pwszReason`.
        reason: Option<String>,
    },
    /// PDB: `_StsMsgResponseChargeStart`.
    ChargeStart(Box<ResponseChargeStart>),
    /// PDB: `_StsMsgResponseSecondPasswordGetStatus`.
    SecondPasswordGetStatus(ResponseSecondPasswordGetStatus),
    /// PDB: `_StsMsgResponseSlotGetSlot`.
    SlotGetSlot(ResponseSlotGetSlot),
}

/// A message that the NP gateway sends. PDB: `_StsMsg` with `_StsMsgInfo`, and `_StsMsgResponse::msgInfo.errInfo`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpMessage {
    /// PDB: `msgInfo.eCmd`.
    pub command: ECommand,
    /// PDB: `msgInfo.msgType`.
    pub message_type: EMessageType,
    /// PDB: `msgInfo.nTxnId`.
    pub txn_id: u32,
    /// PDB: `msgInfo.bComplete`.
    pub complete: bool,
    /// PDB: `msgInfo.errInfo.nStatusCode`. 0 for a message that is not a response.
    pub status_code: u32,
    /// PDB: `msgInfo.errInfo.pwszReason`. `None` = null.
    pub reason: Option<String>,
    /// PDB: `msgInfo.errInfo.nErrorCode`.
    pub error_code: i32,
    /// The fields after `msgInfo`.
    pub body: NpMessageBody,
}

impl StsMessage for NpMessage {
    fn command(&self) -> ECommand {
        self.command
    }
    fn transaction_id(&self) -> u32 {
        self.txn_id
    }
    fn message_type(&self) -> EMessageType {
        self.message_type
    }
    fn complete(&self) -> bool {
        self.complete
    }
}

impl Default for NpMessage {
    fn default() -> Self {
        Self {
            command: ECommand(0),
            message_type: EMessageType::None,
            txn_id: 0,
            complete: false,
            status_code: 0,
            reason: None,
            error_code: 0,
            body: NpMessageBody::None,
        }
    }
}

impl NpMessage {
    /// LIFT: `npReason` of `NPLobbyMessageHandler.cpp` (inline). A null reason logs as `"null"`.
    #[must_use]
    pub fn reason_text(&self) -> &str {
        self.reason.as_deref().unwrap_or("null")
    }

    /// LIFT: `npIsSuccess` of `NPLobbyMessageHandler.cpp` (inline): status 200, or status 400 with the reason
    /// `"Success"` (no case).
    #[must_use]
    pub fn is_success(&self) -> bool {
        self.status_code == 200
            || (self.status_code == 400 && self.reason_text().eq_ignore_ascii_case("Success"))
    }
}

/// The context of a request: the job that waits for the response.
///
/// PDB: `NPLobbyJobTransaction` (base `NPTransaction`, kind `KIND_LOBBYJOB`). The LobbyDaemon has no other kind,
/// so `Some` is the kind check of the handlers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NpLobbyJobTransaction {
    /// PDB: `_jobid`.
    pub jobid: u64,
    /// PDB: `_state`. The state of the job at the send.
    pub state: i32,
    /// PDB: `_task`. The task of the expiry.
    pub task: i32,
}

impl NpLobbyJobTransaction {
    /// LIFT: `NPLobbyJobTransaction::Set` (PDB inline): the job id, the state of the job and the task.
    #[must_use]
    pub const fn set(job: &LobbyJob, task: i32) -> Self {
        Self {
            jobid: job.id,
            state: job.state,
            task,
        }
    }
}

/// The STS codec that the host gives to the core.
// LIFT: stand-in for the host STS codec (StsMsgSrv64.dll) until the step 3 merge.
pub type StsCodec = Box<dyn IStsMsg<Body = NpRequestBody, Message = NpMessage> + Send>;

/// A [`StsCodec`] as a value with `Debug`.
// LIFT: helper. `NpChannel` needs a sized codec type.
pub struct StsCodecBox(pub StsCodec);

impl fmt::Debug for StsCodecBox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StsCodecBox")
    }
}

impl IStsMsg for StsCodecBox {
    type Body = NpRequestBody;
    type Message = NpMessage;

    fn initialize(&mut self, program_id: u32, game_code: &str) -> bool {
        self.0.initialize(program_id, game_code)
    }
    fn build(&mut self, request: &StsRequest<'_, NpRequestBody>, buffer: &mut Vec<u8>) -> EStsMsgError {
        self.0.build(request, buffer)
    }
    fn write_receive_data(&mut self, data: &[u8]) {
        self.0.write_receive_data(data);
    }
    fn parse(&mut self, cmd_dispatcher: &dyn Fn(u32) -> Option<ECommand>) -> StsParse<NpMessage> {
        self.0.parse(cmd_dispatcher)
    }
}

/// LIFT: makes the codec. A function pointer, so that [`crate::Config`] can stay `Clone` and `Eq`.
#[derive(Clone, Copy)]
pub struct StsFactory(pub fn() -> StsCodec);

impl PartialEq for StsFactory {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::fn_addr_eq(self.0, other.0)
    }
}

impl Eq for StsFactory {}

impl fmt::Debug for StsFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StsFactory")
    }
}

/// The NP part of the config. `None` in [`crate::Config::np`] = no NP channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpConfig {
    /// Makes the STS codec.
    pub sts: StsFactory,
    /// PDB: `BnsCommonConfig::_npProgramId`.
    pub program_id: u32,
    /// PDB: `BnsCommonConfig::_npGameCode`.
    pub game_code: String,
    /// The local address for the initial connect message.
    // ❓ The C++ reads it from the connected socket. `Event::Connected` does not have it.
    pub local_ip: String,
    /// PDB: `LobbyConfig::_enableAuctionEscrowService`.
    pub enable_auction_escrow_service: bool,
}

/// One message for the NP channel. A shard that is not shard 0 posts it in [`crate::Msg::NpSend`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpSend {
    /// PDB: `msgInfo.eCmd`.
    pub command: ECommand,
    /// PDB: `msgInfo.msgType`.
    pub message_type: EMessageType,
    /// PDB: `msgInfo.nTxnId`. The id of the request, for a response.
    pub txn_id: u32,
    /// The fields of the command.
    pub body: NpRequestBody,
    /// PDB: the `response` argument of `NPChannel::SendMsg`.
    pub response: bool,
    /// PDB: the transaction argument of `NPChannel::SendMsg`.
    pub tran: Option<NpLobbyJobTransaction>,
}

impl NpSend {
    /// LIFT: `npInitRequest` (inline) with the `SendMsg(&msg, true, t)` arguments.
    #[must_use]
    pub const fn request(
        command: ECommand,
        body: NpRequestBody,
        tran: Option<NpLobbyJobTransaction>,
    ) -> Self {
        Self {
            command,
            message_type: EMessageType::Request,
            txn_id: 0,
            body,
            response: true,
            tran,
        }
    }
}

/// PDB: `NPGameServiceChannel` (base `NPChannel`).
///
/// LIFT: `NPGameServiceChannelCmdDispatcher` (LobbyDaemon 0xcfac0) is not a function here.
/// `NpChannel::poll_message` gives the codec the registry lookup of the channel, which is the same work.
#[derive(Debug)]
pub struct NpGameServiceChannel {
    /// PDB: base class `NPChannel`.
    pub base: NpChannel<StsCodecBox, NpLobbyJobTransaction>,
}

impl NpGameServiceChannel {
    /// LIFT: `NPChannel::SendMsg` with an [`NpSend`]. Returns the result of `SendMsg`, and the transaction id
    /// that the registry gave (0 when no transaction).
    pub fn send(&mut self, cx: &mut Cx<'_, Msg, Job>, send: NpSend) -> (bool, u32) {
        let mut msg = StsRequest {
            command: send.command,
            message_type: send.message_type,
            txn_id: send.txn_id,
            body: StsBody::Service(send.body),
        };
        let sent = self.base.send_msg(cx.out, &mut msg, send.response, send.tran);
        (sent, msg.txn_id)
    }
}

/// PDB: `NPServiceChannelManager`. Only shard 0 has a channel.
#[derive(Debug, Default)]
pub struct NpServiceChannelManager {
    /// PDB: `_init`.
    pub(crate) init: bool,
    /// PDB: `_gameServChannel`.
    pub(crate) game_serv_channel: Option<NpGameServiceChannel>,
    /// LIFT: true while `startNPChannel` waits for the first connect. PDB: `LobbyDaemon::_npInitialConnectEvent`.
    pub(crate) start_wait: bool,
}

/// LIFT: the way to the NP channel from a job or a handler. The C++ reads
/// `LobbyDaemon::_instance->_npServchmgr->_gameServChannel`.
#[derive(Debug)]
pub enum NpLink<'a> {
    /// No channel: the config has no NP part. The C++ pointer is null.
    None,
    /// Shard 0: the channel is here.
    Home(&'a mut NpGameServiceChannel),
    /// Another shard: the channel is on shard 0.
    Remote,
}

impl NpLink<'_> {
    /// LIFT: makes the link for one shard.
    pub fn new<'a>(mgr: &'a mut NpServiceChannelManager, has_np: bool, shard: ShardId) -> NpLink<'a> {
        if !has_np {
            return NpLink::None;
        }
        if shard != ShardId(0) {
            return NpLink::Remote;
        }
        mgr.game_serv_channel.as_mut().map_or(NpLink::None, NpLink::Home)
    }

    /// LIFT: a shorter borrow of the same link.
    pub fn reborrow(&mut self) -> NpLink<'_> {
        match self {
            Self::None => NpLink::None,
            Self::Home(ch) => NpLink::Home(ch),
            Self::Remote => NpLink::Remote,
        }
    }

    /// PDB: the `_gameServChannel != nullptr` checks of the callers.
    #[must_use]
    pub const fn is_available(&self) -> bool {
        !matches!(self, Self::None)
    }

    /// PDB: `SharedChannel::IsConnected` of `_gameServChannel` (base `NPChannel`). [`NpLink::None`] gives false.
    ///
    /// PARITY: [`NpLink::Remote`] gives true. The channel is on shard 0, so this shard cannot read its state. If
    /// the channel is down on shard 0, the send fails there and the job gets its expiry task.
    #[must_use]
    pub fn is_connected(&self) -> bool {
        match self {
            Self::None => false,
            Self::Home(ch) => ch.base.is_connected(),
            Self::Remote => true,
        }
    }

    /// LIFT: sends on shard 0, or posts the message to shard 0.
    ///
    /// PARITY: for [`NpLink::Remote`] the function returns true at once. If the send on shard 0 fails, shard 0
    /// expires the transaction, so the job gets its expiry task. The C++ job gets `false` and takes its fail path,
    /// which sends the same fail to the client.
    pub fn send(&mut self, cx: &mut Cx<'_, Msg, Job>, send: NpSend) -> (bool, u32) {
        match self {
            Self::None => {
                tracing::error!(
                    cmd = send.command.0,
                    "[np], send fail; no np game-service channel"
                );
                (false, 0)
            }
            Self::Home(ch) => ch.send(cx, send),
            Self::Remote => {
                cx.post(Address::Shard(ShardId(0)), Msg::NpSend(Box::new(send)));
                (true, 0)
            }
        }
    }

    /// LIFT: the null transaction check of the send functions. It writes the `== CRASH ==` log.
    fn check_tran(tran: Option<NpLobbyJobTransaction>, what: &str) -> Option<NpLobbyJobTransaction> {
        if tran.is_none() {
            tracing::error!(what, "== CRASH == [np], send request fail; null transaction");
        }
        tran
    }

    /// PDB: `NPGameServiceChannel::SendRequestConsumeGameToken` (LobbyDaemon 0xd0220).
    pub fn send_request_consume_game_token(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        portal_account_id: Id128,
        game_token: Id128,
        client_net_addr: u32,
    ) -> bool {
        let Some(t) = Self::check_tran(t, "consume game token") else {
            return false;
        };
        let body = NpRequestBody::ConsumeGameToken {
            user_id: portal_account_id,
            game_token,
            client_net_address: address_string(client_net_addr),
        };
        self.send(cx, NpSend::request(SRV_AUTH_CONSUME_GAME_TOKEN, body, Some(t)))
            .0
    }

    /// PDB: `NPGameServiceChannel::SendRequestSlotListSlots` (inline in `StartCliSessionWnpTokenJob::listSlotsReq`
    /// 0xd47e0).
    pub fn send_request_slot_list_slots(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        user_id: Id128,
        slot_type: &str,
    ) -> bool {
        let Some(t) = Self::check_tran(t, "slot list slots") else {
            return false;
        };
        let body = NpRequestBody::SlotListSlots {
            user_id,
            slot_type: slot_type.to_owned(),
        };
        self.send(cx, NpSend::request(COMMON_SLOT_LIST_SLOTS, body, Some(t)))
            .0
    }

    /// PDB: `NPGameServiceChannel::SendRequestSlotGetSlot` (LobbyDaemon 0xd03d0).
    pub fn send_request_slot_get_slot(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        portal_account_id: Id128,
        slot_id: Id128,
    ) -> bool {
        let Some(t) = Self::check_tran(t, "slot get slot") else {
            return false;
        };
        let body = NpRequestBody::SlotGetSlot {
            user_id: portal_account_id,
            slot_id,
        };
        self.send(cx, NpSend::request(COMMON_SLOT_GET_SLOT, body, Some(t)))
            .0
    }

    /// PDB: `NPGameServiceChannel::SendRequestSlotCreateActivitySlots` (LobbyDaemon 0xd0450).
    ///
    /// LIFT: LTCG removed the slot type and count arguments. The body sends `"activity"` and 1.
    pub fn send_request_slot_create_activity_slots(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        portal_account_id: Id128,
        activity_status: u64,
        transaction_key: &str,
    ) -> bool {
        let Some(t) = Self::check_tran(t, "slot create activity slots") else {
            return false;
        };
        let body = NpRequestBody::SlotCreateSlots {
            user_id: portal_account_id,
            slot_type: "activity".to_owned(),
            service_id: 0,
            slot_data: format!("0x{activity_status:016X}"),
            count: 1,
            transaction_key: transaction_key.to_owned(),
        };
        self.send(cx, NpSend::request(SRV_SLOT_CREATE_SLOTS, body, Some(t)))
            .0
    }

    /// PDB: `NPGameServiceChannel::SendRequestSlotSetActivitySlotData` (LobbyDaemon 0xd0560).
    pub fn send_request_slot_set_activity_slot_data(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        portal_account_id: Id128,
        slot_id: Id128,
        activity_status: u64,
    ) -> bool {
        let Some(t) = Self::check_tran(t, "slot set activity slot data") else {
            return false;
        };
        let body = NpRequestBody::SlotSetData {
            user_id: portal_account_id,
            slot_id,
            service_id: 0,
            slot_data: format!("0x{activity_status:016X}"),
        };
        self.send(cx, NpSend::request(SRV_SLOT_SET_DATA, body, Some(t))).0
    }

    /// PDB: `NPGameServiceChannel::SendRequestPresenceLogin` (LobbyDaemon 0xd0650).
    ///
    /// LIFT: LTCG removed the alias argument. The body sends an empty alias.
    /// ❓ The C++ converts the login name with `WideCharToMultiByte(CP_ACP, .., 64)`. The code page of the host is
    /// not known. The Rust code keeps the first 64 bytes of the UTF-8 text.
    pub fn send_request_presence_login(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        login_name: &str,
        user_name: &str,
        game_account_id: Id128,
        client_ipaddr: u32,
    ) -> bool {
        let Some(t) = Self::check_tran(t, "presence login") else {
            return false;
        };
        let mut end = login_name.len().min(64);
        while !login_name.is_char_boundary(end) {
            end -= 1;
        }
        let body = NpRequestBody::PresenceLogIn {
            login_name: login_name[..end].to_owned(),
            user_name: user_name.to_owned(),
            game_account_id,
            alias: String::new(),
            client_net_address: address_string(client_ipaddr),
        };
        self.send(cx, NpSend::request(SRV_PRES_LOGIN, body, Some(t))).0
    }

    /// PDB: `NPGameServiceChannel::SendRequestPresenceLogout` (LobbyDaemon 0xd0800). No transaction.
    ///
    /// PARITY: for [`NpLink::Remote`] the log has txn-id 0. Shard 0 gives the id.
    pub fn send_request_presence_logout(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        portal_account_id: Id128,
    ) -> bool {
        let body = NpRequestBody::PresenceLogOut {
            user_id: portal_account_id,
        };
        let (sent, txn_id) = self.send(cx, NpSend::request(SRV_PRES_LOGOUT, body, None));
        if sent {
            tracing::debug!(user_id = %portal_account_id, txn_id, "[np], presence logout sent");
        } else {
            tracing::error!(user_id = %portal_account_id, "[np], presence logout send fail");
        }
        sent
    }

    /// PDB: `NPGameServiceChannel::SendRequestPresenceKick` (LobbyDaemon 0xd09b0).
    ///
    /// LIFT: LTCG removed the transaction argument. The body sends with no transaction.
    pub fn send_request_presence_kick(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        portal_account_id: Id128,
        target_app_id: Id128,
        force: bool,
    ) -> bool {
        let body = NpRequestBody::PresenceKick {
            user_id: portal_account_id,
            app_id: target_app_id,
            force,
        };
        self.send(cx, NpSend::request(SRV_PRES_KICK, body, None)).0
    }

    /// PDB: `NPGameServiceChannel::SendRequestFriendSendMessage` (LobbyDaemon 0xd0a00). No null check of `t`.
    #[allow(clippy::too_many_arguments)] // The PDB signature has 8 arguments.
    pub fn send_request_friend_send_message(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        portal_account_id: Id128,
        dest_app_id_list: &[Id128],
        scope: Option<&str>,
        scope_id: Option<Id128>,
        message_name: Option<&str>,
        contents: &[FriendMessageField],
    ) -> bool {
        let body = NpRequestBody::FriendSendMessage {
            user_id: portal_account_id,
            app_ids: dest_app_id_list.to_vec(),
            scope: scope.map(str::to_owned),
            scope_id,
            message_name: message_name.map(str::to_owned),
            contents: contents.to_vec(),
        };
        self.send(cx, NpSend::request(SRV_FRIEND_SEND_MESSAGE, body, t)).0
    }

    /// PDB: `NPGameServiceChannel::SendRequestChargeGetInfo` (LobbyDaemon 0xd0e90).
    pub fn send_request_charge_get_info(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        portal_account_id: Id128,
        client_net_addr: u32,
    ) -> bool {
        let Some(t) = Self::check_tran(t, "charge get info") else {
            return false;
        };
        let body = NpRequestBody::ChargeGetInfo {
            user_id: portal_account_id,
            client_net_address: address_string(client_net_addr),
        };
        self.send(cx, NpSend::request(SRV_CHARGE_GET_INFO, body, Some(t)))
            .0
    }

    /// PDB: `NPGameServiceChannel::SendRequestChargeStart` (LobbyDaemon 0xd0fc0).
    ///
    /// LIFT: LTCG removed the client instance count argument. The body sends 1.
    pub fn send_request_charge_start(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        portal_account_id: Id128,
        client_net_addr: u32,
        wid: i16,
    ) -> bool {
        let Some(t) = Self::check_tran(t, "charge start") else {
            return false;
        };
        let body = NpRequestBody::ChargeStart {
            user_id: portal_account_id,
            client_net_address: address_string(client_net_addr),
            // PDB: `msg.nWorldCode = wid`: a sign extension of the short.
            world_code: i32::from(wid).cast_unsigned(),
            client_instance_count: 1,
        };
        self.send(cx, NpSend::request(SRV_CHARGE_START, body, Some(t))).0
    }

    /// PDB: `NPGameServiceChannel::SendRequestChargeStop` (LobbyDaemon 0xd1110). No null check of `t`.
    ///
    /// BUG(fixed): 0xd1110: `wcscpy_s(ChargeKey, 65, ..)` stops the process when the key has more than 64
    /// characters. Fix: the Rust code sends the first 64 characters. Client sees: same (the NP side gives
    /// the key, and it has at most 64 characters).
    pub fn send_request_charge_stop(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        portal_account_id: Id128,
        client_net_addr: u32,
        charge_key: &str,
    ) -> bool {
        let body = NpRequestBody::ChargeStop {
            user_id: portal_account_id,
            client_net_address: address_string(client_net_addr),
            charge_key: charge_key.chars().take(64).collect(),
        };
        self.send(cx, NpSend::request(SRV_CHARGE_STOP, body, t)).0
    }

    /// PDB: `NPGameServiceChannel::SendRequestChargeAbandon` (LobbyDaemon 0xd1230).
    ///
    /// BUG(fixed): 0xd1230: the same `wcscpy_s` stop as `SendRequestChargeStop`. Fix and client: the same.
    pub fn send_request_charge_abandon(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        portal_account_id: Id128,
        charge_key: &str,
    ) -> bool {
        let Some(t) = Self::check_tran(t, "charge abandon") else {
            return false;
        };
        let body = NpRequestBody::ChargeAbandon {
            user_id: portal_account_id,
            charge_key: charge_key.chars().take(64).collect(),
        };
        self.send(cx, NpSend::request(SRV_CHARGE_ABANDON, body, Some(t)))
            .0
    }

    /// PDB: `NPGameServiceChannel::SendResponseChargeRequestStopFail` (LobbyDaemon 0xd1310).
    pub fn send_response_charge_request_stop_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        txnid: u32,
        reason: Option<&str>,
        net_error: i32,
    ) -> bool {
        let body = NpRequestBody::ResponseChargeRequestStop {
            status_code: 400,
            reason: reason.map(str::to_owned),
            error_code: net_error,
        };
        let send = NpSend {
            command: SRV_CHARGE_REQUEST_STOP,
            message_type: EMessageType::Response,
            txn_id: txnid,
            body,
            response: false,
            tran: None,
        };
        self.send(cx, send).0
    }

    /// PDB: `NPGameServiceChannel::SendRequestListUserLastPresences` (LobbyDaemon 0xd1390).
    pub fn send_request_list_user_last_presences(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        portal_account_id: Id128,
    ) -> bool {
        let Some(t) = Self::check_tran(t, "list user last presences") else {
            return false;
        };
        let body = NpRequestBody::GameAccountListUserLastPresences {
            user_id: portal_account_id,
        };
        self.send(
            cx,
            NpSend::request(SRV_GAMEACCOUNT_LIST_USER_LAST_PRESENCES, body, Some(t)),
        )
        .0
    }

    /// PDB: `NPGameServiceChannel::SendRequestGradeListAllGrades` (LobbyDaemon 0xd1410). No null check of `t`.
    ///
    /// The app group code is the NP game code. A code with more than 8 characters does not fit `wchar_t[9]`.
    pub fn send_request_grade_list_all_grades(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        portal_account_id: Id128,
        game_code: &str,
    ) -> bool {
        if game_code.encode_utf16().count() > 8 {
            tracing::error!(
                "== CRASH == [np], send request grade list-all-grades fail; insufficient app-group-code buffer"
            );
            return false;
        }
        let body = NpRequestBody::GradeListAllGrades {
            user_id: portal_account_id,
            daily_reward_info: 0,
            app_group_code: game_code.to_owned(),
        };
        self.send(cx, NpSend::request(COMMON_GRADE_LIST_ALL_GRADES, body, t))
            .0
    }

    /// PDB: `NPGameServiceChannel::SendRequestProfileGetUserProfile` (LobbyDaemon 0xd1ce0).
    pub fn send_request_profile_get_user_profile(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        user_id: Id128,
    ) -> bool {
        let Some(t) = Self::check_tran(t, "profile get user profile") else {
            return false;
        };
        let body = NpRequestBody::ProfileGetUserProfile { user_id };
        self.send(cx, NpSend::request(SRV_PROFILE_GET_USER_PROFILE, body, Some(t)))
            .0
    }

    /// LIFT: the send of `SecondPasswordGetStatusJob` (the C++ job builds the message and calls `SendMsg`).
    pub fn send_request_second_password_get_status(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        user_id: Id128,
        r#type: i32,
    ) -> bool {
        let body = NpRequestBody::SecondPasswordGetStatus { user_id, r#type };
        self.send(cx, NpSend::request(COMMON_SECONDPWD_GET_STATUS, body, t))
            .0
    }

    /// LIFT: the send of `SecondPasswordIsVerifiedJob` (the C++ job builds the message and calls `SendMsg`).
    pub fn send_request_second_password_is_verified(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<NpLobbyJobTransaction>,
        user_id: Id128,
        r#type: i32,
        action_index: u32,
    ) -> bool {
        let body = NpRequestBody::SecondPasswordIsVerified {
            user_id,
            r#type,
            action_index,
        };
        self.send(cx, NpSend::request(SRV_SECONDPWD_IS_VERIFIED, body, t))
            .0
    }
}
