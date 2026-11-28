//! One [`Exe`] type for each server exe: its names, its `[daemon]` section and
//! its sockets (listeners and outgoing links).
//!
//! PDB: the virtual functions `Daemon::ShortName`, `Daemon::Name` and
//! `Daemon::Descriptions` of each daemon class give the names.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;

use contract::{LinkId, ListenerId, Service};
use core_cachegate::cache_gate::PUBLIC_PORT_ID;
use core_lobbydaemon::{
    ACCOUNT_INVENTORY_LINK, GAMED_LISTENER, LOBBY_GATE_LISTENER, LOBBY_INFO_GATE_LISTENER, MANAGE_LISTENER,
    NP_GAME_SERVICE_LINK, POST_OFFICE_LINK,
};
use core_lobbygate::{CLIENT_LISTENER, LOBBY_D_LINK};
use core_marketdealer::{AGENT_PORT_ID, MANAGER_PORT_ID};
use core_postoffice::post_office_daemon::{
    AGENT_LISTENER, CACHEGATE_LINK, MANAGEMENT_LISTENER, WORLD_LISTENER,
};
use core_smartcoupon::smart_coupon_daemon::{DAEMON_PORT_ID, MANAGE_PORT_ID, NP_PORT_ID};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::config::cachegate::CacheGateSection;
use crate::config::lobbydaemon::LobbyDaemonSection;
use crate::config::lobbygate::LobbyGateSection;
use crate::config::marketdealer::MarketDealerSection;
use crate::config::postoffice::PostOfficeSection;
use crate::config::smartcoupon::SmartCouponSection;
use crate::error::Error;

/// One listen port of the plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListenerPlan {
    /// The id that the core gets in `Event::Accepted`.
    pub id: ListenerId,
    /// The C++ config key of the port (for logs).
    pub key: &'static str,
    /// The port.
    pub port: u16,
    /// The session limit of this listener. 0 = no limit from the daemon config.
    pub max_sessions: u32,
}

/// One outgoing daemon link of the plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkPlan {
    /// The id that the core uses in `Action::Connect`.
    pub id: LinkId,
    /// The C++ config key of the port (for logs).
    pub key: &'static str,
    /// The peer address.
    pub addr: SocketAddr,
}

/// The fixed facts of one exe.
pub trait Exe: 'static {
    /// The name of the Rust binary and the stem of the config file (`<BIN>.toml`).
    const BIN: &'static str;
    /// PDB: `Daemon::ShortName`. The C++ log lines start with `[<short name>]`.
    const SHORT_NAME: &'static str;
    /// PDB: `Daemon::Name`.
    const NAME: &'static str;
    /// PDB: `Daemon::Descriptions`.
    const DESCRIPTIONS: &'static str;
    /// The C++ config file name (the first argument of `DaemonConfig::Load`). For the docs only.
    const CPP_CONFIG_FILE: &'static str;
    /// PDB: `Daemon::PrintDependency`. The lines that `--version` prints after the version
    /// (`BloodDaemonMain`). The default is no line.
    const PRINT_DEPENDENCY: &'static str = "";
    /// The `[daemon]` section type.
    type Daemon: DeserializeOwned + Serialize + Default + Send + Sync + 'static;
    /// The core of the exe.
    type Core: Service;

    /// The C++ `log-path` value.
    fn log_path(daemon: &Self::Daemon) -> &Path;

    /// The listen ports from the daemon config.
    fn listeners(daemon: &Self::Daemon) -> Result<Vec<ListenerPlan>, Error>;

    /// The outgoing links from the daemon config.
    fn links(daemon: &Self::Daemon) -> Result<Vec<LinkPlan>, Error>;

    /// The outgoing links from the core config. The plan has them after [`Exe::links`].
    ///
    /// The core config has the lists that a core loader reads from a second file
    /// (for example the CacheD list of CacheGate). The default is no link.
    fn core_links(_core: &CoreConfig<Self>) -> Vec<LinkPlan> {
        Vec::new()
    }
}

