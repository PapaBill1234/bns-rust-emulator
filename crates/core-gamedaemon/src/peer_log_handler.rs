//! Peer channel handlers that only read the packet, log and return (C++ `accountinventorychannel`,
//! `achievementchannel`, `arenagamechannel`, `cachedaemonchannel`, `chattingserverchannel`,
//! `duelbotdaemonchannel`, `lobbydaemonchannel`, `marketdealeragentchannel`, `rankingchannel` and the
//! smart coupon handler).
//!
//! Each handler takes the body after the command id. A short body gives 0 for the fields that are
//! missing. PARITY: the C++ `Decompose` leaves those locals not set. `AlertSender::Write` maps to the
//! same `tracing` line (rules.tsv: AlertSender is replaced by tracing).

use contract::wire::Reader;

use crate::game_daemon::{GameDaemon, ReplyCacheHelloEvent};

/// PDB: `HandleAccountInventoryGame_BoardGachaCancelDrawByItemFail` (GameDaemon 0x30b30).
///
/// C++ format `"hqqE"`.
pub fn handle_account_inventory_game_board_gacha_cancel_draw_by_item_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let game_tid = r.i64().unwrap_or(0);
    let _pcdbid = r.i64().unwrap_or(0);
    let error_reason = r.i16().unwrap_or(0);
    tracing::debug!(
        "[game-accountI] #BoardGachaCancelDrawByItemFail, tid:{:#x}, errorCode:{}",
        game_tid,
        error_reason
    );
    true
}

/// PDB: `HandleAccountInventoryGame_BoardGachaCancelDrawByItemOk` (GameDaemon 0x30ac0).
///
/// C++ format `"hqq"`.
pub fn handle_account_inventory_game_board_gacha_cancel_draw_by_item_ok(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let game_tid = r.i64().unwrap_or(0);
    let pcdbid = r.i64().unwrap_or(0);
    tracing::debug!(
        "[game-accountI] #BoardGachaCancelDrawByItemOk, tid:{:#x}, pcdbid:{:#x}",
        game_tid,
        pcdbid
    );
    true
}

/// PDB: `HandleAccountInventoryGame_BoardGachaRetrieveSeasonScheduleFail` (GameDaemon 0x2db50).
///
/// C++ format `"hE"`.
pub fn handle_account_inventory_game_board_gacha_retrieve_season_schedule_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let error_reason = r.i16().unwrap_or(0);
    tracing::debug!(
        "[game-accountI] HandleAccountInventoryGame_BoardGachaRetrieveSeasonScheduleFail, errorCode:{}",
        error_reason
    );
    true
}

/// PDB: `HandleAccountInventoryGame_RefundInstantPaymentFail` (GameDaemon 0x2dae0).
///
/// C++ format `"hqE"`.
pub fn handle_account_inventory_game_refund_instant_payment_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let game_tid = r.i64().unwrap_or(0);
    let error_reason = r.i16().unwrap_or(0);
    tracing::debug!(
        "[game-accountI] HandleAccountInventoryGame_RefundInstantPaymentFail, tid:{:#x}, errorCode:{}",
        game_tid,
        error_reason
    );
    true
}

/// PDB: `HandleAccountInventoryGame_RefundInstantPaymentOk` (GameDaemon 0x2da60).
///
/// C++ format `"hqqq"`.
pub fn handle_account_inventory_game_refund_instant_payment_ok(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let game_tid = r.i64().unwrap_or(0);
    let purchase_id = r.i64().unwrap_or(0);
    let refund_reception_id = r.i64().unwrap_or(0);
    tracing::debug!(
        "[game-accountI] HandleAccountInventoryGame_RefundInstantPaymentOk, tid:{:#x}, purchaseId:{}, refundReceptionId:{}",
        game_tid,
        purchase_id,
        refund_reception_id
    );
    true
}

/// PDB: `HandleAchievementGameGameHelloFail` (GameDaemon 0x33520).
///
/// C++ format `"hh"`.
pub fn handle_achievement_game_game_hello_fail(session_id: u64, body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let reason = r.i16().unwrap_or(0);
    tracing::error!(
        "[achievement-channel], hello failed, session-id:{:#x}, reason:{}",
        session_id,
        reason
    );
    true
}

