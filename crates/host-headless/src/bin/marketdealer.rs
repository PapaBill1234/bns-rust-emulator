//! The MarketDealerDaemon exe. PDB: `MarketDealerDaemon`.
//!
//! | Socket | Id | Crypt |
//! | --- | --- | --- |
//! | `agent-listen-port` | `AGENT_PORT_ID` | trusted ❓ |
//! | `manager-listen-port` | `MANAGER_PORT_ID` | trusted ❓ |
//!
//! ❓ The lift does not have the `Network::OpenPort` calls of MarketDealerDaemon. The two ports are
//! daemon ports, so they use the trusted format, as the ports of PostOfficeDaemon do.
#![forbid(unsafe_code)]

use std::process::ExitCode;
use std::sync::Arc;

use contract::PacketCrypt;
use contract::service::JobRunner;
use core_marketdealer::manager_packet_handler::ECONOMY_COMMON_PACKET_VERSION;
use core_marketdealer::{
    AGENT_PORT_ID, Config, DbCall, DbError, InMemoryMarketDb, Job, MANAGER_PORT_ID, MarketDealerConfig,
    MarketDealerDaemon, Msg, StoreJobRunner,
};
use crypto::packet_buffer_handler::TrustedPacketCrypt;
use host_headless::config::marketdealer::MarketDealerSection;
use host_headless::exe::MarketDealer;
use host_headless::{Error, ExeConfig, LaunchPlan, Launcher, StackError, StackLauncher};
use net::CryptFactory;

type Core = MarketDealerDaemon;

// LIFT: no C++ source. Stand-in for the SQL store (`MarketDB` on `SQLTransaction`): the host has no
// SQL client yet. The start load gives empty tables, so the daemon starts. Each other call gives
// the C++ failure of a call that did not run (`false`, `dbRetValue` 0).
struct NoSqlJobRunner(StoreJobRunner<InMemoryMarketDb>);

impl JobRunner<Core> for NoSqlJobRunner {
    fn run(&mut self, job: Job) -> Option<Msg> {
        let store = self.0.store_mut();
        store.calls.clear();
        store.fail_next = match job {
            Job::Db(DbCall::Load) => None,
            Job::Db(_) => Some(DbError::Failed),
        };
        self.0.run(job)
    }
}

fn make_config(file: &ExeConfig<MarketDealerSection>) -> Result<Config, Error> {
    let d = &file.daemon;
    Ok(Config {
        market_dealer: MarketDealerConfig {
            root_path: d.root_path.to_string_lossy().into_owned(),
            log_path: d.log_path.to_string_lossy().into_owned(),
            data_path: d.data_path.to_string_lossy().into_owned(),
            cert_file: d.cert_file.clone(),
            worker_thread_count: d.worker_thread_count,
            max_agent_session_count: d.max_agent_session_count,
            dump_type: d.dump_type,
            timeout_check_interval: d.timeout_check_interval,
            delivery_check_interval: d.delivery_check_interval,
            agent_listen_port: d.agent_listen_port,
            manager_listen_port: d.manager_listen_port,
            service_world_id: d.service_world_id,
            rule_reset_time: d.rule_reset_time,
            concurrent_sale_count: d.concurrent_sale_count,
            accumulated_sale_count: d.accumulated_sale_count,
            concurrent_bid_count: d.concurrent_bid_count,
            bid_price_unit_ratio: d.bid_price_unit_ratio,
            search_page_size: d.search_page_size,
        },
        // ❓ The agent hello handler is not in the lift. 0 refuses each agent that gives a version.
        marketdealer_packet_version: 0,
        economy_common_packet_version: ECONOMY_COMMON_PACKET_VERSION,
    })
}

struct MarketDealerLauncher;

impl Launcher<Core> for MarketDealerLauncher {
    type Error = StackError;

    fn launch(self, plan: LaunchPlan<Core>) -> Result<(), StackError> {
        let trusted: CryptFactory = Arc::new(|| Box::new(TrustedPacketCrypt) as Box<dyn PacketCrypt>);
        tracing::warn!(
            "[marketdealerd], no SQL store: the start load gives no rows and each other database call fails"
        );
        StackLauncher::<Core, _>::new(|_| NoSqlJobRunner(StoreJobRunner::new(InMemoryMarketDb::default())))
            .listener_crypt(AGENT_PORT_ID, Arc::clone(&trusted))
            .listener_crypt(MANAGER_PORT_ID, trusted)
            .launch(plan)
    }
}

fn main() -> ExitCode {
    host_headless::run::<MarketDealer, Core, _>(make_config, MarketDealerLauncher)
}