/// The config type of the core of the exe `E`.
pub type CoreConfig<E> = <<E as Exe>::Core as Service>::Config;

/// Changes a C++ `CFG_INT` port to `u16`. 0 and values out of range are errors.
fn port(key: &'static str, value: i32) -> Result<u16, Error> {
    match u16::try_from(value) {
        Ok(p) if p != 0 => Ok(p),
        _ => Err(Error::ConfigValue {
            key,
            value: i64::from(value),
        }),
    }
}

/// Changes a C++ session count to a limit. A negative value is an error.
fn limit(key: &'static str, value: i32) -> Result<u32, Error> {
    u32::try_from(value).map_err(|_| Error::ConfigValue {
        key,
        value: i64::from(value),
    })
}

fn listener(id: u16, key: &'static str, value: i32, max_sessions: u32) -> Result<ListenerPlan, Error> {
    Ok(ListenerPlan {
        id: ListenerId(id),
        key,
        port: port(key, value)?,
        max_sessions,
    })
}

fn link(id: u16, key: &'static str, addr: Ipv4Addr, value: i32) -> Result<LinkPlan, Error> {
    Ok(LinkPlan {
        id: LinkId(id),
        key,
        addr: SocketAddr::new(IpAddr::V4(addr), port(key, value)?),
    })
}

// The listener ids and link ids below are the C++ port ids: the first argument of
// `Network::OpenPort` and of `Channel::MakeSession`. Each core crate owns its ids as constants.
// The C++ has one id space for listeners and links, thus no listener id is equal to a link id
// in one exe. (CacheGate is the exception: see `CacheGate::links`.)

/// LobbyGate. PDB: `LobbyGate` (`src/Server/LobbyGate/LobbyGate.cpp`).
#[derive(Clone, Copy, Debug)]
pub struct LobbyGate;

impl Exe for LobbyGate {
    const BIN: &'static str = "lobbygate";
    const SHORT_NAME: &'static str = core_lobbygate::SHORT_NAME;
    const NAME: &'static str = core_lobbygate::NAME;
    const DESCRIPTIONS: &'static str = core_lobbygate::DESCRIPTIONS;
    const PRINT_DEPENDENCY: &'static str = core_lobbygate::PRINT_DEPENDENCY;
    const CPP_CONFIG_FILE: &'static str = "lobbygate.config.xml";
    type Daemon = LobbyGateSection;
    type Core = core_lobbygate::LobbyGate;

    fn log_path(daemon: &Self::Daemon) -> &Path {
        &daemon.log_path
    }

    fn listeners(d: &Self::Daemon) -> Result<Vec<ListenerPlan>, Error> {
        // PDB: `LobbyGate::initNetwork` (0x13220) has two `Network::OpenPort` calls: port 2 (the LobbyD
        // link, no listen socket) and port 1 (`_clientPort`). No call opens `internal-port`: the
        // value only goes to LobbyD in the hello (`LobbyDChannel.cpp`, `LobbyD::hello`).
        Ok(vec![listener(
            CLIENT_LISTENER.0,
            "client-port",
            d.client_port,
            limit("max-client", d.max_client_session)?,
        )?])
    }

    fn links(d: &Self::Daemon) -> Result<Vec<LinkPlan>, Error> {
        Ok(vec![link(
            LOBBY_D_LINK.0,
            "lobby-daemon-port",
            d.lobby_addr,
            d.lobby_port,
        )?])
    }
}

/// LobbyDaemon. PDB: `LobbyDaemon` (`src/Server/LobbyDaemon/LobbyDaemon.cpp`).
#[derive(Clone, Copy, Debug)]
pub struct LobbyDaemon;

impl Exe for LobbyDaemon {
    const BIN: &'static str = "lobbydaemon";
    const SHORT_NAME: &'static str = "lobbyd";
    const NAME: &'static str = "LobbyDaemon";
    const DESCRIPTIONS: &'static str = "Blade&Soul Lobby Daemon";
    const CPP_CONFIG_FILE: &'static str = "lobbyd.config.xml"; // ❓ The lift does not show the Load call.
    type Daemon = LobbyDaemonSection;
    type Core = core_lobbydaemon::LobbyDaemon;

