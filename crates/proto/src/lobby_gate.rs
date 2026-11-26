//! Packets between the game client and LobbyGate.
//!
//! Source: bns-lift `src/Server/Packet/LobbyGatePacketCommand.h`. Each packet gives its C++ format string and call site.
//!
//! LobbyGate relays most client requests to LobbyDaemon and most replies to the client
//! (see `LobbyLobbyGateBypassPacket` in `lobby_lobby_gate`). This module has the packets that
//! LobbyGate itself reads or composes.

mod ids;

pub use ids::*;

use contract::wire::WStr;

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// One grade level. Site: `HandleLobbyLobbyGate_StartSessionWithNPTokenOk` and `HandleLobbyLobbyGate_StartSessionWithLobbyTokenOk` (LobbyGate, send).
    pub struct LobbyGateGradeLevelInfo: "iiiii" {
        /// C++: `level`.
        pub level: i32 [reserve 0x14],
        /// C++: `score`.
        pub score: i32,
        /// C++: `minLevelScore`.
        pub min_level_score: i32,
        /// C++: `maxLevelScore`.
        pub max_level_score: i32,
        /// C++: `maxGradeScore`.
        pub max_grade_score: i32,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// One grade. Site: `HandleLobbyLobbyGate_StartSessionWithNPTokenOk` and `HandleLobbyLobbyGate_StartSessionWithLobbyTokenOk` (LobbyGate, send).
    pub struct LobbyGateGradeInfo: "iiQiqq" {
        /// C++: `gameGradeKey`.
        pub game_grade_key: i32 [reserve 0x1D],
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
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// The account experience. Site: `HandleLobbyLobbyGate_StartSessionWithNPTokenOk` and `HandleLobbyLobbyGate_StartSessionWithLobbyTokenOk` (LobbyGate, send).
    pub struct LobbyGateAccountExpInfo: "qiq" {
        /// C++: `acountExpInfo.exp`.
        pub exp: i64 [reserve 0x14],
        /// C++: `expQuotaPerDay`.
        pub exp_quota_per_day: i32,
        /// C++: `lastUpdateTime`.
        pub last_update_time: i64,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// The broadcast key of the session (format `K`). Never log this field. Site: `HandleLobbyLobbyGate_StartSessionWithNPTokenOk` and `HandleLobbyLobbyGate_StartSessionWithLobbyTokenOk` (LobbyGate, send).
    pub struct LobbyGateBroadcastCryptKey<'a>: "K" {
        /// C++: `broadcastCrypt.key`.
        pub key: &'a [u8],
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// One lobby service item. Site: `Client::SendTakeGoodsOk` and `Client::SendListLobbyServiceItemInfoOk` (LobbyGate, send).
    pub struct LobbyGateLobbyServiceItem: "qqqiQ" {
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
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_HelloReq` (read).
    pub struct LobbyGateHelloReq<'a>: "LobbyGate_HelloReqCmd"
        = LobbyGateCommand::LOBBY_GATE_HELLO_REQ_CMD, "hhb" {
        /// C++: `packetVersion`.
        pub packet_version: i16,
        /// C++: `handshakeData`.
        pub handshake_data: &'a [u8] [max 4000],
    }
}

packet! {
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_HelloReq` (send).
    pub struct LobbyGateHelloOk<'a>: "LobbyGate_HelloOkCmd"
        = LobbyGateCommand::LOBBY_GATE_HELLO_OK_CMD, "hb" {
        /// C++: the literal `0`. The C++ name is not known. // ❓
        pub handshake_data: &'a [u8],
    }
}

packet! {
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_LoginWithNPTokenReq` (read).
    pub struct LobbyGateLoginWithNPTokenReq: "LobbyGate_LoginWithNPTokenReqCmd"
        = LobbyGateCommand::LOBBY_GATE_LOGIN_WITH_NP_TOKEN_REQ_CMD, "hoo" {
        /// C++: `npGameToken`.
        pub np_game_token: [u8; 16],
        /// C++: `portalAccountId`.
        pub portal_account_id: [u8; 16],
    }
}

fragment_head! {
    /// Full C++ format: `"hiqQoihCiiiii;CiiQiqq;QqiqiqK"`.
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_StartSessionWithNPTokenOk` (send).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyGateLoginWithNPTokenOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyGateGradeLevelInfo { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    /// 6. `start_repeat()`
    /// 7. for each item: `compose(&LobbyGateGradeInfo { .. })`
    /// 8. `inc_repeat_count()`
    /// 9. `pop_repeat_count()`
    /// 10. `compose(&LobbyGateLoginWithNPTokenOkTail { .. })`
    /// 11. `compose(&LobbyGateAccountExpInfo { .. })`
    /// 12. `compose(&LobbyGateBroadcastCryptKey { .. })`
    pub struct LobbyGateLoginWithNPTokenOk: "LobbyGate_LoginWithNPTokenOkCmd"
        = LobbyGateCommand::LOBBY_GATE_LOGIN_WITH_NP_TOKEN_OK_CMD, "hiqQoih" {
        /// C++: `cliKey`.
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
    /// A part of [`LobbyGateLoginWithNPTokenOk`].
    pub struct LobbyGateLoginWithNPTokenOkTail: "Qqi" {
        /// C++: `teen`.
        pub teen: u8 [reserve 0xD],
        /// C++: `closestEndTime`.
        pub closest_end_time: i64,
        /// C++: `remainJumpingCharacterCreationQuota`.
        pub remain_jumping_character_creation_quota: i32,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_LoginWithNPTokenReq` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_InitSessionWithNPTokenOk` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_InitSessionWithNPTokenFail` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_StartSessionWithNPTokenFail` (send).
    ///
    /// The two C++ sites in `HandleLobbyLobbyGate_InitSessionWithNPTokenOk` give no reason argument. The C++ sends 2 bytes that are not defined. A core must give a reason. `HandleLobbyLobbyGate_StartSessionWithNPTokenFail` changes the reasons 15, 16, 17, 18 to 10, 11, 12, 13 before the send.
    pub struct LobbyGateLoginWithNPTokenFail: "LobbyGate_LoginWithNPTokenFailCmd"
        = LobbyGateCommand::LOBBY_GATE_LOGIN_WITH_NP_TOKEN_FAIL_CMD, "hh" {
        /// C++: `reason`.
        pub reason: LobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_LoginWithLobbyTokenReq` (read).
    pub struct LobbyGateLoginWithLobbyTokenReq: "LobbyGate_LoginWithLobbyTokenReqCmd"
        = LobbyGateCommand::LOBBY_GATE_LOGIN_WITH_LOBBY_TOKEN_REQ_CMD, "hqq" {
        /// C++: `cliKey`.
        pub cli_key: u64,
        /// C++: `lobbyToken`.
        pub lobby_token: u64,
    }
}

fragment_head! {
    /// Full C++ format: `"hiqCiiiii;CiiQiqq;iqiqK"`.
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_StartSessionWithLobbyTokenOk` (send).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyGateLoginWithLobbyTokenOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyGateGradeLevelInfo { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    /// 6. `start_repeat()`
    /// 7. for each item: `compose(&LobbyGateGradeInfo { .. })`
    /// 8. `inc_repeat_count()`
    /// 9. `pop_repeat_count()`
    /// 10. `compose(&LobbyGateLoginWithLobbyTokenOkQuota { .. })`
    /// 11. `compose(&LobbyGateAccountExpInfo { .. })`
    /// 12. `compose(&LobbyGateBroadcastCryptKey { .. })`
    pub struct LobbyGateLoginWithLobbyTokenOk: "LobbyGate_LoginWithLobbyTokenOkCmd"
        = LobbyGateCommand::LOBBY_GATE_LOGIN_WITH_LOBBY_TOKEN_OK_CMD, "hiq" {
        /// C++: `cliKey`.
        pub cli_key: u64,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyGateLoginWithLobbyTokenOk`].
    pub struct LobbyGateLoginWithLobbyTokenOkQuota: "i" {
        /// C++: `remainJumpingCharacterCreationQuota`.
        pub remain_jumping_character_creation_quota: i32 [reserve 4],
    }
}

packet! {
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_LoginWithLobbyTokenReq` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_InitSessionWithLobbyTokenOk` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_InitSessionWithLobbyTokenFail` (send).
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_StartSessionWithLobbyTokenFail` (send).
    ///
    /// The two C++ sites in `HandleLobbyLobbyGate_InitSessionWithLobbyTokenOk` give no reason argument. The C++ sends 2 bytes that are not defined. A core must give a reason.
    pub struct LobbyGateLoginWithLobbyTokenFail: "LobbyGate_LoginWithLobbyTokenFailCmd"
        = LobbyGateCommand::LOBBY_GATE_LOGIN_WITH_LOBBY_TOKEN_FAIL_CMD, "hh" {
        /// C++: `reason`.
        pub reason: LobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_LogoutReq` (read). The handler reads no field.
    pub struct LobbyGateLogoutReq: "LobbyGate_LogoutReqCmd"
        = LobbyGateCommand::LOBBY_GATE_LOGOUT_REQ_CMD, "h" {
    }
}

packet! {
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_PingReq` (read). The handler reads no field.
    pub struct LobbyGatePingReq: "LobbyGate_PingReqCmd"
        = LobbyGateCommand::LOBBY_GATE_PING_REQ_CMD, "h" {
    }
}

packet! {
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_KickNotify` (send).
    pub struct LobbyGateKickNotify: "LobbyGate_KickNotifyCmd"
        = LobbyGateCommand::LOBBY_GATE_KICK_NOTIFY_CMD, "hQ" {
        /// C++: `reason`.
        pub reason: u8,
    }
}

packet! {
    /// Site: `LobbyGate/Client.cpp`, the announce broadcast (send, line 612).
    pub struct LobbyGateAnnounceNotify<'a>: "LobbyGate_AnnounceNotifyCmd"
        = LobbyGateCommand::LOBBY_GATE_ANNOUNCE_NOTIFY_CMD, "hs" {
        /// C++: `message`.
        pub message: WStr<'a>,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_GetEnterWorldTokenOk` (send).
    pub struct LobbyGateGetEnterWorldTokenOk: "LobbyGate_GetEnterWorldTokenOkCmd"
        = LobbyGateCommand::LOBBY_GATE_GET_ENTER_WORLD_TOKEN_OK_CMD, "hq" {
        /// C++: `lobbyToken`.
        pub lobby_token: u64,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_GetWorldInfoListReq` (send).
    ///
    /// The only C++ send site is the handler of `LobbyGate_GetWorldInfoListReqCmd`. It sends this command, not a world info list fail command. // ❓
    pub struct LobbyGateGetWaitInfoFail: "LobbyGate_GetWaitInfoFailCmd"
        = LobbyGateCommand::LOBBY_GATE_GET_WAIT_INFO_FAIL_CMD, "hh" {
        /// C++: `reason`.
        pub reason: LobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_GetWorldInfoListReq` (read). The handler reads no field.
    pub struct LobbyGateGetWorldInfoListReq: "LobbyGate_GetWorldInfoListReqCmd"
        = LobbyGateCommand::LOBBY_GATE_GET_WORLD_INFO_LIST_REQ_CMD, "h" {
    }
}

fragment_head! {
    /// Full C++ format: `"hiChhsQQihiQQQQQQQ;"`.
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_GetWorldInfoListReq` (send).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyGateGetWorldInfoListOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyGateGetWorldInfoListOkItem { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    pub struct LobbyGateGetWorldInfoListOk: "LobbyGate_GetWorldInfoListOkCmd"
        = LobbyGateCommand::LOBBY_GATE_GET_WORLD_INFO_LIST_OK_CMD, "hi" {
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyGateGetWorldInfoListOk`].
    pub struct LobbyGateGetWorldInfoListOkItem<'a>: "hhsQQihiQQQQQQQ" {
        /// C++: `worldId`.
        pub world_id: i16 [reserve 0x3D],
        /// C++: `worldClusterId`.
        pub world_cluster_id: i16,
        /// C++: `worldName`.
        pub world_name: WStr<'a>,
        /// C++: `worldType`.
        pub world_type: u8,
        /// C++: `playType`.
        pub play_type: u8,
        /// C++: `publicAddress`.
        pub public_address: i32,
        /// C++: `publicPort`.
        pub public_port: i16,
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

fragment_head! {
    /// Full C++ format: `"hiqhCqohsbqQQi;"`.
    /// Site: `LobbyGate/Client.cpp`, `Client::SendGetCharacterInfoListOk` (send).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyGateGetCharacterInfoListOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyGateGetCharacterInfoListOkItem { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    pub struct LobbyGateGetCharacterInfoListOk: "LobbyGate_GetCharacterInfoListOkCmd"
        = LobbyGateCommand::LOBBY_GATE_GET_CHARACTER_INFO_LIST_OK_CMD, "hiqh" {
        /// C++: `now`.
        pub now: i64,
        /// C++: `timeZoneBias`.
        pub time_zone_bias: i16,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyGateGetCharacterInfoListOk`].
    pub struct LobbyGateGetCharacterInfoListOkItem<'a>: "qohsbqQQi" {
        /// C++: `pcId`.
        pub pc_id: u64,
        /// C++: `slotId`.
        pub slot_id: [u8; 16],
        /// C++: `worldId`.
        pub world_id: i16,
        /// C++: `characterName`.
        pub character_name: WStr<'a> [reserve 0x44],
        /// C++: `characterData`.
        pub character_data: &'a [u8],
        /// C++: `lastPlayEndDate`.
        pub last_play_end_date: i64,
        /// C++: `state`.
        pub state: u8,
        /// C++: `jumpingCharacterState`.
        pub jumping_character_state: u8,
        /// C++: `deleteRemainTime`.
        pub delete_remain_time: i32,
    }
}

fragment_head! {
    /// Full C++ format: `"hiCqiQQqqssissbbCiiibb;;"`.
    /// Site: `LobbyGate/Client.cpp`, `Client::SendListGoodsOk` (send).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyGateListGoodsOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyGateListGoodsOkGoods { .. })`
    /// 4. `start_repeat()`
    /// 5. for each item: `compose(&LobbyGateListGoodsOkGoodsItem { .. })`
    /// 6. `inc_repeat_count()`
    /// 7. `pop_repeat_count()`
    /// 8. `inc_repeat_count()`
    /// 9. `pop_repeat_count()`
    pub struct LobbyGateListGoodsOk: "LobbyGate_ListGoodsOkCmd"
        = LobbyGateCommand::LOBBY_GATE_LIST_GOODS_OK_CMD, "hi" {
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyGateListGoodsOk`].
    pub struct LobbyGateListGoodsOkGoods<'a>: "qiQQqqssissbb" {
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
        pub sender_desc: WStr<'a>,
        /// C++: `senderMessage`.
        pub sender_message: WStr<'a>,
        /// C++: `goodsIconId`.
        pub goods_icon_id: i32,
        /// C++: `goodsName`.
        pub goods_name: WStr<'a>,
        /// C++: `goodsDesc`.
        pub goods_desc: WStr<'a>,
        /// C++: `goodsRestrictionCondition`.
        pub goods_restriction_condition: &'a [u8],
        /// C++: `customizedGoodsAttribute`.
        pub customized_goods_attribute: &'a [u8],
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyGateListGoodsOk`].
    pub struct LobbyGateListGoodsOkGoodsItem<'a>: "iiibb" {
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

fragment_head! {
    /// Full C++ format: `"hiqCqqqiQ;"`.
    /// Site: `LobbyGate/Client.cpp`, `Client::SendTakeGoodsOk` (send).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyGateTakeGoodsOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyGateLobbyServiceItem { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    pub struct LobbyGateTakeGoodsOk: "LobbyGate_TakeGoodsOkCmd"
        = LobbyGateCommand::LOBBY_GATE_TAKE_GOODS_OK_CMD, "hiq" {
        /// C++: `goodsId`.
        pub goods_id: u64,
    }
}

fragment_head! {
    /// Full C++ format: `"hiQiCqqqiQ;"`.
    /// Site: `LobbyGate/Client.cpp`, `Client::SendListLobbyServiceItemInfoOk` (send).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyGateListLobbyServiceItemInfoOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyGateLobbyServiceItem { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    pub struct LobbyGateListLobbyServiceItemInfoOk: "LobbyGate_ListLobbyServiceItemInfoOkCmd"
        = LobbyGateCommand::LOBBY_GATE_LIST_LOBBY_SERVICE_ITEM_INFO_OK_CMD, "hiQi" {
        /// C++: `searchType`.
        pub search_type: u8,
        /// C++: `searchCount`.
        pub search_count: i32,
    }
}

fragment_head! {
    /// Full C++ format: `"hiCqQqohq;"`.
    /// Site: `LobbyGate/Client.cpp`, `Client::SendGetServiceEntryListOk` (send).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyGateGetServiceEntryListOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyGateGetServiceEntryListOkItem { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    pub struct LobbyGateGetServiceEntryListOk: "LobbyGate_GetServiceEntryListOkCmd"
        = LobbyGateCommand::LOBBY_GATE_GET_SERVICE_ENTRY_LIST_OK_CMD, "hi" {
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyGateGetServiceEntryListOk`].
    pub struct LobbyGateGetServiceEntryListOkItem: "qQqohq" {
        /// C++: `serviceId`.
        pub service_id: i64 [reserve 0x2B],
        /// C++: `serviceKind`.
        pub service_kind: u8,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `targetSlotId`.
        pub target_slot_id: [u8; 16],
        /// C++: `targetWorldId`.
        pub target_world_id: i16,
        /// C++: `hint1`.
        pub hint1: i64,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_GetPcCafeMileageFeverTimeScheduleListReq` (read). The handler reads no field.
    pub struct LobbyGateGetPcCafeMileageFeverTimeScheduleListReq: "LobbyGate_GetPcCafeMileageFeverTimeScheduleListReqCmd"
        = LobbyGateCommand::LOBBY_GATE_GET_PC_CAFE_MILEAGE_FEVER_TIME_SCHEDULE_LIST_REQ_CMD, "h" {
    }
}

fragment_head! {
    /// Full C++ format: `"hiQQqCqqiQiic;"`.
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_GetPcCafeMileageFeverTimeScheduleListReq` (send).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyGateGetPcCafeMileageFeverTimeScheduleListOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyGateGetPcCafeMileageFeverTimeScheduleListOkItem { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    pub struct LobbyGateGetPcCafeMileageFeverTimeScheduleListOk: "LobbyGate_GetPcCafeMileageFeverTimeScheduleListOkCmd"
        = LobbyGateCommand::LOBBY_GATE_GET_PC_CAFE_MILEAGE_FEVER_TIME_SCHEDULE_LIST_OK_CMD, "hiQQq" {
        /// C++: `enablePcCafeMileage`.
        pub enable_pc_cafe_mileage: u8,
        /// C++: `enablePcCafeMileageDeposit`.
        pub enable_pc_cafe_mileage_deposit: u8,
        /// C++: `seasonExpireTime`.
        pub season_expire_time: i64,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyGateGetPcCafeMileageFeverTimeScheduleListOk`].
    pub struct LobbyGateGetPcCafeMileageFeverTimeScheduleListOkItem: "qqiQiic" {
        /// C++: `startTime`.
        pub start_time: i64 [reserve 0x1E],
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
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_GetPcCafeMileageFeverTimeScheduleListReq` (send).
    pub struct LobbyGateGetPcCafeMileageFeverTimeScheduleListFail: "LobbyGate_GetPcCafeMileageFeverTimeScheduleListFailCmd"
        = LobbyGateCommand::LOBBY_GATE_GET_PC_CAFE_MILEAGE_FEVER_TIME_SCHEDULE_LIST_FAIL_CMD, "hh" {
        /// C++: `reason`.
        pub reason: LobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_ContentsRuleListReq` (read). The handler reads no field.
    pub struct LobbyGateContentsRuleListReq: "LobbyGate_ContentsRuleListReqCmd"
        = LobbyGateCommand::LOBBY_GATE_CONTENTS_RULE_LIST_REQ_CMD, "h" {
    }
}

fragment_head! {
    /// Full C++ format: `"hihhiCb;"`.
    /// Site: `LobbyGate/ContentsRuleConfigDefinition.cpp` (compose).
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_ContentsRuleListReq` (send).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyGateContentsRuleListOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyGateContentsRuleListOkItem { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    pub struct LobbyGateContentsRuleListOk: "LobbyGate_ContentsRuleListOkCmd"
        = LobbyGateCommand::LOBBY_GATE_CONTENTS_RULE_LIST_OK_CMD, "hihhi" {
        /// C++: the literal `65`. The C++ name is not known. // ❓
        pub unknown_65: i16,
        /// C++: the literal `0`. The C++ name is not known. // ❓
        pub unknown_0: i16,
        /// C++: `ConfigReloadCount`.
        pub config_reload_count: i32,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// A part of [`LobbyGateContentsRuleListOk`].
    pub struct LobbyGateContentsRuleListOkItem<'a>: "b" {
        /// C++: `elementStr`.
        pub element_str: &'a [u8],
    }
}

packet! {
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_ContentsRuleListReq` (send).
    pub struct LobbyGateContentsRuleListFail: "LobbyGate_ContentsRuleListFailCmd"
        = LobbyGateCommand::LOBBY_GATE_CONTENTS_RULE_LIST_FAIL_CMD, "hE" {
        /// C++: `reason`.
        pub reason: LobbyGateFailReason,
    }
}

packet! {
    /// Site: `LobbyGate/LobbyDPacketHandler.cpp`, `LobbyDBroadcastReload` (send).
    pub struct LobbyGateContentsRuleReloadNotify: "LobbyGate_ContentsRuleReloadNotifyCmd"
        = LobbyGateCommand::LOBBY_GATE_CONTENTS_RULE_RELOAD_NOTIFY_CMD, "hi" {
        /// C++: `ConfigReloadCount`.
        pub config_reload_count: i32,
    }
}

// HAND

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{check, check_fragment, check_record, w};
    use contract::wire::Command;

    #[test]
    fn lobby_gate_grade_level_info_bytes() {
        check_record(
            &LobbyGateGradeLevelInfo {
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
    fn lobby_gate_grade_info_bytes() {
        check_record(
            &LobbyGateGradeInfo {
                game_grade_key: 0x0C0B0A09,
                grade_id: 0x14131211,
                activation: 0x19,
                grade_count: 0x24232221,
                total_effective_from: 0x302F2E2D2C2B2A29,
                total_effective_to: 0x3837363534333231,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x11, 0x12, 0x13, 0x14, 0x19, 0x21, 0x22, 0x23, 0x24, 0x29, 0x2A,
                0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38,
            ],
        );
    }

    #[test]
    fn lobby_gate_account_exp_info_bytes() {
        check_record(
            &LobbyGateAccountExpInfo {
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
    fn lobby_gate_broadcast_crypt_key_bytes() {
        check_record(
            &LobbyGateBroadcastCryptKey {
                key: &[0xB1, 0x02, 0x03],
            },
            &[0x03, 0x00, 0xB1, 0x02, 0x03],
        );
    }

    #[test]
    fn lobby_gate_lobby_service_item_bytes() {
        check_record(
            &LobbyGateLobbyServiceItem {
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
    fn lobby_gate_hello_req_bytes() {
        check(
            command_name,
            &LobbyGateHelloReq {
                packet_version: 0x0A09,
                handshake_data: &[0xB2, 0x02, 0x03],
            },
            &[0x09, 0x0A, 0x03, 0x00, 0xB2, 0x02, 0x03],
        );
    }

    #[test]
    fn lobby_gate_hello_ok_bytes() {
        check(
            command_name,
            &LobbyGateHelloOk {
                handshake_data: &[0xB1, 0x02, 0x03],
            },
            &[0x03, 0x00, 0xB1, 0x02, 0x03],
        );
    }

    #[test]
    fn lobby_gate_login_with_np_token_req_bytes() {
        check(
            command_name,
            &LobbyGateLoginWithNPTokenReq {
                np_game_token: [
                    0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                    0x18,
                ],
                portal_account_id: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
                0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn lobby_gate_login_with_np_token_ok_tail_bytes() {
        check_record(
            &LobbyGateLoginWithNPTokenOkTail {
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
    fn lobby_gate_login_with_np_token_ok_frame() {
        check_fragment(
            command_name,
            LobbyGateLoginWithNPTokenOk::CMD,
            LobbyGateLoginWithNPTokenOk::NAME,
            "hiqQoihCiiiii;CiiQiqq;QqiqiqK",
            |fp| {
                fp.compose(&LobbyGateLoginWithNPTokenOk {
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
                fp.compose(&LobbyGateGradeLevelInfo {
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
                fp.compose(&LobbyGateGradeInfo {
                    game_grade_key: 0x5C5B5A59,
                    grade_id: 0x64636261,
                    activation: 0x69,
                    grade_count: 0x74737271,
                    total_effective_from: 0x017F7E7D7C7B7A79,
                    total_effective_to: 0x0908070605040302,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
                fp.compose(&LobbyGateLoginWithNPTokenOkTail {
                    teen: 0x0A,
                    closest_end_time: 0x1918171615141312,
                    remain_jumping_character_creation_quota: 0x1D1C1B1A,
                })
                .unwrap();
                fp.compose(&LobbyGateAccountExpInfo {
                    exp: 0x2928272625242322,
                    exp_quota_per_day: 0x2D2C2B2A,
                    last_update_time: 0x3938373635343332,
                })
                .unwrap();
                fp.compose(&LobbyGateBroadcastCryptKey {
                    key: &[0xB7, 0x02, 0x03],
                })
                .unwrap();
            },
            &[
                0x04, 0x00, 0x7A, 0x00, 0x00, 0x00, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11,
                0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
                0x28, 0x21, 0x22, 0x23, 0x24, 0x29, 0x2A, 0x01, 0x00, 0x31, 0x32, 0x33, 0x34, 0x39, 0x3A,
                0x3B, 0x3C, 0x41, 0x42, 0x43, 0x44, 0x49, 0x4A, 0x4B, 0x4C, 0x51, 0x52, 0x53, 0x54, 0x01,
                0x00, 0x59, 0x5A, 0x5B, 0x5C, 0x61, 0x62, 0x63, 0x64, 0x69, 0x71, 0x72, 0x73, 0x74, 0x79,
                0x7A, 0x7B, 0x7C, 0x7D, 0x7E, 0x7F, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09,
                0x0A, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x22, 0x23,
                0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x32, 0x33, 0x34, 0x35, 0x36,
                0x37, 0x38, 0x39, 0x03, 0x00, 0xB7, 0x02, 0x03,
            ],
        );
    }

    #[test]
    fn lobby_gate_login_with_np_token_fail_bytes() {
        check(
            command_name,
            &LobbyGateLoginWithNPTokenFail {
                reason: LobbyGateFailReason(0x0A09),
            },
            &[0x09, 0x0A],
        );
    }

    #[test]
    fn lobby_gate_login_with_lobby_token_req_bytes() {
        check(
            command_name,
            &LobbyGateLoginWithLobbyTokenReq {
                cli_key: 0x100F0E0D0C0B0A09,
                lobby_token: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn lobby_gate_login_with_lobby_token_ok_quota_bytes() {
        check_record(
            &LobbyGateLoginWithLobbyTokenOkQuota {
                remain_jumping_character_creation_quota: 0x6C6B6A69,
            },
            &[0x69, 0x6A, 0x6B, 0x6C],
        );
    }

    #[test]
    fn lobby_gate_login_with_lobby_token_ok_frame() {
        check_fragment(
            command_name,
            LobbyGateLoginWithLobbyTokenOk::CMD,
            LobbyGateLoginWithLobbyTokenOk::NAME,
            "hiqCiiiii;CiiQiqq;iqiqK",
            |fp| {
                fp.compose(&LobbyGateLoginWithLobbyTokenOk {
                    cli_key: 0x100F0E0D0C0B0A09,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyGateGradeLevelInfo {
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
                fp.compose(&LobbyGateGradeInfo {
                    game_grade_key: 0x3C3B3A39,
                    grade_id: 0x44434241,
                    activation: 0x49,
                    grade_count: 0x54535251,
                    total_effective_from: 0x605F5E5D5C5B5A59,
                    total_effective_to: 0x6867666564636261,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
                fp.compose(&LobbyGateLoginWithLobbyTokenOkQuota {
                    remain_jumping_character_creation_quota: 0x6C6B6A69,
                })
                .unwrap();
                fp.compose(&LobbyGateAccountExpInfo {
                    exp: 0x7877767574737271,
                    exp_quota_per_day: 0x7C7B7A79,
                    last_update_time: 0x0908070605040302,
                })
                .unwrap();
                fp.compose(&LobbyGateBroadcastCryptKey {
                    key: &[0xB1, 0x02, 0x03],
                })
                .unwrap();
            },
            &[
                0x07, 0x00, 0x5A, 0x00, 0x00, 0x00, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x01,
                0x00, 0x11, 0x12, 0x13, 0x14, 0x19, 0x1A, 0x1B, 0x1C, 0x21, 0x22, 0x23, 0x24, 0x29, 0x2A,
                0x2B, 0x2C, 0x31, 0x32, 0x33, 0x34, 0x01, 0x00, 0x39, 0x3A, 0x3B, 0x3C, 0x41, 0x42, 0x43,
                0x44, 0x49, 0x51, 0x52, 0x53, 0x54, 0x59, 0x5A, 0x5B, 0x5C, 0x5D, 0x5E, 0x5F, 0x60, 0x61,
                0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6C, 0x71, 0x72, 0x73, 0x74,
                0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x7B, 0x7C, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,
                0x09, 0x03, 0x00, 0xB1, 0x02, 0x03,
            ],
        );
    }

    #[test]
    fn lobby_gate_login_with_lobby_token_fail_bytes() {
        check(
            command_name,
            &LobbyGateLoginWithLobbyTokenFail {
                reason: LobbyGateFailReason(0x0A09),
            },
            &[0x09, 0x0A],
        );
    }

    #[test]
    fn lobby_gate_logout_req_bytes() {
        check(command_name, &LobbyGateLogoutReq {}, &[]);
    }

    #[test]
    fn lobby_gate_ping_req_bytes() {
        check(command_name, &LobbyGatePingReq {}, &[]);
    }

    #[test]
    fn lobby_gate_kick_notify_bytes() {
        check(command_name, &LobbyGateKickNotify { reason: 0x09 }, &[0x09]);
    }

    #[test]
    fn lobby_gate_announce_notify_bytes() {
        check(
            command_name,
            &LobbyGateAnnounceNotify {
                message: w(b"B\0z\0"),
            },
            &[0x02, 0x00, 0x42, 0x00, 0x7A, 0x00],
        );
    }

    #[test]
    fn lobby_gate_get_enter_world_token_ok_bytes() {
        check(
            command_name,
            &LobbyGateGetEnterWorldTokenOk {
                lobby_token: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn lobby_gate_get_wait_info_fail_bytes() {
        check(
            command_name,
            &LobbyGateGetWaitInfoFail {
                reason: LobbyGateFailReason(0x0A09),
            },
            &[0x09, 0x0A],
        );
    }

    #[test]
    fn lobby_gate_get_world_info_list_req_bytes() {
        check(command_name, &LobbyGateGetWorldInfoListReq {}, &[]);
    }

    #[test]
    fn lobby_gate_get_world_info_list_ok_item_bytes() {
        check_record(
            &LobbyGateGetWorldInfoListOkItem {
                world_id: 0x0A09,
                world_cluster_id: 0x1211,
                world_name: w(b"D\0z\0"),
                world_type: 0x21,
                play_type: 0x29,
                public_address: 0x34333231,
                public_port: 0x3A39,
                world_score: 0x44434241,
                world_live: 0x49,
                entrance: 0x51,
                character_creation: 0x59,
                character_creation_limited_on_new_account: 0x61,
                recommend: 0x69,
                brandnew: 0x71,
                crowdness: 0x79,
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x02, 0x00, 0x44, 0x00, 0x7A, 0x00, 0x21, 0x29, 0x31, 0x32, 0x33,
                0x34, 0x39, 0x3A, 0x41, 0x42, 0x43, 0x44, 0x49, 0x51, 0x59, 0x61, 0x69, 0x71, 0x79,
            ],
        );
    }

    #[test]
    fn lobby_gate_get_world_info_list_ok_frame() {
        check_fragment(
            command_name,
            LobbyGateGetWorldInfoListOk::CMD,
            LobbyGateGetWorldInfoListOk::NAME,
            "hiChhsQQihiQQQQQQQ;",
            |fp| {
                fp.compose(&LobbyGateGetWorldInfoListOk {}).unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyGateGetWorldInfoListOkItem {
                    world_id: 0x0A09,
                    world_cluster_id: 0x1211,
                    world_name: w(b"D\0z\0"),
                    world_type: 0x21,
                    play_type: 0x29,
                    public_address: 0x34333231,
                    public_port: 0x3A39,
                    world_score: 0x44434241,
                    world_live: 0x49,
                    entrance: 0x51,
                    character_creation: 0x59,
                    character_creation_limited_on_new_account: 0x61,
                    recommend: 0x69,
                    brandnew: 0x71,
                    crowdness: 0x79,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x19, 0x00, 0x1F, 0x00, 0x00, 0x00, 0x01, 0x00, 0x09, 0x0A, 0x11, 0x12, 0x02, 0x00, 0x44,
                0x00, 0x7A, 0x00, 0x21, 0x29, 0x31, 0x32, 0x33, 0x34, 0x39, 0x3A, 0x41, 0x42, 0x43, 0x44,
                0x49, 0x51, 0x59, 0x61, 0x69, 0x71, 0x79,
            ],
        );
    }

    #[test]
    fn lobby_gate_get_character_info_list_ok_item_bytes() {
        check_record(
            &LobbyGateGetCharacterInfoListOkItem {
                pc_id: 0x201F1E1D1C1B1A19,
                slot_id: [
                    0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F,
                    0x30,
                ],
                world_id: 0x2A29,
                character_name: w(b"G\0z\0"),
                character_data: &[0xB7, 0x02, 0x03],
                last_play_end_date: 0x4847464544434241,
                state: 0x49,
                jumping_character_state: 0x51,
                delete_remain_time: 0x5C5B5A59,
            },
            &[
                0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
                0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x29, 0x2A, 0x02, 0x00, 0x47, 0x00,
                0x7A, 0x00, 0x03, 0x00, 0xB7, 0x02, 0x03, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
                0x49, 0x51, 0x59, 0x5A, 0x5B, 0x5C,
            ],
        );
    }

    #[test]
    fn lobby_gate_get_character_info_list_ok_frame() {
        check_fragment(
            command_name,
            LobbyGateGetCharacterInfoListOk::CMD,
            LobbyGateGetCharacterInfoListOk::NAME,
            "hiqhCqohsbqQQi;",
            |fp| {
                fp.compose(&LobbyGateGetCharacterInfoListOk {
                    now: 0x100F0E0D0C0B0A09,
                    time_zone_bias: 0x1211,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyGateGetCharacterInfoListOkItem {
                    pc_id: 0x201F1E1D1C1B1A19,
                    slot_id: [
                        0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E,
                        0x2F, 0x30,
                    ],
                    world_id: 0x2A29,
                    character_name: w(b"G\0z\0"),
                    character_data: &[0xB7, 0x02, 0x03],
                    last_play_end_date: 0x4847464544434241,
                    state: 0x49,
                    jumping_character_state: 0x51,
                    delete_remain_time: 0x5C5B5A59,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x1C, 0x00, 0x3F, 0x00, 0x00, 0x00, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11,
                0x12, 0x01, 0x00, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24,
                0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x29, 0x2A, 0x02,
                0x00, 0x47, 0x00, 0x7A, 0x00, 0x03, 0x00, 0xB7, 0x02, 0x03, 0x41, 0x42, 0x43, 0x44, 0x45,
                0x46, 0x47, 0x48, 0x49, 0x51, 0x59, 0x5A, 0x5B, 0x5C,
            ],
        );
    }

    #[test]
    fn lobby_gate_list_goods_ok_goods_bytes() {
        check_record(
            &LobbyGateListGoodsOkGoods {
                goods_id: 0x100F0E0D0C0B0A09,
                goods_number: 0x14131211,
                is_refundable: 0x19,
                use_refund_expiration_date: 0x21,
                refund_expiration_date: 0x302F2E2D2C2B2A29,
                delivery_date: 0x3837363534333231,
                sender_desc: w(b"H\0z\0"),
                sender_message: w(b"I\0z\0"),
                goods_icon_id: 0x4C4B4A49,
                goods_name: w(b"K\0z\0"),
                goods_desc: w(b"L\0z\0"),
                goods_restriction_condition: &[0xBC, 0x02, 0x03],
                customized_goods_attribute: &[0xBD, 0x02, 0x03],
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x19, 0x21, 0x29,
                0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38,
                0x02, 0x00, 0x48, 0x00, 0x7A, 0x00, 0x02, 0x00, 0x49, 0x00, 0x7A, 0x00, 0x49, 0x4A, 0x4B,
                0x4C, 0x02, 0x00, 0x4B, 0x00, 0x7A, 0x00, 0x02, 0x00, 0x4C, 0x00, 0x7A, 0x00, 0x03, 0x00,
                0xBC, 0x02, 0x03, 0x03, 0x00, 0xBD, 0x02, 0x03,
            ],
        );
    }

    #[test]
    fn lobby_gate_list_goods_ok_goods_item_bytes() {
        check_record(
            &LobbyGateListGoodsOkGoodsItem {
                item_number: 0x74737271,
                item_amount: 0x7C7B7A79,
                item_data_id: 0x05040302,
                customized_item_attribute_1: &[0xB1, 0x02, 0x03],
                customized_item_attribute_2: &[0xB2, 0x02, 0x03],
            },
            &[
                0x71, 0x72, 0x73, 0x74, 0x79, 0x7A, 0x7B, 0x7C, 0x02, 0x03, 0x04, 0x05, 0x03, 0x00, 0xB1,
                0x02, 0x03, 0x03, 0x00, 0xB2, 0x02, 0x03,
            ],
        );
    }

    #[test]
    fn lobby_gate_list_goods_ok_frame() {
        check_fragment(
            command_name,
            LobbyGateListGoodsOk::CMD,
            LobbyGateListGoodsOk::NAME,
            "hiCqiQQqqssissbbCiiibb;;",
            |fp| {
                fp.compose(&LobbyGateListGoodsOk {}).unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyGateListGoodsOkGoods {
                    goods_id: 0x100F0E0D0C0B0A09,
                    goods_number: 0x14131211,
                    is_refundable: 0x19,
                    use_refund_expiration_date: 0x21,
                    refund_expiration_date: 0x302F2E2D2C2B2A29,
                    delivery_date: 0x3837363534333231,
                    sender_desc: w(b"H\0z\0"),
                    sender_message: w(b"I\0z\0"),
                    goods_icon_id: 0x4C4B4A49,
                    goods_name: w(b"K\0z\0"),
                    goods_desc: w(b"L\0z\0"),
                    goods_restriction_condition: &[0xBC, 0x02, 0x03],
                    customized_goods_attribute: &[0xBD, 0x02, 0x03],
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyGateListGoodsOkGoodsItem {
                    item_number: 0x74737271,
                    item_amount: 0x7C7B7A79,
                    item_data_id: 0x05040302,
                    customized_item_attribute_1: &[0xB1, 0x02, 0x03],
                    customized_item_attribute_2: &[0xB2, 0x02, 0x03],
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x3C, 0x00, 0x5E, 0x00, 0x00, 0x00, 0x01, 0x00, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F,
                0x10, 0x11, 0x12, 0x13, 0x14, 0x19, 0x21, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
                0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x02, 0x00, 0x48, 0x00, 0x7A, 0x00, 0x02,
                0x00, 0x49, 0x00, 0x7A, 0x00, 0x49, 0x4A, 0x4B, 0x4C, 0x02, 0x00, 0x4B, 0x00, 0x7A, 0x00,
                0x02, 0x00, 0x4C, 0x00, 0x7A, 0x00, 0x03, 0x00, 0xBC, 0x02, 0x03, 0x03, 0x00, 0xBD, 0x02,
                0x03, 0x01, 0x00, 0x71, 0x72, 0x73, 0x74, 0x79, 0x7A, 0x7B, 0x7C, 0x02, 0x03, 0x04, 0x05,
                0x03, 0x00, 0xB1, 0x02, 0x03, 0x03, 0x00, 0xB2, 0x02, 0x03,
            ],
        );
    }

    #[test]
    fn lobby_gate_take_goods_ok_frame() {
        check_fragment(
            command_name,
            LobbyGateTakeGoodsOk::CMD,
            LobbyGateTakeGoodsOk::NAME,
            "hiqCqqqiQ;",
            |fp| {
                fp.compose(&LobbyGateTakeGoodsOk {
                    goods_id: 0x100F0E0D0C0B0A09,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyGateLobbyServiceItem {
                    owner_pc_id: 0x1817161514131211,
                    instance_id: 0x201F1E1D1C1B1A19,
                    label_id: 0x2827262524232221,
                    data_id: 0x2C2B2A29,
                    state: 0x31,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x3F, 0x00, 0x27, 0x00, 0x00, 0x00, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x01,
                0x00, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
                0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x31,
            ],
        );
    }

    #[test]
    fn lobby_gate_list_lobby_service_item_info_ok_frame() {
        check_fragment(
            command_name,
            LobbyGateListLobbyServiceItemInfoOk::CMD,
            LobbyGateListLobbyServiceItemInfoOk::NAME,
            "hiQiCqqqiQ;",
            |fp| {
                fp.compose(&LobbyGateListLobbyServiceItemInfoOk {
                    search_type: 0x09,
                    search_count: 0x14131211,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyGateLobbyServiceItem {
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
                0x42, 0x00, 0x24, 0x00, 0x00, 0x00, 0x09, 0x11, 0x12, 0x13, 0x14, 0x01, 0x00, 0x19, 0x1A,
                0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29,
                0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x39,
            ],
        );
    }

    #[test]
    fn lobby_gate_get_service_entry_list_ok_item_bytes() {
        check_record(
            &LobbyGateGetServiceEntryListOkItem {
                service_id: 0x100F0E0D0C0B0A09,
                service_kind: 0x11,
                item_instance_id: 0x201F1E1D1C1B1A19,
                target_slot_id: [
                    0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F,
                    0x30,
                ],
                target_world_id: 0x2A29,
                hint1: 0x3837363534333231,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
                0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D,
                0x2E, 0x2F, 0x30, 0x29, 0x2A, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38,
            ],
        );
    }

    #[test]
    fn lobby_gate_get_service_entry_list_ok_frame() {
        check_fragment(
            command_name,
            LobbyGateGetServiceEntryListOk::CMD,
            LobbyGateGetServiceEntryListOk::NAME,
            "hiCqQqohq;",
            |fp| {
                fp.compose(&LobbyGateGetServiceEntryListOk {}).unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyGateGetServiceEntryListOkItem {
                    service_id: 0x100F0E0D0C0B0A09,
                    service_kind: 0x11,
                    item_instance_id: 0x201F1E1D1C1B1A19,
                    target_slot_id: [
                        0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E,
                        0x2F, 0x30,
                    ],
                    target_world_id: 0x2A29,
                    hint1: 0x3837363534333231,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x48, 0x00, 0x2D, 0x00, 0x00, 0x00, 0x01, 0x00, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F,
                0x10, 0x11, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25,
                0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x29, 0x2A, 0x31, 0x32,
                0x33, 0x34, 0x35, 0x36, 0x37, 0x38,
            ],
        );
    }

    #[test]
    fn lobby_gate_get_pc_cafe_mileage_fever_time_schedule_list_req_bytes() {
        check(
            command_name,
            &LobbyGateGetPcCafeMileageFeverTimeScheduleListReq {},
            &[],
        );
    }

    #[test]
    fn lobby_gate_get_pc_cafe_mileage_fever_time_schedule_list_ok_item_bytes() {
        check_record(
            &LobbyGateGetPcCafeMileageFeverTimeScheduleListOkItem {
                start_time: 0x2827262524232221,
                end_time: 0x302F2E2D2C2B2A29,
                fever_points: 0x34333231,
                repeat_type: 0x39,
                repeat_start_time: 0x44434241,
                repeat_duration: 0x4C4B4A49,
                days_of_week: 0x51,
            },
            &[
                0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F,
                0x30, 0x31, 0x32, 0x33, 0x34, 0x39, 0x41, 0x42, 0x43, 0x44, 0x49, 0x4A, 0x4B, 0x4C, 0x51,
            ],
        );
    }

    #[test]
    fn lobby_gate_get_pc_cafe_mileage_fever_time_schedule_list_ok_frame() {
        check_fragment(
            command_name,
            LobbyGateGetPcCafeMileageFeverTimeScheduleListOk::CMD,
            LobbyGateGetPcCafeMileageFeverTimeScheduleListOk::NAME,
            "hiQQqCqqiQiic;",
            |fp| {
                fp.compose(&LobbyGateGetPcCafeMileageFeverTimeScheduleListOk {
                    enable_pc_cafe_mileage: 0x09,
                    enable_pc_cafe_mileage_deposit: 0x11,
                    season_expire_time: 0x201F1E1D1C1B1A19,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyGateGetPcCafeMileageFeverTimeScheduleListOkItem {
                    start_time: 0x2827262524232221,
                    end_time: 0x302F2E2D2C2B2A29,
                    fever_points: 0x34333231,
                    repeat_type: 0x39,
                    repeat_start_time: 0x44434241,
                    repeat_duration: 0x4C4B4A49,
                    days_of_week: 0x51,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x68, 0x00, 0x2A, 0x00, 0x00, 0x00, 0x09, 0x11, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x01, 0x00, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C,
                0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x39, 0x41, 0x42, 0x43, 0x44, 0x49, 0x4A,
                0x4B, 0x4C, 0x51,
            ],
        );
    }

    #[test]
    fn lobby_gate_get_pc_cafe_mileage_fever_time_schedule_list_fail_bytes() {
        check(
            command_name,
            &LobbyGateGetPcCafeMileageFeverTimeScheduleListFail {
                reason: LobbyGateFailReason(0x0A09),
            },
            &[0x09, 0x0A],
        );
    }

    #[test]
    fn lobby_gate_contents_rule_list_req_bytes() {
        check(command_name, &LobbyGateContentsRuleListReq {}, &[]);
    }

    #[test]
    fn lobby_gate_contents_rule_list_ok_item_bytes() {
        check_record(
            &LobbyGateContentsRuleListOkItem {
                element_str: &[0xB4, 0x02, 0x03],
            },
            &[0x03, 0x00, 0xB4, 0x02, 0x03],
        );
    }

    #[test]
    fn lobby_gate_contents_rule_list_ok_frame() {
        check_fragment(
            command_name,
            LobbyGateContentsRuleListOk::CMD,
            LobbyGateContentsRuleListOk::NAME,
            "hihhiCb;",
            |fp| {
                fp.compose(&LobbyGateContentsRuleListOk {
                    unknown_65: 0x0A09,
                    unknown_0: 0x1211,
                    config_reload_count: 0x1C1B1A19,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyGateContentsRuleListOkItem {
                    element_str: &[0xB4, 0x02, 0x03],
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x6B, 0x00, 0x0F, 0x00, 0x00, 0x00, 0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x01,
                0x00, 0x03, 0x00, 0xB4, 0x02, 0x03,
            ],
        );
    }

    #[test]
    fn lobby_gate_contents_rule_list_fail_bytes() {
        check(
            command_name,
            &LobbyGateContentsRuleListFail {
                reason: LobbyGateFailReason(0x0A09),
            },
            &[0x09, 0x0A],
        );
    }

    #[test]
    fn lobby_gate_contents_rule_reload_notify_bytes() {
        check(
            command_name,
            &LobbyGateContentsRuleReloadNotify {
                config_reload_count: 0x0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C],
        );
    }
    // HAND-TESTS
}