/// PDB: `HandleArenaGameArenaHelloFail` (GameDaemon 0x37030).
///
/// C++ format `"hh"`.
/// It gives `false`, so the C++ dispatcher closes the session.
pub fn handle_arena_game_arena_hello_fail(session_id: u64, body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let reason = r.i16().unwrap_or(0);
    tracing::error!(
        "[arena-game], hello failed, session-id:{:#x}, reason:{}",
        session_id,
        reason
    );
    false
}

/// PDB: `HandleArenaLobbyArenaHelloFail` (GameDaemon 0x3d850).
///
/// C++ format `"hh"`.
/// It gives `false`, so the C++ dispatcher closes the session.
pub fn handle_arena_lobby_arena_hello_fail(session_id: u64, body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let reason = r.i16().unwrap_or(0);
    tracing::error!(
        "[arena-lobby], hello arena failed, session-id:{:#x}, reason:{}",
        session_id,
        reason
    );
    false
}

/// PDB: `HandleCacheGame_BindRaidDungeonFail` (GameDaemon 0x304520).
pub fn handle_cache_game_bind_raid_dungeon_fail() -> bool {
    tracing::error!("[cache-channel], HandleCacheGame_BindRaidDungeonFail");
    true
}

/// PDB: `HandleCacheGame_UpdateRaidDungeonFail` (GameDaemon 0x3046b0).
pub fn handle_cache_game_update_raid_dungeon_fail() -> bool {
    tracing::error!("[cache-channel], HandleCacheGame_UpdateRaidDungeonFail");
    true
}

/// PDB: `HandleCacheGame_DeliverSystemPostFail` (GameDaemon 0x2e4080).
///
/// C++ format `"hqE"`.
pub fn handle_cache_game_deliver_system_post_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let tid = r.i64().unwrap_or(0);
    let fail_reason = r.i16().unwrap_or(0);
    tracing::debug!(
        "[cachedchannel], HandleCacheGame_DeliverSystemPostFail, tid:{:#x}, failReason:{}",
        tid,
        fail_reason
    );
    true
}

/// PDB: `HandleCacheGame_DeliverSystemPostOk` (GameDaemon 0x2e4010).
///
/// C++ format `"hqq"`.
pub fn handle_cache_game_deliver_system_post_ok(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let tid = r.i64().unwrap_or(0);
    let receipt_id = r.i64().unwrap_or(0);
    tracing::debug!(
        "[cachedchannel], HandleCacheGame_DeliverSystemPostOk, tid:{:#x}, receiptId:{:#x}",
        tid,
        receipt_id
    );
    true
}

/// PDB: `HandleCacheGame_HelloFail` (GameDaemon 0x2e1380).
pub fn handle_cache_game_hello_fail() -> bool {
    tracing::error!("[cachedchannel] Cached didn't authorize this gamed");
    true
}

/// PDB: `HandleCacheGame_InitializeSeasonContentsChallengePartyScheduleFail` (GameDaemon 0x2e15b0).
pub fn handle_cache_game_initialize_season_contents_challenge_party_schedule_fail() -> bool {
    tracing::error!(
        "[challenge-party], HandleCacheGame_InitializeSeasonContentsChallengePartyScheduleFail; recv ok."
    );
    true
}

/// PDB: `HandleCacheGame_InitializeSeasonContentsScheduleFail` (GameDaemon 0x2e14a0).
pub fn handle_cache_game_initialize_season_contents_schedule_fail() -> bool {
    tracing::error!("[cachedchannel], CacheGame_InitializeSeasonContentsScheduleFail; recv ok,");
    true
}

/// PDB: `HandleCacheGame_LoadGuildCombatRecordFail` (GameDaemon 0x2e1a80).
///
/// C++ format `"hh"`.
/// It gives `false`, so the C++ dispatcher closes the session.
pub fn handle_cache_game_load_guild_combat_record_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let reason = r.i16().unwrap_or(0);
    tracing::error!(
        "== CRASH == [cachedchannel], CacheGame_LoadGuildCombatRecordFail; recv ok, recv reason:{}",
        reason
    );
    false
}

/// PDB: `HandleCacheGame_LoadMileageDepositRetryListFail` (GameDaemon 0x3041c0).
pub fn handle_cache_game_load_mileage_deposit_retry_list_fail() -> bool {
    tracing::debug!("[cache-channel], LoadMileageDepositRetryListFail, recv ok, ");
    true
}

