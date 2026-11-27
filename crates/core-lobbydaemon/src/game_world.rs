//! The game worlds and the world clusters. C++ file: `GameWorld.cpp`.
//!
//! The daemon loads the clusters and the worlds from the database one time (`GameWorldRegistry::Setup`). A
//! cluster has the network address of its worlds and the wait queues. The [`GameWorldReporter`] writes the world
//! list into a packet each period, and the listener sends it to all lobby gates.
//!
//! LIFT: the C++ locks (`SRWLOCK`, `CriticalSection`) are not ported. Each shard has a copy of the registry (see
//! `LobbyDaemon::new`). A world keeps the id of its cluster, not a pointer.
//!
//! LIFT: the perf counters of a cluster (`WorldClusterCounterSet`, `_usePerfMonitor`) are not ported.

use std::collections::BTreeMap;
use std::net::Ipv4Addr;

use contract::{Command, Cx, EncodeError, TimerToken, WStr};
use proto::FragmentPacket;
use proto::lobby_info_gate::LobbyInfoGateWorldInfo;
use proto::lobby_lobby_gate::{LobbyLobbyGateUpdateWorldInfoListNotify, LobbyLobbyGateWorldInfo};

use crate::cli_session::{CliSession, LobbyError};
use crate::cli_session_ext::AuthorityOperation;
use crate::lobby_db_call::{DbResult, GameWorldClusterDb, GameWorldDb};
use crate::wait_queue::{WaitQueueList, WaitQueueType};
use crate::{Job, LobbyDaemon, Msg};

/// The timer of the [`GameWorldReporter`]. LIFT: no PDB name. The C++ timer is the reporter object itself.
pub const GAME_WORLD_REPORTER_TIMER: TimerToken = TimerToken(0x4757_0001);

/// The text of a flag in the setup logs.
const fn yes_no(flag: bool) -> &'static str {
    if flag { "yes" } else { "no" }
}

/// The UTF-16LE bytes of a world name.
fn name_bytes(name: &[u16]) -> Vec<u8> {
    name.iter().flat_map(|u| u.to_le_bytes()).collect()
}

/// PDB: `GameWorld`. One world of the lobby.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameWorld {
    /// PDB: `_db`.
    db: GameWorldDb,
    /// PDB: `_cluster`. The id of the cluster. `None` = null.
    cluster: Option<i16>,
    /// PDB: `_playingUserCount`.
    pub playing_user_count: i32,
    /// PDB: `_quickPassPlayingUserCount`.
    pub quick_pass_playing_user_count: i32,
    /// PDB: `_live`.
    /// The hello and service-open handlers of the gamed and the gamed close write it.
    pub live: bool,
}

impl GameWorld {
    /// PDB: `GameWorld::GameWorld` (LobbyDaemon 0x4c820).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// PDB: `GameWorld::GetWid` (LobbyDaemon 0x4c810).
    #[must_use]
    pub const fn get_wid(&self) -> i16 {
        self.db.wid
    }

    /// LIFT: `GameWorld::GetDB` (inline).
    #[must_use]
    pub const fn get_db(&self) -> &GameWorldDb {
        &self.db
    }

    /// LIFT: `GameWorld::IsLive` (inline in `ChangeCharacterRaceJob::init`, 0x1ed90).
    #[must_use]
    pub const fn is_live(&self) -> bool {
        self.live
    }

    /// LIFT: the row of the world, to change in a test.
    #[cfg(test)]
    pub(crate) const fn db_mut(&mut self) -> &mut GameWorldDb {
        &mut self.db
    }

    /// LIFT: the cluster id of `GameWorld::_cluster`.
    #[must_use]
    pub const fn cluster_id(&self) -> Option<i16> {
        self.cluster
    }

    /// PDB: `GameWorld::Setup` (LobbyDaemon 0x4c880). Copies the row and links the cluster.
    ///
    /// LIFT: the arguments are references, so the C++ fail path `"[game-world], setup fail; invalid parameter"`
    /// (a null argument) is not possible.
    pub fn setup(&mut self, db: &GameWorldDb, cluster: &GameWorldCluster) -> bool {
        tracing::debug!(
            wid = db.wid,
            world_cluster_id = db.cluster_id,
            name = %String::from_utf16_lossy(&db.name),
            score = db.score,
            world_type = db.world_type,
            play_type = db.play_type,
            r#use = yes_no(db.r#use),
            entrance = yes_no(db.entrance),
            pc_creation_limited = yes_no(db.character_creation_limited),
            pc_creation_limited_on_new_account = yes_no(db.character_creation_limited_on_new_account),
            recommend = yes_no(db.recommend),
            brandnew = yes_no(db.brandnew),
            crowdness = db.crowdness,
            "[game-world], setup to"
        );
        self.db = db.clone();
        self.playing_user_count = 0;
        self.quick_pass_playing_user_count = 0;
        self.cluster = Some(cluster.get_cluster_id());
        tracing::debug!(wid = self.db.wid, "[game-world], setup ok");
        true
    }

    /// PDB: `GameWorld::Update` (LobbyDaemon 0x4ca30). Copies the fields of the row except the wid and the cluster
    /// id.
    ///
    /// LIFT: the argument is a reference, so the C++ fail path `"[game-world], update fail; invalid parameter"` is
    /// not possible.
    pub fn update(&mut self, db: &GameWorldDb) -> bool {
        tracing::debug!(
            wid = db.wid,
            world_cluster_id = db.cluster_id,
            name = %String::from_utf16_lossy(&db.name),
            score = db.score,
            world_type = db.world_type,
            play_type = db.play_type,
            r#use = yes_no(db.r#use),
            entrance = yes_no(db.entrance),
            pc_creation_limited = yes_no(db.character_creation_limited),
            pc_creation_limited_on_new_account = yes_no(db.character_creation_limited_on_new_account),
            recommend = yes_no(db.recommend),
            brandnew = yes_no(db.brandnew),
            crowdness = db.crowdness,
            "[game-world], update to"
        );
        self.db.name.clone_from(&db.name);
        self.db.world_type = db.world_type;
        self.db.play_type = db.play_type;
        self.db.score = db.score;
        self.db.r#use = db.r#use;
        self.db.entrance = db.entrance;
        self.db.character_creation_limited = db.character_creation_limited;
        self.db.character_creation_limited_on_new_account = db.character_creation_limited_on_new_account;
        self.db.recommend = db.recommend;
        self.db.brandnew = db.brandnew;
        self.db.crowdness = db.crowdness;
        tracing::info!(wid = self.db.wid, "[game-world], update ok");
        true
    }