    fn log_path(daemon: &Self::Daemon) -> &Path {
        &daemon.log_path
    }

    fn listeners(d: &Self::Daemon) -> Result<Vec<ListenerPlan>, Error> {
        let mut list = vec![
            listener(
                GAMED_LISTENER.0,
                "world-port",
                d.world_port,
                limit("max-game-world-session-count", d.max_game_world_session_count)?,
            )?,
            listener(
                LOBBY_GATE_LISTENER.0,
                "lobby-gate-port",
                d.lobby_gate_port,
                limit("max-lobby-gate-session-count", d.max_lobby_gate_session_count)?,
            )?,
            listener(
                MANAGE_LISTENER.0,
                "manage-port",
                d.manage_port,
                limit("max-management-session-count", d.max_manage_session_count)?,
            )?,
        ];
        if d.use_info_gate {
            list.push(listener(
                LOBBY_INFO_GATE_LISTENER.0,
                "info-gate-port",
                d.info_gate_port,
                limit("max-info-gate-session-count", d.max_info_gate_session_count)?,
            )?);
        }
        Ok(list)
    }

    fn links(d: &Self::Daemon) -> Result<Vec<LinkPlan>, Error> {
        let mut list = vec![
            link(NP_GAME_SERVICE_LINK.0, "np-port", d.np_addr, d.np_port)?,
            link(
                POST_OFFICE_LINK.0,
                "post-office-port",
                d.post_office_addr,
                d.post_office_port,
            )?,
        ];
        if d.use_account_inventory == Some(true) {
            list.push(link(
                ACCOUNT_INVENTORY_LINK.0,
                "account-inventory-port",
                d.account_inventory_addr,
                d.account_inventory_port,
            )?);
        }
        Ok(list)
    }
}

/// CacheGate. PDB: `CacheGate` (`src/Server/Economy/CacheGate/CacheGate.cpp`).
#[derive(Clone, Copy, Debug)]
pub struct CacheGate;

impl Exe for CacheGate {
    const BIN: &'static str = "cachegate";
    const SHORT_NAME: &'static str = core_cachegate::CacheGate::SHORT_NAME;
    const NAME: &'static str = core_cachegate::CacheGate::NAME;
    const DESCRIPTIONS: &'static str = core_cachegate::CacheGate::DESCRIPTIONS;
    const CPP_CONFIG_FILE: &'static str = "cachegate.config.xml";
    const PRINT_DEPENDENCY: &'static str = core_cachegate::CacheGate::PRINT_DEPENDENCY;
    type Daemon = CacheGateSection;
    type Core = core_cachegate::CacheGate;

    fn log_path(daemon: &Self::Daemon) -> &Path {
        &daemon.log_path
    }

    fn listeners(d: &Self::Daemon) -> Result<Vec<ListenerPlan>, Error> {
        // PDB: `Network::OpenPort(1, ..)` in `CacheGate::initNetwork` (0x4770).
        Ok(vec![listener(
            PUBLIC_PORT_ID.0,
            "public-port",
            d.public_port,
            limit("max-public-session-count", d.max_public_session_count)?,
        )?])
    }

    fn links(_: &Self::Daemon) -> Result<Vec<LinkPlan>, Error> {
        // The `[daemon]` section has no link.
        Ok(Vec::new())
    }

    /// One link for each CacheD of the list. The link id is the wid: the core asks for the
    /// connect of `LinkId(wid)`.
    ///
    /// PDB: `CacheDList::MakeSessionAll` (0x27D0), `CacheD::MakeSession(2, ..)`. The list comes
    /// from `cached-list.config.xml`. The core loader reads it into the core config.
    // LIFT: the C++ has one port id (2) for all CacheD sessions and finds the CacheD by its
    // address. The Rust runtime has one link id for each peer. Thus a link id can be equal to
    // the listener id here.
    fn core_links(core: &CoreConfig<Self>) -> Vec<LinkPlan> {
        core.cached_list
            .iter()
            .map(|cached| LinkPlan {
                id: LinkId(cached.wid),
                key: "cached",
                addr: SocketAddr::new(cached.addr.into(), cached.port),
            })
            .collect()
    }
}

