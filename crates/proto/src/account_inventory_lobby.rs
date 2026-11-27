//! Packets between LobbyDaemon and the account inventory daemon.
//!
//! Source: bns-lift `src/Server/LobbyDaemon/AccountInventoryChannel.cpp` (send) and
//! `src/Server/LobbyDaemon/AccountInventoryLobbyPacketHandler.cpp` (read). The lift has no packet header for
//! this peer. Each packet gives its C++ format string and call site.

mod ids;

pub use ids::*;

use contract::wire::WStr;

packet! {
    /// Site: `LobbyDaemon/AccountInventoryChannel.cpp`, `AccountInventoryChannel::SendHelloReq` (send).
    pub struct AccountInventoryLobbyHelloReq: "AccountInventoryLobby_HelloReqCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_HELLO_REQ_CMD, "hhhh" {
        /// C++: the literal 9. // ❓ no PDB name; it is probably the packet version.
        pub packet_version: i16,
        /// C++: `version`.
        pub version: i16,
        /// C++: `wid`.
        pub wid: i16,
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryLobbyPacketHandler.cpp`, `HandleAccountInventoryLobby_HelloFail` (read).
    pub struct AccountInventoryLobbyHelloFail: "AccountInventoryLobby_HelloFailCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_HELLO_FAIL_CMD, "hh" {
        /// C++: `reason`.
        pub reason: i16,
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryChannel.cpp`, `AccountInventoryChannel::SendLoginNotify` (send).
    pub struct AccountInventoryLobbyLoginNotify: "AccountInventoryLobby_LoginNotifyCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_LOGIN_NOTIFY_CMD, "ho" {
        /// C++: `account`.
        pub account: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryChannel.cpp`, `AccountInventoryChannel::SendLogoutNotify` (send).
    pub struct AccountInventoryLobbyLogoutNotify: "AccountInventoryLobby_LogoutNotifyCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_LOGOUT_NOTIFY_CMD, "ho" {
        /// C++: `account`.
        pub account: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryChannel.cpp`, `AccountInventoryChannel::SendGetGoodsCountReq` (send).
    pub struct AccountInventoryLobbyGetGoodsCountReq: "AccountInventoryLobby_GetGoodsCountReqCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_GET_GOODS_COUNT_REQ_CMD, "hqo" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `account`.
        pub account: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryLobbyPacketHandler.cpp`, `HandleAccountInventoryLobby_GetGoodsCountOk` (read).
    pub struct AccountInventoryLobbyGetGoodsCountOk: "AccountInventoryLobby_GetGoodsCountOkCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_GET_GOODS_COUNT_OK_CMD, "hqi" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `count`.
        pub count: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryChannel.cpp`, `AccountInventoryChannel::SendListGoodsReq` (send).
    pub struct AccountInventoryLobbyListGoodsReq: "AccountInventoryLobby_ListGoodsReqCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_LIST_GOODS_REQ_CMD, "hqoc" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `account`.
        pub account: [u8; 16],
        /// C++: `languageCode`.
        pub language_code: u8,
    }
}

