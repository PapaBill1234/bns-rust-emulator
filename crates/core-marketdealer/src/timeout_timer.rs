//! PDB: `TimeoutTimer` (TimeoutTimer.obj), `DeliveryTimer`
//! (DeliveryTimer.obj), `InstantSaleTimeoutEvent` and `AuctionTimeoutEvent`
//! (TimeoutEvent.obj).

use contract::TimerToken;

use crate::dealings::{DeliveryRelation, Participant};
use crate::delivery_context::{DeliveryContext, DeliveryInfo, JobStatus};
use crate::error::DbResult;
use crate::market_db::{DbCall, DbOut};
use crate::market_dealer_daemon::{DELIVERY_TIMER, Job, MarketDealerDaemon, MdCx, TIMEOUT_TIMER};
use crate::market_dealer_define::{EconomyMarketDeliveryReason as DeliveryReason, EconomySaleType};
use crate::sale_context::{SaleContext, SaleStatus};

/// LIFT: no PDB name. Seconds of the config to timer milliseconds
/// (`1000 * interval`). A value below 1 gives 1 second.
fn interval_ms(seconds: i32) -> u64 {
    1000 * u64::try_from(seconds).unwrap_or(0).max(1)
}

impl MarketDealerDaemon {
    /// PDB: the `Timer::Register` calls of the two timers (home shard only).
    pub(crate) fn start_timers(&mut self, cx: &mut MdCx<'_>) {
        cx.set_timer_in(TIMEOUT_TIMER, interval_ms(self.config.timeout_check_interval));
        cx.set_timer_in(DELIVERY_TIMER, interval_ms(self.config.delivery_check_interval));
    }

    /// PDB: `TimeoutTimer::HandleEvent` (0x319d0) and
    /// `DeliveryTimer::HandleEvent` (0x82e0).
    pub(crate) fn on_timer(&mut self, cx: &mut MdCx<'_>, token: TimerToken) {
        // PDB: the timers do no work and do not start again in the stop states.
        if self.stopping {
            return;
        }
        if token == TIMEOUT_TIMER {
            self.check_sale_expiration(cx);
            cx.set_timer_in(TIMEOUT_TIMER, interval_ms(self.config.timeout_check_interval));
        } else if token == DELIVERY_TIMER {
            self.check_delivery(cx);
            cx.set_timer_in(DELIVERY_TIMER, interval_ms(self.config.delivery_check_interval));
        }
    }

    /// PDB: `TimeoutTimer::checkSaleExpiration` (0x31b10).
    fn check_sale_expiration(&mut self, cx: &mut MdCx<'_>) {
        let now = Self::time64(cx);
        let expired: Vec<i64> = self
            .sale_time_context_manager
            .expired(now)
            .map(|key| key.sale_id)
            .collect();
        for sale_id in expired {
            let Some(context) = self.sale_context_manager.get_context(sale_id) else {
                tracing::error!(sale_id, "[md], checkSaleExpiration; no sale context");
                continue;
            };
            // The C++ event waits on the context lock. The next timer run
            // does the work when the context is free.
            if context.busy {
                continue;
            }
            self.post_timeout_event(cx, sale_id, context.sale_type());
        }
    }

    /// PDB: `TimeoutTimer::postTimeoutEvent` (0x31e20).
    ///
    /// BUG(fixed): 0x31e20: the C++ does not check the event alloc and
    /// posts a null event. Fix: the event is a direct call. Client sees: same.
    fn post_timeout_event(&mut self, cx: &mut MdCx<'_>, sale_id: i64, sale_type: EconomySaleType) {
        if sale_id <= 0 {
            tracing::error!(sale_id, "[md], postTimeoutEvent; invalid sale id");
            return;
        }
        match sale_type {
            EconomySaleType::ECONOMY_SALETYPE_INSTANT_SALE => self.instant_sale_process_timeout(cx, sale_id),
            EconomySaleType::ECONOMY_SALETYPE_AUCTION => self.auction_process_timeout(cx, sale_id),
            other => tracing::error!(
                sale_id,
                sale_type = other.0,
                "[md], postTimeoutEvent; invalid sale type"
            ),
        }
    }

    /// PDB: `InstantSaleTimeoutEvent::processTimeout` (0x2fac0), the part
    /// before `MarketDB::ExpireSale`.
    fn instant_sale_process_timeout(&mut self, cx: &mut MdCx<'_>, sale_id: i64) {
        let Some(context) = self.sale_context_manager.get_context_mut(sale_id) else {
            return;
        };
        if context.sale_info.sale_status != SaleStatus::SALESTATUS_SELLING {
            return;
        }
        context.busy = true;
        cx.job(Job::Db(DbCall::ExpireSale { sale_id }));
    }