/// MarketDealerDaemon. PDB: `MarketDealerDaemon` (`src/Server/Economy/MarketDealerDaemon`).
#[derive(Clone, Copy, Debug)]
pub struct MarketDealer;

impl Exe for MarketDealer {
    const BIN: &'static str = "marketdealer";
    // ❓ The lift does not have ShortName, Name and Descriptions of MarketDealerDaemon yet.
    // These follow the form of PostOfficeDaemon.
    const SHORT_NAME: &'static str = "marketdealerd";
    const NAME: &'static str = "MarketDealerDaemon";
    const DESCRIPTIONS: &'static str = "Blade&Soul MarketDealer Daemon";
    const CPP_CONFIG_FILE: &'static str = "marketdealerd.config.xml"; // ❓ As above.
    type Daemon = MarketDealerSection;
    type Core = core_marketdealer::MarketDealerDaemon;

    fn log_path(daemon: &Self::Daemon) -> &Path {
        &daemon.log_path
    }

    fn listeners(d: &Self::Daemon) -> Result<Vec<ListenerPlan>, Error> {
        Ok(vec![
            // PDB: `MarketDealerDaemon::AGENT_PORT_ID` = 1.
            listener(
                AGENT_PORT_ID.0,
                "agent-listen-port",
                d.agent_listen_port,
                limit("max-agent-session-count", d.max_agent_session_count)?,
            )?,
            // PDB: `MarketDealerDaemon::MANAGER_PORT_ID` = 2.
            listener(MANAGER_PORT_ID.0, "manager-listen-port", d.manager_listen_port, 0)?,
        ])
    }

    fn links(_: &Self::Daemon) -> Result<Vec<LinkPlan>, Error> {
        Ok(Vec::new())
    }
}

/// SmartCouponDaemon. PDB: `SmartCouponDaemon` (`src/Server/SmartCouponDaemon/SmartCouponDaemon.cpp`).
#[derive(Clone, Copy, Debug)]
pub struct SmartCoupon;

impl Exe for SmartCoupon {
    const BIN: &'static str = "smartcoupon";
    const SHORT_NAME: &'static str = core_smartcoupon::smart_coupon_daemon::SHORT_NAME;
    const NAME: &'static str = core_smartcoupon::smart_coupon_daemon::NAME;
    const DESCRIPTIONS: &'static str = core_smartcoupon::smart_coupon_daemon::DESCRIPTIONS;
    const PRINT_DEPENDENCY: &'static str = core_smartcoupon::smart_coupon_daemon::PRINT_DEPENDENCY;
    const CPP_CONFIG_FILE: &'static str = "smartcoupond.config.xml";
    type Daemon = SmartCouponSection;
    type Core = core_smartcoupon::smart_coupon_daemon::SmartCouponDaemon;

    fn log_path(daemon: &Self::Daemon) -> &Path {
        &daemon.log_path
    }

    fn listeners(d: &Self::Daemon) -> Result<Vec<ListenerPlan>, Error> {
        // PDB: `SmartCouponDaemon::initNetwork` (0x155F0): `Network::OpenPort(2, ..)` for the game
        // daemons and `Network::OpenPort(3, ..)` for the manager. The session limit of port 2 is
        // `_maxDaemonSessionCount + 1`. 0 stays 0 (no limit).
        let max_world = limit("max-world", d.max_daemon_session_count)?;
        let max_sessions = if max_world == 0 {
            0
        } else {
            max_world.saturating_add(1)
        };
        Ok(vec![
            listener(
                DAEMON_PORT_ID,
                "daemon-listen-port",
                d.daemon_listen_port,
                max_sessions,
            )?,
            listener(MANAGE_PORT_ID, "manage-listen-port", d.manage_listen_port, 0)?,
        ])
    }

