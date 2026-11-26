//! The runtime config: plain data that the host reads from a file.
//!
//! The id fields are raw `u16` values, because the `contract` id types have
//! no `serde` support. Use the accessor functions to get the typed ids.

use crate::error::Error;
use contract::{LinkId, ListenerId, ShardId};
use core::net::SocketAddr;
use serde::Deserialize;

/// How the shards get accepted sockets.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AcceptMode {
    /// `PerShard` on Linux. `Handoff` on all other systems.
    #[default]
    Auto,
    /// Each shard has its own listen socket with `SO_REUSEPORT`. The kernel
    /// spreads the accepts. Unix only.
    PerShard,
    /// Shard 0 accepts and gives each socket to the next shard in turn.
    Handoff,
}

/// One listen port.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ListenerConfig {
    /// The raw [`ListenerId`].
    pub id: u16,
    /// The listen address. Port 0 lets the system choose a port.
    pub addr: SocketAddr,
    /// The listen backlog.
    #[serde(default = "default_backlog")]
    pub backlog: u32,
    /// The send queue limit of each accepted socket, in bytes.
    #[serde(default = "default_listener_send_queue")]
    pub send_queue_limit: usize,
}

impl ListenerConfig {
    /// The typed id.
    #[must_use]
    pub const fn listener_id(&self) -> ListenerId {
        ListenerId(self.id)
    }
}

/// One outgoing daemon link.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LinkConfig {
    /// The raw [`LinkId`].
    pub id: u16,
    /// The address of the other daemon.
    pub addr: SocketAddr,
    /// The raw [`ShardId`] of the shard that owns the link.
    #[serde(default)]
    pub home_shard: u16,
    /// The delay before the next connect, in milliseconds. 0 = no automatic
    /// reconnect.
    #[serde(default = "default_reconnect_delay")]
    pub reconnect_delay_ms: u64,
    /// The time limit of one connect, in milliseconds.
    #[serde(default = "default_connect_timeout")]
    pub connect_timeout_ms: u64,
    /// The send queue limit of the link socket, in bytes.
    #[serde(default = "default_link_send_queue")]
    pub send_queue_limit: usize,
}

impl LinkConfig {
    /// The typed id.
    #[must_use]
    pub const fn link_id(&self) -> LinkId {
        LinkId(self.id)
    }

    /// The shard that owns the link.
    #[must_use]
    pub const fn home(&self) -> ShardId {
        ShardId(self.home_shard)
    }
}

/// The job pool.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct JobConfig {
    /// The number of job threads. 0 = no job pool; a job is then an error.
    pub threads: usize,
    /// The capacity of the job queue.
    pub queue_capacity: usize,
}

impl Default for JobConfig {
    fn default() -> Self {
        Self {
            threads: 1,
            queue_capacity: 1024,
        }
    }
}

/// The full runtime config.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct RuntimeConfig {
    /// The number of shards. 0 = the number of cores.
    pub shards: u16,
    /// The period of `Stack::tick`, in milliseconds.
    pub tick_ms: u64,
    /// Pin each shard thread to one core (best effort).
    pub pin_threads: bool,
    /// How the shards get accepted sockets.
    pub accept: AcceptMode,
    /// The listen ports.
    pub listeners: Vec<ListenerConfig>,
    /// The outgoing links.
    pub links: Vec<LinkConfig>,
    /// The capacity of the inbox of each shard, in messages.
    pub cross_shard_queue_capacity: usize,
    /// The job pool.
    pub jobs: JobConfig,
    /// The time limit of the flush of a graceful close, in milliseconds.
    pub close_linger_ms: u64,
    /// The time limit of the flush at shutdown, in milliseconds.
    pub shutdown_timeout_ms: u64,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            shards: 0,
            tick_ms: 100,
            pin_threads: true,
            accept: AcceptMode::Auto,
            listeners: Vec::new(),
            links: Vec::new(),
            cross_shard_queue_capacity: 4096,
            jobs: JobConfig::default(),
            close_linger_ms: 5_000,
            shutdown_timeout_ms: 10_000,
        }
    }
}

const fn default_backlog() -> u32 {
    1024
}
const fn default_listener_send_queue() -> usize {
    256 * 1024
}
const fn default_link_send_queue() -> usize {
    4 * 1024 * 1024
}
const fn default_reconnect_delay() -> u64 {
    3_000
}
const fn default_connect_timeout() -> u64 {
    5_000
}