    /// PDB: `GameWorld::FetchWorldInfo` (LobbyDaemon 0x4cc40). Composes one `LobbyLobbyGateWorldInfo` record.
    ///
    /// LIFT: the C++ reads the cluster through `_cluster`. The caller gives the cluster.
    pub fn fetch_world_info(&self, cluster: &GameWorldCluster, fp: &mut FragmentPacket) -> bool {
        fp.reserve(0x61);
        let crowdness = match self.db.crowdness {
            1 => 0,
            3 => 2,
            _ => 1,
        };
        let name = name_bytes(&self.db.name);
        let Some(world_name) = WStr::from_bytes(&name) else {
            return false;
        };
        let c = &cluster.db;
        fp.compose(&LobbyLobbyGateWorldInfo {
            world_id: self.db.wid,
            world_cluster_id: self.db.cluster_id,
            world_name,
            world_type: self.db.world_type.cast_unsigned(),
            play_type: self.db.play_type.cast_unsigned(),
            public_address: c.pub_ipv4.cast_signed(),
            internal_address: c.internal_ipv4.cast_signed(),
            public_port: c.pub_port.cast_signed(),
            mobile_port: c.mobile_port.cast_signed(),
            world_score: self.db.score,
            world_live: u8::from(self.live),
            entrance: u8::from(self.db.entrance),
            character_creation: u8::from(!self.db.character_creation_limited),
            character_creation_limited_on_new_account: u8::from(
                self.db.character_creation_limited_on_new_account,
            ),
            recommend: u8::from(self.db.recommend),
            brandnew: u8::from(self.db.brandnew),
            crowdness,
        })
        .is_ok()
    }

    /// PDB: `GameWorld::FetchWorldInfoForInfoGate` (LobbyDaemon 0x4ce60). Composes one `LobbyInfoGateWorldInfo`
    /// record.
    pub fn fetch_world_info_for_info_gate(&self, fp: &mut FragmentPacket) -> bool {
        fp.reserve(5);
        let ok = fp
            .compose(&LobbyInfoGateWorldInfo {
                wid: self.db.wid,
                cluster_id: self.db.cluster_id,
                r#use: u8::from(self.db.r#use),
            })
            .is_ok();
        tracing::info!(
            wid = self.db.wid,
            cluster_id = self.db.cluster_id,
            r#use = u8::from(self.db.r#use),
            "[game-world], fetch world info for infogate ok"
        );
        ok
    }

    /// PDB: `GameWorld::EnterUser` (LobbyDaemon 0x4cf40). The world checks before the cluster takes the user.
    ///
    /// LIFT: the argument is a reference, so the C++ fail path `"null cli-session"` is not possible.
    ///
    /// ❓ The cluster step `GameWorldCluster::enterUser` (0x4dd90) is `LIFT_STUB` in the C++ lift (it aborts). It
    /// is not ported. When all world checks pass, the Rust gives `LOBERR_SYSTEM`.
    ///
    /// # Errors
    ///
    /// The `TLobbyError` value of the C++.
    pub fn enter_user(&self, cs: &CliSession) -> Result<(), LobbyError> {
        if !self.live {
            tracing::error!(
                wid = self.db.wid,
                "[game-world], enter user fail; world not alive"
            );
            return Err(LobbyError::LOBERR_GAMEWORLD_NOT_ALIVE);
        }
        if !self.db.r#use {
            tracing::error!(
                wid = self.db.wid,
                "[game-world], enter user fail; world not usable"
            );
            return Err(LobbyError::LOBERR_GAMEWORLD_NOT_USABLE);
        }
        if !self.db.entrance
            && !cs
                .auth
                .authorize(AuthorityOperation::EnterGameworldOnEntranceNotAllowed)
        {
            tracing::error!(
                wid = self.db.wid,
                "[game-world], enter user fail; entrance not allowed"
            );
            if self.db.character_creation_limited {
                return Err(LobbyError::LOBERR_GAMEWORLD_ENTRANCE_NOT_ALLOWED);
            }
            return Err(LobbyError::LOBERR_GAMEWORLD_PRE_CHARACTER_CREATION_MODE);
        }
        Err(LobbyError::LOBERR_SYSTEM)
    }

    /// PDB: `GameWorld::PermitCharacterManagement` (LobbyDaemon 0x4d120). Checks if the session can create
    /// (`creation`), delete or restore a character in this world.
    ///
    /// LIFT: the argument is a reference, so the C++ fail path `"invalid paramter"` is not possible.
    ///
    /// # Errors
    ///
    /// The `TLobbyError` value of the C++.
    pub fn permit_character_management(&self, cs: &CliSession, creation: bool) -> Result<(), LobbyError> {
        let (cli_key, cli_state) = (cs.clikey, cs.state);
        if !self.db.r#use {
            tracing::debug!(
                cli_key,
                cli_state = %cli_state,
                "[game-world], check character management fail; world not usable"
            );
            return Err(LobbyError::LOBERR_GAMEWORLD_NOT_USABLE);
        }
        if self.db.character_creation_limited
            && !cs.auth.authorize(AuthorityOperation::ManageCharacterOnNotAllowed)
        {
            tracing::debug!(
                cli_key,
                cli_state = %cli_state,
                "[game-world], check character management fail; not allwed"
            );
            return Err(LobbyError::LOBERR_GAMEWORLD_CHARACTER_MANAGEMENT_NOT_ALLOWED);
        }
        if creation
            && self.db.character_creation_limited_on_new_account
            && !cs
                .auth
                .authorize(AuthorityOperation::CreateCharacterOnNewAccountCreationNotAllowed)
            && !cs.characters.iter().any(|c| c.db.belonging_world == self.db.wid)
        {
            tracing::debug!(
                cli_key,
                cli_state = %cli_state,
                "[game-world], check character management fail; new game-account limited"
            );
            return Err(LobbyError::LOBERR_GAMEWORLD_NEW_ACCOUNT_CHARACTER_CREATION_NOT_ALLOWED);
        }
        tracing::debug!(
            cli_key,
            cli_state = %cli_state,
            "[game-world], check character management ok"
        );
        Ok(())
    }
}

