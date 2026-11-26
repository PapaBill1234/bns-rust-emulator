//! The bid jobs of the agent port (`JobContext.cpp`).
//!
//! This file is a frame: it has no job yet. See `docs/style/core-marketdealer.md`
//! ("How to add a job") for the pattern.

use contract::SessionId;

use crate::error::{DbResult, HandlerError};
use crate::market_db::MarketDb;
use crate::market_dealer_daemon::{Handled, MarketDealerDaemon, MdCx};

/// The DB calls of the bid jobs. Each variant holds the decoded job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BidDbCall {}

/// The out values of the bid DB calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BidDbOut {}

/// The part of `MarketDB` that the bid jobs use.
pub trait BidDb {}

/// The bid part of [`crate::store::InMemoryMarketDb`].
#[derive(Clone, Debug, Default)]
pub struct BidMem {}

impl BidDb for crate::store::InMemoryMarketDb {}

/// The entry of the agent dispatch. `None`: the command is not a bid command.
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
pub(crate) fn run<T: MarketDb>(_store: &mut T, call: &BidDbCall) -> DbResult<BidDbOut> {
    match *call {}
}

/// Applies the result of one DB call on the home shard.
pub(crate) fn done(
    _svc: &mut MarketDealerDaemon,
    _cx: &mut MdCx<'_>,
    call: BidDbCall,
    _result: DbResult<BidDbOut>,
) {
    match call {}
}
