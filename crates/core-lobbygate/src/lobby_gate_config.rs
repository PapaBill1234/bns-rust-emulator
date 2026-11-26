//! `LobbyGateConfig.cpp`: the daemon config as plain data.
//!
//! The core uses the rows below only. The host owns all other rows of the C++
//! definition (ports, addresses, thread counts, idle time, dump type).

/// PDB: `LobbyGateConfig`. The rows of `LobbyGateConfig::_Def` that the core reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LobbyGateConfig {
    /// PDB: `LobbyGateConfig::_predefinedWorldId`. Row `predefined-world-id`.
    pub predefined_world_id: i16,
    /// PDB: `LobbyGateConfig::_internalPort`. Row `internal-port`. The hello to
    /// LobbyD carries it as a C++ `short`.
    pub internal_port: i16,
    /// PDB: `LobbyGateConfig::_closeTimeout`. Row `client-close-timeout`, in ms.
    /// 0 or less = LobbyD cannot close a client with a timer.
    pub client_close_timeout: i32,
    /// PDB: `LobbyGateConfig::_cooldownCompleteDelay`. Row `cooldown-complete-delay`, in s.
    pub cooldown_complete_delay: i32,
}

impl Default for LobbyGateConfig {
    /// The default values of `LobbyGateConfig::_Def`.
    fn default() -> Self {
        Self {
            predefined_world_id: 4001,
            internal_port: 20900,
            client_close_timeout: 0,
            cooldown_complete_delay: 180,
        }
    }
}