/// PDB: `GameWorldCluster`. A group of worlds with one network address and one set of wait queues.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameWorldCluster {
    /// PDB: `_db`.
    db: GameWorldClusterDb,
    /// PDB: `_currentEntranceCount`.
    pub current_entrance_count: i32,
    /// PDB: `_waitQueueList`.
    pub wait_queue_list: WaitQueueList,
    /// PDB: `_worlds`. The wids of the worlds.
    worlds: Vec<i16>,
}

impl GameWorldCluster {
    /// PDB: `GameWorldCluster::GameWorldCluster` (LobbyDaemon 0x4d390).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            db: GameWorldClusterDb {
                cluster_id: 0,
                pub_ipv4: 0,
                internal_ipv4: 0,
                pub_port: 0,
                mobile_port: 0,
                max_player_count: 0,
                max_waiting_count: 0,
            },
            current_entrance_count: 0,
            wait_queue_list: WaitQueueList::new(),
            worlds: Vec::new(),
        }
    }

    /// LIFT: `GameWorldCluster::GetClusterId` (inline).
    #[must_use]
    pub const fn get_cluster_id(&self) -> i16 {
        self.db.cluster_id
    }

    /// LIFT: `GameWorldCluster::_db` (read by the friends).
    #[must_use]
    pub const fn get_db(&self) -> &GameWorldClusterDb {
        &self.db
    }

    /// LIFT: the wids of `GameWorldCluster::_worlds`.
    #[must_use]
    pub fn worlds(&self) -> &[i16] {
        &self.worlds
    }

    /// PDB: `GameWorldCluster::Setup` (LobbyDaemon 0x4d510). Copies the row and makes the wait queues.
    ///
    /// LIFT: the argument is a reference, so the C++ fail path `"invalid paramter"` is not possible. The address
    /// text is from `Network::GetAddressStringW`: the four bytes in memory order.
    ///
    /// LIFT: the perf counter step (`_usePerfMonitor`: `WorldClusterCounterSet::Create`, `SetWorldClusterId`,
    /// `UpdateCounters`) is not ported.
    pub fn setup(&mut self, db: &GameWorldClusterDb) -> bool {
        tracing::debug!(
            world_cluster_id = db.cluster_id,
            public_ip = %Ipv4Addr::from(db.pub_ipv4.to_le_bytes()),
            internal_ip = %Ipv4Addr::from(db.internal_ipv4.to_le_bytes()),
            public_port = db.pub_port,
            mobile_port = db.mobile_port,
            max_player_count = db.max_player_count,
            max_waiting_count = db.max_waiting_count,
            "[game-world-cluster], setup to"
        );
        self.db = *db;
        self.current_entrance_count = 0;
        if !self.wait_queue_list.init(self.db.max_waiting_count) {
            tracing::error!(
                world_cluster_id = self.db.cluster_id,
                "[game-world-cluster], setup fail; init wait queue fail"
            );
            return false;
        }
        tracing::debug!(
            world_cluster_id = self.db.cluster_id,
            "[game-world-cluster], setup ok"
        );
        true
    }

    /// PDB: `GameWorldCluster::UpdateCounters` (LobbyDaemon 0x4dc70). Returns the playing users (with quick pass)
    /// plus the waiting users of the cluster.
    ///
    /// LIFT: the C++ reads the worlds through `_worlds`. The Rust finds each wid in the registry. The four
    /// `WorldClusterCounterSet` setters are not ported.
    #[must_use]
    pub fn update_counters(&self, registry: &GameWorldRegistry) -> i64 {
        let (mut playing, mut quick_pass) = (0i32, 0i32);
        for world in self.worlds.iter().filter_map(|&wid| registry.slot(wid)) {
            playing = playing.wrapping_add(world.playing_user_count);
            quick_pass = quick_pass.wrapping_add(world.quick_pass_playing_user_count);
        }
        let current_player = i64::from(playing.wrapping_add(quick_pass));
        current_player + i64::from(self.wait_queue_list.get_all_waiting_player())
    }

    /// PDB: `GameWorldCluster::giveupWait` (LobbyDaemon 0x4e310). Takes the cli-key out of its wait queue. `wid` is
    /// the wid of the world (the C++ logs 0 for a null world).
    pub fn giveup_wait(&mut self, wid: i16, clikey: u64, queue_type: WaitQueueType, waitpos: i16) -> bool {
        let removed = self.wait_queue_list.remove(queue_type, waitpos, clikey);
        if removed {
            tracing::debug!(
                cli_key = clikey,
                world_cluster_id = self.db.cluster_id,
                wid,
                queue_type = queue_type.0,
                "[game-world-cluster], giveup wait ok"
            );
        } else {
            tracing::error!(
                cli_key = clikey,
                world_cluster_id = self.db.cluster_id,
                wid,
                queue_type = queue_type.0,
                "[game-world-cluster], giveup wait fail; not in wait queue"
            );
        }
        removed
    }

    /// PDB: `GameWorldCluster::addGameWorld` (LobbyDaemon 0x4e4f0).
    ///
    /// LIFT: the argument is the wid, so the C++ fail path `"null param"` is not possible.
    pub fn add_game_world(&mut self, wid: i16) -> bool {
        self.worlds.push(wid);
        tracing::debug!(
            wid,
            world_cluster_id = self.db.cluster_id,
            "[game-world-cluster], add game-world ok"
        );
        true
    }
}

/// PDB: `GameWorldRegistry` (`LobbyDaemon::_gameWorldRegistry`). The clusters and the worlds of the reserved wid
/// range.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameWorldRegistry {
    /// PDB: `_clusterList`.
    cluster_list: BTreeMap<i16, GameWorldCluster>,
    /// PDB: `_worlds` (`_size` slots). Empty = null.
    worlds: Vec<Option<GameWorld>>,
    /// PDB: `_min`.
    min: i16,
}