/// PDB: `HandleCacheGame_LoadRaidDungeonListFail` (GameDaemon 0x3042c0).
pub fn handle_cache_game_load_raid_dungeon_list_fail() -> bool {
    tracing::error!("== CRASH == [cache-channel], HandleCacheGame_LoadRaidDungeonListFail");
    true
}

/// PDB: `HandleCacheGame_PurePropertyTransactionOk` (GameDaemon 0x314b00).
///
/// C++ format `"hqq"`.
pub fn handle_cache_game_pure_property_transaction_ok(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let tid = r.i64().unwrap_or(0);
    let pc_db_id = r.i64().unwrap_or(0);
    tracing::debug!(
        "[cachedchannel], PurePropertyTransactionOk; tid:{:#X}, pcDbId:{:#X}",
        tid,
        pc_db_id
    );
    true
}

/// PDB: `HandleCacheGame_RetrieveFactionStatisticsFail` (GameDaemon 0x2e1b00).
///
/// C++ format `"hh"`.
pub fn handle_cache_game_retrieve_faction_statistics_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let fail_reason = r.i16().unwrap_or(0);
    tracing::error!(
        "[cachedchannel], CacheGame_RetrieveFactionStatisticsFail, reason:{}",
        fail_reason
    );
    true
}

/// PDB: `HandleChattingGame_A2G_PROTOCOL_VERSIONNotify` (GameDaemon 0x77250).
///
/// C++ format `"hi"`.
pub fn handle_chatting_game_a2g_protocol_version_notify(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let protocol_version = r.i32().unwrap_or(0);
    tracing::debug!(
        "[chatting-channel], HandleChattingGame_A2G_PROTOCOL_VERSIONNotify, protocolVersion :{}",
        protocol_version
    );
    true
}

/// PDB: `HandleDuelBotGameGameHelloFail` (GameDaemon 0xa7f70).
///
/// C++ format `"hh"`.
pub fn handle_duel_bot_game_game_hello_fail(session_id: u64, body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let reason = r.i16().unwrap_or(0);
    tracing::error!(
        "[duelbot-channel], hello failed, session-id:{:#x}, reason:{}",
        session_id,
        reason
    );
    true
}

/// PDB: `HandleLobbyGame_CloseSessionNotify` (GameDaemon 0x140250).
///
/// C++ format `"hq"`.
pub fn handle_lobby_game_close_session_notify(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let cli_key = r.i64().unwrap_or(0);
    tracing::debug!("[lobbydchannel] CloseSessionNotify, cliKey:{:x}", cli_key);
    true
}

/// PDB: `HandleLobbyGame_UpdateAccountContentQuotaFail` (GameDaemon 0x14b120).
///
/// C++ format `"hqqE"`.
pub fn handle_lobby_game_update_account_content_quota_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let game_tid = r.i64().unwrap_or(0);
    let pcdbid = r.i64().unwrap_or(0);
    let reason = r.i16().unwrap_or(0);
    tracing::error!(
        "[lobbyd channel], HandleLobbyGame_UpdateAccountContentQuotaFail, tid:{:#x}, pcDbId:{:#x}, reason:{}",
        game_tid,
        pcdbid,
        reason
    );
    true
}

/// PDB: `HandleLobbyGame_UpdateAccountExpFail` (GameDaemon 0x14b060).
///
/// C++ format `"hqqE"`.
pub fn handle_lobby_game_update_account_exp_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let game_tid = r.i64().unwrap_or(0);
    let pcdbid = r.i64().unwrap_or(0);
    let reason = r.i16().unwrap_or(0);
    tracing::error!(
        "[lobbyd channel], HandleLobbyGame_UpdateAccountExpFail, tid:{:#x}, pcDbId:{:#x}, reason:{}",
        game_tid,
        pcdbid,
        reason
    );
    true
}

/// PDB: `HandleLobbyGame_UpdateAccountRecycleTimeFail` (GameDaemon 0x14b1a0).
///
/// C++ format `"hqqE"`.
pub fn handle_lobby_game_update_account_recycle_time_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let game_tid = r.i64().unwrap_or(0);
    let pcdbid = r.i64().unwrap_or(0);
    let reason = r.i16().unwrap_or(0);
    tracing::error!(
        "[lobbyd channel], HandleLobbyGame_UpdateAccountRecycleTimeFail, tid:{:#x}, pcDbId:{:#x}, reason:{}",
        game_tid,
        pcdbid,
        reason
    );
    true
}