fragment_head! {
    /// Full C++ format: `"hiqCqiQQqqssissbbCiiibb;;"`.
    /// Site: `LobbyDaemon/AccountInventoryLobbyPacketHandler.cpp`, `HandleAccountInventoryLobby_ListGoodsOk` (read).
    ///
    /// Read order of the joined payload: this head, `repeat_count`, then for each goods
    /// [`AccountInventoryLobbyGoods`], two [`AccountInventoryLobbyBlob`], `repeat_count`, and for each item
    /// [`AccountInventoryLobbyGoodsItem`] and two [`AccountInventoryLobbyBlob`].
    pub struct AccountInventoryLobbyListGoodsOk: "AccountInventoryLobby_ListGoodsOkCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_LIST_GOODS_OK_CMD, "hiq" {
        /// C++: `tid`.
        pub tid: u64,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// The body of one goods of [`AccountInventoryLobbyListGoodsOk`] (`Decompose(11, ..)`).
    pub struct AccountInventoryLobbyGoods<'a>: "qiQQqqssiss" {
        /// C++: `goods.goodsId`.
        pub goods_id: u64,
        /// C++: `goods.goodsNumber`.
        pub goods_number: i32,
        /// C++: `goods.isRefundable`.
        pub is_refundable: u8,
        /// C++: `goods.useRefundExpirationDate`.
        pub use_refund_expiration_date: u8,
        /// C++: `goods.refundExpirationDate`.
        pub refund_expiration_date: i64,
        /// C++: `goods.deliveryDate`.
        pub delivery_date: i64,
        /// C++: `goods.senderDesc`, buffer of 51 units.
        pub sender_desc: WStr<'a> [max 50],
        /// C++: `goods.senderMessage`, buffer of 81 units.
        pub sender_message: WStr<'a> [max 80],
        /// C++: `goods.goodsIconId`.
        pub goods_icon_id: i32,
        /// C++: `goods.goodsName`, buffer of 81 units.
        pub goods_name: WStr<'a> [max 80],
        /// C++: `goods.goodsDesc`, buffer of 201 units.
        pub goods_desc: WStr<'a> [max 200],
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// One `PacketConcatenateBuffer::VarData` field (`Decompose(&varData)`).
    pub struct AccountInventoryLobbyBlob<'a>: "b" {
        /// C++: `varData.buffer`, `*varData.size` bytes.
        pub data: &'a [u8],
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// The body of one goods item of [`AccountInventoryLobbyListGoodsOk`] (`Decompose(3, ..)`).
    pub struct AccountInventoryLobbyGoodsItem: "iii" {
        /// C++: `item.itemNumber`.
        pub item_number: u32,
        /// C++: `item.itemAmount`.
        pub item_amount: i32,
        /// C++: `item.itemDataId`.
        pub item_data_id: u32,
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryChannel.cpp`, `AccountInventoryChannel::SendTakeGoodsReq` (send).
    pub struct AccountInventoryLobbyTakeGoodsReq: "AccountInventoryLobby_TakeGoodsReqCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_TAKE_GOODS_REQ_CMD, "hqoq" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `account`.
        pub account: [u8; 16],
        /// C++: `goodsId`.
        pub goods_id: u64,
    }
}

fragment_head! {
    /// Full C++ format: `"hiqCqqqiQ;"`.
    /// Site: `LobbyDaemon/AccountInventoryLobbyPacketHandler.cpp`, `HandleAccountInventoryLobby_TakeGoodsOk` (read).
    ///
    /// Read order: this head, `repeat_count`, then one [`AccountInventoryLobbyServiceItem`] for each item.
    pub struct AccountInventoryLobbyTakeGoodsOk: "AccountInventoryLobby_TakeGoodsOkCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_TAKE_GOODS_OK_CMD, "hiq" {
        /// C++: `tid`.
        pub tid: u64,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// One `LobbyServiceItem` of a fragment packet (`Decompose(5, ..)`).
    pub struct AccountInventoryLobbyServiceItem: "qqqiQ" {
        /// C++: `item.ownerPcId`.
        pub owner_pc_id: u64,
        /// C++: `item.instanceId`.
        pub instance_id: u64,
        /// C++: `item.labelId`.
        pub label_id: u64,
        /// C++: `item.dataId`.
        pub data_id: u32,
        /// C++: `item.state`.
        pub state: u8,
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryChannel.cpp`, `AccountInventoryChannel::SendRetrieveLobbyServiceItemListReq` (send).
    pub struct AccountInventoryLobbyRetrieveLobbyServiceItemListReq: "AccountInventoryLobby_RetrieveLobbyServiceItemListReqCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_LOBBY_SERVICE_ITEM_LIST_REQ_CMD, "hqoQq" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `account`.
        pub account: [u8; 16],
        /// C++: `searchType`.
        pub search_type: u8,
        /// C++: `searchKey`.
        pub search_key: i64,
    }
}

