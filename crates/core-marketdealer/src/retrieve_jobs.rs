//! The retrieve jobs of the agent port (`JobContext.cpp`).
//!
//! This file is a frame: it has no job yet. See `docs/style/core-marketdealer.md`
//! ("How to add a job") for the pattern.

use contract::SessionId;

use crate::error::{DbResult, HandlerError};
use crate::market_db::MarketDb;
use crate::market_dealer_daemon::{Handled, MarketDealerDaemon, MdCx};

/// The DB calls of the retrieve jobs. Each variant holds the decoded job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RetrieveDbCall {}

/// The out values of the retrieve DB calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RetrieveDbOut {}

/// The part of `MarketDB` that the retrieve jobs use.
pub trait RetrieveDb {}

/// The retrieve part of [`crate::store::InMemoryMarketDb`].
#[derive(Clone, Debug, Default)]
pub struct RetrieveMem {}

impl RetrieveDb for crate::store::InMemoryMarketDb {}

/// The entry of the agent dispatch. `None`: the command is not a retrieve command.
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
pub(crate) fn run<T: MarketDb>(_store: &mut T, call: &RetrieveDbCall) -> DbResult<RetrieveDbOut> {
    match *call {}
}

/// Applies the result of one DB call on the home shard.
pub(crate) fn done(
    _svc: &mut MarketDealerDaemon,
    _cx: &mut MdCx<'_>,
    call: RetrieveDbCall,
    _result: DbResult<RetrieveDbOut>,
) {
    match call {}
}