/// PDB: `HandleMarketServiceCancelBidReservationFail` (GameDaemon 0x15c3d0).
///
/// C++ format `"hqE"`.
pub fn handle_market_service_cancel_bid_reservation_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let tid = r.i64().unwrap_or(0);
    let reason = r.i16().unwrap_or(0);
    tracing::error!(
        "[game-marketD], HandleMarketServiceCancelBidReservationFail; tid:{:#x}, reason:{}",
        tid,
        reason
    );
    true
}

/// PDB: `HandleMarketServiceCancelBidReservationOk` (GameDaemon 0x15c440).
///
/// C++ format `"hq"`.
pub fn handle_market_service_cancel_bid_reservation_ok(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let tid = r.i64().unwrap_or(0);
    tracing::debug!(
        "[game-marketD], HandleMarketServiceCancelBidReservationOk; tid:{:#x}",
        tid
    );
    true
}

/// PDB: `HandleMarketServiceCancelPurchaseReservationFail` (GameDaemon 0x15b8f0).
///
/// C++ format `"hqE"`.
pub fn handle_market_service_cancel_purchase_reservation_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let tid = r.i64().unwrap_or(0);
    let reason = r.i16().unwrap_or(0);
    tracing::error!(
        "[game-marketD], MarketService_CancelPurchaseReservationFail; tid:{:#x}, reason:{}",
        tid,
        reason
    );
    true
}

/// PDB: `HandleMarketServiceCancelPurchaseReservationOk` (GameDaemon 0x15b960).
///
/// C++ format `"hq"`.
pub fn handle_market_service_cancel_purchase_reservation_ok(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let tid = r.i64().unwrap_or(0);
    tracing::debug!(
        "[game-marketD], MarketService_CancelPurchaseReservationOk; tid:{:#x}",
        tid
    );
    true
}

/// PDB: `HandleMarketServiceCancelSaleReservationFail` (GameDaemon 0x15d010).
///
/// C++ format `"hqE"`.
pub fn handle_market_service_cancel_sale_reservation_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let tid = r.i64().unwrap_or(0);
    let reason = r.i16().unwrap_or(0);
    tracing::debug!(
        "[game-marketD], HandleMarketServiceCancelSaleReservationFail; pc:{:#x}, reason:{}",
        pc_id_of(tid),
        reason
    );
    true
}

/// PDB: `HandleMarketServiceCancelSaleReservationOk` (GameDaemon 0x15d090).
///
/// C++ format `"hq"`.
pub fn handle_market_service_cancel_sale_reservation_ok(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let tid = r.i64().unwrap_or(0);
    tracing::debug!(
        "[game-marketD], HandleMarketServiceCancelSaleReservationOk; pc:{:#x}",
        pc_id_of(tid)
    );
    true
}

/// PDB: `HandleMarketServiceHelloFail` (GameDaemon 0x15eb10).
pub fn handle_market_service_hello_fail() -> bool {
    tracing::debug!("[game-marketD], HandleMarketServiceHelloFail");
    true
}

/// PDB: `HandleMarketServiceHelloOk` (GameDaemon 0x15eb40).
pub fn handle_market_service_hello_ok() -> bool {
    tracing::debug!("[game-marketD], HandleMarketServiceHelloOk");
    true
}

/// PDB: `HandleSmartCoupon_GameEventByAccountFail` (GameDaemon 0x1c0220).
///
/// C++ format `"hqE"`.
pub fn handle_smart_coupon_game_event_by_account_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let game_tid = r.i64().unwrap_or(0);
    let error_reason = r.i16().unwrap_or(0);
    tracing::error!(
        "[game-smart] GameEventByAccountFail, tid:{}, errorCode:{}",
        game_tid,
        error_reason
    );
    true
}

/// PDB: `HandleSmartCoupon_GameEventByAccountOk` (GameDaemon 0x1c01b0).
///
/// C++ format `"hqq"`.
pub fn handle_smart_coupon_game_event_by_account_ok(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let game_tid = r.i64().unwrap_or(0);
    let accept_log_id = r.i64().unwrap_or(0);
    tracing::debug!(
        "[game-smart] GameEventByAccountOk, tid:{}, acceptLogId:{}",
        game_tid,
        accept_log_id
    );
    true
}