    /// PDB: `InstantSaleTimeoutEvent::processTimeout` (0x2fac0), the part
    /// after `MarketDB::ExpireSale`.
    ///
    /// BUG(fixed): 0x2fac0: the C++ does not check the `DeliveryContext`
    /// alloc and locks a null context. Fix: the context is a value. Client
    /// sees: same.
    pub(crate) fn instant_sale_timeout_done(
        &mut self,
        cx: &mut MdCx<'_>,
        sale_id: i64,
        result: DbResult<DbOut>,
    ) {
        let Some(context) = self.sale_context_manager.get_context_mut(sale_id) else {
            return;
        };
        context.busy = false;
        let (delivery_id, statement) = match result {
            Ok(DbOut::ExpireSale(delivery_id, statement)) => (delivery_id, statement),
            Ok(_) => return,
            Err(error) => return error.log("InstantSaleTimeoutEvent::processTimeout"),
        };
        context.sale_info.sale_status = SaleStatus::SALESTATUS_SALE_TIMEOUT;
        let info = &context.sale_info;
        let time = info.sale_expiration_time;
        let delivery = DeliveryContext::with_item(
            DeliveryInfo {
                delivery_id,
                delivery_reason: DeliveryReason::ECONOMY_MARKET_DELIVERYREASON_SALE_TIMEOUT.0,
                sale_id,
                pawn_id: info.pawn_id,
                pawn_service_id: sale_id,
                pawn_owner: info.seller.clone(),
                recipient: info.seller.clone(),
                market_statement: statement,
                job_status: JobStatus::JOBSTATUS_DELIVERY_READY,
            },
            &context.sale_item_info,
        );
        if !self.sale_time_context_manager.remove_context(sale_id, time) {
            tracing::error!(sale_id, "[md], failed to remove sale time context");
        }
        if self.sale_context_manager.remove_context(sale_id).is_none() {
            tracing::error!(sale_id, "[md], failed to remove sale context");
        }
        self.add_and_deliver(cx, delivery);
    }

    /// PDB: the tail of the two `processTimeout` functions:
    /// `DeliveryContextManager::AddContext`, then `Postman::DeliverPost`.
    pub(crate) fn add_and_deliver(&mut self, cx: &mut MdCx<'_>, delivery: DeliveryContext) {
        let delivery_id = delivery.delivery_info.delivery_id;
        if !self.delivery_context_manager.add_context(delivery) {
            tracing::error!(delivery_id, "[md], failed to add delivery context");
            return;
        }
        if !self.deliver_post(cx, delivery_id) {
            tracing::debug!(
                delivery_id,
                "[md], DeliverPost gives false; the delivery timer does it again"
            );
        }
    }

    /// PDB: `AuctionTimeoutEvent::processTimeout` (0x30240), the part
    /// before `MarketDB::ExpireAuction`.
    fn auction_process_timeout(&mut self, cx: &mut MdCx<'_>, sale_id: i64) {
        let rule_reset_time = self.config.rule_reset_time;
        let Some(context) = self.sale_context_manager.get_context_mut(sale_id) else {
            return;
        };
        if context.sale_info.sale_status != SaleStatus::SALESTATUS_SELLING {
            return;
        }
        context.busy = true;
        let array_size = context.bid_count.saturating_add(1);
        cx.job(Job::Db(DbCall::ExpireAuction {
            sale_id,
            rule_reset_time,
            array_size,
        }));
    }

    /// PDB: `AuctionTimeoutEvent::processTimeout` (0x30240), the part after
    /// `MarketDB::ExpireAuction`.
    ///
    /// BUG(fixed): 0x30240: a list entry is null when a relation check
    /// fails or the alloc fails; the C++ then locks a null context. Fix:
    /// the core makes no delivery for a relation that fails a check. Client
    /// sees: same for good data; no crash of the daemon for bad data.
    pub(crate) fn auction_timeout_done(
        &mut self,
        cx: &mut MdCx<'_>,
        sale_id: i64,
        array_size: i32,
        result: DbResult<DbOut>,
    ) {
        let Some(context) = self.sale_context_manager.get_context_mut(sale_id) else {
            return;
        };
        context.busy = false;
        let relations = match result {
            Ok(DbOut::ExpireAuction(relations)) => relations,
            Ok(_) => return,
            Err(error) => return error.log("AuctionTimeoutEvent::processTimeout"),
        };
        context.sale_info.sale_status = SaleStatus::SALESTATUS_SOLDOUT;
        if usize::try_from(array_size).ok() != Some(relations.len()) {
            // PARITY: the C++ returns here with the status SOLDOUT and the
            // contexts in place.
            tracing::error!(
                sale_id,
                array_size,
                count = relations.len(),
                "[md], delivery count is not the same"
            );
            return;
        }
        let time = context.sale_info.sale_expiration_time;
        let deliveries: Vec<DeliveryContext> = relations
            .into_iter()
            .filter_map(|relation| auction_delivery(context, relation))
            .collect();
        if !self.sale_time_context_manager.remove_context(sale_id, time) {
            tracing::error!(sale_id, "[md], failed to remove sale time context");
        }
        if self.sale_context_manager.remove_context(sale_id).is_none() {
            tracing::error!(sale_id, "[md], failed to remove sale context");
        }
        for delivery in deliveries {
            self.add_and_deliver(cx, delivery);
        }
    }