    fn links(d: &Self::Daemon) -> Result<Vec<LinkPlan>, Error> {
        if d.np_enabled {
            // PDB: `Network::OpenPort(1, 0, ..)` with `RawPacketBufferHandler` (0x155F0).
            Ok(vec![link(NP_PORT_ID, "np-port", d.np_address, d.np_port)?])
        } else {
            Ok(Vec::new())
        }
    }
}

/// PostOfficeDaemon. PDB: `PostOfficeDaemon` (`src/Server/Economy/PostOfficeDaemon/PostOfficeDaemon.cpp`).
#[derive(Clone, Copy, Debug)]
pub struct PostOffice;

impl Exe for PostOffice {
    const BIN: &'static str = "postoffice";
    const SHORT_NAME: &'static str = core_postoffice::post_office_daemon::SHORT_NAME;
    const NAME: &'static str = core_postoffice::post_office_daemon::NAME;
    const DESCRIPTIONS: &'static str = core_postoffice::post_office_daemon::DESCRIPTIONS;
    const CPP_CONFIG_FILE: &'static str = core_postoffice::post_office_daemon::CONFIG_FILE;
    type Daemon = PostOfficeSection;
    type Core = core_postoffice::PostOfficeDaemon;

    fn log_path(daemon: &Self::Daemon) -> &Path {
        &daemon.log_path
    }

    fn listeners(d: &Self::Daemon) -> Result<Vec<ListenerPlan>, Error> {
        // PDB: `Network::OpenPort(2, ..)`, `(3, ..)` and `(4, ..)` in `PostOfficeDaemon.cpp`.
        // Port id 1 is the CacheGate link.
        Ok(vec![
            listener(
                AGENT_LISTENER.0,
                "agent-listen-port",
                d.agent_listen_port,
                limit("max-agent-session-count", d.max_agent_session_count)?,
            )?,
            listener(
                WORLD_LISTENER.0,
                "world-listen-port",
                d.world_listen_port,
                limit("max-world-session-count", d.max_world_session_count)?,
            )?,
            listener(MANAGEMENT_LISTENER.0, "manage-port", d.manage_port, 0)?,
        ])
    }

    fn links(d: &Self::Daemon) -> Result<Vec<LinkPlan>, Error> {
        // PDB: `PostOfficeDaemon` calls `cachegateChannel->MakeSession(1, _cachegateIpAddr, _cachegateListenPort, ..)`.
        Ok(vec![link(
            CACHEGATE_LINK.0,
            "cachegate_listen-port",
            d.cachegate_ip_addr,
            d.cachegate_listen_port,
        )?])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ports<E: Exe>() -> (Vec<u16>, Vec<SocketAddr>) {
        let d = E::Daemon::default();
        (
            E::listeners(&d).unwrap().iter().map(|l| l.port).collect(),
            E::links(&d).unwrap().iter().map(|l| l.addr).collect(),
        )
    }

    fn local(port: u16) -> SocketAddr {
        SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port)
    }

    #[test]
    fn default_ports_are_the_cpp_defaults() {
        assert_eq!(ports::<LobbyGate>(), (vec![10_900], vec![local(21_801)]));
        assert_eq!(
            ports::<LobbyDaemon>(),
            (vec![21_800, 21_801, 31_800], vec![local(6_601), local(20_500)])
        );
        assert_eq!(ports::<CacheGate>(), (vec![20_800], vec![]));
        assert_eq!(ports::<SmartCoupon>(), (vec![22_000, 32_000], vec![]));
        assert_eq!(
            ports::<PostOffice>(),
            (vec![20_500, 20_501, 30_500], vec![local(20_800)])
        );
        assert_eq!(ports::<MarketDealer>().0.len(), 2);
    }