impl GameWorldRegistry {
    /// PDB: `GameWorldRegistry::GameWorldRegistry` (LobbyDaemon 0x4e630).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            cluster_list: BTreeMap::new(),
            worlds: Vec::new(),
            min: 0,
        }
    }

    /// The slot index of a wid, if it is in the range.
    fn index(&self, wid: i16) -> Option<usize> {
        usize::try_from(i32::from(wid) - i32::from(self.min))
            .ok()
            .filter(|&i| i < self.worlds.len())
    }

    /// LIFT: `GameWorldRegistry::Get` with no log (the inline copies in the handlers).
    fn slot(&self, wid: i16) -> Option<&GameWorld> {
        self.index(wid)
            .and_then(|i| self.worlds.get(i))
            .and_then(Option::as_ref)
    }

    /// PDB: `GameWorldRegistry::Get` (LobbyDaemon 0x4e8b0). `None` = no world in the slot, or a wid out of the
    /// range (with a log).
    #[must_use]
    pub fn get(&self, wid: i16) -> Option<&GameWorld> {
        if self.index(wid).is_none() {
            tracing::error!(wid, "[game-world-registry], get fail; wid out of range");
            return None;
        }
        self.slot(wid)
    }

    /// LIFT: the mutable form of [`Self::get`]. The C++ `Get` gives a non-const pointer.
    pub fn get_mut(&mut self, wid: i16) -> Option<&mut GameWorld> {
        let Some(i) = self.index(wid) else {
            tracing::error!(wid, "[game-world-registry], get fail; wid out of range");
            return None;
        };
        self.worlds.get_mut(i).and_then(Option::as_mut)
    }

    /// LIFT: adds a world of the row in its slot, with no cluster (for the tests of other modules). The slot range
    /// grows to hold the wid. Returns false if the slot is in use.
    #[cfg(test)]
    pub(crate) fn insert_for_test(&mut self, db: GameWorldDb) -> bool {
        let wid = db.wid;
        if self.worlds.is_empty() {
            self.min = wid;
        }
        let Ok(i) = usize::try_from(i32::from(wid) - i32::from(self.min)) else {
            return false;
        };
        if self.worlds.len() <= i {
            self.worlds.resize(i + 1, None);
        }
        match self.worlds.get_mut(i) {
            Some(slot @ None) => {
                *slot = Some(GameWorld {
                    db,
                    ..GameWorld::default()
                });
                true
            }
            _ => false,
        }
    }

    /// PDB: `GameWorldRegistry::EnumerateCluster` (LobbyDaemon 0x4e900). The clusters in id order.
    pub fn enumerate_cluster(&self) -> impl Iterator<Item = &GameWorldCluster> {
        self.cluster_list.values()
    }

    /// PDB: `GameWorldRegistry::FetchWorldInfoList` (LobbyDaemon 0x4e9b0). Composes the repeat block of the
    /// worlds in use.
    ///
    /// LIFT: the argument is a reference, so the C++ fail path `"invalid parameter"` is not possible.
    pub fn fetch_world_info_list(&self, fp: &mut FragmentPacket) -> bool {
        let res = (|| -> Result<bool, EncodeError> {
            fp.start_repeat()?;
            for world in self.worlds.iter().flatten().filter(|w| w.db.r#use) {
                let fetched = world
                    .cluster
                    .and_then(|id| self.cluster_list.get(&id))
                    .is_some_and(|c| world.fetch_world_info(c, fp));
                if !fetched {
                    tracing::error!(
                        wid = world.get_wid(),
                        "[game-world-registry], fetch world info list fail; fetch fail"
                    );
                    return Ok(false);
                }
                fp.inc_repeat_count()?;
            }
            fp.pop_repeat_count()?;
            Ok(true)
        })();
        res.unwrap_or(false)
    }

    /// PDB: `GameWorldRegistry::FetchWorldInfoListForInfoGate` (LobbyDaemon 0x4ead0). Composes the repeat block of
    /// all worlds.
    pub fn fetch_world_info_list_for_info_gate(&self, fp: &mut FragmentPacket) -> bool {
        let res = (|| -> Result<bool, EncodeError> {
            fp.start_repeat()?;
            for world in self.worlds.iter().flatten() {
                if !world.fetch_world_info_for_info_gate(fp) {
                    tracing::error!(
                        wid = world.get_wid(),
                        "[game-world-registry], fetch world info list for infogate fail; fetch fail"
                    );
                    return Ok(false);
                }
                fp.inc_repeat_count()?;
            }
            fp.pop_repeat_count()?;
            Ok(true)
        })();
        res.unwrap_or(false)
    }

    /// PDB: `GameWorldRegistry::getGameWorldCluster` (LobbyDaemon 0x4ebf0).
    #[must_use]
    pub fn get_game_world_cluster(&self, cluster_id: i16) -> Option<&GameWorldCluster> {
        self.cluster_list.get(&cluster_id)
    }

    /// LIFT: the mutable form of [`Self::get_game_world_cluster`].
    pub fn get_game_world_cluster_mut(&mut self, cluster_id: i16) -> Option<&mut GameWorldCluster> {
        self.cluster_list.get_mut(&cluster_id)
    }

    /// PDB: `GameWorldRegistry::addGameWorldCluster` (LobbyDaemon 0x4ec90). Fails on a cluster id in use.
    pub fn add_game_world_cluster(&mut self, cluster: GameWorldCluster) -> bool {
        match self.cluster_list.entry(cluster.get_cluster_id()) {
            std::collections::btree_map::Entry::Occupied(_) => false,
            std::collections::btree_map::Entry::Vacant(v) => {
                v.insert(cluster);
                true
            }
        }
    }

    /// PDB: `GameWorldRegistry::Setup` (LobbyDaemon 0x4ed00). Loads the clusters and the worlds of the wid range
    /// `[min_wid, max_wid]`.
    ///
    /// LIFT: the C++ calls `LobbyDB::LoadGameWorldCluster` and `LobbyDB::LoadGameWorld` here. The core does no
    /// database call in `new`: the host loads the rows and the caller gives the two results.
    ///
    /// LIFT: `AlertSender::Write` of the two `== CRASH ==` lines is not ported. The log line stays.
    pub fn setup(
        &mut self,
        min_wid: i16,
        max_wid: i16,
        clusters: &DbResult<Vec<GameWorldClusterDb>>,
        worlds: &DbResult<Vec<GameWorldDb>>,
    ) -> bool {
        if !self.worlds.is_empty() {
            tracing::error!("[game-world-registry], setup fail; already setup");
            return false;
        }
        if min_wid <= 0 || max_wid <= 0 || min_wid > max_wid {
            tracing::error!(
                min = min_wid,
                max = max_wid,
                "[game-world-registry], setup fail; invalid id range"
            );
            return false;
        }
        let clusters = match clusters {
            Ok(rows) => rows,
            Err(dbrtn) => {
                tracing::error!(
                    dbrtn,
                    "[game-world-registry], setup fail; load game-world-cluster fail"
                );
                return false;
            }
        };
        if clusters.is_empty() {
            tracing::error!("[game-world-registry], setup fail; game-world-cluster not exists");
            return false;
        }
        for db in clusters {
            let mut cluster = GameWorldCluster::new();
            if !cluster.setup(db) {
                tracing::error!(
                    world_cluster_id = db.cluster_id,
                    "[game-world-registry], setup game-world-cluster exception; setup fail"
                );
                continue;
            }
            if self.add_game_world_cluster(cluster) {
                tracing::debug!(
                    world_cluster_id = db.cluster_id,
                    "[game-world-registry], setup game-world-cluster ok"
                );
            } else {
                tracing::error!(
                    world_cluster_id = db.cluster_id,
                    "== CRASH == [game-world-registry], setup game-world-cluster exception; duplicated"
                );
            }
        }
        let worlds = match worlds {
            Ok(rows) => rows,
            Err(dbrtn) => {
                tracing::error!(dbrtn, "[game-world-registry], setup fail; load from db fail");
                return false;
            }
        };
        self.min = min_wid;
        let size = usize::try_from(i32::from(max_wid) - i32::from(min_wid) + 1).unwrap_or(0);
        self.worlds = vec![None; size];
        let mut count = 0;
        for db in worlds {
            if db.wid < min_wid || db.wid > max_wid {
                tracing::error!(
                    wid = db.wid,
                    allowed_range = %format_args!("[{min_wid}, {max_wid}]"),
                    "[game-world-registry], setup game-world exception; game-world id is out of range"
                );
                continue;
            }
            let Some(cluster) = self.cluster_list.get_mut(&db.cluster_id) else {
                tracing::error!(
                    wid = db.wid,
                    world_cluster_id = db.cluster_id,
                    "[game-world-registry], setup game-world exception; game-world-cluster not exists"
                );
                continue;
            };
            let mut world = GameWorld::new();
            if !world.setup(db, cluster) {
                tracing::error!("[game-world-registry], setup exception; setup game-world fail");
                continue;
            }
            let Some(i) = self.index(db.wid) else {
                continue;
            };
            match self.worlds.get_mut(i) {
                Some(slot @ None) => {
                    *slot = Some(world);
                    if let Some(cluster) = self.cluster_list.get_mut(&db.cluster_id) {
                        let _ = cluster.add_game_world(db.wid);
                    }
                    count += 1;
                    tracing::debug!(wid = db.wid, "[game-world-registry], setup game-world ok");
                }
                _ => {
                    tracing::error!(
                        "== CRASH == [game-world-registry], setup exception; game-world id duplicated"
                    );
                }
            }
        }
        tracing::info!(
            game_world_cluster_count = self.cluster_list.len(),
            game_world_count = count,
            reserved_range = %format_args!("[{min_wid}, {max_wid}]"),
            "[game-world-registry], setup ok"
        );
        true
    }

    /// LIFT: the worlds in wid order (the non-null slots of `_worlds`).
    pub fn iter(&self) -> impl Iterator<Item = &GameWorld> {
        self.worlds.iter().flatten()
    }
}