    /// PDB: `DeliveryTimer::checkDelivery` (0x8420).
    fn check_delivery(&mut self, cx: &mut MdCx<'_>) {
        if self.agent_channel_manager.market_agent_channel().is_none() {
            return;
        }
        let ready: Vec<i64> = self
            .delivery_context_manager
            .ids()
            .filter(|&id| {
                self.delivery_context_manager
                    .get_context(id)
                    .is_some_and(|context| {
                        let status = context.delivery_info.job_status;
                        !context.busy
                            && (status == JobStatus::JOBSTATUS_DELIVERY_READY
                                || status == JobStatus::JOBSTATUS_RETRY_READY)
                    })
            })
            .collect();
        for delivery_id in ready {
            self.deliver_post(cx, delivery_id);
        }
    }
}

/// PDB: the relation switch of `AuctionTimeoutEvent::processTimeout`
/// (0x30240). `None`: the relation fails a check.
fn auction_delivery(sale: &SaleContext, relation: DeliveryRelation) -> Option<DeliveryContext> {
    let sale_info = &sale.sale_info;
    let sale_id = sale_info.sale_id;
    let seller = &sale_info.seller;
    let reject = |relation: &DeliveryRelation, what: &'static str| {
        tracing::error!(
            sale_id,
            delivery_id = relation.delivery_id,
            reason = relation.delivery_reason,
            what
        );
        None
    };
    let info = |relation: DeliveryRelation,
                pawn_id: i64,
                pawn_service_id: i64,
                owner: &Participant,
                recipient: &Participant| {
        DeliveryInfo {
            delivery_id: relation.delivery_id,
            delivery_reason: relation.delivery_reason,
            sale_id,
            pawn_id,
            pawn_service_id,
            pawn_owner: owner.clone(),
            recipient: recipient.clone(),
            market_statement: relation.market_statement,
            job_status: JobStatus::JOBSTATUS_DELIVERY_READY,
        }
    };
    match relation.reason() {
        DeliveryReason::ECONOMY_MARKET_DELIVERYREASON_SALE_TIMEOUT => {
            if relation.pawn_owner_service_id != sale_id
                || relation.pawn_owner_pc_id != seller.participant_pc_id
                || relation.recipient_pc_id != seller.participant_pc_id
            {
                return reject(&relation, "sale timeout relation is not valid");
            }
            let info = info(relation, sale_info.pawn_id, sale_id, seller, seller);
            Some(DeliveryContext::with_item(info, &sale.sale_item_info))
        }
        DeliveryReason::ECONOMY_MARKET_DELIVERYREASON_SALE_SUCCESS => {
            let Some(bid) = sale.get_bid_context(relation.pawn_owner_pc_id) else {
                return reject(&relation, "no bid context");
            };
            let dealing = &bid.dealing_info;
            if relation.pawn_owner_service_id != dealing.dealing_id
                || relation.pawn_owner_pc_id != dealing.trader.participant_pc_id
                || relation.recipient_pc_id != seller.participant_pc_id
            {
                return reject(&relation, "sale success relation is not valid");
            }
            let money = relation.money_amount;
            let info = info(
                relation,
                dealing.pawn_id,
                dealing.dealing_id,
                &dealing.trader,
                seller,
            );
            Some(DeliveryContext::with_money(info, money))
        }
        DeliveryReason::ECONOMY_MARKET_DELIVERYREASON_BID_WINNER => {
            if relation.pawn_owner_service_id != sale_id
                || relation.pawn_owner_pc_id != seller.participant_pc_id
            {
                return reject(&relation, "bid winner relation is not valid");
            }
            let Some(bid) = sale.get_bid_context(sale_info.top_bidder.participant_pc_id) else {
                return reject(&relation, "no bid context of the top bidder");
            };
            let winner = &bid.dealing_info.trader;
            if relation.recipient_pc_id != winner.participant_pc_id {
                return reject(&relation, "bid winner is not the recipient");
            }
            let info = info(relation, sale_info.pawn_id, sale_id, seller, winner);
            Some(DeliveryContext::with_item(info, &sale.sale_item_info))
        }
        DeliveryReason::ECONOMY_MARKET_DELIVERYREASON_BID_LOSER => {
            let Some(bid) = sale.get_bid_context(relation.pawn_owner_pc_id) else {
                return reject(&relation, "no bid context");
            };
            let dealing = &bid.dealing_info;
            if relation.pawn_owner_service_id != dealing.dealing_id
                || relation.pawn_owner_pc_id != dealing.trader.participant_pc_id
                || relation.recipient_pc_id != dealing.trader.participant_pc_id
                || relation.money_amount != dealing.dealing_price
            {
                return reject(&relation, "bid loser relation is not valid");
            }
            let money = relation.money_amount;
            let info = info(
                relation,
                dealing.pawn_id,
                dealing.dealing_id,
                &dealing.trader,
                &dealing.trader,
            );
            Some(DeliveryContext::with_money(info, money))
        }
        _ => reject(&relation, "invalid delivery reason"),
    }
}
