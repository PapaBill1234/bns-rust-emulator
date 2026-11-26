//! The purchase jobs of the agent port (`JobContext.cpp`).
//!
//! This file is a frame: it has no job yet. See `docs/style/core-marketdealer.md`
//! ("How to add a job") for the pattern.

use contract::SessionId;

use crate::error::{DbResult, HandlerError};
use crate::market_db::MarketDb;
use crate::market_dealer_daemon::{Handled, MarketDealerDaemon, MdCx};

/// The DB calls of the purchase jobs. Each variant holds the decoded job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PurchaseDbCall {}

/// The out values of the purchase DB calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PurchaseDbOut {}

/// The part of `MarketDB` that the purchase jobs use.
pub trait PurchaseDb {}

/// The purchase part of [`crate::store::InMemoryMarketDb`].
#[derive(Clone, Debug, Default)]
pub struct PurchaseMem {}

impl PurchaseDb for crate::store::InMemoryMarketDb {}

/// The entry of the agent dispatch. `None`: the command is not a purchase command.
pub(crate) fn handle(
    _svc: &mut MarketDealerDaemon,
    _cx: &mut MdCx<'_>,
    _session: SessionId,
    _cmd: u16,
    _body: &[u8],
) -> Option<Result<Handled, HandlerError>> {
    None
}

/// Runs one DB call. The job runner calls this function on a job thread.
pub(crate) fn run<T: MarketDb>(_store: &mut T, call: &PurchaseDbCall) -> DbResult<PurchaseDbOut> {
    match *call {}
}

/// Applies the result of one DB call on the home shard.
pub(crate) fn done(
    _svc: &mut MarketDealerDaemon,
    _cx: &mut MdCx<'_>,
    call: PurchaseDbCall,
    _result: DbResult<PurchaseDbOut>,
) {
    match call {}
}