/// PDB: `HandleSmartCoupon_GameEventByCharacterFail` (GameDaemon 0x1c0140).
///
/// C++ format `"hqE"`.
pub fn handle_smart_coupon_game_event_by_character_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let game_tid = r.i64().unwrap_or(0);
    let error_reason = r.i16().unwrap_or(0);
    tracing::error!(
        "[game-smart] GameEventByCharacterFail, tid:{}, errorCode:{}",
        game_tid,
        error_reason
    );
    true
}

/// PDB: `HandleSmartCoupon_GameEventByCharacterOk` (GameDaemon 0x1c00d0).
///
/// C++ format `"hqq"`.
pub fn handle_smart_coupon_game_event_by_character_ok(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let game_tid = r.i64().unwrap_or(0);
    let accept_log_id = r.i64().unwrap_or(0);
    tracing::debug!(
        "[game-smart] GameEventByCharacterOk, tid:{}, acceptLogId:{}",
        game_tid,
        accept_log_id
    );
    true
}

/// PDB: `HandleAccountInventoryGame_BoardGachaFinishDrawByItemRecoveryFail` (GameDaemon 0x30a40).
///
/// C++ format `"hqE"`.
pub fn handle_account_inventory_game_board_gacha_finish_draw_by_item_recovery_fail(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let game_tid = r.i64().unwrap_or(0);
    // BUG: the format "hqE" has no field for pcdbid. Decompose writes errorReason into pcdbid, and
    // the log shows a stack value as the error code. PARITY: the Rust log shows 0 as the error code.
    let pcdbid = r.i16().unwrap_or(0);
    let error_reason = 0;
    tracing::debug!(
        "[game-accountI] #BoardGachaFinishDrawByItemRecoveryFail, tid:{:#x}, pcdbid:{:#x}, errorCode:{}",
        game_tid,
        pcdbid,
        error_reason
    );
    true
}

/// PDB: `HandleCacheGame_InitializeMentoringFail` (GameDaemon 0x311c10).
///
/// LIFT: the C++ inlines `GameDaemon::SetEventReplyCacheHello` (0x180e10) and ignores the result.
pub fn handle_cache_game_initialize_mentoring_fail(
    daemon: &GameDaemon,
    event: Option<&mut dyn ReplyCacheHelloEvent>,
) -> bool {
    tracing::error!("[cachedchannel], CacheGame_InitializeMentoringFail; recv ok,");
    daemon.set_event_reply_cache_hello(event);
    true
}

/// PDB: `HandleLobbyGame_UpdateAccountContentQuotaOk` (GameDaemon 0x14b0e0).
///
/// C++ format `"hqq"`. The C++ reads the fields and does nothing with them.
pub fn handle_lobby_game_update_account_content_quota_ok(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let _game_tid = r.i64().unwrap_or(0);
    let _pcdbid = r.i64().unwrap_or(0);
    true
}

/// PDB: `HandleRankingGame_HelloFail` (GameDaemon 0x1af940).
///
/// C++ format `"hh"`. LIFT: the C++ inlines `GameDaemon::SetEventReplyCacheHello` (0x180e10) and
/// ignores the result.
pub fn handle_ranking_game_hello_fail(
    daemon: &GameDaemon,
    event: Option<&mut dyn ReplyCacheHelloEvent>,
    session_id: u64,
    body: &[u8],
) -> bool {
    let reason = Reader::new(body).i16().unwrap_or(0);
    tracing::error!(
        "[ranking-channel], hello failed, session-id:{:#x}, reason:{}",
        session_id,
        reason
    );
    daemon.set_event_reply_cache_hello(event);
    true
}

