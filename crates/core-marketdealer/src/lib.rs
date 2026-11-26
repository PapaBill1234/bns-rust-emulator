//! The MarketDealerDaemon core: the market (auction and instant sale) of a
//! service world. Market agents and market managers connect to it.
//!
//! Source: bns-lift `src/Server/Economy/MarketDealerDaemon` (2019 build
//! with PDB). The core is sans-IO: see [`contract::Service`].
//!
//! | C++ file | Module |
//! | --- | --- |
//! | `MarketDealerDaemon.h` | [`market_dealer_daemon`] |
//! | `MarketDealerDefine.h`, `Packet/MarketManagerPacketCommand.h` | [`market_dealer_define`] |
//! | `AgentChannel.cpp` | [`agent_channel`] |
//! | `ManagerChannel.cpp` | [`manager_channel`] |
//! | `ManagerPacketHandler.cpp`, `MarketManagerServerSideHandlerList.cpp` | [`manager_packet_handler`] |
//! | `ManagementJobContext.cpp` | [`management_job_context`] |
//! | `JobContext.cpp` | [`job_context`], [`sale_jobs`], [`bid_jobs`], [`purchase_jobs`], [`retrieve_jobs`] |
//! | `MarketDB.cpp` | [`market_db`], [`store`] |
//! | `SaleContext.cpp`, `SaleTimeContext.cpp`, `BidContext.cpp`, `PurchaseContext.cpp` | [`sale_context`], [`dealings`] |
//! | `DeliveryContext.cpp` | [`delivery_context`] |
//! | `TimeoutTimer.cpp`, `TimeoutEvent.cpp`, `DeliveryTimer.cpp` | `timeout_timer` |
//! | `Postman.cpp` | `postman` |
//! | `Packet/FragmentPacket.cpp` | `proto::fragment` |
//! | The packets of the agent port (`MarketDealer_*Cmd`) | `proto::market_dealer` |
//! | The packets of the manager port (`MarketManager_*Cmd`) | `proto::market_manager` |
//! | `Shared/ThreadFreePacketPump.cpp` | `economy::tfpp_pump_packet` |
//!
//! The style notes of this crate are in `STYLE.md` (the root of the repo).
#![forbid(unsafe_code)]

pub mod agent_channel;
pub mod bid_jobs;
pub mod dealings;
pub mod delivery_context;
pub mod error;
pub mod job_context;
pub mod management_job_context;
pub mod manager_channel;
pub mod manager_packet_handler;
pub mod market_db;
pub mod market_dealer_daemon;
pub mod market_dealer_define;
mod postman;
pub mod purchase_jobs;
pub mod retrieve_jobs;
pub mod sale_context;
pub mod sale_jobs;
pub mod store;
mod timeout_timer;

pub use error::{DbError, DbResult, HandlerError};
pub use market_db::{DbCall, DbDone, DbOut, MarketDb, StoreJobRunner};
pub use market_dealer_daemon::{
    AGENT_PORT_ID, Config, DELIVERY_TIMER, HOME_SHARD, Job, MANAGER_PORT_ID, MarketDealerConfig,
    MarketDealerDaemon, Msg, TIMEOUT_TIMER,
};
pub use store::InMemoryMarketDb;

#[cfg(test)]
mod tests;