fragment_head! {
    /// Full C++ format: `"hiqiCqqqiQ;"`.
    /// Site: `LobbyDaemon/AccountInventoryLobbyPacketHandler.cpp`,
    /// `HandleAccountInventoryLobby_RetrieveLobbyServiceItemListOk` (read).
    ///
    /// Read order: this head, `repeat_count`, then one [`AccountInventoryLobbyServiceItem`] for each item.
    pub struct AccountInventoryLobbyRetrieveLobbyServiceItemListOk: "AccountInventoryLobby_RetrieveLobbyServiceItemListOkCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_LOBBY_SERVICE_ITEM_LIST_OK_CMD, "hiqi" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `param.searchCount`.
        pub search_count: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryChannel.cpp`, `AccountInventoryChannel::SendRetrieveSingleWarehouseItemReq` (send).
    pub struct AccountInventoryLobbyRetrieveSingleWarehouseItemReq: "AccountInventoryLobby_RetrieveSingleWarehouseItemReqCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_SINGLE_WAREHOUSE_ITEM_REQ_CMD, "hqqoq" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `account`.
        pub account: [u8; 16],
        /// C++: `ownerPcId`.
        pub owner_pc_id: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryLobbyPacketHandler.cpp`,
    /// `HandleAccountInventoryLobby_RetrieveSingleWarehouseItemOk` (read).
    pub struct AccountInventoryLobbyRetrieveSingleWarehouseItemOk: "AccountInventoryLobby_RetrieveSingleWarehouseItemOkCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_SINGLE_WAREHOUSE_ITEM_OK_CMD, "hqqqqiQ" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `item.ownerPcId`.
        pub owner_pc_id: u64,
        /// C++: `item.instanceId`.
        pub instance_id: u64,
        /// C++: `item.labelId`.
        pub label_id: u64,
        /// C++: `item.dataId`.
        pub data_id: u32,
        /// C++: `item.state`.
        pub state: u8,
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryChannel.cpp`, `AccountInventoryChannel::SendTryWarehouseItemConsumptionReq` (send).
    pub struct AccountInventoryLobbyTryWarehouseItemConsumptionReq: "AccountInventoryLobby_TryWarehouseItemConsumptionReqCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_TRY_WAREHOUSE_ITEM_CONSUMPTION_REQ_CMD, "hqqqo" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `account`.
        pub account: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryChannel.cpp`, `AccountInventoryChannel::SendFinishWarehouseItemConsumptionReq` (send).
    pub struct AccountInventoryLobbyFinishWarehouseItemConsumptionReq: "AccountInventoryLobby_FinishWarehouseItemConsumptionReqCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_FINISH_WAREHOUSE_ITEM_CONSUMPTION_REQ_CMD, "hqqqoE" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `account`.
        pub account: [u8; 16],
        /// C++: `result`. The exe sends 0 (the argument is folded).
        pub result: AccountInventoryLobbyFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryChannel.cpp`, `AccountInventoryChannel::SendConsumeWarehouseItemReq` (send).
    pub struct AccountInventoryLobbyConsumeWarehouseItemReq: "AccountInventoryLobby_ConsumeWarehouseItemReqCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_CONSUME_WAREHOUSE_ITEM_REQ_CMD, "hqqqo" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `labelId`.
        pub label_id: u64,
        /// C++: `itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `account`.
        pub account: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryChannel.cpp`, `AccountInventoryChannel::SendRetrieveCharacterGoodsCountReq` (send).
    pub struct AccountInventoryLobbyRetrieveCharacterGoodsCountReq: "AccountInventoryLobby_RetrieveCharacterGoodsCountReqCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_CHARACTER_GOODS_COUNT_REQ_CMD, "hqoq" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `account`.
        pub account: [u8; 16],
        /// C++: `characterId`.
        pub character_id: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/AccountInventoryLobbyPacketHandler.cpp`,
    /// `HandleAccountInventoryLobby_RetrieveCharacterGoodsCountOk` (read).
    pub struct AccountInventoryLobbyRetrieveCharacterGoodsCountOk: "AccountInventoryLobby_RetrieveCharacterGoodsCountOkCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_CHARACTER_GOODS_COUNT_OK_CMD, "hqii" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `param.goodsCount`.
        pub goods_count: i32,
        /// C++: `param.takedGoodsCount`.
        pub taked_goods_count: i32,
    }
}