    #[test]
    fn optional_sockets_follow_the_config() {
        let d = LobbyDaemonSection {
            use_info_gate: true,
            use_account_inventory: Some(true),
            ..Default::default()
        };
        assert_eq!(LobbyDaemon::listeners(&d).unwrap().len(), 4);
        assert_eq!(LobbyDaemon::links(&d).unwrap().len(), 3);
        let d = SmartCouponSection {
            np_enabled: true,
            ..Default::default()
        };
        assert_eq!(
            SmartCoupon::links(&d).unwrap(),
            vec![LinkPlan {
                id: LinkId(1),
                key: "np-port",
                addr: local(6_601)
            }]
        );
    }

    #[test]
    fn ids_are_the_cpp_port_ids() {
        fn ids<E: Exe>(d: &E::Daemon) -> (Vec<(&'static str, u16, u32)>, Vec<u16>) {
            (
                E::listeners(d)
                    .unwrap()
                    .iter()
                    .map(|l| (l.key, l.id.0, l.max_sessions))
                    .collect(),
                E::links(d).unwrap().iter().map(|l| l.id.0).collect(),
            )
        }
        let d = SmartCouponSection {
            np_enabled: true,
            max_daemon_session_count: 4,
            ..Default::default()
        };
        assert_eq!(
            ids::<SmartCoupon>(&d),
            (
                vec![("daemon-listen-port", 2, 5), ("manage-listen-port", 3, 0)],
                vec![1]
            )
        );
        let d = SmartCouponSection {
            max_daemon_session_count: 0,
            ..Default::default()
        };
        assert_eq!(SmartCoupon::listeners(&d).unwrap()[0].max_sessions, 0);
        let (listeners, links) = ids::<PostOffice>(&PostOfficeSection::default());
        assert_eq!(
            listeners.iter().map(|l| (l.0, l.1)).collect::<Vec<_>>(),
            [
                ("agent-listen-port", 2),
                ("world-listen-port", 3),
                ("manage-port", 4)
            ]
        );
        assert_eq!(links, [1]);
        let (listeners, links) = ids::<CacheGate>(&CacheGateSection::default());
        assert_eq!((listeners[0].1, links.len()), (1, 0));
        let (listeners, _) = ids::<MarketDealer>(&MarketDealerSection::default());
        assert_eq!(listeners.iter().map(|l| l.1).collect::<Vec<_>>(), [1, 2]);
        let (listeners, links) = ids::<LobbyGate>(&LobbyGateSection::default());
        assert_eq!(
            listeners.iter().map(|l| (l.0, l.1)).collect::<Vec<_>>(),
            [("client-port", 1)]
        );
        assert_eq!(links, [2]);
        let d = LobbyDaemonSection {
            use_info_gate: true,
            use_account_inventory: Some(true),
            ..Default::default()
        };
        let (listeners, links) = ids::<LobbyDaemon>(&d);
        assert_eq!(
            listeners.iter().map(|l| (l.0, l.1)).collect::<Vec<_>>(),
            [
                ("world-port", 5),
                ("lobby-gate-port", 4),
                ("manage-port", 1),
                ("info-gate-port", 6)
            ]
        );
        assert_eq!(links, [2, 7, 3]);
    }

    #[test]
    fn bad_port_is_an_error() {
        for bad in [0, -1, 65_536] {
            let d = LobbyGateSection {
                client_port: bad,
                ..Default::default()
            };
            assert!(matches!(
                LobbyGate::listeners(&d),
                Err(Error::ConfigValue {
                    key: "client-port",
                    ..
                })
            ));
        }
    }

    #[test]
    fn listener_ids_are_unique_in_each_exe() {
        fn check<E: Exe>() {
            let d = E::Daemon::default();
            let mut ids: Vec<u16> = E::listeners(&d).unwrap().iter().map(|l| l.id.0).collect();
            let n = ids.len();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), n, "{}", E::BIN);
        }
        check::<LobbyGate>();
        check::<LobbyDaemon>();
        check::<CacheGate>();
        check::<MarketDealer>();
        check::<SmartCoupon>();
        check::<PostOffice>();
    }
}
