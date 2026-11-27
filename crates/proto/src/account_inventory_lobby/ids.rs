//! Command ids and fail reasons of `account_inventory_lobby`.
//!
//! LIFT: written by hand. The lift has no packet header for this peer. Source: bns-lift
//! `include/pdb/LobbyDaemon/types.h` (`AccountInventoryLobbyMainPacketCommand`, `AccountInventoryLobbyFailReason`).

command_ids! {
    /// PDB: `AccountInventoryLobbyMainPacketCommand`. A command id on the wire.
    pub struct AccountInventoryLobbyMainPacketCommand;
    commands {
        ACCOUNT_INVENTORY_LOBBY_HELLO_REQ_CMD = 0x1, "AccountInventoryLobby_HelloReqCmd";
        ACCOUNT_INVENTORY_LOBBY_HELLO_OK_CMD = 0x2, "AccountInventoryLobby_HelloOkCmd";
        ACCOUNT_INVENTORY_LOBBY_HELLO_FAIL_CMD = 0x3, "AccountInventoryLobby_HelloFailCmd";
        ACCOUNT_INVENTORY_LOBBY_GET_GOODS_COUNT_REQ_CMD = 0x4, "AccountInventoryLobby_GetGoodsCountReqCmd";
        ACCOUNT_INVENTORY_LOBBY_GET_GOODS_COUNT_OK_CMD = 0x5, "AccountInventoryLobby_GetGoodsCountOkCmd";
        ACCOUNT_INVENTORY_LOBBY_GET_GOODS_COUNT_FAIL_CMD = 0x6, "AccountInventoryLobby_GetGoodsCountFailCmd";
        ACCOUNT_INVENTORY_LOBBY_LIST_GOODS_REQ_CMD = 0x7, "AccountInventoryLobby_ListGoodsReqCmd";
        ACCOUNT_INVENTORY_LOBBY_LIST_GOODS_OK_CMD = 0x8, "AccountInventoryLobby_ListGoodsOkCmd";
        ACCOUNT_INVENTORY_LOBBY_LIST_GOODS_FAIL_CMD = 0x9, "AccountInventoryLobby_ListGoodsFailCmd";
        ACCOUNT_INVENTORY_LOBBY_TAKE_GOODS_REQ_CMD = 0xA, "AccountInventoryLobby_TakeGoodsReqCmd";
        ACCOUNT_INVENTORY_LOBBY_TAKE_GOODS_OK_CMD = 0xB, "AccountInventoryLobby_TakeGoodsOkCmd";
        ACCOUNT_INVENTORY_LOBBY_TAKE_GOODS_FAIL_CMD = 0xC, "AccountInventoryLobby_TakeGoodsFailCmd";
        ACCOUNT_INVENTORY_LOBBY_RETRIEVE_LOBBY_SERVICE_ITEM_LIST_REQ_CMD = 0xD, "AccountInventoryLobby_RetrieveLobbyServiceItemListReqCmd";
        ACCOUNT_INVENTORY_LOBBY_RETRIEVE_LOBBY_SERVICE_ITEM_LIST_OK_CMD = 0xE, "AccountInventoryLobby_RetrieveLobbyServiceItemListOkCmd";
        ACCOUNT_INVENTORY_LOBBY_RETRIEVE_LOBBY_SERVICE_ITEM_LIST_FAIL_CMD = 0xF, "AccountInventoryLobby_RetrieveLobbyServiceItemListFailCmd";
        ACCOUNT_INVENTORY_LOBBY_RETRIEVE_SINGLE_WAREHOUSE_ITEM_REQ_CMD = 0x10, "AccountInventoryLobby_RetrieveSingleWarehouseItemReqCmd";
        ACCOUNT_INVENTORY_LOBBY_RETRIEVE_SINGLE_WAREHOUSE_ITEM_OK_CMD = 0x11, "AccountInventoryLobby_RetrieveSingleWarehouseItemOkCmd";
        ACCOUNT_INVENTORY_LOBBY_RETRIEVE_SINGLE_WAREHOUSE_ITEM_FAIL_CMD = 0x12, "AccountInventoryLobby_RetrieveSingleWarehouseItemFailCmd";
        ACCOUNT_INVENTORY_LOBBY_TRY_WAREHOUSE_ITEM_CONSUMPTION_REQ_CMD = 0x13, "AccountInventoryLobby_TryWarehouseItemConsumptionReqCmd";
        ACCOUNT_INVENTORY_LOBBY_TRY_WAREHOUSE_ITEM_CONSUMPTION_OK_CMD = 0x14, "AccountInventoryLobby_TryWarehouseItemConsumptionOkCmd";
        ACCOUNT_INVENTORY_LOBBY_TRY_WAREHOUSE_ITEM_CONSUMPTION_FAIL_CMD = 0x15, "AccountInventoryLobby_TryWarehouseItemConsumptionFailCmd";
        ACCOUNT_INVENTORY_LOBBY_FINISH_WAREHOUSE_ITEM_CONSUMPTION_REQ_CMD = 0x16, "AccountInventoryLobby_FinishWarehouseItemConsumptionReqCmd";
        ACCOUNT_INVENTORY_LOBBY_FINISH_WAREHOUSE_ITEM_CONSUMPTION_OK_CMD = 0x17, "AccountInventoryLobby_FinishWarehouseItemConsumptionOkCmd";
        ACCOUNT_INVENTORY_LOBBY_FINISH_WAREHOUSE_ITEM_CONSUMPTION_FAIL_CMD = 0x18, "AccountInventoryLobby_FinishWarehouseItemConsumptionFailCmd";
        ACCOUNT_INVENTORY_LOBBY_CANCEL_WAREHOUSE_ITEM_CONSUMPTION_REQ_CMD = 0x19, "AccountInventoryLobby_CancelWarehouseItemConsumptionReqCmd";
        ACCOUNT_INVENTORY_LOBBY_CANCEL_WAREHOUSE_ITEM_CONSUMPTION_OK_CMD = 0x1A, "AccountInventoryLobby_CancelWarehouseItemConsumptionOkCmd";
        ACCOUNT_INVENTORY_LOBBY_CANCEL_WAREHOUSE_ITEM_CONSUMPTION_FAIL_CMD = 0x1B, "AccountInventoryLobby_CancelWarehouseItemConsumptionFailCmd";
        ACCOUNT_INVENTORY_LOBBY_CONSUME_WAREHOUSE_ITEM_REQ_CMD = 0x1C, "AccountInventoryLobby_ConsumeWarehouseItemReqCmd";
        ACCOUNT_INVENTORY_LOBBY_CONSUME_WAREHOUSE_ITEM_OK_CMD = 0x1D, "AccountInventoryLobby_ConsumeWarehouseItemOkCmd";
        ACCOUNT_INVENTORY_LOBBY_CONSUME_WAREHOUSE_ITEM_FAIL_CMD = 0x1E, "AccountInventoryLobby_ConsumeWarehouseItemFailCmd";
        ACCOUNT_INVENTORY_LOBBY_RETRIEVE_CHARACTER_GOODS_COUNT_REQ_CMD = 0x1F, "AccountInventoryLobby_RetrieveCharacterGoodsCountReqCmd";
        ACCOUNT_INVENTORY_LOBBY_RETRIEVE_CHARACTER_GOODS_COUNT_OK_CMD = 0x20, "AccountInventoryLobby_RetrieveCharacterGoodsCountOkCmd";
        ACCOUNT_INVENTORY_LOBBY_RETRIEVE_CHARACTER_GOODS_COUNT_FAIL_CMD = 0x21, "AccountInventoryLobby_RetrieveCharacterGoodsCountFailCmd";
        ACCOUNT_INVENTORY_LOBBY_GOODS_INVENTORY_CHANGED_NOTIFY_CMD = 0x22, "AccountInventoryLobby_GoodsInventoryChangedNotifyCmd";
        ACCOUNT_INVENTORY_LOBBY_LOGOUT_NOTIFY_CMD = 0x23, "AccountInventoryLobby_LogoutNotifyCmd";
        ACCOUNT_INVENTORY_LOBBY_LOGIN_NOTIFY_CMD = 0x24, "AccountInventoryLobby_LoginNotifyCmd";
    }
    limits {
        ACCOUNTINVENTORYLOBBY_CMD_MIN = 0x1, "ACCOUNTINVENTORYLOBBY_CMD_MIN";
        ACCOUNTINVENTORYLOBBY_CMD_MAX = 0x25, "ACCOUNTINVENTORYLOBBY_CMD_MAX";
    }
}