/// PDB: `GameWorldReport`. The world list packet of one period.
///
/// LIFT: the report keeps the finalized frames (`[cmd][marker][payload]`) of its `FragmentPacket`. The C++
/// reference count is not needed: the reporter owns the report.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameWorldReport {
    /// PDB: `_fp`. `None` = null.
    frames: Option<Vec<Vec<u8>>>,
}

impl GameWorldReport {
    /// PDB: `GameWorldReport::Write` (LobbyDaemon 0x4fc70). Writes the `UpdateWorldInfoListNotify` packet
    /// (command 4) of the worlds in use.
    ///
    /// LIFT: the argument is a reference, so the C++ fail path `"invalid parameter"` is not possible.
    pub fn write(&mut self, registry: &GameWorldRegistry) -> bool {
        if self.frames.is_some() {
            tracing::error!("[game-world-report], write fail; already written");
            return false;
        }
        let mut fp = FragmentPacket::new(LobbyLobbyGateUpdateWorldInfoListNotify::CMD);
        fp.allocate();
        if registry.fetch_world_info_list(&mut fp)
            && let Ok(frames) = fp.frames()
        {
            self.frames = Some(frames.map(<[u8]>::to_vec).collect());
            return true;
        }
        tracing::error!("[game-world-reporter], write fail; fetch world-info-list fail");
        false
    }

    /// PDB: `GameWorldReport::GetPacket` (LobbyDaemon 0x4fdc0). The frames, or `None` before a write.
    #[must_use]
    pub fn get_packet(&self) -> Option<&[Vec<u8>]> {
        self.frames.as_deref()
    }
}

/// PDB: `GameWorldReporter` (`LobbyDaemon::_gameWorldReporter`). Writes a new [`GameWorldReport`] each period.
///
/// LIFT: the registry and the listener of `Initialize` are fixed: `LobbyDaemon::game_world_registry` and
/// [`LobbyDaemon::game_world_reporter_listener`]. Only shard 0 starts the timer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameWorldReporter {
    /// PDB: `_run`.
    run: bool,
    /// PDB: `_period`. Milliseconds.
    period: i32,
    /// PDB: `_registry != nullptr`.
    initialized: bool,
    /// PDB: `_report`. `None` = null.
    report: Option<GameWorldReport>,
}

impl GameWorldReporter {
    /// PDB: `GameWorldReporter::Initialize` (LobbyDaemon 0x4f9b0).
    pub fn initialize(&mut self, period: i32) -> bool {
        if period <= 0 {
            tracing::error!(
                period,
                "[world-reporter], initialize fail; invalid parameter (msec)"
            );
            return false;
        }
        if self.initialized {
            tracing::error!("[world-reporter], initialize fail; already initialized");
            return false;
        }
        self.initialized = true;
        self.period = period;
        true
    }