fragment_head! {
    /// Full C++ format: `"hioQCqqi;Qqq"`.
    /// Site: `LobbyDaemon/AccountInventoryLobbyPacketHandler.cpp`,
    /// `HandleAccountInventoryLobby_GoodsInventoryChangedNotify` (read).
    ///
    /// Read order: this head, `repeat_count`, one [`AccountInventoryLobbyChangedItem`] for each item, then
    /// [`AccountInventoryLobbyGoodsInventoryChangedTail`].
    pub struct AccountInventoryLobbyGoodsInventoryChangedNotify: "AccountInventoryLobby_GoodsInventoryChangedNotifyCmd"
        = AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_GOODS_INVENTORY_CHANGED_NOTIFY_CMD, "hioQ" {
        /// C++: `gameAccountId`.
        pub game_account_id: [u8; 16],
        /// C++: `param.changedActionType` (`AccountInventoryLobbyGoodsInventoryChangedActionType`).
        pub changed_action_type: u8,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// One item of [`AccountInventoryLobbyGoodsInventoryChangedNotify`] (`Decompose(3, ..)`).
    pub struct AccountInventoryLobbyChangedItem: "qqi" {
        /// C++: `item.instanceId`.
        pub instance_id: u64,
        /// C++: `item.labelId`.
        pub label_id: u64,
        /// C++: `item.dataId`.
        pub data_id: u32,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// The tail of [`AccountInventoryLobbyGoodsInventoryChangedNotify`] (`Decompose(3, ..)`).
    pub struct AccountInventoryLobbyGoodsInventoryChangedTail: "Qqq" {
        /// C++: `param.itemRemain`.
        pub item_remain: u8,
        /// C++: `param.goodsLabelIdMin`.
        pub goods_label_id_min: u64,
        /// C++: `param.goodsItemInsIdMin`.
        pub goods_item_ins_id_min: u64,
    }
}

/// Declares one `"hq"` ok packet (the tid only).
macro_rules! tid_packet {
    ($(#[$m:meta])* $name:ident, $pdb:literal, $cmd:ident) => {
        packet! {
            $(#[$m])*
            pub struct $name: $pdb = AccountInventoryLobbyMainPacketCommand::$cmd, "hq" {
                /// C++: `tid`.
                pub tid: u64,
            }
        }
    };
}

/// Declares one `"hqE"` fail packet (the tid and the reason).
macro_rules! reason_packet {
    ($(#[$m:meta])* $name:ident, $pdb:literal, $cmd:ident) => {
        packet! {
            $(#[$m])*
            pub struct $name: $pdb = AccountInventoryLobbyMainPacketCommand::$cmd, "hqE" {
                /// C++: `tid`.
                pub tid: u64,
                /// C++: `reason`.
                pub reason: AccountInventoryLobbyFailReason,
            }
        }
    };
}

tid_packet! {
    /// Site: `HandleAccountInventoryLobby_TryWarehouseItemConsumptionOk` (read).
    AccountInventoryLobbyTryWarehouseItemConsumptionOk, "AccountInventoryLobby_TryWarehouseItemConsumptionOkCmd",
    ACCOUNT_INVENTORY_LOBBY_TRY_WAREHOUSE_ITEM_CONSUMPTION_OK_CMD
}
tid_packet! {
    /// Site: `HandleAccountInventoryLobby_FinishWarehouseItemConsumptionOk` (read).
    AccountInventoryLobbyFinishWarehouseItemConsumptionOk, "AccountInventoryLobby_FinishWarehouseItemConsumptionOkCmd",
    ACCOUNT_INVENTORY_LOBBY_FINISH_WAREHOUSE_ITEM_CONSUMPTION_OK_CMD
}
tid_packet! {
    /// Site: `HandleAccountInventoryLobby_ConsumeWarehouseItemOk` (read).
    AccountInventoryLobbyConsumeWarehouseItemOk, "AccountInventoryLobby_ConsumeWarehouseItemOkCmd",
    ACCOUNT_INVENTORY_LOBBY_CONSUME_WAREHOUSE_ITEM_OK_CMD
}

reason_packet! {
    /// Site: `HandleAccountInventoryLobby_GetGoodsCountFail` (read).
    AccountInventoryLobbyGetGoodsCountFail, "AccountInventoryLobby_GetGoodsCountFailCmd",
    ACCOUNT_INVENTORY_LOBBY_GET_GOODS_COUNT_FAIL_CMD
}
reason_packet! {
    /// Site: `HandleAccountInventoryLobby_ListGoodsFail` (read).
    AccountInventoryLobbyListGoodsFail, "AccountInventoryLobby_ListGoodsFailCmd",
    ACCOUNT_INVENTORY_LOBBY_LIST_GOODS_FAIL_CMD
}
reason_packet! {
    /// Site: `HandleAccountInventoryLobby_TakeGoodsFail` (read).
    AccountInventoryLobbyTakeGoodsFail, "AccountInventoryLobby_TakeGoodsFailCmd",
    ACCOUNT_INVENTORY_LOBBY_TAKE_GOODS_FAIL_CMD
}
reason_packet! {
    /// Site: `HandleAccountInventoryLobby_RetrieveLobbyServiceItemListFail` (read).
    AccountInventoryLobbyRetrieveLobbyServiceItemListFail, "AccountInventoryLobby_RetrieveLobbyServiceItemListFailCmd",
    ACCOUNT_INVENTORY_LOBBY_RETRIEVE_LOBBY_SERVICE_ITEM_LIST_FAIL_CMD
}
reason_packet! {
    /// Site: `HandleAccountInventoryLobby_RetrieveSingleWarehouseItemFail` (read).
    AccountInventoryLobbyRetrieveSingleWarehouseItemFail, "AccountInventoryLobby_RetrieveSingleWarehouseItemFailCmd",
    ACCOUNT_INVENTORY_LOBBY_RETRIEVE_SINGLE_WAREHOUSE_ITEM_FAIL_CMD
}
reason_packet! {
    /// Site: `HandleAccountInventoryLobby_TryWarehouseItemConsumptionFail` (read).
    AccountInventoryLobbyTryWarehouseItemConsumptionFail, "AccountInventoryLobby_TryWarehouseItemConsumptionFailCmd",
    ACCOUNT_INVENTORY_LOBBY_TRY_WAREHOUSE_ITEM_CONSUMPTION_FAIL_CMD
}
reason_packet! {
    /// Site: `HandleAccountInventoryLobby_FinishWarehouseItemConsumptionFail` (read).
    AccountInventoryLobbyFinishWarehouseItemConsumptionFail, "AccountInventoryLobby_FinishWarehouseItemConsumptionFailCmd",
    ACCOUNT_INVENTORY_LOBBY_FINISH_WAREHOUSE_ITEM_CONSUMPTION_FAIL_CMD
}
reason_packet! {
    /// Site: `HandleAccountInventoryLobby_ConsumeWarehouseItemFail` (read).
    AccountInventoryLobbyConsumeWarehouseItemFail, "AccountInventoryLobby_ConsumeWarehouseItemFailCmd",
    ACCOUNT_INVENTORY_LOBBY_CONSUME_WAREHOUSE_ITEM_FAIL_CMD
}
reason_packet! {
    /// Site: `HandleAccountInventoryLobby_RetrieveCharacterGoodsCountFail` (read).
    AccountInventoryLobbyRetrieveCharacterGoodsCountFail, "AccountInventoryLobby_RetrieveCharacterGoodsCountFailCmd",
    ACCOUNT_INVENTORY_LOBBY_RETRIEVE_CHARACTER_GOODS_COUNT_FAIL_CMD
}

#[cfg(test)]
mod tests {
    use contract::wire::{Command, Decode, Reader};

    use super::*;
    use crate::testing::{check, check_fragment, check_record, w};

    const TID: u64 = 0x1817_1615_1413_1211;
    const ACC: [u8; 16] = [
        0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
    ];

    /// Joins little-endian parts into one byte vector.
    fn cat(parts: &[&[u8]]) -> Vec<u8> {
        parts.concat()
    }

    #[test]
    fn ids_and_limits() {
        assert_eq!(command_name(0x24), Some("AccountInventoryLobby_LoginNotifyCmd"));
        assert_eq!(command_name(0x25), None);
        assert_eq!(command_name(0), None);
        assert_eq!(
            AccountInventoryLobbyMainPacketCommand::ACCOUNTINVENTORYLOBBY_CMD_MIN.0,
            1
        );
        assert_eq!(
            AccountInventoryLobbyMainPacketCommand::ACCOUNTINVENTORYLOBBY_CMD_MAX.0,
            0x25
        );
        assert_eq!(
            AccountInventoryLobbyFailReason(0x14).name(),
            Some("ACCOUNTINVENTORYLOBBY_RETRIEVESINGLEWAREHOUSEITEMFAIL_NO_SUCH_ITEM")
        );
    }

    #[test]
    fn hello_and_notify_bytes() {
        check(
            command_name,
            &AccountInventoryLobbyHelloReq {
                packet_version: 9,
                version: 0x0102,
                wid: 0x0304,
            },
            &[9, 0, 2, 1, 4, 3],
        );
        check(
            command_name,
            &AccountInventoryLobbyHelloFail { reason: 0x0B0A },
            &[0x0A, 0x0B],
        );
        check(
            command_name,
            &AccountInventoryLobbyLoginNotify { account: ACC },
            &ACC,
        );
        check(
            command_name,
            &AccountInventoryLobbyLogoutNotify { account: ACC },
            &ACC,
        );
    }

    #[test]
    fn request_bytes() {
        let t = TID.to_le_bytes();
        let q = 0x4847_4645_4443_4241_u64.to_le_bytes();
        let q2 = 0x5857_5655_5453_5251_u64.to_le_bytes();
        check(
            command_name,
            &AccountInventoryLobbyGetGoodsCountReq {
                tid: TID,
                account: ACC,
            },
            &cat(&[&t, &ACC]),
        );
        check(
            command_name,
            &AccountInventoryLobbyListGoodsReq {
                tid: TID,
                account: ACC,
                language_code: 0x61,
            },
            &cat(&[&t, &ACC, &[0x61]]),
        );
        check(
            command_name,
            &AccountInventoryLobbyTakeGoodsReq {
                tid: TID,
                account: ACC,
                goods_id: 0x4847_4645_4443_4241,
            },
            &cat(&[&t, &ACC, &q]),
        );
        check(
            command_name,
            &AccountInventoryLobbyRetrieveLobbyServiceItemListReq {
                tid: TID,
                account: ACC,
                search_type: 0x62,
                search_key: 0x4847_4645_4443_4241,
            },
            &cat(&[&t, &ACC, &[0x62], &q]),
        );
        check(
            command_name,
            &AccountInventoryLobbyRetrieveSingleWarehouseItemReq {
                tid: TID,
                item_instance_id: 0x4847_4645_4443_4241,
                account: ACC,
                owner_pc_id: 0x5857_5655_5453_5251,
            },
            &cat(&[&t, &q, &ACC, &q2]),
        );
        check(
            command_name,
            &AccountInventoryLobbyTryWarehouseItemConsumptionReq {
                tid: TID,
                label_id: 0x4847_4645_4443_4241,
                item_instance_id: 0x5857_5655_5453_5251,
                account: ACC,
            },
            &cat(&[&t, &q, &q2, &ACC]),
        );
        check(
            command_name,
            &AccountInventoryLobbyFinishWarehouseItemConsumptionReq {
                tid: TID,
                label_id: 0x4847_4645_4443_4241,
                item_instance_id: 0x5857_5655_5453_5251,
                account: ACC,
                result: AccountInventoryLobbyFailReason(0x0201),
            },
            &cat(&[&t, &q, &q2, &ACC, &[1, 2]]),
        );
        check(
            command_name,
            &AccountInventoryLobbyConsumeWarehouseItemReq {
                tid: TID,
                label_id: 0x4847_4645_4443_4241,
                item_instance_id: 0x5857_5655_5453_5251,
                account: ACC,
            },
            &cat(&[&t, &q, &q2, &ACC]),
        );
        check(
            command_name,
            &AccountInventoryLobbyRetrieveCharacterGoodsCountReq {
                tid: TID,
                account: ACC,
                character_id: 0x4847_4645_4443_4241,
            },
            &cat(&[&t, &ACC, &q]),
        );
    }

    #[test]
    fn plain_ack_bytes() {
        let t = TID.to_le_bytes();
        let q = 0x4847_4645_4443_4241_u64.to_le_bytes();
        let q2 = 0x5857_5655_5453_5251_u64.to_le_bytes();
        let q3 = 0x6867_6665_6463_6261_u64.to_le_bytes();
        check(
            command_name,
            &AccountInventoryLobbyGetGoodsCountOk {
                tid: TID,
                count: 0x3433_3231,
            },
            &cat(&[&t, &[0x31, 0x32, 0x33, 0x34]]),
        );
        check(
            command_name,
            &AccountInventoryLobbyRetrieveSingleWarehouseItemOk {
                tid: TID,
                owner_pc_id: 0x4847_4645_4443_4241,
                instance_id: 0x5857_5655_5453_5251,
                label_id: 0x6867_6665_6463_6261,
                data_id: 0x7473_7271,
                state: 0x75,
            },
            &cat(&[&t, &q, &q2, &q3, &[0x71, 0x72, 0x73, 0x74, 0x75]]),
        );
        check(
            command_name,
            &AccountInventoryLobbyRetrieveCharacterGoodsCountOk {
                tid: TID,
                goods_count: 0x3433_3231,
                taked_goods_count: 0x4443_4241,
            },
            &cat(&[&t, &[0x31, 0x32, 0x33, 0x34, 0x41, 0x42, 0x43, 0x44]]),
        );
        check(
            command_name,
            &AccountInventoryLobbyTryWarehouseItemConsumptionOk { tid: TID },
            &t,
        );
        check(
            command_name,
            &AccountInventoryLobbyFinishWarehouseItemConsumptionOk { tid: TID },
            &t,
        );
        check(
            command_name,
            &AccountInventoryLobbyConsumeWarehouseItemOk { tid: TID },
            &t,
        );
    }

    #[test]
    fn reason_ack_bytes() {
        let body = cat(&[&TID.to_le_bytes(), &[0x13, 0x00]]);
        let reason = AccountInventoryLobbyFailReason::ACCOUNTINVENTORYLOBBY_TAKEGOODSFAIL_NO_SUCH_GOODS;
        check(
            command_name,
            &AccountInventoryLobbyGetGoodsCountFail { tid: TID, reason },
            &body,
        );
        check(
            command_name,
            &AccountInventoryLobbyListGoodsFail { tid: TID, reason },
            &body,
        );
        check(
            command_name,
            &AccountInventoryLobbyTakeGoodsFail { tid: TID, reason },
            &body,
        );
        check(
            command_name,
            &AccountInventoryLobbyRetrieveLobbyServiceItemListFail { tid: TID, reason },
            &body,
        );
        check(
            command_name,
            &AccountInventoryLobbyRetrieveSingleWarehouseItemFail { tid: TID, reason },
            &body,
        );
        check(
            command_name,
            &AccountInventoryLobbyTryWarehouseItemConsumptionFail { tid: TID, reason },
            &body,
        );
        check(
            command_name,
            &AccountInventoryLobbyFinishWarehouseItemConsumptionFail { tid: TID, reason },
            &body,
        );
        check(
            command_name,
            &AccountInventoryLobbyConsumeWarehouseItemFail { tid: TID, reason },
            &body,
        );
        check(
            command_name,
            &AccountInventoryLobbyRetrieveCharacterGoodsCountFail { tid: TID, reason },
            &body,
        );
    }

    #[test]
    fn record_bytes() {
        check_record(
            &AccountInventoryLobbyGoods {
                goods_id: 0x1817_1615_1413_1211,
                goods_number: 0x1C1B_1A19,
                is_refundable: 0x21,
                use_refund_expiration_date: 0x29,
                refund_expiration_date: 0x3837_3635_3433_3231,
                delivery_date: 0x403F_3E3D_3C3B_3A39,
                sender_desc: w(b"I\0"),
                sender_message: w(b"J\0"),
                goods_icon_id: 0x5453_5251,
                goods_name: w(b"L\0"),
                goods_desc: w(b"M\0"),
            },
            &cat(&[
                &0x1817_1615_1413_1211_u64.to_le_bytes(),
                &[0x19, 0x1A, 0x1B, 0x1C, 0x21, 0x29],
                &0x3837_3635_3433_3231_u64.to_le_bytes(),
                &0x403F_3E3D_3C3B_3A39_u64.to_le_bytes(),
                &[1, 0, b'I', 0, 1, 0, b'J', 0],
                &[0x51, 0x52, 0x53, 0x54],
                &[1, 0, b'L', 0, 1, 0, b'M', 0],
            ]),
        );
        check_record(
            &AccountInventoryLobbyBlob { data: &[0xB1, 0xB2] },
            &[2, 0, 0xB1, 0xB2],
        );
        check_record(
            &AccountInventoryLobbyGoodsItem {
                item_number: 0x1413_1211,
                item_amount: 0x2423_2221,
                item_data_id: 0x3433_3231,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x21, 0x22, 0x23, 0x24, 0x31, 0x32, 0x33, 0x34,
            ],
        );
        check_record(
            &AccountInventoryLobbyServiceItem {
                owner_pc_id: 1,
                instance_id: 2,
                label_id: 3,
                data_id: 0x0403_0201,
                state: 5,
            },
            &cat(&[
                &1_u64.to_le_bytes(),
                &2_u64.to_le_bytes(),
                &3_u64.to_le_bytes(),
                &[1, 2, 3, 4, 5],
            ]),
        );
        check_record(
            &AccountInventoryLobbyChangedItem {
                instance_id: 1,
                label_id: 2,
                data_id: 3,
            },
            &cat(&[&1_u64.to_le_bytes(), &2_u64.to_le_bytes(), &3_u32.to_le_bytes()]),
        );
        check_record(
            &AccountInventoryLobbyGoodsInventoryChangedTail {
                item_remain: 1,
                goods_label_id_min: 2,
                goods_item_ins_id_min: 3,
            },
            &cat(&[&[1], &2_u64.to_le_bytes(), &3_u64.to_le_bytes()]),
        );
    }

    /// A one-frame fragment: `[cmd][marker = payload size][payload]`.
    fn frame(cmd: u16, payload: &[u8]) -> Vec<u8> {
        let size = i32::try_from(payload.len()).unwrap();
        cat(&[&cmd.to_le_bytes(), &size.to_le_bytes(), payload])
    }

    #[test]
    fn list_goods_ok_fragment() {
        let cmd = AccountInventoryLobbyListGoodsOk::CMD;
        let payload = cat(&[
            &TID.to_le_bytes(),
            &[1, 0],
            &1_u64.to_le_bytes(),
            &[2, 0, 0, 0, 0, 1],
            &3_u64.to_le_bytes(),
            &4_u64.to_le_bytes(),
            &[0, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0],
            &[1, 0, 0xB1, 0, 0],
            &[1, 0],
            &[6, 0, 0, 0, 7, 0, 0, 0, 8, 0, 0, 0],
            &[0, 0, 1, 0, 0xB2],
        ]);
        check_fragment(
            command_name,
            cmd,
            AccountInventoryLobbyListGoodsOk::NAME,
            "hiqCqiQQqqssissbbCiiibb;;",
            |fp| {
                fp.compose(&AccountInventoryLobbyListGoodsOk { tid: TID })
                    .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&AccountInventoryLobbyGoods {
                    goods_id: 1,
                    goods_number: 2,
                    is_refundable: 0,
                    use_refund_expiration_date: 1,
                    refund_expiration_date: 3,
                    delivery_date: 4,
                    sender_desc: w(b""),
                    sender_message: w(b""),
                    goods_icon_id: 5,
                    goods_name: w(b""),
                    goods_desc: w(b""),
                })
                .unwrap();
                fp.compose(&AccountInventoryLobbyBlob { data: &[0xB1] }).unwrap();
                fp.compose(&AccountInventoryLobbyBlob { data: &[] }).unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&AccountInventoryLobbyGoodsItem {
                    item_number: 6,
                    item_amount: 7,
                    item_data_id: 8,
                })
                .unwrap();
                fp.compose(&AccountInventoryLobbyBlob { data: &[] }).unwrap();
                fp.compose(&AccountInventoryLobbyBlob { data: &[0xB2] }).unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &frame(cmd, &payload),
        );
        let mut r = Reader::new(&payload);
        assert_eq!(AccountInventoryLobbyListGoodsOk::decode(&mut r).unwrap().tid, TID);
        assert_eq!(crate::fragment::repeat_count(&mut r).unwrap(), 1);
        assert_eq!(
            AccountInventoryLobbyGoods::decode(&mut r).unwrap().goods_icon_id,
            5
        );
    }

    #[test]
    fn item_list_fragments() {
        let item = AccountInventoryLobbyServiceItem {
            owner_pc_id: 1,
            instance_id: 2,
            label_id: 3,
            data_id: 4,
            state: 5,
        };
        let item_bytes = cat(&[
            &1_u64.to_le_bytes(),
            &2_u64.to_le_bytes(),
            &3_u64.to_le_bytes(),
            &[4, 0, 0, 0, 5],
        ]);
        let cmd = AccountInventoryLobbyTakeGoodsOk::CMD;
        check_fragment(
            command_name,
            cmd,
            AccountInventoryLobbyTakeGoodsOk::NAME,
            "hiqCqqqiQ;",
            |fp| {
                fp.compose(&AccountInventoryLobbyTakeGoodsOk { tid: TID })
                    .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&item).unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &frame(cmd, &cat(&[&TID.to_le_bytes(), &[1, 0], &item_bytes])),
        );
        let cmd = AccountInventoryLobbyRetrieveLobbyServiceItemListOk::CMD;
        check_fragment(
            command_name,
            cmd,
            AccountInventoryLobbyRetrieveLobbyServiceItemListOk::NAME,
            "hiqiCqqqiQ;",
            |fp| {
                fp.compose(&AccountInventoryLobbyRetrieveLobbyServiceItemListOk {
                    tid: TID,
                    search_count: 7,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&item).unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &frame(cmd, &cat(&[&TID.to_le_bytes(), &[7, 0, 0, 0, 1, 0], &item_bytes])),
        );
        let cmd = AccountInventoryLobbyGoodsInventoryChangedNotify::CMD;
        check_fragment(
            command_name,
            cmd,
            AccountInventoryLobbyGoodsInventoryChangedNotify::NAME,
            "hioQCqqi;Qqq",
            |fp| {
                fp.compose(&AccountInventoryLobbyGoodsInventoryChangedNotify {
                    game_account_id: ACC,
                    changed_action_type: 2,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&AccountInventoryLobbyChangedItem {
                    instance_id: 1,
                    label_id: 2,
                    data_id: 3,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
                fp.compose(&AccountInventoryLobbyGoodsInventoryChangedTail {
                    item_remain: 1,
                    goods_label_id_min: 2,
                    goods_item_ins_id_min: 3,
                })
                .unwrap();
            },
            &frame(
                cmd,
                &cat(&[
                    &ACC,
                    &[2, 1, 0],
                    &1_u64.to_le_bytes(),
                    &2_u64.to_le_bytes(),
                    &3_u32.to_le_bytes(),
                    &[1],
                    &2_u64.to_le_bytes(),
                    &3_u64.to_le_bytes(),
                ]),
            ),
        );
    }
}