fail_reasons! {
    /// PDB: `AccountInventoryLobbyFailReason`. A fail reason on the wire (format `E`).
    pub struct AccountInventoryLobbyFailReason;
    reasons {
        ACCOUNTINVENTORYLOBBY_NO_ERROR = 0x0;
        ACCOUNTINVENTORYLOBBY_UNKNOWN_ERROR = 0x1;
        ACCOUNTINVENTORYLOBBY_SYSTEM_ERROR = 0x2;
        ACCOUNTINVENTORYLOBBY_TIMEOUT = 0x3;
        ACCOUNTINVENTORYLOBBY_NP_ERROR = 0x4;
        ACCOUNTINVENTORYLOBBY_NP_NOT_AVAILABLE = 0x5;
        ACCOUNTINVENTORYLOBBY_DB_ERROR = 0x6;
        ACCOUNTINVENTORYLOBBY_INVALID_PARAMETER = 0x7;
        ACCOUNTINVENTORYLOBBY_ALREADY_REQUEST = 0x8;
        ACCOUNTINVENTORYLOBBY_SERVICE_NOT_AVAILABLE = 0x9;
        ACCOUNTINVENTORYLOBBY_HELLOFAIL_INVALID_PACKET_VERSION = 0xA;
        ACCOUNTINVENTORYLOBBY_HELLOFAIL_NOT_CONFIGURED = 0xB;
        ACCOUNTINVENTORYLOBBY_HELLOFAIL_IP_ADDRESS_MISMATCH = 0xC;
        ACCOUNTINVENTORYLOBBY_HELLOFAIL_PORT_MISMATCH = 0xD;
        ACCOUNTINVENTORYLOBBY_HELLOFAIL_DUPLICATED_WORLD = 0xE;
        ACCOUNTINVENTORYLOBBY_TAKEGOODSFAIL_CANNOT_FIND_GOODS = 0xF;
        ACCOUNTINVENTORYLOBBY_TAKEGOODSFAIL_CANNOT_FIND_GOODS_DEF = 0x10;
        ACCOUNTINVENTORYLOBBY_TAKEGOODSFAIL_ALREADY_REFUND = 0x11;
        ACCOUNTINVENTORYLOBBY_TAKEGOODSFAIL_ALREADY_TAKE = 0x12;
        ACCOUNTINVENTORYLOBBY_TAKEGOODSFAIL_NO_SUCH_GOODS = 0x13;
        ACCOUNTINVENTORYLOBBY_RETRIEVESINGLEWAREHOUSEITEMFAIL_NO_SUCH_ITEM = 0x14;
        ACCOUNTINVENTORYLOBBY_GLOBAL_MAX = 0x15;
    }
    aliases {
    }
}