    /// PDB: `GameWorldReporter::Start` (no RVA; inline in `LobbyDaemon::onStart`, 0x9dca0).
    pub fn start(&mut self, cx: &mut Cx<'_, Msg, Job>) -> bool {
        if self.run {
            tracing::error!("[world-reporter], start fail; already started");
            return false;
        }
        cx.set_timer_in(GAME_WORLD_REPORTER_TIMER, u64::from(self.period.cast_unsigned()));
        self.run = true;
        true
    }

    /// PDB: `GameWorldReporter::WriteReport` (LobbyDaemon 0x4fa80). Writes a new report and keeps it.
    pub fn write_report(&mut self, registry: &GameWorldRegistry) -> bool {
        if !self.initialized {
            tracing::error!("[world-reporter], write report fail; invalid parameter, registry:null");
            return false;
        }
        let mut next = GameWorldReport::default();
        if !next.write(registry) {
            tracing::error!("[world-reporter], write report fail; writing fail");
            return false;
        }
        self.report = Some(next);
        true
    }

    /// LIFT: the inline accessor of `GameWorldReporterListener` (0x994b0): the current report.
    #[must_use]
    pub const fn report(&self) -> Option<&GameWorldReport> {
        self.report.as_ref()
    }
}

impl LobbyDaemon {
    /// PDB: `GameWorldReporter::HandleEvent` (LobbyDaemon 0x4fa30). Writes a report, calls the listener and sets
    /// the timer again.
    pub(crate) fn game_world_reporter_handle_event(&mut self, cx: &mut Cx<'_, Msg, Job>) {
        if !self.game_world_reporter.run {
            return;
        }
        if self.game_world_reporter.write_report(&self.game_world_registry) {
            self.game_world_reporter_listener(cx);
        }
        let period = self.game_world_reporter.period;
        cx.set_timer_in(GAME_WORLD_REPORTER_TIMER, u64::from(period.cast_unsigned()));
    }

    /// PDB: `GameWorldReporterListener` (LobbyDaemon 0x994b0). Sends the report to all lobby gates.
    ///
    /// LIFT: the C++ calls the folded body of `InfoGateChannelManager::Broadcast` (0x2ef40) with `_lgatechmgr`.
    /// ❓ The folded body reads `InfoGateChannel::_broadcastable` on a `LobbyGateChannel`, which has no such
    /// member. The value of that byte is not known. The Rust sends to each gate.
    pub(crate) fn game_world_reporter_listener(&self, cx: &mut Cx<'_, Msg, Job>) {
        let Some(report) = self.game_world_reporter.report() else {
            tracing::error!("[lobby], listen world reporter fail; null report");
            return;
        };
        let Some(frames) = report.get_packet() else {
            tracing::error!("[lobby-gate], broadcast update-world-info-list-notify fail; invalid parameter");
            return;
        };
        for gate in self.lgatechmgr.iter() {
            let _ = gate.send_frames(cx, frames);
        }
    }

    /// LIFT: the world part of `LobbyDaemon::init` (LobbyDaemon.cpp line 1465): `GameWorldRegistry::Setup`,
    /// `GameWorldReporter::Initialize` and `GameWorldReporter::WriteReport`. Returns false on a fail; then the
    /// daemon stops at the start.
    ///
    /// LIFT: `None` = the host has no database. The registry stays empty, as before the port.
    pub(crate) fn setup_game_worlds(&mut self) -> bool {
        if let Some(rows) = &self.config.game_worlds
            && !self.game_world_registry.setup(
                self.config.reserved_min_game_world_wid_range,
                self.config.reserved_max_game_world_wid_range,
                &rows.clusters,
                &rows.worlds,
            )
        {
            tracing::error!("[lobby], setup world registry fail");
            return false;
        }
        if !self
            .game_world_reporter
            .initialize(self.config.world_info_list_update_period)
        {
            tracing::error!("[lobby], setup world reporter fail");
            return false;
        }
        let _ = self.game_world_reporter.write_report(&self.game_world_registry);
        true
    }
}

/// The rows that `GameWorldRegistry::Setup` loads. LIFT: no PDB name. The host loads them before the start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameWorldRows {
    /// The result of `LobbyDB::LoadGameWorldCluster`.
    pub clusters: DbResult<Vec<GameWorldClusterDb>>,
    /// The result of `LobbyDB::LoadGameWorld`.
    pub worlds: DbResult<Vec<GameWorldDb>>,
}

#[cfg(test)]
pub(crate) mod tests {
    use contract::testing::{Harness, Recorded, session};
    use contract::{Event, SessionId, ShardId, ShardInfo};

    use super::*;
    use crate::character::CharacterState;
    use crate::character::tests::character;
    use crate::cli_session_ext::Role;
    use crate::lobby_gate_channel::LobbyGateChannel;
    use crate::tests::config;

    fn cluster_db(cluster_id: i16) -> GameWorldClusterDb {
        GameWorldClusterDb {
            cluster_id,
            pub_ipv4: u32::from_le_bytes([10, 0, 0, 1]),
            internal_ipv4: u32::from_le_bytes([192, 168, 0, 1]),
            pub_port: 10_100,
            mobile_port: 10_200,
            max_player_count: 1000,
            max_waiting_count: 100,
        }
    }

    fn world_db(wid: i16, cluster_id: i16, name: &str) -> GameWorldDb {
        GameWorldDb {
            wid,
            cluster_id,
            name: name.encode_utf16().collect(),
            score: 7,
            world_type: 1,
            play_type: 2,
            r#use: true,
            entrance: true,
            crowdness: 3,
            ..GameWorldDb::default()
        }
    }

    /// The rows of [`registry`]: clusters 1 and 2, worlds 1101 (Alpha), 1102 (Hidden, not used) and 1103
    /// (Gamma).
    pub(crate) fn rows() -> GameWorldRows {
        let mut hidden = world_db(1102, 1, "Hidden");
        hidden.r#use = false;
        GameWorldRows {
            clusters: Ok(vec![cluster_db(1), cluster_db(2)]),
            worlds: Ok(vec![
                world_db(1101, 1, "Alpha"),
                hidden,
                world_db(1103, 2, "Gamma"),
            ]),
        }
    }