/// The market pc id form: the low 32 bits of the db id plus `0x1000000000000`.
fn pc_id_of(db_id: i64) -> u64 {
    // LIFT: inlined pc id form in HandleMarketServiceCancelSale* (0x15d010, 0x15d090). No PDB name.
    // PARITY: C++ `static_cast<unsigned int>(tid)` keeps the low 32 bits.
    (db_id.cast_unsigned() & 0xFFFF_FFFF) + 0x1_0000_0000_0000
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A body that is long enough for each format.
    const BODY: [u8; 32] = [1; 32];

    struct Event(u32);

    impl ReplyCacheHelloEvent for Event {
        fn set_event(&mut self) -> bool {
            self.0 += 1;
            true
        }
    }

    #[test]
    fn log_handlers_give_true() {
        let results = [
            handle_account_inventory_game_board_gacha_cancel_draw_by_item_fail(&BODY),
            handle_account_inventory_game_board_gacha_cancel_draw_by_item_ok(&BODY),
            handle_account_inventory_game_board_gacha_retrieve_season_schedule_fail(&BODY),
            handle_account_inventory_game_refund_instant_payment_fail(&BODY),
            handle_account_inventory_game_refund_instant_payment_ok(&BODY),
            handle_achievement_game_game_hello_fail(0x55, &BODY),
            handle_cache_game_bind_raid_dungeon_fail(),
            handle_cache_game_update_raid_dungeon_fail(),
            handle_cache_game_deliver_system_post_fail(&BODY),
            handle_cache_game_deliver_system_post_ok(&BODY),
            handle_cache_game_hello_fail(),
            handle_cache_game_initialize_season_contents_challenge_party_schedule_fail(),
            handle_cache_game_initialize_season_contents_schedule_fail(),
            handle_cache_game_load_mileage_deposit_retry_list_fail(),
            handle_cache_game_load_raid_dungeon_list_fail(),
            handle_cache_game_pure_property_transaction_ok(&BODY),
            handle_cache_game_retrieve_faction_statistics_fail(&BODY),
            handle_chatting_game_a2g_protocol_version_notify(&BODY),
            handle_duel_bot_game_game_hello_fail(0x55, &BODY),
            handle_lobby_game_close_session_notify(&BODY),
            handle_lobby_game_update_account_content_quota_fail(&BODY),
            handle_lobby_game_update_account_exp_fail(&BODY),
            handle_lobby_game_update_account_recycle_time_fail(&BODY),
            handle_market_service_cancel_bid_reservation_fail(&BODY),
            handle_market_service_cancel_bid_reservation_ok(&BODY),
            handle_market_service_cancel_purchase_reservation_fail(&BODY),
            handle_market_service_cancel_purchase_reservation_ok(&BODY),
            handle_market_service_cancel_sale_reservation_fail(&BODY),
            handle_market_service_cancel_sale_reservation_ok(&BODY),
            handle_market_service_hello_fail(),
            handle_market_service_hello_ok(),
            handle_smart_coupon_game_event_by_account_fail(&BODY),
            handle_smart_coupon_game_event_by_account_ok(&BODY),
            handle_smart_coupon_game_event_by_character_fail(&BODY),
            handle_smart_coupon_game_event_by_character_ok(&BODY),
            handle_account_inventory_game_board_gacha_finish_draw_by_item_recovery_fail(&BODY),
            handle_lobby_game_update_account_content_quota_ok(&BODY),
        ];
        assert!(results.iter().all(|ok| *ok));
    }

    #[test]
    fn failed_hello_and_guild_combat_record_give_false() {
        assert!(!handle_arena_game_arena_hello_fail(0x55, &BODY));
        assert!(!handle_arena_lobby_arena_hello_fail(0x55, &BODY));
        assert!(!handle_cache_game_load_guild_combat_record_fail(&BODY));
    }

    #[test]
    fn short_body_gives_zero_fields() {
        assert!(handle_cache_game_deliver_system_post_ok(&[]));
        assert!(!handle_arena_game_arena_hello_fail(1, &[1]));
    }

    #[test]
    fn mentoring_fail_and_ranking_hello_fail_set_the_event() {
        let daemon = GameDaemon::default();
        let mut event = Event(0);
        assert!(handle_cache_game_initialize_mentoring_fail(
            &daemon,
            Some(&mut event)
        ));
        assert!(handle_ranking_game_hello_fail(
            &daemon,
            Some(&mut event),
            1,
            &BODY
        ));
        assert_eq!(event.0, 2);
    }

    #[test]
    fn mentoring_fail_and_ranking_hello_fail_without_event() {
        let daemon = GameDaemon::default();
        assert!(handle_cache_game_initialize_mentoring_fail(&daemon, None));
        assert!(handle_ranking_game_hello_fail(&daemon, None, 1, &BODY));
    }

    #[test]
    fn sale_reservation_pc_id_keeps_low_32_bits() {
        assert_eq!(pc_id_of(0x7777_0000_0012), 0x1_0000_0000_0012);
        assert_eq!(pc_id_of(-1), 0x1_0000_FFFF_FFFF);
    }
}
