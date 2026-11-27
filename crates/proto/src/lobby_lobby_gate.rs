//! Packets between LobbyGate and LobbyDaemon.
//!
//! Source: bns-lift `src/Server/Packet/LobbyLobbyGatePacketCommand.h`. Each packet gives its C++ format string and call site.

mod ids;

pub use ids::*;

use contract::wire::{Decode, DecodeError, Encode, EncodeError, Reader, WStr, Writer};

use crate::field::{Field, Repeat, Rest};

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// One game world. The names are from the read site. Site: `LobbyDaemon/GameWorld.cpp`, `GameWorld::FetchWorldInfo` (send). `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_HelloOk` and `HandleLobbyLobbyGate_UpdateWorldInfoListNotify` (read).
    pub struct LobbyLobbyGateWorldInfo<'a>: "hhsQQiihhiQQQQQQQ" {
        /// C++: `worldId`.
        pub world_id: i16,
        /// C++: `worldClusterId`.
        pub world_cluster_id: i16,
        /// C++: `worldName`.
        pub world_name: WStr<'a> [max 16],
        /// C++: `worldType`.
        pub world_type: u8,
        /// C++: `playType`.
        pub play_type: u8,
        /// C++: `publicAddress`.
        pub public_address: i32,
        /// C++: `internalAddress`.
        pub internal_address: i32,
        /// C++: `publicPort`.
        pub public_port: i16,
        /// C++: `mobilePort`.
        pub mobile_port: i16,
        /// C++: `worldScore`.
        pub world_score: i32,
        /// C++: `worldLive`.
        pub world_live: u8,
        /// C++: `entrance`.
        pub entrance: u8,
        /// C++: `characterCreation`.
        pub character_creation: u8,
        /// C++: `characterCreationLimitedOnNewAccount`.
        pub character_creation_limited_on_new_account: u8,
        /// C++: `recommend`.
        pub recommend: u8,
        /// C++: `brandnew`.
        pub brandnew: u8,
        /// C++: `crowdness`.
        pub crowdness: u8,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// One grade level. Site: `LobbyDaemon/GradeService.cpp`, `GradeService::FetchGradeLevel` (send).
    pub struct LobbyLobbyGateGradeLevelInfo: "iiiii" {
        /// C++: `_gradeLevel.level`.
        pub level: i32,
        /// C++: `_gradeLevel.score`.
        pub score: i32,
        /// C++: `_gradeLevel.minLevelScore`.
        pub min_level_score: i32,
        /// C++: `_gradeLevel.maxLevelScore`.
        pub max_level_score: i32,
        /// C++: `_gradeLevel.maxGradeScore`.
        pub max_grade_score: i32,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// One grade. Site: `LobbyDaemon/GradeService.cpp`, `Grade::FetchGame` (send).
    pub struct LobbyLobbyGateGradeInfo: "iiQiqq" {
        /// C++: `_gameGradeKey`.
        pub game_grade_key: i32,
        /// C++: `_gradeId`.
        pub grade_id: i32,
        /// C++: `_activation`.
        pub activation: u8,
        /// C++: `_gradeCount`.
        pub grade_count: i32,
        /// C++: `_effectiveFrom`.
        pub effective_from: i64,
        /// C++: `_effectiveTo`.
        pub effective_to: i64,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// The account experience. Site: `LobbyGateChannel::SendStartSessionWithNPTokenOk` and `LobbyGateChannel::SendStartSessionWithLobbyTokenOk` (LobbyDaemon, send).
    pub struct LobbyLobbyGateAccountExpInfo: "qiq" {
        /// C++: `accExpInfo._info.exp`.
        pub exp: i64 [reserve 0x14],
        /// C++: `accExpInfo._info.expQuotaPerDay`.
        pub exp_quota_per_day: i32,
        /// C++: `accExpInfo._info.lastUpdateTime`.
        pub last_update_time: i64,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// One lobby service item. PDB: `LobbyServiceItem`. Site: `LobbyGateChannel::SendTakeGoodsOk` and `LobbyGateChannel::SendListLobbyServiceItemInfoOk` (LobbyDaemon, send).
    pub struct LobbyLobbyGateLobbyServiceItem: "qqqiQ" {
        /// C++: `ownerPcId`.
        pub owner_pc_id: u64 [reserve 0x1D],
        /// C++: `instanceId`.
        pub instance_id: u64,
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `dataId`.
        pub data_id: i32,
        /// C++: `state`.
        pub state: u8,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyDChannel.cpp`, `LobbyD::hello` (send).
    pub struct LobbyLobbyGateHelloReq: "LobbyLobbyGate_HelloReqCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_HELLO_REQ_CMD, "hhhh" {
        /// C++: `config->_predefinedWorldId`.
        pub predefined_world_id: i16,
        /// C++: the literal `58`. The C++ name is not known. // ❓
        pub packet_version: i16,
        /// C++: `config->_internalPort`.
        pub internal_port: i16,
    }
}

fragment_head! {
    /// Full C++ format: `"hiChhsQQiihhiQQQQQQQ;QQqCqqiQiic;"`.
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_HelloOk` (read).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyLobbyGateHelloOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyLobbyGateWorldInfo { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    /// 6. `compose(&LobbyLobbyGateHelloOkPcCafeMileage { .. })`
    /// 7. `start_repeat()`
    /// 8. for each item: `compose(&LobbyLobbyGateHelloOkFeverTimeSchedule { .. })`
    /// 9. `inc_repeat_count()`
    /// 10. `pop_repeat_count()`
    pub struct LobbyLobbyGateHelloOk: "LobbyLobbyGate_HelloOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_HELLO_OK_CMD, "hi" {
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyLobbyGateHelloOk`].
    pub struct LobbyLobbyGateHelloOkPcCafeMileage: "QQq" {
        /// C++: `enablePcCafeMileage`.
        pub enable_pc_cafe_mileage: u8,
        /// C++: `enablePcCafeMileageDeposit`.
        pub enable_pc_cafe_mileage_deposit: u8,
        /// C++: `pcCafeMileageSeasonExpireTime`.
        pub pc_cafe_mileage_season_expire_time: i64,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyLobbyGateHelloOk`].
    pub struct LobbyLobbyGateHelloOkFeverTimeSchedule: "qqiQiic" {
        /// C++: `startTime`.
        pub start_time: i64,
        /// C++: `endTime`.
        pub end_time: i64,
        /// C++: `feverPoints`.
        pub fever_points: i32,
        /// C++: `repeatType`.
        pub repeat_type: u8,
        /// C++: `repeatStartTime`.
        pub repeat_start_time: i32,
        /// C++: `repeatDuration`.
        pub repeat_duration: i32,
        /// C++: `daysOfWeek`.
        pub days_of_week: u8,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_HelloFail` (read).
    pub struct LobbyLobbyGateHelloFail: "LobbyLobbyGate_HelloFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_HELLO_FAIL_CMD, "hh" {
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

fragment_head! {
    /// Full C++ format: `"hiChhsQQiihhiQQQQQQQ;"`.
    /// Site: `LobbyDaemon/GameWorld.cpp`, `GameWorldRegistry::FetchWorldInfoList` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_UpdateWorldInfoListNotify` (read).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyLobbyGateUpdateWorldInfoListNotify { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyLobbyGateWorldInfo { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    pub struct LobbyLobbyGateUpdateWorldInfoListNotify: "LobbyLobbyGate_UpdateWorldInfoListNotifyCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_UPDATE_WORLD_INFO_LIST_NOTIFY_CMD, "hi" {
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannelManager::BroadcastAnnounceNotify` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_AnnounceNotify` (read).
    pub struct LobbyLobbyGateAnnounceNotify<'a>: "LobbyLobbyGate_AnnounceNotifyCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_ANNOUNCE_NOTIFY_CMD, "hs" {
        /// C++: `message`.
        pub message: WStr<'a> [max 1024],
    }
}

packet! {
    /// Site: `LobbyGate/LobbyDChannel.cpp`, `LobbyD::SendInitSessionWithNPTokenReq` (send).
    pub struct LobbyLobbyGateInitSessionWithNPTokenReq: "LobbyLobbyGate_InitSessionWithNPTokenReqCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_INIT_SESSION_WITH_NP_TOKEN_REQ_CMD, "hqooi" {
        /// C++: `gateKey`.
        pub gate_key: u64,
        /// C++: `npToken`.
        pub np_token: [u8; 16],
        /// C++: `portalAccountId`.
        pub portal_account_id: [u8; 16],
        /// C++: `ipAddress`.
        pub ip_address: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendInitSessionWithNPTokenOk` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_InitSessionWithNPTokenOk` (read).
    pub struct LobbyLobbyGateInitSessionWithNPTokenOk: "LobbyLobbyGate_InitSessionWithNPTokenOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_INIT_SESSION_WITH_NP_TOKEN_OK_CMD, "hqqoo" {
        /// C++: `gatekey`.
        pub gate_key: u64,
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `nptoken`.
        pub np_token: [u8; 16],
        /// C++: `portalAccountId`.
        pub portal_account_id: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendInitSessionWithNPTokenFail` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_InitSessionWithNPTokenFail` (read).
    pub struct LobbyLobbyGateInitSessionWithNPTokenFail: "LobbyLobbyGate_InitSessionWithNPTokenFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_INIT_SESSION_WITH_NP_TOKEN_FAIL_CMD, "hqE" {
        /// C++: `gatekey`.
        pub gate_key: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyDChannel.cpp`, `LobbyD::SendStartSessionWithNPTokenReq` (send).
    ///
    /// The C++ call gives one more argument (`ipAddress`) than the format has. `Compose` ignores it. // ❓
    pub struct LobbyLobbyGateStartSessionWithNPTokenReq: "LobbyLobbyGate_StartSessionWithNPTokenReqCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_START_SESSION_WITH_NP_TOKEN_REQ_CMD, "hqoo" {
        /// C++: `cliKey`.
        pub cli_key: u64,
        /// C++: `npToken`.
        pub np_token: [u8; 16],
        /// C++: `portalAccountId`.
        pub portal_account_id: [u8; 16],
    }
}

fragment_head! {
    /// Full C++ format: `"hiqQoihCiiiii;CiiQiqq;Qqiqiq"`.
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendStartSessionWithNPTokenOk` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_StartSessionWithNPTokenOk` (read).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyLobbyGateStartSessionWithNPTokenOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyLobbyGateGradeLevelInfo { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    /// 6. `start_repeat()`
    /// 7. for each item: `compose(&LobbyLobbyGateGradeInfo { .. })`
    /// 8. `inc_repeat_count()`
    /// 9. `pop_repeat_count()`
    /// 10. `compose(&LobbyLobbyGateStartSessionWithNPTokenOkTail { .. })`
    /// 11. `compose(&LobbyLobbyGateAccountExpInfo { .. })`
    pub struct LobbyLobbyGateStartSessionWithNPTokenOk: "LobbyLobbyGate_StartSessionWithNPTokenOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_START_SESSION_WITH_NP_TOKEN_OK_CMD, "hiqQoih" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `createInitialUserName`.
        pub create_initial_user_name: u8,
        /// C++: `infoGateToken`.
        pub info_gate_token: [u8; 16],
        /// C++: `infoGatePubAddr`.
        pub info_gate_pub_addr: i32,
        /// C++: `infoGatePubPort`.
        pub info_gate_pub_port: i16,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyLobbyGateStartSessionWithNPTokenOk`].
    pub struct LobbyLobbyGateStartSessionWithNPTokenOkTail: "Qqi" {
        /// C++: `teen`.
        pub teen: u8 [reserve 0xD],
        /// C++: `closestEndTime`.
        pub closest_end_time: i64,
        /// C++: `remainJumpingCharacterCreationQuota`.
        pub remain_jumping_character_creation_quota: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendStartSessionWithNPTokenFail` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_StartSessionWithNPTokenFail` (read).
    pub struct LobbyLobbyGateStartSessionWithNPTokenFail: "LobbyLobbyGate_StartSessionWithNPTokenFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_START_SESSION_WITH_NP_TOKEN_FAIL_CMD, "hqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyDChannel.cpp`, `LobbyD::SendInitSessionWithLobbyTokenReq` (send).
    pub struct LobbyLobbyGateInitSessionWithLobbyTokenReq: "LobbyLobbyGate_InitSessionWithLobbyTokenReqCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_INIT_SESSION_WITH_LOBBY_TOKEN_REQ_CMD, "hqqqi" {
        /// C++: `gateKey`.
        pub gate_key: u64,
        /// C++: `cliKey`.
        pub cli_key: u64,
        /// C++: `lobbyToken`.
        pub lobby_token: u64,
        /// C++: `ipAddress`.
        pub ip_address: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendInitSessionWithLobbyTokenOk` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_InitSessionWithLobbyTokenOk` (read).
    pub struct LobbyLobbyGateInitSessionWithLobbyTokenOk: "LobbyLobbyGate_InitSessionWithLobbyTokenOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_INIT_SESSION_WITH_LOBBY_TOKEN_OK_CMD, "hqq" {
        /// C++: `gatekey`.
        pub gate_key: u64,
        /// C++: `clikey`.
        pub cli_key: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendInitSessionWithLobbyTokenFail` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_InitSessionWithLobbyTokenFail` (read).
    pub struct LobbyLobbyGateInitSessionWithLobbyTokenFail: "LobbyLobbyGate_InitSessionWithLobbyTokenFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_INIT_SESSION_WITH_LOBBY_TOKEN_FAIL_CMD, "hqE" {
        /// C++: `gatekey`.
        pub gate_key: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyDChannel.cpp`, `LobbyD::SendStartSessionWithLobbyTokenReq` (send).
    pub struct LobbyLobbyGateStartSessionWithLobbyTokenReq: "LobbyLobbyGate_StartSessionWithLobbyTokenReqCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_START_SESSION_WITH_LOBBY_TOKEN_REQ_CMD, "hq" {
        /// C++: `cliKey`.
        pub cli_key: u64,
    }
}

fragment_head! {
    /// Full C++ format: `"hiqCiiiii;CiiQiqq;iqiq"`.
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendStartSessionWithLobbyTokenOk` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_StartSessionWithLobbyTokenOk` (read).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyLobbyGateStartSessionWithLobbyTokenOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyLobbyGateGradeLevelInfo { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    /// 6. `start_repeat()`
    /// 7. for each item: `compose(&LobbyLobbyGateGradeInfo { .. })`
    /// 8. `inc_repeat_count()`
    /// 9. `pop_repeat_count()`
    /// 10. `compose(&LobbyLobbyGateStartSessionWithLobbyTokenOkQuota { .. })`
    /// 11. `compose(&LobbyLobbyGateAccountExpInfo { .. })`
    pub struct LobbyLobbyGateStartSessionWithLobbyTokenOk: "LobbyLobbyGate_StartSessionWithLobbyTokenOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_START_SESSION_WITH_LOBBY_TOKEN_OK_CMD, "hiq" {
        /// C++: `clikey`.
        pub cli_key: u64,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyLobbyGateStartSessionWithLobbyTokenOk`].
    pub struct LobbyLobbyGateStartSessionWithLobbyTokenOkQuota: "i" {
        /// C++: `remainJumpingCharacterCreationQuota`.
        pub remain_jumping_character_creation_quota: i32 [reserve 4],
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendStartSessionWithLobbyTokenFail` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_StartSessionWithLobbyTokenFail` (read).
    pub struct LobbyLobbyGateStartSessionWithLobbyTokenFail: "LobbyLobbyGate_StartSessionWithLobbyTokenFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_START_SESSION_WITH_LOBBY_TOKEN_FAIL_CMD, "hqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyDChannel.cpp`, `LobbyD::SendLostAnonymousConnectionNotify` (send).
    pub struct LobbyLobbyGateLostAnonymousConnectionNotify: "LobbyLobbyGate_LostAnonymousConnectionNotifyCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_LOST_ANONYMOUS_CONNECTION_NOTIFY_CMD, "hq" {
        /// C++: `gateKey`.
        pub gate_key: u64,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyDChannel.cpp`, `LobbyD::SendLostConnectionNotify` (send).
    pub struct LobbyLobbyGateLostConnectionNotify: "LobbyLobbyGate_LostConnectionNotifyCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_LOST_CONNECTION_NOTIFY_CMD, "hq" {
        /// C++: `cliKey`.
        pub cli_key: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendCloseAnonymousSessionNotify` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_CloseAnonymousSessionNotify` (read).
    pub struct LobbyLobbyGateCloseAnonymousSessionNotify: "LobbyLobbyGate_CloseAnonymousSessionNotifyCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CLOSE_ANONYMOUS_SESSION_NOTIFY_CMD, "hq" {
        /// C++: `gatekey`.
        pub gate_key: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendCloseSessionNotify` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_CloseSessionNotify` (read).
    pub struct LobbyLobbyGateCloseSessionNotify: "LobbyLobbyGate_CloseSessionNotifyCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CLOSE_SESSION_NOTIFY_CMD, "hq" {
        /// C++: `clikey`.
        pub cli_key: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendKickNotify` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_KickNotify` (read).
    pub struct LobbyLobbyGateKickNotify: "LobbyLobbyGate_KickNotifyCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_KICK_NOTIFY_CMD, "hqQ" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `reason`.
        pub reason: u8,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyLobbyGatePacketHandler.cpp`, `HandleLobbyLobbyGate_GetEnterWorldTokenReq` (read).
    pub struct LobbyLobbyGateGetEnterWorldTokenReq: "LobbyLobbyGate_GetEnterWorldTokenReqCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_ENTER_WORLD_TOKEN_REQ_CMD, "hqo" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slotid`.
        pub slotid: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGetEnterWorldTokenOk` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_GetEnterWorldTokenOk` (read).
    pub struct LobbyLobbyGateGetEnterWorldTokenOk: "LobbyLobbyGate_GetEnterWorldTokenOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_ENTER_WORLD_TOKEN_OK_CMD, "hqqh" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `token`.
        pub token: u64,
        /// C++: `worldId`.
        pub world_id: i16,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGetEnterWorldTokenFail` (send).
    pub struct LobbyLobbyGateGetEnterWorldTokenFail: "LobbyLobbyGate_GetEnterWorldTokenFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_ENTER_WORLD_TOKEN_FAIL_CMD, "hqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGetWaitInfoFail` (send).
    pub struct LobbyLobbyGateGetWaitInfoFail: "LobbyLobbyGate_GetWaitInfoFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_WAIT_INFO_FAIL_CMD, "hqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGiveupWaitOk` (send).
    pub struct LobbyLobbyGateGiveupWaitOk: "LobbyLobbyGate_GiveupWaitOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GIVEUP_WAIT_OK_CMD, "hq" {
        /// C++: `clikey`.
        pub cli_key: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGiveupWaitFail` (send).
    pub struct LobbyLobbyGateGiveupWaitFail: "LobbyLobbyGate_GiveupWaitFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GIVEUP_WAIT_FAIL_CMD, "hqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendEndWaitNotify` (send).
    pub struct LobbyLobbyGateEndWaitNotify: "LobbyLobbyGate_EndWaitNotifyCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_END_WAIT_NOTIFY_CMD, "hqq" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `token`.
        pub token: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyLobbyGatePacketHandler.cpp`, `HandleLobbyLobbyGate_GetCharacterInfoListReq` (read).
    pub struct LobbyLobbyGateGetCharacterInfoListReq: "LobbyLobbyGate_GetCharacterInfoListReqCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_CHARACTER_INFO_LIST_REQ_CMD, "hq" {
        /// C++: `clikey`.
        pub cli_key: u64,
    }
}

fragment_head! {
    /// Full C++ format: `"hiqqhCqohsbqQQi;"`.
    /// Site: `LobbyDaemon/LobbyLobbyGatePacketHandler.cpp`, `HandleLobbyLobbyGate_GetCharacterInfoListReq` (send).
    /// Site: `LobbyDaemon/Character.cpp`, `Character::FetchCharacterInfo` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_GetCharacterInfoListOk` (read).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyLobbyGateGetCharacterInfoListOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyLobbyGateGetCharacterInfoListOkItem { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    pub struct LobbyLobbyGateGetCharacterInfoListOk: "LobbyLobbyGate_GetCharacterInfoListOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_CHARACTER_INFO_LIST_OK_CMD, "hiqqh" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `now`.
        pub now: i64,
        /// C++: `_timeZoneBias`.
        pub time_zone_bias: i16,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyLobbyGateGetCharacterInfoListOk`].
    pub struct LobbyLobbyGateGetCharacterInfoListOkItem<'a>: "qohsbqQQi" {
        /// C++: `_db.pcid`.
        pub pcid: u64,
        /// C++: `_db.slotid`.
        pub slotid: [u8; 16],
        /// C++: `_db.belongingWorld`.
        pub belonging_world: i16,
        /// C++: `_db.name`.
        pub name: WStr<'a> [max 32],
        /// C++: `_db.showcase`.
        // `char characterData[1024]` (LobbyGate/LobbyDPacketHandler.cpp:1153).
        pub showcase: &'a [u8] [max 1024],
        /// C++: `_db.lastPlayEndTime`.
        pub last_play_end_time: i64,
        /// C++: `value`.
        pub state: u8,
        /// C++: `_db.jumpingCharacterState`.
        pub jumping_character_state: u8,
        /// C++: `remain`.
        pub delete_remain_time: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGetCharacterInfoListFail` (send).
    pub struct LobbyLobbyGateGetCharacterInfoListFail: "LobbyLobbyGate_GetCharacterInfoListFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_CHARACTER_INFO_LIST_FAIL_CMD, "hqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyLobbyGatePacketHandler.cpp`, `HandleLobbyLobbyGate_GetCharacterInfoReq` (read).
    pub struct LobbyLobbyGateGetCharacterInfoReq: "LobbyLobbyGate_GetCharacterInfoReqCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_CHARACTER_INFO_REQ_CMD, "hqo" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slotid`.
        pub slotid: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyLobbyGatePacketHandler.cpp:248`, `HandleLobbyLobbyGate_GetCharacterInfoReq` (send).
    /// Site: `LobbyDaemon/Character.cpp:148`, `Character::FetchCharacterInfo(Packet*, PacketComposer*)` (send).
    ///
    /// The fields after `cli_key` are the fields of [`LobbyLobbyGateGetCharacterInfoListOkItem`].
    /// LobbyGate has an empty handler for this command (`LobbyGate/LobbyDPacketHandler.cpp:1558`).
    pub struct LobbyLobbyGateGetCharacterInfoOk<'a>: "LobbyLobbyGate_GetCharacterInfoOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_CHARACTER_INFO_OK_CMD, "hqqohsbqQQi" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `_db.pcid`.
        pub pcid: u64,
        /// C++: `_db.slotid`.
        pub slotid: [u8; 16],
        /// C++: `_db.belongingWorld`.
        pub belonging_world: i16,
        /// C++: `_db.name`.
        pub name: WStr<'a>,
        /// C++: `_db.showcase`.
        pub showcase: &'a [u8],
        /// C++: `_db.lastPlayEndTime`.
        pub last_play_end_time: i64,
        /// C++: `value`.
        pub state: u8,
        /// C++: `_db.jumpingCharacterState`.
        pub jumping_character_state: u8,
        /// C++: `remain`.
        pub delete_remain_time: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGetCharacterInfoFail` (send).
    pub struct LobbyLobbyGateGetCharacterInfoFail: "LobbyLobbyGate_GetCharacterInfoFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_CHARACTER_INFO_FAIL_CMD, "hqoE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendCreateCharacterOk` (send).
    pub struct LobbyLobbyGateCreateCharacterOk<'a>: "LobbyLobbyGate_CreateCharacterOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CREATE_CHARACTER_OK_CMD, "hqqohsbqQQii" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `pcId`.
        pub pc_id: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `wid`.
        pub wid: i16,
        /// C++: `characterName`.
        pub character_name: WStr<'a>,
        /// C++: `showcaseData`.
        pub showcase_data: &'a [u8],
        /// C++: `lastPlayEndDate`.
        pub last_play_end_date: i64,
        /// C++: the literal `1`. The C++ name is not known. // ❓
        pub state: u8,
        /// C++: `jumpingCharacterState`.
        pub jumping_character_state: u8,
        /// C++: the literal `0`. The C++ name is not known. // ❓
        pub unknown_0: i32,
        /// C++: `deleteRemainTime`.
        pub delete_remain_time: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendCreateCharacterFail` (send).
    pub struct LobbyLobbyGateCreateCharacterFail: "LobbyLobbyGate_CreateCharacterFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CREATE_CHARACTER_FAIL_CMD, "hqoE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendDeleteCharacterOk` (send).
    pub struct LobbyLobbyGateDeleteCharacterOk: "LobbyLobbyGate_DeleteCharacterOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_DELETE_CHARACTER_OK_CMD, "hqoQi" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `deleteActionType`.
        pub delete_action_type: u8,
        /// C++: `deleteRemainTime`.
        pub delete_remain_time: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendDeleteCharacterFail` (send).
    pub struct LobbyLobbyGateDeleteCharacterFail: "LobbyLobbyGate_DeleteCharacterFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_DELETE_CHARACTER_FAIL_CMD, "hqoQE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `stateCode`.
        pub state_code: u8,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendEndWaitCharacterDeletionNotify` (send).
    pub struct LobbyLobbyGateEndWaitCharacterDeletionNotify: "LobbyLobbyGate_EndWaitCharacterDeletionNotifyCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_END_WAIT_CHARACTER_DELETION_NOTIFY_CMD, "hqo" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendCancelWaitCharacterDeletionOk` (send).
    pub struct LobbyLobbyGateCancelWaitCharacterDeletionOk: "LobbyLobbyGate_CancelWaitCharacterDeletionOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CANCEL_WAIT_CHARACTER_DELETION_OK_CMD, "hqo" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendCancelWaitCharacterDeletionFail` (send).
    pub struct LobbyLobbyGateCancelWaitCharacterDeletionFail: "LobbyLobbyGate_CancelWaitCharacterDeletionFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CANCEL_WAIT_CHARACTER_DELETION_FAIL_CMD, "hqoQE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `stateCode`.
        pub state_code: u8,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendRecoverCharacterOk` (send).
    pub struct LobbyLobbyGateRecoverCharacterOk: "LobbyLobbyGate_RecoverCharacterOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_RECOVER_CHARACTER_OK_CMD, "hqo" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendRecoverCharacterFail` (send).
    pub struct LobbyLobbyGateRecoverCharacterFail: "LobbyLobbyGate_RecoverCharacterFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_RECOVER_CHARACTER_FAIL_CMD, "hqoQE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `stateCode`.
        pub state_code: u8,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/BindCharacterSlotJob.cpp`, `BindCharacterSlotJob::bindCharacterSlot` (send).
    pub struct LobbyLobbyGateBindCharacterSlotOk: "LobbyLobbyGate_BindCharacterSlotOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_BIND_CHARACTER_SLOT_OK_CMD, "hqoq" {
        /// C++: `_owner->_clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `_pcId`.
        pub pc_id: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendBindCharacterSlotFail` (send).
    pub struct LobbyLobbyGateBindCharacterSlotFail: "LobbyLobbyGate_BindCharacterSlotFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_BIND_CHARACTER_SLOT_FAIL_CMD, "hqoqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `pcId`.
        pub pc_id: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGetChargeInfoOk` (send).
    pub struct LobbyLobbyGateGetChargeInfoOk: "LobbyLobbyGate_GetChargeInfoOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_CHARGE_INFO_OK_CMD, "hqQQihQiQQQ" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `chargeBaseType`.
        pub charge_base_type: u8,
        /// C++: `personalInfo`.
        pub personal_info: u8,
        /// C++: `remainPlayTime`.
        pub remain_play_time: i32,
        /// C++: `reservations`.
        pub reservations: i16,
        /// C++: `valueType`.
        pub value_type: u8,
        /// C++: `itemId`.
        pub item_id: i32,
        /// C++: `computationBasis`.
        pub computation_basis: u8,
        /// C++: `pcCafeInfo`.
        pub pc_cafe_info: u8,
        /// C++: `ipKind`.
        pub ip_kind: u8,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGetChargeInfoFail` (send).
    pub struct LobbyLobbyGateGetChargeInfoFail: "LobbyLobbyGate_GetChargeInfoFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_CHARGE_INFO_FAIL_CMD, "hqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendAccountInventoryNotify` (send).
    pub struct LobbyLobbyGateAccountInventoryNotify: "LobbyLobbyGate_AccountInventoryNotifyCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_ACCOUNT_INVENTORY_NOTIFY_CMD, "hqQq" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `notificationType`.
        pub notification_type: u8,
        /// C++: `goodsItemInsIdMin`.
        pub goods_item_ins_id_min: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGetGoodsCountOk` (send).
    pub struct LobbyLobbyGateGetGoodsCountOk: "LobbyLobbyGate_GetGoodsCountOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_GOODS_COUNT_OK_CMD, "hqi" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `count`.
        pub count: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGetGoodsCountFail` (send).
    pub struct LobbyLobbyGateGetGoodsCountFail: "LobbyLobbyGate_GetGoodsCountFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_GOODS_COUNT_FAIL_CMD, "hqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

fragment_head! {
    /// Full C++ format: `"hiqCqiQQqqssissbbCiiibb;;"`.
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendListGoodsOk` (send).
    /// Site: `LobbyDaemon/AccountInventory.cpp`, `Goods::Fetch` (send, a stub in the lift).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_ListGoodsOk` (read).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyLobbyGateListGoodsOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyLobbyGateListGoodsOkGoods { .. })`
    /// 4. `start_repeat()`
    /// 5. for each item: `compose(&LobbyLobbyGateListGoodsOkGoodsItem { .. })`
    /// 6. `inc_repeat_count()`
    /// 7. `pop_repeat_count()`
    /// 8. `inc_repeat_count()`
    /// 9. `pop_repeat_count()`
    ///
    /// `Goods::Fetch` is a stub in the lift. The field names of the two item records are from the LobbyGate read site.
    pub struct LobbyLobbyGateListGoodsOk: "LobbyLobbyGate_ListGoodsOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_LIST_GOODS_OK_CMD, "hiq" {
        /// C++: `clikey`.
        pub cli_key: u64,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyLobbyGateListGoodsOk`].
    pub struct LobbyLobbyGateListGoodsOkGoods<'a>: "qiQQqqssissbb" {
        /// C++: `goodsId`.
        pub goods_id: u64,
        /// C++: `goodsNumber`.
        pub goods_number: i32,
        /// C++: `isRefundable`.
        pub is_refundable: u8,
        /// C++: `useRefundExpirationDate`.
        pub use_refund_expiration_date: u8,
        /// C++: `refundExpirationDate`.
        pub refund_expiration_date: i64,
        /// C++: `deliveryDate`.
        pub delivery_date: i64,
        /// C++: `senderDesc`.
        // `wchar_t senderDesc[51]` (LobbyGate/LobbyGatePredefine.cpp:90). `Decompose` needs `len + 1` units
        // (BloodLib/source/PacketBuffer.cpp, case 's').
        pub sender_desc: WStr<'a> [max 50],
        /// C++: `senderMessage`.
        pub sender_message: WStr<'a> [max 80],
        /// C++: `goodsIconId`.
        pub goods_icon_id: i32,
        /// C++: `goodsName`.
        pub goods_name: WStr<'a> [max 80],
        /// C++: `goodsDesc`.
        pub goods_desc: WStr<'a> [max 200],
        /// C++: `goodsRestrictionCondition`.
        pub goods_restriction_condition: &'a [u8],
        /// C++: `customizedGoodsAttribute`.
        pub customized_goods_attribute: &'a [u8],
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyLobbyGateListGoodsOk`].
    pub struct LobbyLobbyGateListGoodsOkGoodsItem<'a>: "iiibb" {
        /// C++: `itemNumber`.
        pub item_number: i32,
        /// C++: `itemAmount`.
        pub item_amount: i32,
        /// C++: `itemDataId`.
        pub item_data_id: i32,
        /// C++: `customizedItemAttribute_1`.
        pub customized_item_attribute_1: &'a [u8],
        /// C++: `customizedItemAttribute_2`.
        pub customized_item_attribute_2: &'a [u8],
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendListGoodsFail` (send).
    pub struct LobbyLobbyGateListGoodsFail: "LobbyLobbyGate_ListGoodsFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_LIST_GOODS_FAIL_CMD, "hqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

fragment_head! {
    /// Full C++ format: `"hiqqCqqqiQ;"`.
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendTakeGoodsOk` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_TakeGoodsOk` (read).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyLobbyGateTakeGoodsOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyLobbyGateLobbyServiceItem { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    pub struct LobbyLobbyGateTakeGoodsOk: "LobbyLobbyGate_TakeGoodsOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_TAKE_GOODS_OK_CMD, "hiqq" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `goodsId`.
        pub goods_id: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendTakeGoodsFail` (send).
    pub struct LobbyLobbyGateTakeGoodsFail: "LobbyLobbyGate_TakeGoodsFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_TAKE_GOODS_FAIL_CMD, "hqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

fragment_head! {
    /// Full C++ format: `"hiqQiCqqqiQ;"`.
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendListLobbyServiceItemInfoOk` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_ListLobbyServiceItemInfoOk` (read).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyLobbyGateListLobbyServiceItemInfoOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyLobbyGateLobbyServiceItem { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    pub struct LobbyLobbyGateListLobbyServiceItemInfoOk: "LobbyLobbyGate_ListLobbyServiceItemInfoOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_LIST_LOBBY_SERVICE_ITEM_INFO_OK_CMD, "hiqQi" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `searchType`.
        pub search_type: u8,
        /// C++: `searchCount`.
        pub search_count: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendListLobbyServiceItemInfoFail` (send).
    pub struct LobbyLobbyGateListLobbyServiceItemInfoFail: "LobbyLobbyGate_ListLobbyServiceItemInfoFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_LIST_LOBBY_SERVICE_ITEM_INFO_FAIL_CMD, "hqQE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `searchType`.
        pub search_type: u8,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGetLobbyServiceItemInfoOk` (send).
    pub struct LobbyLobbyGateGetLobbyServiceItemInfoOk: "LobbyLobbyGate_GetLobbyServiceItemInfoOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_LOBBY_SERVICE_ITEM_INFO_OK_CMD, "hqqqqiQ" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `item.ownerPcId`.
        pub owner_pc_id: u64,
        /// C++: `item.instanceId`.
        pub instance_id: u64,
        /// C++: `item.labelId`.
        pub label_id: u64,
        /// C++: `item.dataId`.
        pub data_id: i32,
        /// C++: `item.state`.
        pub state: u8,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGetLobbyServiceItemInfoFail` (send).
    pub struct LobbyLobbyGateGetLobbyServiceItemInfoFail: "LobbyLobbyGate_GetLobbyServiceItemInfoFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_LOBBY_SERVICE_ITEM_INFO_FAIL_CMD, "hqqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyLobbyGatePacketHandler.cpp`, `HandleLobbyLobbyGate_GetServiceEntryListReq` (read).
    pub struct LobbyLobbyGateGetServiceEntryListReq: "LobbyLobbyGate_GetServiceEntryListReqCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_SERVICE_ENTRY_LIST_REQ_CMD, "hq" {
        /// C++: `clikey`.
        pub cli_key: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp:981`, `LobbyGateChannel::SendGetServiceEntryListFail` (send, 0xbf3c0).
    /// Site: `LobbyDaemon/LobbyLobbyGatePacketHandler.cpp:381`, `HandleLobbyLobbyGate_GetServiceEntryListReq` (caller).
    ///
    // ❓ The C++ body of the sender is a `LIFT_STUB`. The fields are from the signature
    // `(unsigned long long, short)` and from the 18 other `"hqE"` fail senders of the same file.
    pub struct LobbyLobbyGateGetServiceEntryListFail: "LobbyLobbyGate_GetServiceEntryListFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_SERVICE_ENTRY_LIST_FAIL_CMD, "hqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

fragment_head! {
    /// Full C++ format: `"hiqCqQqohq;"`.
    /// Site: `LobbyDaemon/LobbyLobbyGatePacketHandler.cpp`, `HandleLobbyLobbyGate_GetServiceEntryListReq` (send).
    /// Site: `LobbyDaemon/LobbyService.cpp`, `LobbyService::Fetch` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_GetServiceEntryListOk` (read).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyLobbyGateGetServiceEntryListOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyLobbyGateGetServiceEntryListOkItem { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    ///
    /// The names of the last three item fields are from the LobbyGate read site. `LobbyService::Fetch` and its overrides give `slotid, 0, 0` or `ID128_GUID_ZERO, 0, 0`.
    pub struct LobbyLobbyGateGetServiceEntryListOk: "LobbyLobbyGate_GetServiceEntryListOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_SERVICE_ENTRY_LIST_OK_CMD, "hiq" {
        /// C++: `clikey`.
        pub cli_key: u64,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyLobbyGateGetServiceEntryListOk`].
    pub struct LobbyLobbyGateGetServiceEntryListOkItem: "qQqohq" {
        /// C++: `_db.serviceId`.
        pub service_id: i64,
        /// C++: `_db.serviceType`.
        pub service_type: u8,
        /// C++: `_db.itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `targetSlotId`.
        pub target_slot_id: [u8; 16],
        /// C++: `targetWorldId`.
        pub target_world_id: i16,
        /// C++: `hint1`.
        pub hint1: i64,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// The first part of [`LobbyLobbyGateGetServiceEntryListOkItem`]. Site: `LobbyDaemon/LobbyService.cpp`,
    /// `LobbyService::Fetch` (send, 0x6c330). The C++ starts a new frame when less than 17 bytes are free.
    pub struct LobbyLobbyGateServiceEntry: "qQq" {
        /// C++: `_db.serviceId`.
        pub service_id: u64 [reserve 0x11],
        /// C++: `_db.serviceType`.
        pub service_type: u8,
        /// C++: `_db.itemInstanceId`.
        pub item_instance_id: u64,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// The second part of [`LobbyLobbyGateGetServiceEntryListOkItem`]. Site: `LobbyDaemon/LobbyService.cpp`, the
    /// `Fetch` overrides of the services (send, for example 0x6f000). The C++ starts a new frame when less than
    /// 0x1A bytes are free.
    pub struct LobbyLobbyGateServiceEntryTarget: "ohq" {
        /// C++: `slotid` or `ID128_GUID_ZERO`.
        pub target_slot_id: [u8; 16] [reserve 0x1A],
        /// C++: the constant 0.
        pub target_world_id: i16,
        /// C++: the constant 0.
        pub hint1: i64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendChangeCharacterAppearanceWithAccountInventoryItemOk` (send).
    pub struct LobbyLobbyGateChangeCharacterAppearanceWithAccountInventoryItemOk<'a>: "LobbyLobbyGate_ChangeCharacterAppearanceWithAccountInventoryItemOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CHANGE_CHARACTER_APPEARANCE_WITH_ACCOUNT_INVENTORY_ITEM_OK_CMD, "hqobqq" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `newShowcaseData`.
        pub new_showcase_data: &'a [u8],
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendChangeCharacterAppearanceWithAccountInventoryItemFail` (send).
    pub struct LobbyLobbyGateChangeCharacterAppearanceWithAccountInventoryItemFail: "LobbyLobbyGate_ChangeCharacterAppearanceWithAccountInventoryItemFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CHANGE_CHARACTER_APPEARANCE_WITH_ACCOUNT_INVENTORY_ITEM_FAIL_CMD, "hqoqqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendChangeCharacterSexWithAccountInventoryItemOk` (send).
    pub struct LobbyLobbyGateChangeCharacterSexWithAccountInventoryItemOk<'a>: "LobbyLobbyGate_ChangeCharacterSexWithAccountInventoryItemOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CHANGE_CHARACTER_SEX_WITH_ACCOUNT_INVENTORY_ITEM_OK_CMD, "hqobqq" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `newShowcaseData`.
        pub new_showcase_data: &'a [u8],
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendChangeCharacterSexWithAccountInventoryItemFail` (send).
    pub struct LobbyLobbyGateChangeCharacterSexWithAccountInventoryItemFail: "LobbyLobbyGate_ChangeCharacterSexWithAccountInventoryItemFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CHANGE_CHARACTER_SEX_WITH_ACCOUNT_INVENTORY_ITEM_FAIL_CMD, "hqoqqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendChangeCharacterRaceWithAccountInventoryItemOk` (send).
    pub struct LobbyLobbyGateChangeCharacterRaceWithAccountInventoryItemOk<'a>: "LobbyLobbyGate_ChangeCharacterRaceWithAccountInventoryItemOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CHANGE_CHARACTER_RACE_WITH_ACCOUNT_INVENTORY_ITEM_OK_CMD, "hqobqq" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `newShowcaseData`.
        pub new_showcase_data: &'a [u8],
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendChangeCharacterRaceWithAccountInventoryItemFail` (send).
    pub struct LobbyLobbyGateChangeCharacterRaceWithAccountInventoryItemFail: "LobbyLobbyGate_ChangeCharacterRaceWithAccountInventoryItemFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CHANGE_CHARACTER_RACE_WITH_ACCOUNT_INVENTORY_ITEM_FAIL_CMD, "hqoqqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendRenameCharacterWithAccountInventoryItemOk` (send).
    pub struct LobbyLobbyGateRenameCharacterWithAccountInventoryItemOk<'a>: "LobbyLobbyGate_RenameCharacterWithAccountInventoryItemOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_RENAME_CHARACTER_WITH_ACCOUNT_INVENTORY_ITEM_OK_CMD, "hqosqq" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `newName`.
        pub new_name: WStr<'a>,
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendRenameCharacterWithAccountInventoryItemFail` (send).
    pub struct LobbyLobbyGateRenameCharacterWithAccountInventoryItemFail: "LobbyLobbyGate_RenameCharacterWithAccountInventoryItemFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_RENAME_CHARACTER_WITH_ACCOUNT_INVENTORY_ITEM_FAIL_CMD, "hqoqqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendAddSlotWithAccountInventoryItemOk` (send).
    pub struct LobbyLobbyGateAddSlotWithAccountInventoryItemOk: "LobbyLobbyGate_AddSlotWithAccountInventoryItemOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_ADD_SLOT_WITH_ACCOUNT_INVENTORY_ITEM_OK_CMD, "hqqqo" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `slot`.
        pub slot: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendAddSlotWithAccountInventoryItemFail` (send).
    pub struct LobbyLobbyGateAddSlotWithAccountInventoryItemFail: "LobbyLobbyGate_AddSlotWithAccountInventoryItemFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_ADD_SLOT_WITH_ACCOUNT_INVENTORY_ITEM_FAIL_CMD, "hqqqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendChangeUserNameWithAccountInventoryItemOk` (send).
    pub struct LobbyLobbyGateChangeUserNameWithAccountInventoryItemOk<'a>: "LobbyLobbyGate_ChangeUserNameWithAccountInventoryItemOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CHANGE_USER_NAME_WITH_ACCOUNT_INVENTORY_ITEM_OK_CMD, "hqsqqi" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `newUserName`.
        pub new_user_name: WStr<'a>,
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `itemDataId`.
        pub item_data_id: u32,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendChangeUserNameWithAccountInventoryItemFail` (send).
    pub struct LobbyLobbyGateChangeUserNameWithAccountInventoryItemFail: "LobbyLobbyGate_ChangeUserNameWithAccountInventoryItemFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CHANGE_USER_NAME_WITH_ACCOUNT_INVENTORY_ITEM_FAIL_CMD, "hqqqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyLobbyGatePacketHandler.cpp`, `HandleLobbyLobbyGate_ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq` (read).
    pub struct LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq: "LobbyLobbyGate_ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_EXTEND_JUMPING_CHARACTER_CREATION_QUOTA_WITH_ACCOUNT_INVENTORY_ITEM_REQ_CMD, "hqqqi" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `param.labelId`.
        pub label_id: u64,
        /// C++: `param.itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `param.itemDataId`.
        pub item_data_id: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk` (send).
    pub struct LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk: "LobbyLobbyGate_ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_EXTEND_JUMPING_CHARACTER_CREATION_QUOTA_WITH_ACCOUNT_INVENTORY_ITEM_OK_CMD, "hqqqi" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `remainQuota`.
        pub remain_quota: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail` (send).
    pub struct LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail: "LobbyLobbyGate_ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_EXTEND_JUMPING_CHARACTER_CREATION_QUOTA_WITH_ACCOUNT_INVENTORY_ITEM_FAIL_CMD, "hqqqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendCreateInitialUserNameOk` (send).
    pub struct LobbyLobbyGateCreateInitialUserNameOk<'a>: "LobbyLobbyGate_CreateInitialUserNameOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CREATE_INITIAL_USER_NAME_OK_CMD, "hqs" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `newUserName`.
        pub new_user_name: WStr<'a>,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendCreateInitialUserNameFail` (send).
    pub struct LobbyLobbyGateCreateInitialUserNameFail: "LobbyLobbyGate_CreateInitialUserNameFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CREATE_INITIAL_USER_NAME_FAIL_CMD, "hqE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendActivateGradeOk` (send).
    pub struct LobbyLobbyGateActivateGradeOk: "LobbyLobbyGate_ActivateGradeOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_ACTIVATE_GRADE_OK_CMD, "hqiiqq" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `gameGradeKey`.
        pub game_grade_key: i32,
        /// C++: `gradeId`.
        pub grade_id: i32,
        /// C++: `effectiveFrom`.
        pub effective_from: i64,
        /// C++: `effectiveTo`.
        pub effective_to: i64,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendActivateGradeFail` (send).
    pub struct LobbyLobbyGateActivateGradeFail: "LobbyLobbyGate_ActivateGradeFailCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_ACTIVATE_GRADE_FAIL_CMD, "hqQiE" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `keyType`.
        pub key_type: u8,
        /// C++: `key`.
        pub key: i32,
        /// C++: `reason`.
        pub reason: LobbyLobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendChangedGradeNotify` (send).
    pub struct LobbyLobbyGateChangedGradeNotify: "LobbyLobbyGate_ChangedGradeNotifyCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CHANGED_GRADE_NOTIFY_CMD, "hqiiQiqqQ" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `gameGradeKey`.
        pub game_grade_key: i32,
        /// C++: `gradeId`.
        pub grade_id: i32,
        /// C++: `activation`.
        pub activation: u8,
        /// C++: `gradeCount`.
        pub grade_count: i32,
        /// C++: `totalEffectiveFrom`.
        pub total_effective_from: i64,
        /// C++: `totalEffectiveTo`.
        pub total_effective_to: i64,
        /// C++: `reasonCode`.
        pub reason_code: u8,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendChangedGradeLevelNotify` (send).
    pub struct LobbyLobbyGateChangedGradeLevelNotify: "LobbyLobbyGate_ChangedGradeLevelNotifyCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_CHANGED_GRADE_LEVEL_NOTIFY_CMD, "hqiiiii" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `levelId`.
        pub level_id: i32,
        /// C++: `accumulateGradeScore`.
        pub accumulate_grade_score: i32,
        /// C++: `minimumLevelScore`.
        pub minimum_level_score: i32,
        /// C++: `maximumLevelScore`.
        pub maximum_level_score: i32,
        /// C++: `maximumGradeScore`.
        pub maximum_grade_score: i32,
    }
}

// LIFT: no PDB name. One item of the repeat block of the two wait info packets.
record! {
    /// One wait queue. PDB: `WaitQueueInfo`.
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendStartWaitNotify` and
    /// `LobbyGateChannel::SendGetWaitInfoOk` (send).
    pub struct LobbyLobbyGateWaitQueueInfo: "ch" {
        /// C++: `info.queueType`. The C++ changes it to a `signed char` first.
        pub queue_type: i8,
        /// C++: `info.waitingPlayerCount`.
        pub waiting_player_count: i16,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendStartWaitNotify` (send).
    ///
    /// A plain packet with a repeat block (`RepeatPacketComposer`), not a fragment packet.
    pub struct LobbyLobbyGateStartWaitNotify<'a>: "LobbyLobbyGate_StartWaitNotifyCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_START_WAIT_NOTIFY_CMD, "hqiiCch;" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `waitinfo.turn`.
        pub turn: i32,
        /// C++: `waitinfo.avg`.
        pub avg: i32,
        /// C++: `waitinfo.waitQueueInfo`, `waitinfo.waitQueueInfoCount` items.
        pub wait_queue_info: Repeat<'a, LobbyLobbyGateWaitQueueInfo>,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGetWaitInfoOk` (send).
    ///
    /// A plain packet with a repeat block (`RepeatPacketComposer`), not a fragment packet.
    pub struct LobbyLobbyGateGetWaitInfoOk<'a>: "LobbyLobbyGate_GetWaitInfoOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_WAIT_INFO_OK_CMD, "hqiiCch;" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `waitinfo.turn`.
        pub turn: i32,
        /// C++: `waitinfo.avg`.
        pub avg: i32,
        /// C++: `waitinfo.waitQueueInfo`, `waitinfo.waitQueueInfoCount` items.
        pub wait_queue_info: Repeat<'a, LobbyLobbyGateWaitQueueInfo>,
    }
}

/// A relayed client packet. It has no command id of its own: the command id is
/// the id of the client packet. C++ format: `"hq"`, then the client body with no length.
///
/// | Direction | Frame | C++ site |
/// | --- | --- | --- |
/// | LobbyGate to LobbyDaemon | `[client cmd][cliKey][client body]` | `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_BypassPacket` (send) |
/// | LobbyDaemon to LobbyGate | `[cmd][cliKey][body]`; LobbyGate sends `[cmd][body]` to the client | `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_BypassPacket` (read) |
///
/// It has `Encode` and `Decode` but not `Command`. Send it with
/// `Outbox::send_with(session, cmd, |w| packet.encode(w))`.
// LIFT: no PDB name. The PDB has the two handler names only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbyLobbyGateBypassPacket<'a> {
    /// C++: `cliKey`.
    pub cli_key: u64,
    /// The body of the client packet (the bytes after its command id).
    pub body: Rest<'a>,
}

impl Encode for LobbyLobbyGateBypassPacket<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u64(self.cli_key)?.put(self.body.0)?;
        Ok(())
    }
}

impl<'a> Decode<'a> for LobbyLobbyGateBypassPacket<'a> {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        let cli_key = r.u64()?;
        let body = Rest::get(r)?;
        Ok(Self { cli_key, body })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{check, check_fragment, check_record, w};
    use contract::wire::Command;

    #[test]
    fn lobby_lobby_gate_world_info_bytes() {
        check_record(
            &LobbyLobbyGateWorldInfo {
                world_id: 0x0A09,
                world_cluster_id: 0x1211,
                world_name: w(b"D\0z\0"),
                world_type: 0x21,
                play_type: 0x29,
                public_address: 0x34333231,
                internal_address: 0x3C3B3A39,
                public_port: 0x4241,
                mobile_port: 0x4A49,
                world_score: 0x54535251,
                world_live: 0x59,
                entrance: 0x61,
                character_creation: 0x69,
                character_creation_limited_on_new_account: 0x71,
                recommend: 0x79,
                brandnew: 0x02,
                crowdness: 0x0A,
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x02, 0x00, 0x44, 0x00, 0x7A, 0x00, 0x21, 0x29, 0x31, 0x32, 0x33,
                0x34, 0x39, 0x3A, 0x3B, 0x3C, 0x41, 0x42, 0x49, 0x4A, 0x51, 0x52, 0x53, 0x54, 0x59, 0x61,
                0x69, 0x71, 0x79, 0x02, 0x0A,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_grade_level_info_bytes() {
        check_record(
            &LobbyLobbyGateGradeLevelInfo {
                level: 0x0C0B0A09,
                score: 0x14131211,
                min_level_score: 0x1C1B1A19,
                max_level_score: 0x24232221,
                max_grade_score: 0x2C2B2A29,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x11, 0x12, 0x13, 0x14, 0x19, 0x1A, 0x1B, 0x1C, 0x21, 0x22, 0x23,
                0x24, 0x29, 0x2A, 0x2B, 0x2C,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_grade_info_bytes() {
        check_record(
            &LobbyLobbyGateGradeInfo {
                game_grade_key: 0x0C0B0A09,
                grade_id: 0x14131211,
                activation: 0x19,
                grade_count: 0x24232221,
                effective_from: 0x302F2E2D2C2B2A29,
                effective_to: 0x3837363534333231,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x11, 0x12, 0x13, 0x14, 0x19, 0x21, 0x22, 0x23, 0x24, 0x29, 0x2A,
                0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_account_exp_info_bytes() {
        check_record(
            &LobbyLobbyGateAccountExpInfo {
                exp: 0x100F0E0D0C0B0A09,
                exp_quota_per_day: 0x14131211,
                last_update_time: 0x201F1E1D1C1B1A19,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x19, 0x1A, 0x1B,
                0x1C, 0x1D, 0x1E, 0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_lobby_service_item_bytes() {
        check_record(
            &LobbyLobbyGateLobbyServiceItem {
                owner_pc_id: 0x100F0E0D0C0B0A09,
                instance_id: 0x1817161514131211,
                label_id: 0x201F1E1D1C1B1A19,
                data_id: 0x24232221,
                state: 0x29,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x29,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_hello_req_bytes() {
        check(
            command_name,
            &LobbyLobbyGateHelloReq {
                predefined_world_id: 0x0A09,
                packet_version: 0x1211,
                internal_port: 0x1A19,
            },
            &[0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A],
        );
    }

    #[test]
    fn lobby_lobby_gate_hello_ok_pc_cafe_mileage_bytes() {
        check_record(
            &LobbyLobbyGateHelloOkPcCafeMileage {
                enable_pc_cafe_mileage: 0x12,
                enable_pc_cafe_mileage_deposit: 0x1A,
                pc_cafe_mileage_season_expire_time: 0x2928272625242322,
            },
            &[0x12, 0x1A, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29],
        );
    }

    #[test]
    fn lobby_lobby_gate_hello_ok_fever_time_schedule_bytes() {
        check_record(
            &LobbyLobbyGateHelloOkFeverTimeSchedule {
                start_time: 0x31302F2E2D2C2B2A,
                end_time: 0x3938373635343332,
                fever_points: 0x3D3C3B3A,
                repeat_type: 0x42,
                repeat_start_time: 0x4D4C4B4A,
                repeat_duration: 0x55545352,
                days_of_week: 0x5A,
            },
            &[
                0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38,
                0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x42, 0x4A, 0x4B, 0x4C, 0x4D, 0x52, 0x53, 0x54, 0x55, 0x5A,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_hello_ok_frame() {
        check_fragment(
            command_name,
            LobbyLobbyGateHelloOk::CMD,
            LobbyLobbyGateHelloOk::NAME,
            "hiChhsQQiihhiQQQQQQQ;QQqCqqiQiic;",
            |fp| {
                fp.compose(&LobbyLobbyGateHelloOk {}).unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyLobbyGateWorldInfo {
                    world_id: 0x0A09,
                    world_cluster_id: 0x1211,
                    world_name: w(b"D\0z\0"),
                    world_type: 0x21,
                    play_type: 0x29,
                    public_address: 0x34333231,
                    internal_address: 0x3C3B3A39,
                    public_port: 0x4241,
                    mobile_port: 0x4A49,
                    world_score: 0x54535251,
                    world_live: 0x59,
                    entrance: 0x61,
                    character_creation: 0x69,
                    character_creation_limited_on_new_account: 0x71,
                    recommend: 0x79,
                    brandnew: 0x02,
                    crowdness: 0x0A,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
                fp.compose(&LobbyLobbyGateHelloOkPcCafeMileage {
                    enable_pc_cafe_mileage: 0x12,
                    enable_pc_cafe_mileage_deposit: 0x1A,
                    pc_cafe_mileage_season_expire_time: 0x2928272625242322,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyLobbyGateHelloOkFeverTimeSchedule {
                    start_time: 0x31302F2E2D2C2B2A,
                    end_time: 0x3938373635343332,
                    fever_points: 0x3D3C3B3A,
                    repeat_type: 0x42,
                    repeat_start_time: 0x4D4C4B4A,
                    repeat_duration: 0x55545352,
                    days_of_week: 0x5A,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x02, 0x00, 0x4F, 0x00, 0x00, 0x00, 0x01, 0x00, 0x09, 0x0A, 0x11, 0x12, 0x02, 0x00, 0x44,
                0x00, 0x7A, 0x00, 0x21, 0x29, 0x31, 0x32, 0x33, 0x34, 0x39, 0x3A, 0x3B, 0x3C, 0x41, 0x42,
                0x49, 0x4A, 0x51, 0x52, 0x53, 0x54, 0x59, 0x61, 0x69, 0x71, 0x79, 0x02, 0x0A, 0x12, 0x1A,
                0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x01, 0x00, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E,
                0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D,
                0x42, 0x4A, 0x4B, 0x4C, 0x4D, 0x52, 0x53, 0x54, 0x55, 0x5A,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_hello_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateHelloFail {
                reason: LobbyLobbyGateFailReason(0x0A09),
            },
            &[0x09, 0x0A],
        );
    }

    #[test]
    fn lobby_lobby_gate_update_world_info_list_notify_frame() {
        check_fragment(
            command_name,
            LobbyLobbyGateUpdateWorldInfoListNotify::CMD,
            LobbyLobbyGateUpdateWorldInfoListNotify::NAME,
            "hiChhsQQiihhiQQQQQQQ;",
            |fp| {
                fp.compose(&LobbyLobbyGateUpdateWorldInfoListNotify {}).unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyLobbyGateWorldInfo {
                    world_id: 0x0A09,
                    world_cluster_id: 0x1211,
                    world_name: w(b"D\0z\0"),
                    world_type: 0x21,
                    play_type: 0x29,
                    public_address: 0x34333231,
                    internal_address: 0x3C3B3A39,
                    public_port: 0x4241,
                    mobile_port: 0x4A49,
                    world_score: 0x54535251,
                    world_live: 0x59,
                    entrance: 0x61,
                    character_creation: 0x69,
                    character_creation_limited_on_new_account: 0x71,
                    recommend: 0x79,
                    brandnew: 0x02,
                    crowdness: 0x0A,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x04, 0x00, 0x25, 0x00, 0x00, 0x00, 0x01, 0x00, 0x09, 0x0A, 0x11, 0x12, 0x02, 0x00, 0x44,
                0x00, 0x7A, 0x00, 0x21, 0x29, 0x31, 0x32, 0x33, 0x34, 0x39, 0x3A, 0x3B, 0x3C, 0x41, 0x42,
                0x49, 0x4A, 0x51, 0x52, 0x53, 0x54, 0x59, 0x61, 0x69, 0x71, 0x79, 0x02, 0x0A,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_announce_notify_bytes() {
        check(
            command_name,
            &LobbyLobbyGateAnnounceNotify {
                message: w(b"B\0z\0"),
            },
            &[0x02, 0x00, 0x42, 0x00, 0x7A, 0x00],
        );
    }

    #[test]
    fn lobby_lobby_gate_init_session_with_np_token_req_bytes() {
        check(
            command_name,
            &LobbyLobbyGateInitSessionWithNPTokenReq {
                gate_key: 0x100F0E0D0C0B0A09,
                np_token: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                portal_account_id: [
                    0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
                    0x28,
                ],
                ip_address: 0x24232221,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
                0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x21, 0x22, 0x23, 0x24,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_init_session_with_np_token_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateInitSessionWithNPTokenOk {
                gate_key: 0x100F0E0D0C0B0A09,
                cli_key: 0x1817161514131211,
                np_token: [
                    0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
                    0x28,
                ],
                portal_account_id: [
                    0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F,
                    0x30,
                ],
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D,
                0x2E, 0x2F, 0x30,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_init_session_with_np_token_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateInitSessionWithNPTokenFail {
                gate_key: 0x100F0E0D0C0B0A09,
                reason: LobbyLobbyGateFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn lobby_lobby_gate_start_session_with_np_token_req_bytes() {
        check(
            command_name,
            &LobbyLobbyGateStartSessionWithNPTokenReq {
                cli_key: 0x100F0E0D0C0B0A09,
                np_token: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                portal_account_id: [
                    0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
                    0x28,
                ],
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
                0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_start_session_with_np_token_ok_tail_bytes() {
        check_record(
            &LobbyLobbyGateStartSessionWithNPTokenOkTail {
                teen: 0x0A,
                closest_end_time: 0x1918171615141312,
                remain_jumping_character_creation_quota: 0x1D1C1B1A,
            },
            &[
                0x0A, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_start_session_with_np_token_ok_frame() {
        check_fragment(
            command_name,
            LobbyLobbyGateStartSessionWithNPTokenOk::CMD,
            LobbyLobbyGateStartSessionWithNPTokenOk::NAME,
            "hiqQoihCiiiii;CiiQiqq;Qqiqiq",
            |fp| {
                fp.compose(&LobbyLobbyGateStartSessionWithNPTokenOk {
                    cli_key: 0x100F0E0D0C0B0A09,
                    create_initial_user_name: 0x11,
                    info_gate_token: [
                        0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                        0x27, 0x28,
                    ],
                    info_gate_pub_addr: 0x24232221,
                    info_gate_pub_port: 0x2A29,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyLobbyGateGradeLevelInfo {
                    level: 0x34333231,
                    score: 0x3C3B3A39,
                    min_level_score: 0x44434241,
                    max_level_score: 0x4C4B4A49,
                    max_grade_score: 0x54535251,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyLobbyGateGradeInfo {
                    game_grade_key: 0x5C5B5A59,
                    grade_id: 0x64636261,
                    activation: 0x69,
                    grade_count: 0x74737271,
                    effective_from: 0x017F7E7D7C7B7A79,
                    effective_to: 0x0908070605040302,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
                fp.compose(&LobbyLobbyGateStartSessionWithNPTokenOkTail {
                    teen: 0x0A,
                    closest_end_time: 0x1918171615141312,
                    remain_jumping_character_creation_quota: 0x1D1C1B1A,
                })
                .unwrap();
                fp.compose(&LobbyLobbyGateAccountExpInfo {
                    exp: 0x2928272625242322,
                    exp_quota_per_day: 0x2D2C2B2A,
                    last_update_time: 0x3938373635343332,
                })
                .unwrap();
            },
            &[
                0x0A, 0x00, 0x75, 0x00, 0x00, 0x00, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11,
                0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
                0x28, 0x21, 0x22, 0x23, 0x24, 0x29, 0x2A, 0x01, 0x00, 0x31, 0x32, 0x33, 0x34, 0x39, 0x3A,
                0x3B, 0x3C, 0x41, 0x42, 0x43, 0x44, 0x49, 0x4A, 0x4B, 0x4C, 0x51, 0x52, 0x53, 0x54, 0x01,
                0x00, 0x59, 0x5A, 0x5B, 0x5C, 0x61, 0x62, 0x63, 0x64, 0x69, 0x71, 0x72, 0x73, 0x74, 0x79,
                0x7A, 0x7B, 0x7C, 0x7D, 0x7E, 0x7F, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09,
                0x0A, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x22, 0x23,
                0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x32, 0x33, 0x34, 0x35, 0x36,
                0x37, 0x38, 0x39,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_start_session_with_np_token_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateStartSessionWithNPTokenFail {
                cli_key: 0x100F0E0D0C0B0A09,
                reason: LobbyLobbyGateFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn lobby_lobby_gate_init_session_with_lobby_token_req_bytes() {
        check(
            command_name,
            &LobbyLobbyGateInitSessionWithLobbyTokenReq {
                gate_key: 0x100F0E0D0C0B0A09,
                cli_key: 0x1817161514131211,
                lobby_token: 0x201F1E1D1C1B1A19,
                ip_address: 0x24232221,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_init_session_with_lobby_token_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateInitSessionWithLobbyTokenOk {
                gate_key: 0x100F0E0D0C0B0A09,
                cli_key: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_init_session_with_lobby_token_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateInitSessionWithLobbyTokenFail {
                gate_key: 0x100F0E0D0C0B0A09,
                reason: LobbyLobbyGateFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn lobby_lobby_gate_start_session_with_lobby_token_req_bytes() {
        check(
            command_name,
            &LobbyLobbyGateStartSessionWithLobbyTokenReq {
                cli_key: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn lobby_lobby_gate_start_session_with_lobby_token_ok_quota_bytes() {
        check_record(
            &LobbyLobbyGateStartSessionWithLobbyTokenOkQuota {
                remain_jumping_character_creation_quota: 0x6C6B6A69,
            },
            &[0x69, 0x6A, 0x6B, 0x6C],
        );
    }

    #[test]
    fn lobby_lobby_gate_start_session_with_lobby_token_ok_frame() {
        check_fragment(
            command_name,
            LobbyLobbyGateStartSessionWithLobbyTokenOk::CMD,
            LobbyLobbyGateStartSessionWithLobbyTokenOk::NAME,
            "hiqCiiiii;CiiQiqq;iqiq",
            |fp| {
                fp.compose(&LobbyLobbyGateStartSessionWithLobbyTokenOk {
                    cli_key: 0x100F0E0D0C0B0A09,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyLobbyGateGradeLevelInfo {
                    level: 0x14131211,
                    score: 0x1C1B1A19,
                    min_level_score: 0x24232221,
                    max_level_score: 0x2C2B2A29,
                    max_grade_score: 0x34333231,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyLobbyGateGradeInfo {
                    game_grade_key: 0x3C3B3A39,
                    grade_id: 0x44434241,
                    activation: 0x49,
                    grade_count: 0x54535251,
                    effective_from: 0x605F5E5D5C5B5A59,
                    effective_to: 0x6867666564636261,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
                fp.compose(&LobbyLobbyGateStartSessionWithLobbyTokenOkQuota {
                    remain_jumping_character_creation_quota: 0x6C6B6A69,
                })
                .unwrap();
                fp.compose(&LobbyLobbyGateAccountExpInfo {
                    exp: 0x7877767574737271,
                    exp_quota_per_day: 0x7C7B7A79,
                    last_update_time: 0x0908070605040302,
                })
                .unwrap();
            },
            &[
                0x10, 0x00, 0x55, 0x00, 0x00, 0x00, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x01,
                0x00, 0x11, 0x12, 0x13, 0x14, 0x19, 0x1A, 0x1B, 0x1C, 0x21, 0x22, 0x23, 0x24, 0x29, 0x2A,
                0x2B, 0x2C, 0x31, 0x32, 0x33, 0x34, 0x01, 0x00, 0x39, 0x3A, 0x3B, 0x3C, 0x41, 0x42, 0x43,
                0x44, 0x49, 0x51, 0x52, 0x53, 0x54, 0x59, 0x5A, 0x5B, 0x5C, 0x5D, 0x5E, 0x5F, 0x60, 0x61,
                0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6C, 0x71, 0x72, 0x73, 0x74,
                0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x7B, 0x7C, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,
                0x09,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_start_session_with_lobby_token_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateStartSessionWithLobbyTokenFail {
                cli_key: 0x100F0E0D0C0B0A09,
                reason: LobbyLobbyGateFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn lobby_lobby_gate_lost_anonymous_connection_notify_bytes() {
        check(
            command_name,
            &LobbyLobbyGateLostAnonymousConnectionNotify {
                gate_key: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn lobby_lobby_gate_lost_connection_notify_bytes() {
        check(
            command_name,
            &LobbyLobbyGateLostConnectionNotify {
                cli_key: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn lobby_lobby_gate_close_anonymous_session_notify_bytes() {
        check(
            command_name,
            &LobbyLobbyGateCloseAnonymousSessionNotify {
                gate_key: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn lobby_lobby_gate_close_session_notify_bytes() {
        check(
            command_name,
            &LobbyLobbyGateCloseSessionNotify {
                cli_key: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn lobby_lobby_gate_kick_notify_bytes() {
        check(
            command_name,
            &LobbyLobbyGateKickNotify {
                cli_key: 0x100F0E0D0C0B0A09,
                reason: 0x11,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_enter_world_token_req_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetEnterWorldTokenReq {
                cli_key: 0x100F0E0D0C0B0A09,
                slotid: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_enter_world_token_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetEnterWorldTokenOk {
                cli_key: 0x100F0E0D0C0B0A09,
                token: 0x1817161514131211,
                world_id: 0x1A19,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_enter_world_token_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetEnterWorldTokenFail {
                cli_key: 0x100F0E0D0C0B0A09,
                reason: LobbyLobbyGateFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_wait_info_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetWaitInfoFail {
                cli_key: 0x100F0E0D0C0B0A09,
                reason: LobbyLobbyGateFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn lobby_lobby_gate_giveup_wait_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGiveupWaitOk {
                cli_key: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn lobby_lobby_gate_giveup_wait_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGiveupWaitFail {
                cli_key: 0x100F0E0D0C0B0A09,
                reason: LobbyLobbyGateFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn lobby_lobby_gate_end_wait_notify_bytes() {
        check(
            command_name,
            &LobbyLobbyGateEndWaitNotify {
                cli_key: 0x100F0E0D0C0B0A09,
                token: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_character_info_list_req_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetCharacterInfoListReq {
                cli_key: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_character_info_list_ok_item_bytes() {
        check_record(
            &LobbyLobbyGateGetCharacterInfoListOkItem {
                pcid: 0x2827262524232221,
                slotid: [
                    0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
                    0x38,
                ],
                belonging_world: 0x3231,
                name: w(b"H\0z\0"),
                showcase: &[0xB8, 0x02, 0x03],
                last_play_end_time: 0x504F4E4D4C4B4A49,
                state: 0x51,
                jumping_character_state: 0x59,
                delete_remain_time: 0x64636261,
            },
            &[
                0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F,
                0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x31, 0x32, 0x02, 0x00, 0x48, 0x00,
                0x7A, 0x00, 0x03, 0x00, 0xB8, 0x02, 0x03, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F, 0x50,
                0x51, 0x59, 0x61, 0x62, 0x63, 0x64,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_character_info_list_ok_frame() {
        check_fragment(
            command_name,
            LobbyLobbyGateGetCharacterInfoListOk::CMD,
            LobbyLobbyGateGetCharacterInfoListOk::NAME,
            "hiqqhCqohsbqQQi;",
            |fp| {
                fp.compose(&LobbyLobbyGateGetCharacterInfoListOk {
                    cli_key: 0x100F0E0D0C0B0A09,
                    now: 0x1817161514131211,
                    time_zone_bias: 0x1A19,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyLobbyGateGetCharacterInfoListOkItem {
                    pcid: 0x2827262524232221,
                    slotid: [
                        0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36,
                        0x37, 0x38,
                    ],
                    belonging_world: 0x3231,
                    name: w(b"H\0z\0"),
                    showcase: &[0xB8, 0x02, 0x03],
                    last_play_end_time: 0x504F4E4D4C4B4A49,
                    state: 0x51,
                    jumping_character_state: 0x59,
                    delete_remain_time: 0x64636261,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x24, 0x00, 0x47, 0x00, 0x00, 0x00, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11,
                0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x01, 0x00, 0x21, 0x22, 0x23, 0x24,
                0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33,
                0x34, 0x35, 0x36, 0x37, 0x38, 0x31, 0x32, 0x02, 0x00, 0x48, 0x00, 0x7A, 0x00, 0x03, 0x00,
                0xB8, 0x02, 0x03, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F, 0x50, 0x51, 0x59, 0x61, 0x62,
                0x63, 0x64,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_character_info_list_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetCharacterInfoListFail {
                cli_key: 0x100F0E0D0C0B0A09,
                reason: LobbyLobbyGateFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_service_entry_list_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetServiceEntryListFail {
                cli_key: 0x100F0E0D0C0B0A09,
                reason: LobbyLobbyGateFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_character_info_req_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetCharacterInfoReq {
                cli_key: 0x100F0E0D0C0B0A09,
                slotid: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_character_info_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetCharacterInfoFail {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                reason: LobbyLobbyGateFailReason(0x1A19),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x1A,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_create_character_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateCreateCharacterOk {
                cli_key: 0x100F0E0D0C0B0A09,
                pc_id: 0x1817161514131211,
                slot: [
                    0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
                    0x28,
                ],
                wid: 0x2221,
                character_name: w(b"F\0z\0"),
                showcase_data: &[0xB6, 0x02, 0x03],
                last_play_end_date: 0x403F3E3D3C3B3A39,
                state: 0x41,
                jumping_character_state: 0x49,
                unknown_0: 0x54535251,
                delete_remain_time: 0x5C5B5A59,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28, 0x21, 0x22, 0x02, 0x00, 0x46, 0x00, 0x7A, 0x00, 0x03, 0x00, 0xB6, 0x02, 0x03,
                0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x49, 0x51, 0x52, 0x53, 0x54, 0x59,
                0x5A, 0x5B, 0x5C,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_character_info_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetCharacterInfoOk {
                cli_key: 0x100F0E0D0C0B0A09,
                pcid: 0x1817161514131211,
                slotid: [
                    0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
                    0x28,
                ],
                belonging_world: 0x2221,
                name: w(b"F\0z\0"),
                showcase: &[0xB6, 0x02, 0x03],
                last_play_end_time: 0x403F3E3D3C3B3A39,
                state: 0x41,
                jumping_character_state: 0x49,
                delete_remain_time: 0x5C5B5A59,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28, 0x21, 0x22, 0x02, 0x00, 0x46, 0x00, 0x7A, 0x00, 0x03, 0x00, 0xB6, 0x02, 0x03,
                0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x49, 0x59, 0x5A, 0x5B, 0x5C,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_create_character_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateCreateCharacterFail {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                reason: LobbyLobbyGateFailReason(0x1A19),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x1A,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_delete_character_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateDeleteCharacterOk {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                delete_action_type: 0x19,
                delete_remain_time: 0x24232221,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x21, 0x22, 0x23, 0x24,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_delete_character_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateDeleteCharacterFail {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                state_code: 0x19,
                reason: LobbyLobbyGateFailReason(0x2221),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_end_wait_character_deletion_notify_bytes() {
        check(
            command_name,
            &LobbyLobbyGateEndWaitCharacterDeletionNotify {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_cancel_wait_character_deletion_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateCancelWaitCharacterDeletionOk {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_cancel_wait_character_deletion_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateCancelWaitCharacterDeletionFail {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                state_code: 0x19,
                reason: LobbyLobbyGateFailReason(0x2221),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_recover_character_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateRecoverCharacterOk {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_recover_character_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateRecoverCharacterFail {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                state_code: 0x19,
                reason: LobbyLobbyGateFailReason(0x2221),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_bind_character_slot_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateBindCharacterSlotOk {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                pc_id: 0x201F1E1D1C1B1A19,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
                0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_bind_character_slot_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateBindCharacterSlotFail {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                pc_id: 0x201F1E1D1C1B1A19,
                reason: LobbyLobbyGateFailReason(0x2221),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
                0x1F, 0x20, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_charge_info_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetChargeInfoOk {
                cli_key: 0x100F0E0D0C0B0A09,
                charge_base_type: 0x11,
                personal_info: 0x19,
                remain_play_time: 0x24232221,
                reservations: 0x2A29,
                value_type: 0x31,
                item_id: 0x3C3B3A39,
                computation_basis: 0x41,
                pc_cafe_info: 0x49,
                ip_kind: 0x51,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x19, 0x21, 0x22, 0x23, 0x24, 0x29,
                0x2A, 0x31, 0x39, 0x3A, 0x3B, 0x3C, 0x41, 0x49, 0x51,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_charge_info_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetChargeInfoFail {
                cli_key: 0x100F0E0D0C0B0A09,
                reason: LobbyLobbyGateFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn lobby_lobby_gate_account_inventory_notify_bytes() {
        check(
            command_name,
            &LobbyLobbyGateAccountInventoryNotify {
                cli_key: 0x100F0E0D0C0B0A09,
                notification_type: 0x11,
                goods_item_ins_id_min: 0x201F1E1D1C1B1A19,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
                0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_goods_count_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetGoodsCountOk {
                cli_key: 0x100F0E0D0C0B0A09,
                count: 0x14131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_goods_count_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetGoodsCountFail {
                cli_key: 0x100F0E0D0C0B0A09,
                reason: LobbyLobbyGateFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn lobby_lobby_gate_list_goods_ok_goods_bytes() {
        check_record(
            &LobbyLobbyGateListGoodsOkGoods {
                goods_id: 0x1817161514131211,
                goods_number: 0x1C1B1A19,
                is_refundable: 0x21,
                use_refund_expiration_date: 0x29,
                refund_expiration_date: 0x3837363534333231,
                delivery_date: 0x403F3E3D3C3B3A39,
                sender_desc: w(b"I\0z\0"),
                sender_message: w(b"J\0z\0"),
                goods_icon_id: 0x54535251,
                goods_name: w(b"L\0z\0"),
                goods_desc: w(b"M\0z\0"),
                goods_restriction_condition: &[0xBD, 0x02, 0x03],
                customized_goods_attribute: &[0xBE, 0x02, 0x03],
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x21, 0x29, 0x31,
                0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40,
                0x02, 0x00, 0x49, 0x00, 0x7A, 0x00, 0x02, 0x00, 0x4A, 0x00, 0x7A, 0x00, 0x51, 0x52, 0x53,
                0x54, 0x02, 0x00, 0x4C, 0x00, 0x7A, 0x00, 0x02, 0x00, 0x4D, 0x00, 0x7A, 0x00, 0x03, 0x00,
                0xBD, 0x02, 0x03, 0x03, 0x00, 0xBE, 0x02, 0x03,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_list_goods_ok_goods_item_bytes() {
        check_record(
            &LobbyLobbyGateListGoodsOkGoodsItem {
                item_number: 0x7C7B7A79,
                item_amount: 0x05040302,
                item_data_id: 0x0D0C0B0A,
                customized_item_attribute_1: &[0xB2, 0x02, 0x03],
                customized_item_attribute_2: &[0xB3, 0x02, 0x03],
            },
            &[
                0x79, 0x7A, 0x7B, 0x7C, 0x02, 0x03, 0x04, 0x05, 0x0A, 0x0B, 0x0C, 0x0D, 0x03, 0x00, 0xB2,
                0x02, 0x03, 0x03, 0x00, 0xB3, 0x02, 0x03,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_list_goods_ok_frame() {
        check_fragment(
            command_name,
            LobbyLobbyGateListGoodsOk::CMD,
            LobbyLobbyGateListGoodsOk::NAME,
            "hiqCqiQQqqssissbbCiiibb;;",
            |fp| {
                fp.compose(&LobbyLobbyGateListGoodsOk {
                    cli_key: 0x100F0E0D0C0B0A09,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyLobbyGateListGoodsOkGoods {
                    goods_id: 0x1817161514131211,
                    goods_number: 0x1C1B1A19,
                    is_refundable: 0x21,
                    use_refund_expiration_date: 0x29,
                    refund_expiration_date: 0x3837363534333231,
                    delivery_date: 0x403F3E3D3C3B3A39,
                    sender_desc: w(b"I\0z\0"),
                    sender_message: w(b"J\0z\0"),
                    goods_icon_id: 0x54535251,
                    goods_name: w(b"L\0z\0"),
                    goods_desc: w(b"M\0z\0"),
                    goods_restriction_condition: &[0xBD, 0x02, 0x03],
                    customized_goods_attribute: &[0xBE, 0x02, 0x03],
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyLobbyGateListGoodsOkGoodsItem {
                    item_number: 0x7C7B7A79,
                    item_amount: 0x05040302,
                    item_data_id: 0x0D0C0B0A,
                    customized_item_attribute_1: &[0xB2, 0x02, 0x03],
                    customized_item_attribute_2: &[0xB3, 0x02, 0x03],
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x44, 0x00, 0x66, 0x00, 0x00, 0x00, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x01,
                0x00, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x21, 0x29,
                0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F,
                0x40, 0x02, 0x00, 0x49, 0x00, 0x7A, 0x00, 0x02, 0x00, 0x4A, 0x00, 0x7A, 0x00, 0x51, 0x52,
                0x53, 0x54, 0x02, 0x00, 0x4C, 0x00, 0x7A, 0x00, 0x02, 0x00, 0x4D, 0x00, 0x7A, 0x00, 0x03,
                0x00, 0xBD, 0x02, 0x03, 0x03, 0x00, 0xBE, 0x02, 0x03, 0x01, 0x00, 0x79, 0x7A, 0x7B, 0x7C,
                0x02, 0x03, 0x04, 0x05, 0x0A, 0x0B, 0x0C, 0x0D, 0x03, 0x00, 0xB2, 0x02, 0x03, 0x03, 0x00,
                0xB3, 0x02, 0x03,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_list_goods_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateListGoodsFail {
                cli_key: 0x100F0E0D0C0B0A09,
                reason: LobbyLobbyGateFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn lobby_lobby_gate_take_goods_ok_frame() {
        check_fragment(
            command_name,
            LobbyLobbyGateTakeGoodsOk::CMD,
            LobbyLobbyGateTakeGoodsOk::NAME,
            "hiqqCqqqiQ;",
            |fp| {
                fp.compose(&LobbyLobbyGateTakeGoodsOk {
                    cli_key: 0x100F0E0D0C0B0A09,
                    goods_id: 0x1817161514131211,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyLobbyGateLobbyServiceItem {
                    owner_pc_id: 0x201F1E1D1C1B1A19,
                    instance_id: 0x2827262524232221,
                    label_id: 0x302F2E2D2C2B2A29,
                    data_id: 0x34333231,
                    state: 0x39,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x47, 0x00, 0x2F, 0x00, 0x00, 0x00, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11,
                0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x01, 0x00, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
                0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D,
                0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x39,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_take_goods_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateTakeGoodsFail {
                cli_key: 0x100F0E0D0C0B0A09,
                reason: LobbyLobbyGateFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn lobby_lobby_gate_list_lobby_service_item_info_ok_frame() {
        check_fragment(
            command_name,
            LobbyLobbyGateListLobbyServiceItemInfoOk::CMD,
            LobbyLobbyGateListLobbyServiceItemInfoOk::NAME,
            "hiqQiCqqqiQ;",
            |fp| {
                fp.compose(&LobbyLobbyGateListLobbyServiceItemInfoOk {
                    cli_key: 0x100F0E0D0C0B0A09,
                    search_type: 0x11,
                    search_count: 0x1C1B1A19,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyLobbyGateLobbyServiceItem {
                    owner_pc_id: 0x2827262524232221,
                    instance_id: 0x302F2E2D2C2B2A29,
                    label_id: 0x3837363534333231,
                    data_id: 0x3C3B3A39,
                    state: 0x41,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x4A, 0x00, 0x2C, 0x00, 0x00, 0x00, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11,
                0x19, 0x1A, 0x1B, 0x1C, 0x01, 0x00, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29,
                0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38,
                0x39, 0x3A, 0x3B, 0x3C, 0x41,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_list_lobby_service_item_info_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateListLobbyServiceItemInfoFail {
                cli_key: 0x100F0E0D0C0B0A09,
                search_type: 0x11,
                reason: LobbyLobbyGateFailReason(0x1A19),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x19, 0x1A],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_lobby_service_item_info_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetLobbyServiceItemInfoOk {
                cli_key: 0x100F0E0D0C0B0A09,
                owner_pc_id: 0x1817161514131211,
                instance_id: 0x201F1E1D1C1B1A19,
                label_id: 0x2827262524232221,
                data_id: 0x2C2B2A29,
                state: 0x31,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x31,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_lobby_service_item_info_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetLobbyServiceItemInfoFail {
                cli_key: 0x100F0E0D0C0B0A09,
                item_instance_id: 0x1817161514131211,
                reason: LobbyLobbyGateFailReason(0x1A19),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_service_entry_list_req_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetServiceEntryListReq {
                cli_key: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_service_entry_list_ok_item_bytes() {
        check_record(
            &LobbyLobbyGateGetServiceEntryListOkItem {
                service_id: 0x1817161514131211,
                service_type: 0x19,
                item_instance_id: 0x2827262524232221,
                target_slot_id: [
                    0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
                    0x38,
                ],
                target_world_id: 0x3231,
                hint1: 0x403F3E3D3C3B3A39,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35,
                0x36, 0x37, 0x38, 0x31, 0x32, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_service_entry_bytes() {
        check_record(
            &LobbyLobbyGateServiceEntry {
                service_id: 0x1817161514131211,
                service_type: 0x19,
                item_instance_id: 0x2827262524232221,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_service_entry_target_bytes() {
        check_record(
            &LobbyLobbyGateServiceEntryTarget {
                target_slot_id: [
                    0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
                    0x38,
                ],
                target_world_id: 0x3231,
                hint1: 0x403F3E3D3C3B3A39,
            },
            &[
                0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
                0x38, 0x31, 0x32, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_get_service_entry_list_ok_frame() {
        check_fragment(
            command_name,
            LobbyLobbyGateGetServiceEntryListOk::CMD,
            LobbyLobbyGateGetServiceEntryListOk::NAME,
            "hiqCqQqohq;",
            |fp| {
                fp.compose(&LobbyLobbyGateGetServiceEntryListOk {
                    cli_key: 0x100F0E0D0C0B0A09,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyLobbyGateGetServiceEntryListOkItem {
                    service_id: 0x1817161514131211,
                    service_type: 0x19,
                    item_instance_id: 0x2827262524232221,
                    target_slot_id: [
                        0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36,
                        0x37, 0x38,
                    ],
                    target_world_id: 0x3231,
                    hint1: 0x403F3E3D3C3B3A39,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x50, 0x00, 0x35, 0x00, 0x00, 0x00, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x01,
                0x00, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x21, 0x22, 0x23, 0x24, 0x25,
                0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34,
                0x35, 0x36, 0x37, 0x38, 0x31, 0x32, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_change_character_appearance_with_account_inventory_item_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateChangeCharacterAppearanceWithAccountInventoryItemOk {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                new_showcase_data: &[0xB3, 0x02, 0x03],
                label_id: 0x2827262524232221,
                item_instance_id: 0x302F2E2D2C2B2A29,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x03, 0x00, 0xB3, 0x02, 0x03, 0x21,
                0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_change_character_appearance_with_account_inventory_item_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateChangeCharacterAppearanceWithAccountInventoryItemFail {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                label_id: 0x201F1E1D1C1B1A19,
                item_instance_id: 0x2827262524232221,
                reason: LobbyLobbyGateFailReason(0x2A29),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
                0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_change_character_sex_with_account_inventory_item_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateChangeCharacterSexWithAccountInventoryItemOk {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                new_showcase_data: &[0xB3, 0x02, 0x03],
                label_id: 0x2827262524232221,
                item_instance_id: 0x302F2E2D2C2B2A29,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x03, 0x00, 0xB3, 0x02, 0x03, 0x21,
                0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_change_character_sex_with_account_inventory_item_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateChangeCharacterSexWithAccountInventoryItemFail {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                label_id: 0x201F1E1D1C1B1A19,
                item_instance_id: 0x2827262524232221,
                reason: LobbyLobbyGateFailReason(0x2A29),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
                0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_change_character_race_with_account_inventory_item_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateChangeCharacterRaceWithAccountInventoryItemOk {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                new_showcase_data: &[0xB3, 0x02, 0x03],
                label_id: 0x2827262524232221,
                item_instance_id: 0x302F2E2D2C2B2A29,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x03, 0x00, 0xB3, 0x02, 0x03, 0x21,
                0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_change_character_race_with_account_inventory_item_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateChangeCharacterRaceWithAccountInventoryItemFail {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                label_id: 0x201F1E1D1C1B1A19,
                item_instance_id: 0x2827262524232221,
                reason: LobbyLobbyGateFailReason(0x2A29),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
                0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_rename_character_with_account_inventory_item_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateRenameCharacterWithAccountInventoryItemOk {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                new_name: w(b"D\0z\0"),
                label_id: 0x2827262524232221,
                item_instance_id: 0x302F2E2D2C2B2A29,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x02, 0x00, 0x44, 0x00, 0x7A, 0x00,
                0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F,
                0x30,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_rename_character_with_account_inventory_item_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateRenameCharacterWithAccountInventoryItemFail {
                cli_key: 0x100F0E0D0C0B0A09,
                slot: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                label_id: 0x201F1E1D1C1B1A19,
                item_instance_id: 0x2827262524232221,
                reason: LobbyLobbyGateFailReason(0x2A29),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
                0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_add_slot_with_account_inventory_item_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateAddSlotWithAccountInventoryItemOk {
                cli_key: 0x100F0E0D0C0B0A09,
                label_id: 0x1817161514131211,
                item_instance_id: 0x201F1E1D1C1B1A19,
                slot: [
                    0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F,
                    0x30,
                ],
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_add_slot_with_account_inventory_item_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateAddSlotWithAccountInventoryItemFail {
                cli_key: 0x100F0E0D0C0B0A09,
                label_id: 0x1817161514131211,
                item_instance_id: 0x201F1E1D1C1B1A19,
                reason: LobbyLobbyGateFailReason(0x2221),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_change_user_name_with_account_inventory_item_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateChangeUserNameWithAccountInventoryItemOk {
                cli_key: 0x100F0E0D0C0B0A09,
                new_user_name: w(b"C\0z\0"),
                label_id: 0x201F1E1D1C1B1A19,
                item_instance_id: 0x2827262524232221,
                item_data_id: 0x2C2B2A29,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x02, 0x00, 0x43, 0x00, 0x7A, 0x00, 0x19,
                0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28,
                0x29, 0x2A, 0x2B, 0x2C,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_change_user_name_with_account_inventory_item_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateChangeUserNameWithAccountInventoryItemFail {
                cli_key: 0x100F0E0D0C0B0A09,
                label_id: 0x1817161514131211,
                item_instance_id: 0x201F1E1D1C1B1A19,
                reason: LobbyLobbyGateFailReason(0x2221),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_extend_jumping_character_creation_quota_with_account_inventory_item_req_bytes() {
        check(
            command_name,
            &LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq {
                cli_key: 0x100F0E0D0C0B0A09,
                label_id: 0x1817161514131211,
                item_instance_id: 0x201F1E1D1C1B1A19,
                item_data_id: 0x24232221,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_extend_jumping_character_creation_quota_with_account_inventory_item_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk {
                cli_key: 0x100F0E0D0C0B0A09,
                label_id: 0x1817161514131211,
                item_instance_id: 0x201F1E1D1C1B1A19,
                remain_quota: 0x24232221,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_extend_jumping_character_creation_quota_with_account_inventory_item_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail {
                cli_key: 0x100F0E0D0C0B0A09,
                label_id: 0x1817161514131211,
                item_instance_id: 0x201F1E1D1C1B1A19,
                reason: LobbyLobbyGateFailReason(0x2221),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_create_initial_user_name_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateCreateInitialUserNameOk {
                cli_key: 0x100F0E0D0C0B0A09,
                new_user_name: w(b"C\0z\0"),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x02, 0x00, 0x43, 0x00, 0x7A, 0x00,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_create_initial_user_name_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateCreateInitialUserNameFail {
                cli_key: 0x100F0E0D0C0B0A09,
                reason: LobbyLobbyGateFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn lobby_lobby_gate_activate_grade_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateActivateGradeOk {
                cli_key: 0x100F0E0D0C0B0A09,
                game_grade_key: 0x14131211,
                grade_id: 0x1C1B1A19,
                effective_from: 0x2827262524232221,
                effective_to: 0x302F2E2D2C2B2A29,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x19, 0x1A, 0x1B,
                0x1C, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E,
                0x2F, 0x30,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_activate_grade_fail_bytes() {
        check(
            command_name,
            &LobbyLobbyGateActivateGradeFail {
                cli_key: 0x100F0E0D0C0B0A09,
                key_type: 0x11,
                key: 0x1C1B1A19,
                reason: LobbyLobbyGateFailReason(0x2221),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x19, 0x1A, 0x1B, 0x1C, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_changed_grade_notify_bytes() {
        check(
            command_name,
            &LobbyLobbyGateChangedGradeNotify {
                cli_key: 0x100F0E0D0C0B0A09,
                game_grade_key: 0x14131211,
                grade_id: 0x1C1B1A19,
                activation: 0x21,
                grade_count: 0x2C2B2A29,
                total_effective_from: 0x3837363534333231,
                total_effective_to: 0x403F3E3D3C3B3A39,
                reason_code: 0x41,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x19, 0x1A, 0x1B,
                0x1C, 0x21, 0x29, 0x2A, 0x2B, 0x2C, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39,
                0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41,
            ],
        );
    }

    #[test]
    fn lobby_lobby_gate_changed_grade_level_notify_bytes() {
        check(
            command_name,
            &LobbyLobbyGateChangedGradeLevelNotify {
                cli_key: 0x100F0E0D0C0B0A09,
                level_id: 0x14131211,
                accumulate_grade_score: 0x1C1B1A19,
                minimum_level_score: 0x24232221,
                maximum_level_score: 0x2C2B2A29,
                maximum_grade_score: 0x34333231,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x19, 0x1A, 0x1B,
                0x1C, 0x21, 0x22, 0x23, 0x24, 0x29, 0x2A, 0x2B, 0x2C, 0x31, 0x32, 0x33, 0x34,
            ],
        );
    }
    #[test]
    fn lobby_lobby_gate_wait_queue_info_bytes() {
        check_record(
            &LobbyLobbyGateWaitQueueInfo {
                queue_type: -2,
                waiting_player_count: 0x0102,
            },
            &[0xFE, 0x02, 0x01],
        );
    }

    const WAIT_BODY: &[u8] = &[
        0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, // cliKey
        0x0A, 0x00, 0x00, 0x00, // turn
        0x14, 0x00, 0x00, 0x00, // avg
        0x02, 0x00, // count
        0x01, 0x03, 0x00, // item 0
        0xFF, 0x04, 0x00, // item 1
    ];
    const WAIT_ITEMS: &[LobbyLobbyGateWaitQueueInfo] = &[
        LobbyLobbyGateWaitQueueInfo {
            queue_type: 1,
            waiting_player_count: 3,
        },
        LobbyLobbyGateWaitQueueInfo {
            queue_type: -1,
            waiting_player_count: 4,
        },
    ];

    #[test]
    fn lobby_lobby_gate_start_wait_notify_bytes() {
        check(
            command_name,
            &LobbyLobbyGateStartWaitNotify {
                cli_key: 0x0102030405060708,
                turn: 10,
                avg: 20,
                wait_queue_info: Repeat::Items(WAIT_ITEMS),
            },
            WAIT_BODY,
        );
    }

    #[test]
    fn lobby_lobby_gate_get_wait_info_ok_bytes() {
        check(
            command_name,
            &LobbyLobbyGateGetWaitInfoOk {
                cli_key: 0x0102030405060708,
                turn: 10,
                avg: 20,
                wait_queue_info: Repeat::Items(WAIT_ITEMS),
            },
            WAIT_BODY,
        );
    }

    #[test]
    fn lobby_lobby_gate_get_wait_info_ok_decode_is_a_view() {
        let p = LobbyLobbyGateGetWaitInfoOk::decode(&mut Reader::new(WAIT_BODY)).unwrap();
        assert_eq!(p.wait_queue_info.len(), 2);
        assert!(matches!(p.wait_queue_info, Repeat::Wire { count: 2, .. }));
        let items: Vec<_> = p.wait_queue_info.iter().collect();
        assert_eq!(items, WAIT_ITEMS);
        // The view encodes to the same bytes.
        let mut buf = Vec::new();
        p.encode(&mut Writer::new(&mut buf, 100)).unwrap();
        assert_eq!(buf, WAIT_BODY);
        // A count that is larger than the data is an error.
        let mut bad = WAIT_BODY.to_vec();
        bad[16] = 3;
        assert!(LobbyLobbyGateGetWaitInfoOk::decode(&mut Reader::new(&bad)).is_err());
    }

    #[test]
    fn lobby_lobby_gate_bypass_packet_bytes() {
        let body = [0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, 0xAA, 0xBB, 0xCC];
        let packet = LobbyLobbyGateBypassPacket {
            cli_key: 0x0102030405060708,
            body: Rest(&[0xAA, 0xBB, 0xCC]),
        };
        let mut buf = Vec::new();
        packet.encode(&mut Writer::new(&mut buf, 100)).unwrap();
        assert_eq!(buf, body);
        let mut r = Reader::new(&body);
        assert_eq!(LobbyLobbyGateBypassPacket::decode(&mut r).unwrap(), packet);
        assert_eq!(r.remaining(), 0);
        // An empty client body is good. A cut cliKey is an error.
        let empty = LobbyLobbyGateBypassPacket::decode(&mut Reader::new(&body[..8])).unwrap();
        assert_eq!(empty.body, Rest(&[]));
        assert!(LobbyLobbyGateBypassPacket::decode(&mut Reader::new(&body[..7])).is_err());
    }
}