    fn registry() -> GameWorldRegistry {
        let mut r = GameWorldRegistry::new();
        let mut hidden = world_db(1102, 1, "Hidden");
        hidden.r#use = false;
        assert!(r.setup(
            1101,
            1110,
            &Ok(vec![cluster_db(1), cluster_db(2)]),
            &Ok(vec![
                world_db(1101, 1, "Alpha"),
                hidden,
                world_db(1103, 2, "Gamma")
            ]),
        ));
        r
    }

    fn contains(hay: &[u8], needle: &[u8]) -> bool {
        hay.windows(needle.len()).any(|w| w == needle)
    }

    fn name(text: &str) -> Vec<u8> {
        name_bytes(&text.encode_utf16().collect::<Vec<_>>())
    }

    #[test]
    fn registry_setup_ok() {
        let r = registry();
        assert_eq!(r.enumerate_cluster().count(), 2);
        assert_eq!(r.iter().count(), 3);
        assert_eq!(r.get(1101).map(GameWorld::get_wid), Some(1101));
        assert_eq!(r.get(1101).and_then(GameWorld::cluster_id), Some(1));
        assert!(r.get(1104).is_none());
        assert!(r.get(1100).is_none());
        assert!(r.get(1111).is_none());
        assert_eq!(
            r.get_game_world_cluster(1).map(GameWorldCluster::worlds),
            Some(&[1101, 1102][..])
        );
        assert_eq!(
            r.get_game_world_cluster(2).map(GameWorldCluster::worlds),
            Some(&[1103][..])
        );
    }

    #[test]
    fn registry_setup_fail_paths() {
        let mut r = registry();
        assert!(!r.setup(1101, 1110, &Ok(vec![cluster_db(1)]), &Ok(vec![])));
        let mut r = GameWorldRegistry::new();
        assert!(!r.setup(0, 1110, &Ok(vec![cluster_db(1)]), &Ok(vec![])));
        assert!(!r.setup(1110, 1101, &Ok(vec![cluster_db(1)]), &Ok(vec![])));
        assert!(!r.setup(1101, 1110, &Err(-1), &Ok(vec![])));
        assert!(!r.setup(1101, 1110, &Ok(vec![]), &Ok(vec![])));
        assert!(!r.setup(1101, 1110, &Ok(vec![cluster_db(1)]), &Err(-2)));
        assert_eq!(r.enumerate_cluster().count(), 1);
        assert_eq!(r.iter().count(), 0);
    }

    #[test]
    fn registry_setup_skips_bad_rows() {
        let mut r = GameWorldRegistry::new();
        assert!(r.setup(
            1101,
            1102,
            &Ok(vec![cluster_db(1), cluster_db(1)]),
            &Ok(vec![
                world_db(1100, 1, "Low"),
                world_db(1101, 9, "NoCluster"),
                world_db(1102, 1, "First"),
                world_db(1102, 1, "Second"),
            ]),
        ));
        assert_eq!(r.enumerate_cluster().count(), 1);
        assert_eq!(r.iter().count(), 1);
        assert_eq!(
            r.get(1102).map(|w| w.get_db().name.clone()),
            Some("First".encode_utf16().collect())
        );
        assert_eq!(
            r.get_game_world_cluster(1).map(GameWorldCluster::worlds),
            Some(&[1102][..])
        );
    }

    #[test]
    fn cluster_setup_wait_queue_fail() {
        let mut c = GameWorldCluster::new();
        let mut db = cluster_db(3);
        db.max_waiting_count = 40_000;
        assert!(!c.setup(&db));
        assert_eq!(c.get_cluster_id(), 3);
    }

    #[test]
    fn world_update_keeps_ids() {
        let r = registry();
        let mut w = r.get(1101).cloned().unwrap_or_default();
        let mut db = world_db(1, 9, "Renamed");
        db.score = 99;
        assert!(w.update(&db));
        assert_eq!(w.get_wid(), 1101);
        assert_eq!(w.get_db().cluster_id, 1);
        assert_eq!(w.get_db().score, 99);
        assert_eq!(w.get_db().name, "Renamed".encode_utf16().collect::<Vec<_>>());
    }

    #[test]
    fn report_write_has_used_worlds() {
        assert_eq!(LobbyLobbyGateUpdateWorldInfoListNotify::CMD, 4);
        let r = registry();
        let mut report = GameWorldReport::default();
        assert!(report.get_packet().is_none());
        assert!(report.write(&r));
        assert!(!report.write(&r));
        let frames = report.get_packet().unwrap_or_default();
        assert_eq!(frames.len(), 1);
        let frame = frames.first().cloned().unwrap_or_default();
        assert_eq!(frame.get(..2), Some(&4u16.to_le_bytes()[..]));
        assert!(contains(&frame, &name("Alpha")));
        assert!(contains(&frame, &name("Gamma")));
        assert!(!contains(&frame, &name("Hidden")));
    }

    #[test]
    fn fetch_world_info_list_for_info_gate_has_all_worlds() {
        let r = registry();
        let mut fp = FragmentPacket::new(LobbyLobbyGateUpdateWorldInfoListNotify::CMD);
        fp.allocate();
        assert!(r.fetch_world_info_list_for_info_gate(&mut fp));
        let frames: Vec<Vec<u8>> = fp
            .frames()
            .map(|f| f.map(<[u8]>::to_vec).collect())
            .unwrap_or_default();
        let frame = frames.first().cloned().unwrap_or_default();
        // wid 1102, cluster 1, use 0.
        assert!(contains(&frame, &[0x4e, 0x04, 0x01, 0x00, 0x00]));
        assert!(contains(&frame, &[0x4d, 0x04, 0x01, 0x00, 0x01]));
        assert!(contains(&frame, &[0x4f, 0x04, 0x02, 0x00, 0x01]));
    }