impl RuntimeConfig {
    /// The shard count with `0` replaced by the number of cores.
    #[must_use]
    pub fn shard_count(&self) -> u16 {
        if self.shards != 0 {
            return self.shards;
        }
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        u16::try_from(cores).unwrap_or(u16::MAX)
    }

    /// The accept mode with `Auto` replaced.
    #[must_use]
    pub const fn accept_mode(&self) -> AcceptMode {
        match self.accept {
            AcceptMode::Auto if cfg!(target_os = "linux") => AcceptMode::PerShard,
            AcceptMode::Auto => AcceptMode::Handoff,
            mode => mode,
        }
    }

    /// Checks the config. [`crate::run`] calls it first.
    pub fn validate(&self) -> Result<(), Error> {
        let shards = self.shard_count();
        if self.tick_ms == 0 {
            return Err(Error::Config("tick_ms must be 1 or more"));
        }
        if self.cross_shard_queue_capacity == 0 {
            return Err(Error::Config("cross_shard_queue_capacity must be 1 or more"));
        }
        if self.jobs.threads != 0 && self.jobs.queue_capacity == 0 {
            return Err(Error::Config("jobs.queue_capacity must be 1 or more"));
        }
        if self.accept_mode() == AcceptMode::PerShard && !cfg!(unix) {
            return Err(Error::Config("accept = per_shard needs SO_REUSEPORT (unix only)"));
        }
        for (i, l) in self.listeners.iter().enumerate() {
            if self.listeners.iter().skip(i + 1).any(|o| o.id == l.id) {
                return Err(Error::Config("two listeners have the same id"));
            }
            if l.send_queue_limit == 0 {
                return Err(Error::Config("listener send_queue_limit must be 1 or more"));
            }
        }
        for (i, l) in self.links.iter().enumerate() {
            if self.links.iter().skip(i + 1).any(|o| o.id == l.id) {
                return Err(Error::Config("two links have the same id"));
            }
            if l.home_shard >= shards {
                return Err(Error::Config("link home_shard is not a shard"));
            }
            if l.send_queue_limit == 0 {
                return Err(Error::Config("link send_queue_limit must be 1 or more"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_valid() {
        let c = RuntimeConfig::default();
        c.validate().unwrap();
        assert!(c.shard_count() >= 1);
    }

    #[test]
    fn deserialize_from_toml() {
        let text = r#"
            shards = 2
            tick_ms = 50
            cross_shard_queue_capacity = 8

            [jobs]
            threads = 3

            [[listeners]]
            id = 1
            addr = "127.0.0.1:0"
            send_queue_limit = 1000

            [[links]]
            id = 7
            addr = "127.0.0.1:9"
            home_shard = 1
        "#;
        let c: RuntimeConfig = toml::from_str(text).unwrap();
        c.validate().unwrap();
        assert_eq!(c.shards, 2);
        assert_eq!(c.jobs.threads, 3);
        assert_eq!(c.jobs.queue_capacity, 1024);
        assert_eq!(c.listeners[0].listener_id(), ListenerId(1));
        assert_eq!(c.listeners[0].backlog, 1024);
        assert_eq!(c.links[0].link_id(), LinkId(7));
        assert_eq!(c.links[0].home(), ShardId(1));
        assert_eq!(c.links[0].reconnect_delay_ms, 3_000);
    }

    #[test]
    fn validate_rejects_bad_values() {
        let link = |id, home_shard| LinkConfig {
            id,
            addr: "127.0.0.1:9".parse().unwrap(),
            home_shard,
            reconnect_delay_ms: 0,
            connect_timeout_ms: 1,
            send_queue_limit: 1,
        };
        let mut c = RuntimeConfig {
            shards: 2,
            ..RuntimeConfig::default()
        };
        c.links = vec![link(1, 2)];
        assert!(c.validate().is_err());
        c.links = vec![link(1, 0), link(1, 1)];
        assert!(c.validate().is_err());
        c.links = vec![link(1, 0), link(2, 1)];
        c.validate().unwrap();
        c.tick_ms = 0;
        assert!(c.validate().is_err());
    }
}