    #[test]
    fn enter_user_codes() {
        let r = registry();
        let cs = CliSession::new(7);
        let mut w = r.get(1101).cloned().unwrap_or_default();
        assert_eq!(w.enter_user(&cs), Err(LobbyError::LOBERR_GAMEWORLD_NOT_ALIVE));
        w.live = true;
        assert_eq!(w.enter_user(&cs), Err(LobbyError::LOBERR_SYSTEM));
        w.db.entrance = false;
        assert_eq!(
            w.enter_user(&cs),
            Err(LobbyError::LOBERR_GAMEWORLD_PRE_CHARACTER_CREATION_MODE)
        );
        w.db.character_creation_limited = true;
        assert_eq!(
            w.enter_user(&cs),
            Err(LobbyError::LOBERR_GAMEWORLD_ENTRANCE_NOT_ALLOWED)
        );
        let mut admin = CliSession::new(8);
        assert!(admin.set_role(&[Role::ROLE_ADMIN]));
        assert_eq!(w.enter_user(&admin), Err(LobbyError::LOBERR_SYSTEM));
        w.db.r#use = false;
        assert_eq!(w.enter_user(&admin), Err(LobbyError::LOBERR_GAMEWORLD_NOT_USABLE));
    }

    #[test]
    fn permit_character_management_codes() {
        let r = registry();
        let mut cs = CliSession::new(7);
        let mut w = r.get(1101).cloned().unwrap_or_default();
        assert_eq!(w.permit_character_management(&cs, true), Ok(()));
        w.db.character_creation_limited_on_new_account = true;
        assert_eq!(
            w.permit_character_management(&cs, true),
            Err(LobbyError::LOBERR_GAMEWORLD_NEW_ACCOUNT_CHARACTER_CREATION_NOT_ALLOWED)
        );
        assert_eq!(w.permit_character_management(&cs, false), Ok(()));
        cs.characters.push(character(5, CharacterState::IN_NORMAL));
        assert_eq!(w.permit_character_management(&cs, true), Ok(()));
        w.db.character_creation_limited = true;
        assert_eq!(
            w.permit_character_management(&cs, false),
            Err(LobbyError::LOBERR_GAMEWORLD_CHARACTER_MANAGEMENT_NOT_ALLOWED)
        );
        let mut admin = CliSession::new(8);
        assert!(admin.set_role(&[Role::ROLE_ADMIN]));
        assert_eq!(w.permit_character_management(&admin, true), Ok(()));
        w.db.r#use = false;
        assert_eq!(
            w.permit_character_management(&admin, true),
            Err(LobbyError::LOBERR_GAMEWORLD_NOT_USABLE)
        );
    }

    #[test]
    fn cluster_counters_and_giveup_wait() {
        let mut r = registry();
        if let Some(w) = r.get_mut(1101) {
            w.playing_user_count = 3;
            w.quick_pass_playing_user_count = 2;
        }
        if let Some(w) = r.get_mut(1102) {
            w.playing_user_count = 4;
        }
        let mut c = r.get_game_world_cluster(1).cloned().unwrap_or_default();
        assert_eq!(c.update_counters(&r), 9);
        let pos = c.wait_queue_list.wait_queue[1].add(contract::Millis(0), 77);
        assert!(pos.is_some());
        // The list add (`GameWorldCluster::enterUser`, not ported) counts the player.
        c.wait_queue_list.current_waiting_player += 1;
        assert_eq!(c.update_counters(&r), 10);
        let waitpos = pos.map_or(-1, |p| p.0);
        assert!(!c.giveup_wait(1101, 78, WaitQueueType::WAIT_QUEUE_TYPE_NORMAL, waitpos));
        assert!(c.giveup_wait(1101, 77, WaitQueueType::WAIT_QUEUE_TYPE_NORMAL, waitpos));
        assert_eq!(c.update_counters(&r), 9);
    }

    #[test]
    fn reporter_initialize_and_write() {
        let r = registry();
        let mut rep = GameWorldReporter::default();
        assert!(!rep.write_report(&r));
        assert!(!rep.initialize(0));
        assert!(rep.initialize(5000));
        assert!(!rep.initialize(5000));
        assert!(rep.report().is_none());
        assert!(rep.write_report(&r));
        assert!(rep.report().and_then(GameWorldReport::get_packet).is_some());
    }

    #[test]
    fn reporter_timer_broadcasts_to_gates() {
        let mut cfg = config();
        cfg.reserved_min_game_world_wid_range = 1101;
        cfg.reserved_max_game_world_wid_range = 1110;
        cfg.game_worlds = Some(GameWorldRows {
            clusters: Ok(vec![cluster_db(1)]),
            worlds: Ok(vec![world_db(1101, 1, "Alpha")]),
        });
        let shard = ShardInfo {
            id: ShardId(0),
            count: 2,
        };
        let mut h = Harness::<LobbyDaemon>::with_shard(&cfg, shard);
        assert!(h.service.init_ok);
        let other = SessionId::new(ShardId(1), 2, 1).unwrap_or(session(2));
        assert!(h.service.lgatechmgr.add(LobbyGateChannel {
            session: session(1),
            wid: 11
        }));
        assert!(h.service.lgatechmgr.add(LobbyGateChannel {
            session: other,
            wid: 12
        }));
        // Not started: no report.
        assert_eq!(
            h.feed(Event::Timer {
                token: GAME_WORLD_REPORTER_TIMER
            }),
            vec![]
        );
        let (ok, _) = h.with_cx(|d, cx| d.game_world_reporter.start(cx));
        assert!(ok);
        let (ok, _) = h.with_cx(|d, cx| d.game_world_reporter.start(cx));
        assert!(!ok);
        let rec = h.feed(Event::Timer {
            token: GAME_WORLD_REPORTER_TIMER,
        });
        assert_eq!(rec.len(), 3);
        assert!(
            matches!(&rec[0], Recorded::Send { session: s, cmd: 4, body } if *s == session(1) && contains(body, &name("Alpha")))
        );
        assert!(
            matches!(&rec[1], Recorded::Post { msg: Msg::GateFrame { session: s, .. }, .. } if *s == other)
        );
        assert_eq!(
            rec[2],
            Recorded::SetTimer {
                token: GAME_WORLD_REPORTER_TIMER,
                at: h.now + 5_000,
            }
        );
    }

    #[test]
    fn init_fails_on_bad_registry() {
        let mut cfg = config();
        cfg.game_worlds = Some(GameWorldRows {
            clusters: Ok(vec![]),
            worlds: Ok(vec![]),
        });
        let h = Harness::<LobbyDaemon>::with_shard(
            &cfg,
            ShardInfo {
                id: ShardId(0),
                count: 1,
            },
        );
        assert!(!h.service.init_ok);
    }
}
