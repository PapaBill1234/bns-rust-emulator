//! The database calls of the character, guild and account code. C++ file: `LobbyDB.cpp`.
//!
//! LIFT: this file is the rest of `LobbyDB.cpp`. `lobby_db.rs` has the store trait, the runner and the first calls.
//! The calls are in a separate file so that parallel work does not touch the same lines.
//!
//! Each `LobbyDB::X` function has two parts:
//!
//! | Part | Rust item |
//! | --- | --- |
//! | The parameter check, the result code and the logs | `LobbyDb::x` in this file |
//! | The SQL call | the [`LobbyStore`] method. The host gives the store. |
//!
//! The C++ function gives `bool` and sets `dbrtn`. The Rust function gives a [`DbResult`]: `Err(dbrtn)` is the
//! `false` result. A parameter check failure and a call failure give `Err(0)`, as in the C++.

use crate::character::CharacterDb;
use crate::cli_session::{ExpInfo, JumpingCharacterCreationQuota};
use crate::lobby_db::{LobbyStore, StoreError};
use bloodlib::string_util::Id128;

/// The result of a `LobbyDB` call. `Err(dbrtn)` is the C++ `false` result with the value of `dbrtn`.
pub type DbResult<T> = Result<T, i32>;

/// PDB: `GameAccount::DB`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameAccountDb {
    /// PDB: `name` (`wchar_t[65]`), without the end zero. A null column gives an empty name.
    pub name: Vec<u16>,
    /// PDB: `right`.
    pub right: i8,
    /// PDB: `botScore`.
    pub bot_score: i32,
    /// PDB: `botScoreIgnore`.
    pub bot_score_ignore: bool,
    /// PDB: `representativePcid`. A null column gives 0.
    pub representative_pcid: u64,
}

/// PDB: `TimeBasedPlayInfo`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimeBasedPlayInfo {
    /// PDB: `scheduleNumber`.
    pub schedule_number: i32,
    /// PDB: `duration`.
    pub duration: i32,
    /// PDB: `expireTimeUTC`.
    pub expire_time_utc: i64,
    /// PDB: `lastUpdateTimeUTC`.
    pub last_update_time_utc: i64,
    /// PDB: `rewardList`.
    pub reward_list: [u8; 4],
    /// PDB: `acknowledgedPlayTime`.
    pub acknowledged_play_time: i16,
}

/// PDB: `TimeBasedPlayInfoList`. One entry for each target type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimeBasedPlayInfoList {
    /// PDB: `_timeBasedPlayInfo`.
    pub time_based_play_info: [TimeBasedPlayInfo; 2],
}

/// PDB: `GameWorldCluster::DB`.
///
/// LIFT: the row is here because `LobbyDB::LoadGameWorldCluster` makes it. The class is
/// [`crate::game_world::GameWorldCluster`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameWorldClusterDb {
    /// PDB: `clusterId`.
    pub cluster_id: i16,
    /// PDB: `pub_IPv4`. The C++ gets it from `inet_addr` of the column text. The store gives the number.
    pub pub_ipv4: u32,
    /// PDB: `internal_IPv4`. As `pub_ipv4`.
    pub internal_ipv4: u32,
    /// PDB: `pub_port`.
    pub pub_port: u16,
    /// PDB: `mobile_port`.
    pub mobile_port: u16,
    /// PDB: `maxPlayerCount`.
    pub max_player_count: i32,
    /// PDB: `maxWaitingCount`.
    pub max_waiting_count: i32,
}

/// PDB: `GameWorld::DB`.
///
/// LIFT: the row is here because `LobbyDB::LoadGameWorld` makes it. The class is [`crate::game_world::GameWorld`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameWorldDb {
    /// PDB: `wid`.
    pub wid: i16,
    /// PDB: `clusterId`.
    pub cluster_id: i16,
    /// PDB: `name` (`wchar_t[33]`), without the end zero.
    pub name: Vec<u16>,
    /// PDB: `score`.
    pub score: i32,
    /// PDB: `worldType`.
    pub world_type: i8,
    /// PDB: `playType`.
    pub play_type: i8,
    /// PDB: `use`.
    pub r#use: bool,
    /// PDB: `entrance`.
    pub entrance: bool,
    /// PDB: `characterCreationLimited`.
    pub character_creation_limited: bool,
    /// PDB: `characterCreationLimitedOnNewAccount`.
    pub character_creation_limited_on_new_account: bool,
    /// PDB: `recommend`.
    pub recommend: bool,
    /// PDB: `brandnew`.
    pub brandnew: bool,
    /// PDB: `crowdness`.
    pub crowdness: i8,
}

/// PDB: `LobbyDB::EndWaitDeletionInfo`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EndWaitDeletionInfo {
    /// PDB: `gameAccountId`.
    pub game_account_id: Id128,
    /// PDB: `wid`.
    pub wid: i16,
    /// PDB: `pcid`.
    pub pcid: u64,
}

/// PDB: `AccountContentQuota`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountContentQuota {
    /// PDB: `dataId`.
    pub data_id: i32,
    /// PDB: `version`.
    pub version: i16,
    /// PDB: `quantity`.
    pub quantity: i64,
    /// PDB: `lastUpdateTime`.
    pub last_update_time: i64,
}

/// PDB: the size of `db_showcaseData` in `LobbyDB::LoadCharacterList`. The bound column has 512 bytes.
pub const SHOWCASE_COLUMN_SIZE: usize = 512;

/// PDB: the limit of `maxPlayerCount` in `LobbyDB::LoadGameWorldCluster`.
pub const MAX_PLAYER_COUNT_LIMIT: i32 = 10000;

/// LIFT: the `execute fail` branch of each call. The store gives `Call` for a transaction, prepare, bind, execute
/// or fetch failure. The C++ logs the text of the branch and gives `false` with `dbrtn` 0. A procedure result that
/// is not 0 gives `false` with no log.
fn finish<T>(op: &'static str, result: Result<T, StoreError>) -> DbResult<T> {
    match result {
        Ok(value) => Ok(value),
        Err(StoreError::Dbrtn(dbrtn)) => Err(dbrtn),
        Err(StoreError::Call) => {
            tracing::error!(dbrtn = 0, "{op}execute fail");
            Err(0)
        }
    }
}

/// PDB: `LobbyDB`. The static functions of the class. Each one checks its parameters and calls the store.
#[derive(Debug)]
pub struct LobbyDb;

impl LobbyDb {
    /// PDB: `LobbyDB::LoadGameAccount` (LobbyDaemon 0x9fe00). `usp_LoadGameAccount`. `Ok(None)` = no row
    /// (`exists` is false).
    pub fn load_game_account(
        store: &mut impl LobbyStore,
        game_account_id: &Id128,
    ) -> DbResult<Option<GameAccountDb>> {
        if game_account_id.is_zero() {
            tracing::error!("[lobbydb], load game-account fail; invalid parameter");
            return Err(0);
        }
        finish(
            "[lobbydb], load game-account fail; ",
            store.load_game_account(game_account_id),
        )
    }

    /// PDB: `LobbyDB::UpdateGameAccountTimeBasedPlayInfo` (LobbyDaemon 0xa0a40).
    /// `usp_UpdateGameAccountTimeBasedPlayInfo`, one call for each target type. The first failure stops the loop.
    pub fn update_game_account_time_based_play_info(
        store: &mut impl LobbyStore,
        game_account_id: &Id128,
        info: &TimeBasedPlayInfoList,
    ) -> DbResult<()> {
        if game_account_id.is_zero() {
            tracing::error!("[lobbydb], update game-account-time-based-reward fail; invalid parameter");
            return Err(0);
        }
        for (target_type, entry) in (0_i8..).zip(&info.time_based_play_info) {
            finish(
                "[lobbydb], update game-account-time-based-reward fail; ",
                store.update_game_account_time_based_play_info(game_account_id, target_type, entry),
            )?;
        }
        Ok(())
    }

    /// PDB: `LobbyDB::LoadCharacterList` (LobbyDaemon 0xa17f0). `usp_LoadCharacterList`.
    ///
    /// LIFT: the driver gives the full showcase length, but the bound column has 512 bytes. The C++ copies at most
    /// 512 bytes. The Rust function cuts each showcase to the same size.
    pub fn load_character_list(
        store: &mut impl LobbyStore,
        game_account_id: &Id128,
    ) -> DbResult<Vec<CharacterDb>> {
        if game_account_id.is_zero() {
            tracing::error!("[lobbydb], load character list fail; invalid parameter");
            return Err(0);
        }
        let mut rows = finish(
            "[lobbydb], load character list fail; ",
            store.load_character_list(game_account_id),
        )?;
        for row in &mut rows {
            row.showcase.truncate(SHOWCASE_COLUMN_SIZE);
        }
        Ok(rows)
    }

    /// PDB: `LobbyDB::LoadGameWorldCluster` (LobbyDaemon 0xa24c0). `usp_LoadGameWorldCluster`.
    ///
    /// BUG: 0xa24c0: the bind-column failure log says "load game world group fail". The store has no bind step, so
    /// the Rust code has no such log. Client sees: same.
    pub fn load_game_world_cluster(store: &mut impl LobbyStore) -> DbResult<Vec<GameWorldClusterDb>> {
        let mut rows = finish(
            "[lobbydb], load game-world-cluster fail; ",
            store.load_game_world_cluster(),
        )?;
        for row in &mut rows {
            if row.max_player_count > MAX_PLAYER_COUNT_LIMIT {
                tracing::error!(
                    limit = MAX_PLAYER_COUNT_LIMIT,
                    value = row.max_player_count,
                    world_cluster_id = row.cluster_id,
                    "[lobbydb], load game-world-cluster, loaded max-player-count is forcibly truncated to {}, because \
                     the value {} is too large",
                    MAX_PLAYER_COUNT_LIMIT,
                    row.max_player_count
                );
                row.max_player_count = MAX_PLAYER_COUNT_LIMIT;
            }
        }
        Ok(rows)
    }

    /// PDB: `LobbyDB::LoadGameWorld` (LobbyDaemon 0xa2dd0). `usp_LoadGameWorld`.
    pub fn load_game_world(store: &mut impl LobbyStore) -> DbResult<Vec<GameWorldDb>> {
        finish("[lobbydb], load game world fail; ", store.load_game_world())
    }

    /// PDB: `LobbyDB::CheckValidityOfCharacterName` (LobbyDaemon 0xa37e0). `usp_CheckValidityOfCharacterName`.
    pub fn check_validity_of_character_name(store: &mut impl LobbyStore, name: &[u16]) -> DbResult<()> {
        finish(
            "[lobbydb], check validity of character name fail; ",
            store.check_validity_of_character_name(name),
        )
    }

    /// PDB: `LobbyDB::TryCharacterCreation` (LobbyDaemon 0xa39b0). `usp_TryCharacterCreation`. Gives the new pcid.
    pub fn try_character_creation(
        store: &mut impl LobbyStore,
        game_account_id: &Id128,
        slotid: &Id128,
        wid: i16,
        name: &[u16],
        right: i8,
    ) -> DbResult<u64> {
        // LIFT: the C++ also checks for a null name and a buffer size of 0 or less. A slice has neither case.
        if game_account_id.is_zero() || slotid.is_zero() || wid == 0 {
            tracing::error!("[lobbydb], try character creation fail; invalid parameter");
            return Err(0);
        }
        finish(
            "[lobbydb], try character creation fail; ",
            store.try_character_creation(game_account_id, slotid, wid, name, right),
        )
    }

    /// PDB: `LobbyDB::FinishCharacterCreation` (LobbyDaemon 0xa3da0). `usp_FinishCharacterCreation`.
    pub fn finish_character_creation(
        store: &mut impl LobbyStore,
        pcid: u64,
        job: i16,
        level: i16,
        jumping_character_state: i8,
        consumption_jumping_character_creation_quota: bool,
        showcase: &[u8],
    ) -> DbResult<()> {
        if job < 0 || level <= 0 || showcase.is_empty() {
            tracing::error!("[lobbydb], finish character creation fail; invalid parameter");
            return Err(0);
        }
        finish(
            "[lobbydb], finish character creation fail; ",
            store.finish_character_creation(
                pcid,
                job,
                level,
                jumping_character_state,
                consumption_jumping_character_creation_quota,
                showcase,
            ),
        )
    }

    /// PDB: `LobbyDB::CancelCharacterCreation` (LobbyDaemon 0xa4150). `usp_CancelCharacterCreation`.
    pub fn cancel_character_creation(store: &mut impl LobbyStore, pcid: u64) -> DbResult<()> {
        finish(
            "[lobbydb], cancel character creation fail; ",
            store.cancel_character_creation(pcid),
        )
    }

    /// PDB: `LobbyDB::TryCharacterDeletion` (LobbyDaemon 0xa4320). `usp_TryCharacterDeletion`.
    pub fn try_character_deletion(store: &mut impl LobbyStore, pcid: u64) -> DbResult<()> {
        finish(
            "[lobbydb], try character deletion fail; ",
            store.try_character_deletion(pcid),
        )
    }

    /// PDB: `LobbyDB::FinishCharacterDeletion` (LobbyDaemon 0xa44f0). `usp_FinishCharacterDeletion`. Gives `until`,
    /// the end of the deletion wait in Unix seconds.
    pub fn finish_character_deletion(store: &mut impl LobbyStore, pcid: u64, remain: i32) -> DbResult<i64> {
        finish(
            "[lobbydb], finish character deletion fail; ",
            store.finish_character_deletion(pcid, remain),
        )
    }

    /// PDB: `LobbyDB::CancelCharacterDeletion` (LobbyDaemon 0xa47c0). `usp_CancelCharacterDeletion`.
    pub fn cancel_character_deletion(store: &mut impl LobbyStore, pcid: u64) -> DbResult<()> {
        finish(
            "[lobbydb], cancel character deletion fail; ",
            store.cancel_character_deletion(pcid),
        )
    }

    /// PDB: `LobbyDB::TryCharacterRestoration` (LobbyDaemon 0xa4990). `usp_TryCharacterRestoration`.
    pub fn try_character_restoration(store: &mut impl LobbyStore, pcid: u64) -> DbResult<()> {
        finish(
            "[lobbydb], try character restoration fail; ",
            store.try_character_restoration(pcid),
        )
    }

    /// PDB: `LobbyDB::FinishCharacterRestoration` (LobbyDaemon 0xa4b60). `usp_FinishCharacterRestoration`.
    pub fn finish_character_restoration(store: &mut impl LobbyStore, pcid: u64) -> DbResult<()> {
        finish(
            "[lobbydb], finish character restoration fail; ",
            store.finish_character_restoration(pcid),
        )
    }

    /// PDB: `LobbyDB::RetrieveExpiredDeletionWaitingList` (LobbyDaemon 0xa4d30).
    /// `usp_RetrieveExpiredDeletionWaitingList`. A failure gives no rows: the C++ frees the rows that it read.
    pub fn retrieve_expired_deletion_waiting_list(
        store: &mut impl LobbyStore,
        concurrent_processing_count: i32,
    ) -> DbResult<Vec<EndWaitDeletionInfo>> {
        finish(
            "[lobbydb], retrieve expired deletion waiting list fail; ",
            store.retrieve_expired_deletion_waiting_list(concurrent_processing_count),
        )
    }

    /// PDB: `LobbyDB::ExpireCharacterDeletionWaiting` (LobbyDaemon 0xa5220). `usp_ExpireCharacterDeletionWaiting`.
    pub fn expire_character_deletion_waiting(store: &mut impl LobbyStore, pcid: u64) -> DbResult<()> {
        finish(
            "[lobbydb], expire character deletion waiting fail; ",
            store.expire_character_deletion_waiting(pcid),
        )
    }

    /// PDB: `LobbyDB::UpdateLastPlayStart` (LobbyDaemon 0xa53f0). `usp_UpdateLastPlayStart`.
    pub fn update_last_play_start(store: &mut impl LobbyStore, pcid: u64, ipv4: u32) -> DbResult<()> {
        finish(
            "[lobbydb], update last play start fail; ",
            store.update_last_play_start(pcid, ipv4),
        )
    }

    /// PDB: `LobbyDB::UpdateCharacterData` (LobbyDaemon 0xa58b0). `usp_UpdateCharacterData`.
    ///
    /// BUG: 0xa58b0: the `execute fail` log gives a pointer to `%d`, not `dbrtn`. The Rust log gives `dbrtn`.
    /// Client sees: same.
    pub fn update_character_data(
        store: &mut impl LobbyStore,
        pcid: u64,
        job: i16,
        level: i16,
        showcase: &[u8],
    ) -> DbResult<()> {
        if pcid == 0 || job < 0 || level <= 0 || showcase.is_empty() {
            tracing::error!("[lobbydb], update character data fail; invalid parameter");
            return Err(0);
        }
        finish(
            "[lobbydb], update character data fail; ",
            store.update_character_data(pcid, job, level, showcase),
        )
    }

    /// PDB: `LobbyDB::UpdateCharacterLevel` (LobbyDaemon 0xa5ca0). `usp_UpdateCharacterLevel`.
    pub fn update_character_level(store: &mut impl LobbyStore, pcid: u64, level: i16) -> DbResult<()> {
        if pcid == 0 || level <= 0 {
            tracing::error!("[lobbydb], update character level fail; invalid parameter");
            return Err(0);
        }
        finish(
            "[lobbydb], update character level fail; ",
            store.update_character_level(pcid, level),
        )
    }

    /// PDB: `LobbyDB::TryGuildRegistration` (LobbyDaemon 0xa5f80). `usp_TryGuildRegistration`. Gives the guild id.
    ///
    /// ❓ The C++ signature has an `int` after the name that the body does not read.
    pub fn try_guild_registration(
        store: &mut impl LobbyStore,
        cluster_id: i16,
        wid: i16,
        guild_type: i8,
        guildname: &[u16],
    ) -> DbResult<u64> {
        if wid == 0 || guild_type == 0 || guildname.is_empty() {
            tracing::error!("[lobbydb], try guild registration fail; invalid parameter");
            return Err(0);
        }
        finish(
            "[lobbydb], try guild registration fail; ",
            store.try_guild_registration(cluster_id, wid, guild_type, guildname),
        )
    }

    /// PDB: `LobbyDB::FinishGuildRegistration` (LobbyDaemon 0xa6310). `usp_FinishGuildRegistration`.
    pub fn finish_guild_registration(store: &mut impl LobbyStore, guildid: u64) -> DbResult<()> {
        finish(
            "[lobbydb], finish guild registration fail; ",
            store.finish_guild_registration(guildid),
        )
    }

    /// PDB: `LobbyDB::CancelGuildRegistration` (LobbyDaemon 0xa64e0). `usp_CancelGuildRegistration`.
    pub fn cancel_guild_registration(store: &mut impl LobbyStore, guildid: u64) -> DbResult<()> {
        finish(
            "[lobbydb], cancel guild registration fail; ",
            store.cancel_guild_registration(guildid),
        )
    }

    /// PDB: `LobbyDB::DeleteGuild` (LobbyDaemon 0xa66b0). `usp_DeleteGuild`.
    pub fn delete_guild(
        store: &mut impl LobbyStore,
        guildid: u64,
        reuse_limit_duration: i32,
    ) -> DbResult<()> {
        finish(
            "[lobbydb], guild deletion fail; ",
            store.delete_guild(guildid, reuse_limit_duration),
        )
    }

    /// PDB: `LobbyDB::TryRenameGuild` (LobbyDaemon 0xa68f0). `usp_TryRenameGuild`. Gives the rename key.
    pub fn try_rename_guild(
        store: &mut impl LobbyStore,
        guildid: u64,
        rename_guild_type: i32,
        new_guildname: &[u16],
        reuse_limit_duration: i32,
    ) -> DbResult<u64> {
        if new_guildname.is_empty() {
            tracing::error!("[lobbydb], rename-guild; try rename guild; invalid parameter");
            return Err(0);
        }
        finish(
            "[lobbydb], rename-guild; try rename guild; ",
            store.try_rename_guild(guildid, rename_guild_type, new_guildname, reuse_limit_duration),
        )
    }

    /// PDB: `LobbyDB::FinishRenameGuild` (LobbyDaemon 0xa6c60). `usp_FinishRenameGuild`.
    pub fn finish_rename_guild(store: &mut impl LobbyStore, guild_id: u64, renamekey: u64) -> DbResult<()> {
        if guild_id == 0 {
            tracing::error!("[lobbydb], finish rename guild; invalid parameter");
            return Err(0);
        }
        finish(
            "[lobbydb], rename-guild; finish rename guild; ",
            store.finish_rename_guild(guild_id, renamekey),
        )
    }

    /// PDB: `LobbyDB::CancelRenameGuild` (LobbyDaemon 0xa6ec0). `usp_CancelRenameGuild`.
    pub fn cancel_rename_guild(store: &mut impl LobbyStore, rename_key: u64) -> DbResult<()> {
        if rename_key == 0 {
            tracing::error!("[lobbydb], rename-guild; cancel rename guild; invalid parameter");
            return Err(0);
        }
        finish(
            "[lobbydb], rename-guild; cancel rename guild; ",
            store.cancel_rename_guild(rename_key),
        )
    }

    /// PDB: `LobbyDB::LoadJumpingCharacterCreationQuota` (LobbyDaemon 0xa70b0).
    /// `usp_LoadJumpingCharacterCreationQuota`. No row gives the zero quota. More than one row is a failure.
    pub fn load_jumping_character_creation_quota(
        store: &mut impl LobbyStore,
        game_account_id: &Id128,
    ) -> DbResult<JumpingCharacterCreationQuota> {
        if game_account_id.is_zero() {
            tracing::error!("[lobbydb], load jumping-character-creation-quota fail; invalid parameter");
            return Err(0);
        }
        let rows = finish(
            "[lobbydb], load jumping-character-creation-quota fail; ",
            store.load_jumping_character_creation_quota(game_account_id),
        )?;
        if rows.len() > 1 {
            tracing::error!(
                fetch_count = 2,
                "[lobbydb], load jumping-character-creation-quota fail; invalid fetch count"
            );
            return Err(0);
        }
        tracing::debug!(
            game_account_id = %game_account_id,
            fetch_count = rows.len(),
            "[lobbydb], load jumping-character-creation-quota ok"
        );
        Ok(rows.first().copied().unwrap_or_default())
    }

    /// PDB: `LobbyDB::BindCharacterSlot` (LobbyDaemon 0xa7570). `usp_BindCharacterSlot`.
    pub fn bind_character_slot(store: &mut impl LobbyStore, pcid: u64, slotid: &Id128) -> DbResult<()> {
        if slotid.is_zero() {
            tracing::error!("[lobbydb], bind character slot; invalid parameter");
            return Err(0);
        }
        finish(
            "[lobbydb], bind character slot; ",
            store.bind_character_slot(pcid, slotid),
        )
    }

    /// PDB: `LobbyDB::UpdateJumpingCharacterStateComplete` (LobbyDaemon 0xa77e0).
    /// `usp_UpdateJumpingCharacterStateComplete`, or `usp_UpdateJumpingCharacterStateCompleteWithoutQuota` if
    /// `with_creation_quota` is false.
    pub fn update_jumping_character_state_complete(
        store: &mut impl LobbyStore,
        pcid: u64,
        with_creation_quota: bool,
    ) -> DbResult<()> {
        let result = store.update_jumping_character_state_complete(pcid, with_creation_quota);
        if result == Err(StoreError::Call) {
            tracing::error!(
                dbrtn = 0,
                pcid,
                "[lobbydb], update jumping character state fail; execute fail"
            );
            return Err(0);
        }
        finish("[lobbydb], update jumping character state fail; ", result)
    }

    /// PDB: `LobbyDB::LoadGameAccounExpInfo` (LobbyDaemon 0xa79f0). `usp_LoadGameAccountExp`. `Ok(None)` = no row.
    pub fn load_game_accoun_exp_info(
        store: &mut impl LobbyStore,
        game_account_id: &Id128,
    ) -> DbResult<Option<ExpInfo>> {
        if game_account_id.is_zero() {
            tracing::error!("[lobbydb], load game-account-exp fail; invalid parameter");
            return Err(0);
        }
        finish(
            "[lobbydb], load game-account-exp fail; ",
            store.load_game_account_exp_info(game_account_id),
        )
    }

    /// PDB: `LobbyDB::RegisterGameAccountExpInfo` (LobbyDaemon 0xa7e90). `usp_InsertGameAccountExp`.
    pub fn register_game_account_exp_info(
        store: &mut impl LobbyStore,
        game_account_id: &Id128,
        info: &ExpInfo,
    ) -> DbResult<()> {
        if game_account_id.is_zero()
            || info.exp < 0
            || info.exp_quota_per_day < 0
            || info.last_update_time < 0
        {
            tracing::error!("[lobbydb], register game-account-exp fail; invalid parameter");
            return Err(0);
        }
        finish(
            "[lobbydb], register game-account-exp fail; ",
            store.register_game_account_exp_info(game_account_id, info),
        )
    }

    /// PDB: `LobbyDB::UpdateGameAccountExpInfo` (LobbyDaemon 0xa81e0). `usp_UpdateGameAccountExp`.
    pub fn update_game_account_exp_info(
        store: &mut impl LobbyStore,
        game_account_id: &Id128,
        info: &ExpInfo,
    ) -> DbResult<()> {
        if game_account_id.is_zero() {
            tracing::error!("[lobbydb], update game-account-exp fail; invalid parameter");
            return Err(0);
        }
        finish(
            "[lobbydb], update game-account-exp fail; ",
            store.update_game_account_exp_info(game_account_id, info),
        )
    }

    /// PDB: `LobbyDB::LoadGameAccountContentQuotaList` (LobbyDaemon 0xa84f0). `usp_LoadGameAccountContentQuota`.
    pub fn load_game_account_content_quota_list(
        store: &mut impl LobbyStore,
        game_account_id: &Id128,
    ) -> DbResult<Vec<AccountContentQuota>> {
        if game_account_id.is_zero() {
            tracing::error!("[lobbydb], load game-account-content-quota fail; invalid parameter");
            return Err(0);
        }
        finish(
            "[lobbydb], load game-account-content-quota fail; ",
            store.load_game_account_content_quota_list(game_account_id),
        )
    }

    /// PDB: `LobbyDB::UpdateGameAccountContentQuota` (LobbyDaemon 0xa8a00). `usp_UpdateGameAccountContentQuota`,
    /// one call for each entry. The first failure stops the loop.
    pub fn update_game_account_content_quota(
        store: &mut impl LobbyStore,
        game_account_id: &Id128,
        quota_list: &[AccountContentQuota],
    ) -> DbResult<()> {
        if game_account_id.is_zero() {
            tracing::error!("[lobbydb], update game-account-content-quota fail; invalid parameter");
            return Err(0);
        }
        for quota in quota_list {
            finish(
                "[lobbydb], update game-account-content-quota fail; ",
                store.update_game_account_content_quota(game_account_id, quota),
            )?;
        }
        Ok(())
    }

    /// PDB: `LobbyDB::TryExtendJumpingCharacterCreationQuota` (LobbyDaemon 0xb2e40). `usp_TryExtendJumpingCharacterCreationQuota`. It gives the new service id.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn try_extend_jumping_character_creation_quota(
        store: &mut impl LobbyStore,
        game_account_id: &Id128,
        item_instance_id: u64,
        item_data_id: u32,
    ) -> DbResult<u64> {
        finish(
            "[lobbydb], try extend jumping character creation quota fail; ",
            store.try_extend_jumping_character_creation_quota(
                game_account_id,
                item_instance_id,
                item_data_id,
            ),
        )
    }

    /// PDB: `LobbyDB::UpdateLobbyServiceStateToItemConsumptionTryState_ExtendJumpingCharacterCreationQuota` (LobbyDaemon 0xb33e0). `usp_UpdateLobbyServiceStateToItemConsumptionTryState_ExtendJumpingCharacterCreationQuota`.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn update_lobby_service_state_to_item_consumption_try_state_extend_jumping_character_creation_quota(
        store: &mut impl LobbyStore,
        service_id: u64,
        game_account_id: &Id128,
    ) -> DbResult<()> {
        finish(
            "[lobbydb], update lobby service state to item consumption try state extend jumping character creation quota fail; ",
            store.update_lobby_service_state_to_item_consumption_try_state_extend_jumping_character_creation_quota(service_id, game_account_id),
        )
    }

    /// PDB: `LobbyDB::UpdateLobbyServiceStateToTaskDoneState_ExtendJumpingCharacterCreationQuota` (LobbyDaemon 0xb3910). `usp_UpdateLobbyServiceStateToTaskDoneState_ExtendJumpingCharacterCreationQuota`.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn update_lobby_service_state_to_task_done_state_extend_jumping_character_creation_quota(
        store: &mut impl LobbyStore,
        service_id: u64,
        game_account_id: &Id128,
    ) -> DbResult<()> {
        finish(
            "[lobbydb], update lobby service state to task done state extend jumping character creation quota fail; ",
            store.update_lobby_service_state_to_task_done_state_extend_jumping_character_creation_quota(
                service_id,
                game_account_id,
            ),
        )
    }

    /// PDB: `LobbyDB::UpdateLobbyServiceStateToItemConsumptionFinishState_ExtendJumpingCharacterCreationQuota` (LobbyDaemon 0xb3e40). `usp_UpdateLobbyServiceStateToItemConsumptionFinishState_ExtendJumpingCharacterCreationQuota`.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn update_lobby_service_state_to_item_consumption_finish_state_extend_jumping_character_creation_quota(
        store: &mut impl LobbyStore,
        service_id: u64,
        game_account_id: &Id128,
    ) -> DbResult<()> {
        finish(
            "[lobbydb], update lobby service state to item consumption finish state extend jumping character creation quota fail; ",
            store.update_lobby_service_state_to_item_consumption_finish_state_extend_jumping_character_creation_quota(service_id, game_account_id),
        )
    }

    /// PDB: `LobbyDB::FinishExtendJumpingCharacterCreationQuota` (LobbyDaemon 0xb4370). `usp_FinishExtendJumpingCharacterCreationQuota`.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn finish_extend_jumping_character_creation_quota(
        store: &mut impl LobbyStore,
        service_id: u64,
        game_account_id: &Id128,
    ) -> DbResult<()> {
        finish(
            "[lobbydb], finish extend jumping character creation quota fail; ",
            store.finish_extend_jumping_character_creation_quota(service_id, game_account_id),
        )
    }

    /// PDB: `LobbyDB::TryChangeCharacterSexService` (LobbyDaemon 0xabdc0). `usp_TryChangeCharacterSexService`. It gives the new service id.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn try_change_character_sex_service(
        store: &mut impl LobbyStore,
        game_account_id: &Id128,
        pcid: u64,
        item_instance_id: u64,
        item_data_id: u32,
        new_sex: i8,
        new_appearance_data: &[u8],
    ) -> DbResult<u64> {
        finish(
            "[lobbydb], try change character sex service fail; ",
            store.try_change_character_sex_service(
                game_account_id,
                pcid,
                item_instance_id,
                item_data_id,
                new_sex,
                new_appearance_data,
            ),
        )
    }

    /// PDB: `LobbyDB::UpdateLobbyServiceStateToItemConsumptionTryState_ChangeCharacterSexService` (LobbyDaemon 0xac5c0). `usp_UpdateLobbyServiceStateToItemConsumptionTryState_ChangeCharacterSexService`.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn update_lobby_service_state_to_item_consumption_try_state_change_character_sex_service(
        store: &mut impl LobbyStore,
        service_id: u64,
        game_account_id: &Id128,
    ) -> DbResult<()> {
        finish(
            "[lobbydb], update lobby service state to item consumption try state change character sex service fail; ",
            store.update_lobby_service_state_to_item_consumption_try_state_change_character_sex_service(
                service_id,
                game_account_id,
            ),
        )
    }

    /// PDB: `LobbyDB::UpdateLobbyServiceStateToTaskDoneState_ChangeCharacterSexService` (LobbyDaemon 0xac880). `usp_UpdateLobbyServiceStateToTaskDoneState_ChangeCharacterSexService`.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn update_lobby_service_state_to_task_done_state_change_character_sex_service(
        store: &mut impl LobbyStore,
        service_id: u64,
        game_account_id: &Id128,
    ) -> DbResult<()> {
        finish(
            "[lobbydb], update lobby service state to task done state change character sex service fail; ",
            store.update_lobby_service_state_to_task_done_state_change_character_sex_service(
                service_id,
                game_account_id,
            ),
        )
    }

    /// PDB: `LobbyDB::UpdateLobbyServiceStateToItemConsumptionFinishState_ChangeCharacterSexService` (LobbyDaemon 0xacb40). `usp_UpdateLobbyServiceStateToItemConsumptionFinishState_ChangeCharacterSexService`.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn update_lobby_service_state_to_item_consumption_finish_state_change_character_sex_service(
        store: &mut impl LobbyStore,
        service_id: u64,
        game_account_id: &Id128,
    ) -> DbResult<()> {
        finish(
            "[lobbydb], update lobby service state to item consumption finish state change character sex service fail; ",
            store.update_lobby_service_state_to_item_consumption_finish_state_change_character_sex_service(
                service_id,
                game_account_id,
            ),
        )
    }

    /// PDB: `LobbyDB::FinishChangeCharacterSexService` (LobbyDaemon 0xace00). `usp_FinishChangeCharacterSexService`.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn finish_change_character_sex_service(
        store: &mut impl LobbyStore,
        service_id: u64,
        game_account_id: &Id128,
    ) -> DbResult<()> {
        finish(
            "[lobbydb], finish change character sex service fail; ",
            store.finish_change_character_sex_service(service_id, game_account_id),
        )
    }

    /// PDB: `LobbyDB::TryChangeCharacterRaceService` (LobbyDaemon 0xad650). `usp_TryChangeCharacterRaceService`. It gives the new service id.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    pub fn try_change_character_race_service(
        store: &mut impl LobbyStore,
        game_account_id: &Id128,
        pcid: u64,
        item_instance_id: u64,
        item_data_id: u32,
        new_race: i8,
        new_sex: i8,
        new_appearance_data: &[u8],
    ) -> DbResult<u64> {
        finish(
            "[lobbydb], try change character race service fail; ",
            store.try_change_character_race_service(
                game_account_id,
                pcid,
                item_instance_id,
                item_data_id,
                new_race,
                new_sex,
                new_appearance_data,
            ),
        )
    }

    /// PDB: `LobbyDB::UpdateLobbyServiceStateToItemConsumptionTryState_ChangeCharacterRaceService` (LobbyDaemon 0xadf10). `usp_UpdateLobbyServiceStateToItemConsumptionTryState_ChangeCharacterRaceService`.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn update_lobby_service_state_to_item_consumption_try_state_change_character_race_service(
        store: &mut impl LobbyStore,
        service_id: u64,
        game_account_id: &Id128,
    ) -> DbResult<()> {
        finish(
            "[lobbydb], update lobby service state to item consumption try state change character race service fail; ",
            store.update_lobby_service_state_to_item_consumption_try_state_change_character_race_service(
                service_id,
                game_account_id,
            ),
        )
    }

    /// PDB: `LobbyDB::UpdateLobbyServiceStateToTaskDoneState_ChangeCharacterRaceService` (LobbyDaemon 0xae1d0). `usp_UpdateLobbyServiceStateToTaskDoneState_ChangeCharacterRaceService`.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn update_lobby_service_state_to_task_done_state_change_character_race_service(
        store: &mut impl LobbyStore,
        service_id: u64,
        game_account_id: &Id128,
    ) -> DbResult<()> {
        finish(
            "[lobbydb], update lobby service state to task done state change character race service fail; ",
            store.update_lobby_service_state_to_task_done_state_change_character_race_service(
                service_id,
                game_account_id,
            ),
        )
    }

    /// PDB: `LobbyDB::UpdateLobbyServiceStateToItemConsumptionFinishState_ChangeCharacterRaceService` (LobbyDaemon 0xae490). `usp_UpdateLobbyServiceStateToItemConsumptionFinishState_ChangeCharacterRaceService`.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn update_lobby_service_state_to_item_consumption_finish_state_change_character_race_service(
        store: &mut impl LobbyStore,
        service_id: u64,
        game_account_id: &Id128,
    ) -> DbResult<()> {
        finish(
            "[lobbydb], update lobby service state to item consumption finish state change character race service fail; ",
            store.update_lobby_service_state_to_item_consumption_finish_state_change_character_race_service(
                service_id,
                game_account_id,
            ),
        )
    }

    /// PDB: `LobbyDB::FinishChangeCharacterRaceService` (LobbyDaemon 0xae750). `usp_FinishChangeCharacterRaceService`.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn finish_change_character_race_service(
        store: &mut impl LobbyStore,
        service_id: u64,
        game_account_id: &Id128,
    ) -> DbResult<()> {
        finish(
            "[lobbydb], finish change character race service fail; ",
            store.finish_change_character_race_service(service_id, game_account_id),
        )
    }

    /// PDB: `LobbyDB::WriteUserRenameServiceLog` (LobbyDaemon 0xb2750). `usp_WriteUserRenameServiceLog`.
    // ❓ The C++ body is a LIFT_STUB. The procedure name, the parameter checks and the log text are not known.
    pub fn write_user_rename_service_log(
        store: &mut impl LobbyStore,
        game_account_id: &Id128,
        item_instance_id: u64,
        item_data_id: u32,
        old_user_name: &[u16],
        new_user_name: &[u16],
    ) -> DbResult<()> {
        finish(
            "[lobbydb], write user rename service log fail; ",
            store.write_user_rename_service_log(
                game_account_id,
                item_instance_id,
                item_data_id,
                old_user_name,
                new_user_name,
            ),
        )
    }
}

/// The value that a scalar call gives back to the job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DbOut {
    /// The call gives no value.
    None,
    /// A new id: the pcid of `TryCharacterCreation`, the guild id of `TryGuildRegistration` or the rename key of
    /// `TryRenameGuild`.
    Id(u64),
    /// The `until` time of `FinishCharacterDeletion`, in Unix seconds.
    Until(i64),
}

/// The result of a [`LobbyDbCall`]. `Err(dbrtn)` is the C++ `false` result.
pub type DbOutcome = DbResult<DbOut>;

/// The job that waits for the result. The handler gives the result to `LobbyJobManager::ExecuteW`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DbReply {
    /// The cli-key of the job owner.
    pub clikey: u64,
    /// The job id.
    pub jobid: u64,
    /// The task number for `LobbyJob::work`.
    pub task: i32,
}

/// The `LobbyDB` calls that give one value or none. Each variant is one stored procedure.
///
/// LIFT: the calls that give rows (`LoadCharacterList`, `LoadGameWorld` and the others) have no variant. Their
/// callers are in the login and world code. Those callers add a job for their own rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LobbyDbCall {
    /// `LobbyDB::CheckValidityOfCharacterName` (`usp_CheckValidityOfCharacterName`).
    CheckValidityOfCharacterName {
        /// The name.
        name: Vec<u16>,
    },
    /// `LobbyDB::TryCharacterCreation` (`usp_TryCharacterCreation`).
    TryCharacterCreation {
        /// The account.
        game_account_id: Id128,
        /// The slot.
        slotid: Id128,
        /// The world.
        wid: i16,
        /// The name.
        name: Vec<u16>,
        /// The right.
        right: i8,
    },
    /// `LobbyDB::FinishCharacterCreation` (`usp_FinishCharacterCreation`).
    FinishCharacterCreation {
        /// The character.
        pcid: u64,
        /// The job.
        job: i16,
        /// The level.
        level: i16,
        /// The jumping state.
        jumping_character_state: i8,
        /// True if the creation uses the jumping quota.
        consumption_jumping_character_creation_quota: bool,
        /// The showcase data.
        showcase: Vec<u8>,
    },
    /// `LobbyDB::CancelCharacterCreation` (`usp_CancelCharacterCreation`).
    CancelCharacterCreation {
        /// The character.
        pcid: u64,
    },
    /// `LobbyDB::TryCharacterDeletion` (`usp_TryCharacterDeletion`).
    TryCharacterDeletion {
        /// The character.
        pcid: u64,
    },
    /// `LobbyDB::FinishCharacterDeletion` (`usp_FinishCharacterDeletion`).
    FinishCharacterDeletion {
        /// The character.
        pcid: u64,
        /// The wait before the deletion, in seconds.
        remain: i32,
    },
    /// `LobbyDB::CancelCharacterDeletion` (`usp_CancelCharacterDeletion`).
    CancelCharacterDeletion {
        /// The character.
        pcid: u64,
    },
    /// `LobbyDB::TryCharacterRestoration` (`usp_TryCharacterRestoration`).
    TryCharacterRestoration {
        /// The character.
        pcid: u64,
    },
    /// `LobbyDB::FinishCharacterRestoration` (`usp_FinishCharacterRestoration`).
    FinishCharacterRestoration {
        /// The character.
        pcid: u64,
    },
    /// `LobbyDB::ExpireCharacterDeletionWaiting` (`usp_ExpireCharacterDeletionWaiting`).
    ExpireCharacterDeletionWaiting {
        /// The character.
        pcid: u64,
    },
    /// `LobbyDB::UpdateLastPlayStart` (`usp_UpdateLastPlayStart`).
    UpdateLastPlayStart {
        /// The character.
        pcid: u64,
        /// The address of the client.
        ipv4: u32,
    },
    /// `LobbyDB::UpdateCharacterData` (`usp_UpdateCharacterData`).
    UpdateCharacterData {
        /// The character.
        pcid: u64,
        /// The job.
        job: i16,
        /// The level.
        level: i16,
        /// The showcase data.
        showcase: Vec<u8>,
    },
    /// `LobbyDB::UpdateCharacterLevel` (`usp_UpdateCharacterLevel`).
    UpdateCharacterLevel {
        /// The character.
        pcid: u64,
        /// The level.
        level: i16,
    },
    /// `LobbyDB::UpdateGameAccountTimeBasedPlayInfo` (`usp_UpdateGameAccountTimeBasedPlayInfo`).
    UpdateGameAccountTimeBasedPlayInfo {
        /// The game account.
        game_account_id: Id128,
        /// The play info of the session.
        info: TimeBasedPlayInfoList,
    },
    /// `LobbyDB::UpdateGameAccountExpInfo` (`usp_UpdateGameAccountExp`).
    UpdateGameAccountExpInfo {
        /// The game account.
        game_account_id: Id128,
        /// The account exp.
        info: ExpInfo,
    },
    /// `LobbyDB::UpdateGameAccountContentQuota` (`usp_UpdateGameAccountContentQuota`).
    UpdateGameAccountContentQuota {
        /// The game account.
        game_account_id: Id128,
        /// The quota list.
        quota_list: Vec<AccountContentQuota>,
    },
    /// `LobbyDB::TryGuildRegistration` (`usp_TryGuildRegistration`).
    TryGuildRegistration {
        /// The cluster.
        cluster_id: i16,
        /// The world.
        wid: i16,
        /// The guild type.
        guild_type: i8,
        /// The name.
        guildname: Vec<u16>,
    },
    /// `LobbyDB::FinishGuildRegistration` (`usp_FinishGuildRegistration`).
    FinishGuildRegistration {
        /// The guild.
        guildid: u64,
    },
    /// `LobbyDB::CancelGuildRegistration` (`usp_CancelGuildRegistration`).
    CancelGuildRegistration {
        /// The guild.
        guildid: u64,
    },
    /// `LobbyDB::DeleteGuild` (`usp_DeleteGuild`).
    DeleteGuild {
        /// The guild.
        guildid: u64,
        /// The time before the name can be used again.
        reuse_limit_duration: i32,
    },
    /// `LobbyDB::TryRenameGuild` (`usp_TryRenameGuild`).
    TryRenameGuild {
        /// The guild.
        guildid: u64,
        /// The rename type.
        rename_guild_type: i32,
        /// The new name.
        new_guildname: Vec<u16>,
        /// The time before the old name can be used again.
        reuse_limit_duration: i32,
    },
    /// `LobbyDB::FinishRenameGuild` (`usp_FinishRenameGuild`).
    FinishRenameGuild {
        /// The guild.
        guild_id: u64,
        /// The key of `TryRenameGuild`.
        renamekey: u64,
    },
    /// `LobbyDB::CancelRenameGuild` (`usp_CancelRenameGuild`).
    CancelRenameGuild {
        /// The key of `TryRenameGuild`.
        rename_key: u64,
    },
    /// `LobbyDB::BindCharacterSlot` (`usp_BindCharacterSlot`).
    BindCharacterSlot {
        /// The character.
        pcid: u64,
        /// The slot.
        slotid: Id128,
    },
    /// `LobbyDB::UpdateJumpingCharacterStateComplete` (`usp_UpdateJumpingCharacterStateComplete`).
    UpdateJumpingCharacterStateComplete {
        /// The character.
        pcid: u64,
        /// False selects the procedure without the quota.
        with_creation_quota: bool,
    },
    /// `LobbyDB::TryExtendJumpingCharacterCreationQuota` (`usp_TryExtendJumpingCharacterCreationQuota`).
    TryExtendJumpingCharacterCreationQuota {
        /// The account.
        game_account_id: Id128,
        /// The item instance.
        item_instance_id: u64,
        /// The item data id.
        item_data_id: u32,
    },
    /// `LobbyDB::UpdateLobbyServiceStateToItemConsumptionTryState_ExtendJumpingCharacterCreationQuota` (`usp_UpdateLobbyServiceStateToItemConsumptionTryState_ExtendJumpingCharacterCreationQuota`).
    UpdateLobbyServiceStateToItemConsumptionTryStateExtendJumpingCharacterCreationQuota {
        /// The service id of the try call.
        service_id: u64,
        /// The account.
        game_account_id: Id128,
    },
    /// `LobbyDB::UpdateLobbyServiceStateToTaskDoneState_ExtendJumpingCharacterCreationQuota` (`usp_UpdateLobbyServiceStateToTaskDoneState_ExtendJumpingCharacterCreationQuota`).
    UpdateLobbyServiceStateToTaskDoneStateExtendJumpingCharacterCreationQuota {
        /// The service id of the try call.
        service_id: u64,
        /// The account.
        game_account_id: Id128,
    },
    /// `LobbyDB::UpdateLobbyServiceStateToItemConsumptionFinishState_ExtendJumpingCharacterCreationQuota` (`usp_UpdateLobbyServiceStateToItemConsumptionFinishState_ExtendJumpingCharacterCreationQuota`).
    UpdateLobbyServiceStateToItemConsumptionFinishStateExtendJumpingCharacterCreationQuota {
        /// The service id of the try call.
        service_id: u64,
        /// The account.
        game_account_id: Id128,
    },
    /// `LobbyDB::FinishExtendJumpingCharacterCreationQuota` (`usp_FinishExtendJumpingCharacterCreationQuota`).
    FinishExtendJumpingCharacterCreationQuota {
        /// The service id of the try call.
        service_id: u64,
        /// The account.
        game_account_id: Id128,
    },
    /// `LobbyDB::TryChangeCharacterSexService` (`usp_TryChangeCharacterSexService`).
    TryChangeCharacterSexService {
        /// The account.
        game_account_id: Id128,
        /// The character.
        pcid: u64,
        /// The item instance.
        item_instance_id: u64,
        /// The item data id.
        item_data_id: u32,
        /// The new sex.
        new_sex: i8,
        /// The new appearance data.
        new_appearance_data: Vec<u8>,
    },
    /// `LobbyDB::UpdateLobbyServiceStateToItemConsumptionTryState_ChangeCharacterSexService` (`usp_UpdateLobbyServiceStateToItemConsumptionTryState_ChangeCharacterSexService`).
    UpdateLobbyServiceStateToItemConsumptionTryStateChangeCharacterSexService {
        /// The service id of the try call.
        service_id: u64,
        /// The account.
        game_account_id: Id128,
    },
    /// `LobbyDB::UpdateLobbyServiceStateToTaskDoneState_ChangeCharacterSexService` (`usp_UpdateLobbyServiceStateToTaskDoneState_ChangeCharacterSexService`).
    UpdateLobbyServiceStateToTaskDoneStateChangeCharacterSexService {
        /// The service id of the try call.
        service_id: u64,
        /// The account.
        game_account_id: Id128,
    },
    /// `LobbyDB::UpdateLobbyServiceStateToItemConsumptionFinishState_ChangeCharacterSexService` (`usp_UpdateLobbyServiceStateToItemConsumptionFinishState_ChangeCharacterSexService`).
    UpdateLobbyServiceStateToItemConsumptionFinishStateChangeCharacterSexService {
        /// The service id of the try call.
        service_id: u64,
        /// The account.
        game_account_id: Id128,
    },
    /// `LobbyDB::FinishChangeCharacterSexService` (`usp_FinishChangeCharacterSexService`).
    FinishChangeCharacterSexService {
        /// The service id of the try call.
        service_id: u64,
        /// The account.
        game_account_id: Id128,
    },
    /// `LobbyDB::TryChangeCharacterRaceService` (`usp_TryChangeCharacterRaceService`).
    TryChangeCharacterRaceService {
        /// The account.
        game_account_id: Id128,
        /// The character.
        pcid: u64,
        /// The item instance.
        item_instance_id: u64,
        /// The item data id.
        item_data_id: u32,
        /// The new race.
        new_race: i8,
        /// The new sex.
        new_sex: i8,
        /// The new appearance data.
        new_appearance_data: Vec<u8>,
    },
    /// `LobbyDB::UpdateLobbyServiceStateToItemConsumptionTryState_ChangeCharacterRaceService` (`usp_UpdateLobbyServiceStateToItemConsumptionTryState_ChangeCharacterRaceService`).
    UpdateLobbyServiceStateToItemConsumptionTryStateChangeCharacterRaceService {
        /// The service id of the try call.
        service_id: u64,
        /// The account.
        game_account_id: Id128,
    },
    /// `LobbyDB::UpdateLobbyServiceStateToTaskDoneState_ChangeCharacterRaceService` (`usp_UpdateLobbyServiceStateToTaskDoneState_ChangeCharacterRaceService`).
    UpdateLobbyServiceStateToTaskDoneStateChangeCharacterRaceService {
        /// The service id of the try call.
        service_id: u64,
        /// The account.
        game_account_id: Id128,
    },
    /// `LobbyDB::UpdateLobbyServiceStateToItemConsumptionFinishState_ChangeCharacterRaceService` (`usp_UpdateLobbyServiceStateToItemConsumptionFinishState_ChangeCharacterRaceService`).
    UpdateLobbyServiceStateToItemConsumptionFinishStateChangeCharacterRaceService {
        /// The service id of the try call.
        service_id: u64,
        /// The account.
        game_account_id: Id128,
    },
    /// `LobbyDB::FinishChangeCharacterRaceService` (`usp_FinishChangeCharacterRaceService`).
    FinishChangeCharacterRaceService {
        /// The service id of the try call.
        service_id: u64,
        /// The account.
        game_account_id: Id128,
    },
    /// `LobbyDB::WriteUserRenameServiceLog` (`usp_WriteUserRenameServiceLog`).
    WriteUserRenameServiceLog {
        /// The account.
        game_account_id: Id128,
        /// The item instance.
        item_instance_id: u64,
        /// The item data id.
        item_data_id: u32,
        /// The old user name.
        old_user_name: Vec<u16>,
        /// The new user name.
        new_user_name: Vec<u16>,
    },
}

impl LobbyDbCall {
    /// Runs the call on the store.
    pub fn run(&self, store: &mut impl LobbyStore) -> DbOutcome {
        let none = |r: DbResult<()>| r.map(|()| DbOut::None);
        match self {
            Self::CheckValidityOfCharacterName { name } => {
                none(LobbyDb::check_validity_of_character_name(store, name))
            }
            Self::TryCharacterCreation {
                game_account_id,
                slotid,
                wid,
                name,
                right,
            } => LobbyDb::try_character_creation(store, game_account_id, slotid, *wid, name, *right)
                .map(DbOut::Id),
            Self::FinishCharacterCreation {
                pcid,
                job,
                level,
                jumping_character_state,
                consumption_jumping_character_creation_quota,
                showcase,
            } => none(LobbyDb::finish_character_creation(
                store,
                *pcid,
                *job,
                *level,
                *jumping_character_state,
                *consumption_jumping_character_creation_quota,
                showcase,
            )),
            Self::CancelCharacterCreation { pcid } => none(LobbyDb::cancel_character_creation(store, *pcid)),
            Self::TryCharacterDeletion { pcid } => none(LobbyDb::try_character_deletion(store, *pcid)),
            Self::FinishCharacterDeletion { pcid, remain } => {
                LobbyDb::finish_character_deletion(store, *pcid, *remain).map(DbOut::Until)
            }
            Self::CancelCharacterDeletion { pcid } => none(LobbyDb::cancel_character_deletion(store, *pcid)),
            Self::TryCharacterRestoration { pcid } => none(LobbyDb::try_character_restoration(store, *pcid)),
            Self::FinishCharacterRestoration { pcid } => {
                none(LobbyDb::finish_character_restoration(store, *pcid))
            }
            Self::ExpireCharacterDeletionWaiting { pcid } => {
                none(LobbyDb::expire_character_deletion_waiting(store, *pcid))
            }
            Self::UpdateLastPlayStart { pcid, ipv4 } => {
                none(LobbyDb::update_last_play_start(store, *pcid, *ipv4))
            }
            Self::UpdateCharacterData {
                pcid,
                job,
                level,
                showcase,
            } => none(LobbyDb::update_character_data(
                store, *pcid, *job, *level, showcase,
            )),
            Self::UpdateCharacterLevel { pcid, level } => {
                none(LobbyDb::update_character_level(store, *pcid, *level))
            }
            Self::UpdateGameAccountTimeBasedPlayInfo { game_account_id, info } => none(
                LobbyDb::update_game_account_time_based_play_info(store, game_account_id, info),
            ),
            Self::UpdateGameAccountExpInfo { game_account_id, info } => {
                none(LobbyDb::update_game_account_exp_info(store, game_account_id, info))
            }
            Self::UpdateGameAccountContentQuota {
                game_account_id,
                quota_list,
            } => none(LobbyDb::update_game_account_content_quota(
                store,
                game_account_id,
                quota_list,
            )),
            Self::TryGuildRegistration {
                cluster_id,
                wid,
                guild_type,
                guildname,
            } => LobbyDb::try_guild_registration(store, *cluster_id, *wid, *guild_type, guildname)
                .map(DbOut::Id),
            Self::FinishGuildRegistration { guildid } => {
                none(LobbyDb::finish_guild_registration(store, *guildid))
            }
            Self::CancelGuildRegistration { guildid } => {
                none(LobbyDb::cancel_guild_registration(store, *guildid))
            }
            Self::DeleteGuild {
                guildid,
                reuse_limit_duration,
            } => none(LobbyDb::delete_guild(store, *guildid, *reuse_limit_duration)),
            Self::TryRenameGuild {
                guildid,
                rename_guild_type,
                new_guildname,
                reuse_limit_duration,
            } => LobbyDb::try_rename_guild(
                store,
                *guildid,
                *rename_guild_type,
                new_guildname,
                *reuse_limit_duration,
            )
            .map(DbOut::Id),
            Self::FinishRenameGuild { guild_id, renamekey } => {
                none(LobbyDb::finish_rename_guild(store, *guild_id, *renamekey))
            }
            Self::CancelRenameGuild { rename_key } => none(LobbyDb::cancel_rename_guild(store, *rename_key)),
            Self::BindCharacterSlot { pcid, slotid } => {
                none(LobbyDb::bind_character_slot(store, *pcid, slotid))
            }
            Self::UpdateJumpingCharacterStateComplete {
                pcid,
                with_creation_quota,
            } => none(LobbyDb::update_jumping_character_state_complete(
                store,
                *pcid,
                *with_creation_quota,
            )),
            Self::TryExtendJumpingCharacterCreationQuota { game_account_id, item_instance_id, item_data_id } => LobbyDb::try_extend_jumping_character_creation_quota(store, game_account_id, *item_instance_id, *item_data_id).map(DbOut::Id),
            Self::UpdateLobbyServiceStateToItemConsumptionTryStateExtendJumpingCharacterCreationQuota { service_id, game_account_id } => none(LobbyDb::update_lobby_service_state_to_item_consumption_try_state_extend_jumping_character_creation_quota(store, *service_id, game_account_id)),
            Self::UpdateLobbyServiceStateToTaskDoneStateExtendJumpingCharacterCreationQuota { service_id, game_account_id } => none(LobbyDb::update_lobby_service_state_to_task_done_state_extend_jumping_character_creation_quota(store, *service_id, game_account_id)),
            Self::UpdateLobbyServiceStateToItemConsumptionFinishStateExtendJumpingCharacterCreationQuota { service_id, game_account_id } => none(LobbyDb::update_lobby_service_state_to_item_consumption_finish_state_extend_jumping_character_creation_quota(store, *service_id, game_account_id)),
            Self::FinishExtendJumpingCharacterCreationQuota { service_id, game_account_id } => none(LobbyDb::finish_extend_jumping_character_creation_quota(store, *service_id, game_account_id)),
            Self::TryChangeCharacterSexService { game_account_id, pcid, item_instance_id, item_data_id, new_sex, new_appearance_data } => LobbyDb::try_change_character_sex_service(store, game_account_id, *pcid, *item_instance_id, *item_data_id, *new_sex, new_appearance_data).map(DbOut::Id),
            Self::UpdateLobbyServiceStateToItemConsumptionTryStateChangeCharacterSexService { service_id, game_account_id } => none(LobbyDb::update_lobby_service_state_to_item_consumption_try_state_change_character_sex_service(store, *service_id, game_account_id)),
            Self::UpdateLobbyServiceStateToTaskDoneStateChangeCharacterSexService { service_id, game_account_id } => none(LobbyDb::update_lobby_service_state_to_task_done_state_change_character_sex_service(store, *service_id, game_account_id)),
            Self::UpdateLobbyServiceStateToItemConsumptionFinishStateChangeCharacterSexService { service_id, game_account_id } => none(LobbyDb::update_lobby_service_state_to_item_consumption_finish_state_change_character_sex_service(store, *service_id, game_account_id)),
            Self::FinishChangeCharacterSexService { service_id, game_account_id } => none(LobbyDb::finish_change_character_sex_service(store, *service_id, game_account_id)),
            Self::TryChangeCharacterRaceService { game_account_id, pcid, item_instance_id, item_data_id, new_race, new_sex, new_appearance_data } => LobbyDb::try_change_character_race_service(store, game_account_id, *pcid, *item_instance_id, *item_data_id, *new_race, *new_sex, new_appearance_data).map(DbOut::Id),
            Self::UpdateLobbyServiceStateToItemConsumptionTryStateChangeCharacterRaceService { service_id, game_account_id } => none(LobbyDb::update_lobby_service_state_to_item_consumption_try_state_change_character_race_service(store, *service_id, game_account_id)),
            Self::UpdateLobbyServiceStateToTaskDoneStateChangeCharacterRaceService { service_id, game_account_id } => none(LobbyDb::update_lobby_service_state_to_task_done_state_change_character_race_service(store, *service_id, game_account_id)),
            Self::UpdateLobbyServiceStateToItemConsumptionFinishStateChangeCharacterRaceService { service_id, game_account_id } => none(LobbyDb::update_lobby_service_state_to_item_consumption_finish_state_change_character_race_service(store, *service_id, game_account_id)),
            Self::FinishChangeCharacterRaceService { service_id, game_account_id } => none(LobbyDb::finish_change_character_race_service(store, *service_id, game_account_id)),
            Self::WriteUserRenameServiceLog { game_account_id, item_instance_id, item_data_id, old_user_name, new_user_name } => none(LobbyDb::write_user_rename_service_log(store, game_account_id, *item_instance_id, *item_data_id, old_user_name, new_user_name)),
        }
    }
}

/// A store in memory for the calls of this file. Tests use it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryCharacterStore {
    /// Each call, in sequence: the procedure name and its parameters.
    pub calls: Vec<String>,
    /// The procedures that fail, and the error that each one gives.
    pub fail: Vec<(&'static str, StoreError)>,
    /// The rows of `load_character_list`.
    pub characters: Vec<CharacterDb>,
    /// The rows of `load_game_world_cluster`.
    pub clusters: Vec<GameWorldClusterDb>,
    /// The rows of `load_game_world`.
    pub worlds: Vec<GameWorldDb>,
    /// The row of `load_game_account`.
    pub game_account: Option<GameAccountDb>,
    /// The row of `load_game_account_exp_info`.
    pub exp: Option<ExpInfo>,
    /// The rows of `load_jumping_character_creation_quota`.
    pub quota: Vec<JumpingCharacterCreationQuota>,
    /// The rows of `load_game_account_content_quota_list`.
    pub content_quota: Vec<AccountContentQuota>,
    /// The rows of `retrieve_expired_deletion_waiting_list`.
    pub expired: Vec<EndWaitDeletionInfo>,
    /// The id that `try_character_creation`, `try_guild_registration` and `try_rename_guild` give.
    pub next_id: u64,
    /// The time that `finish_character_deletion` gives.
    pub until: i64,
}

impl MemoryCharacterStore {
    fn enter(&mut self, proc: &'static str, params: String) -> Result<(), StoreError> {
        self.calls.push(format!("{proc}({params})"));
        self.fail
            .iter()
            .find(|(name, _)| *name == proc)
            .map_or(Ok(()), |(_, error)| Err(*error))
    }
}

impl LobbyStore for MemoryCharacterStore {
    fn update_last_logout(&mut self, game_account_id: &Id128, bot_score: i32) -> Result<(), StoreError> {
        self.enter("usp_UpdateLastLogout", format!("{game_account_id}, {bot_score}"))
    }

    fn update_last_play_end(&mut self, pcid: u64) -> Result<(), StoreError> {
        self.enter("usp_UpdateLastPlayEnd", format!("{pcid:#x}"))
    }

    fn load_game_account(&mut self, game_account_id: &Id128) -> Result<Option<GameAccountDb>, StoreError> {
        self.enter("usp_LoadGameAccount", format!("{game_account_id}"))?;
        Ok(self.game_account.clone())
    }

    fn update_game_account_time_based_play_info(
        &mut self,
        game_account_id: &Id128,
        target_type: i8,
        info: &TimeBasedPlayInfo,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_UpdateGameAccountTimeBasedPlayInfo",
            format!(
                "{game_account_id}, {}, {target_type}, {}, {}, {}",
                info.schedule_number, info.expire_time_utc, info.duration, info.last_update_time_utc
            ),
        )
    }

    fn load_character_list(&mut self, game_account_id: &Id128) -> Result<Vec<CharacterDb>, StoreError> {
        self.enter("usp_LoadCharacterList", format!("{game_account_id}"))?;
        Ok(self.characters.clone())
    }

    fn load_game_world_cluster(&mut self) -> Result<Vec<GameWorldClusterDb>, StoreError> {
        self.enter("usp_LoadGameWorldCluster", String::new())?;
        Ok(self.clusters.clone())
    }

    fn load_game_world(&mut self) -> Result<Vec<GameWorldDb>, StoreError> {
        self.enter("usp_LoadGameWorld", String::new())?;
        Ok(self.worlds.clone())
    }

    fn check_validity_of_character_name(&mut self, name: &[u16]) -> Result<(), StoreError> {
        self.enter("usp_CheckValidityOfCharacterName", String::from_utf16_lossy(name))
    }

    fn try_character_creation(
        &mut self,
        game_account_id: &Id128,
        slotid: &Id128,
        wid: i16,
        name: &[u16],
        right: i8,
    ) -> Result<u64, StoreError> {
        self.enter(
            "usp_TryCharacterCreation",
            format!(
                "{game_account_id}, {slotid}, {wid}, {}, {right}",
                String::from_utf16_lossy(name)
            ),
        )?;
        Ok(self.next_id)
    }

    fn finish_character_creation(
        &mut self,
        pcid: u64,
        job: i16,
        level: i16,
        jumping_character_state: i8,
        consumption_jumping_character_creation_quota: bool,
        showcase: &[u8],
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_FinishCharacterCreation",
            format!(
                "{pcid:#x}, {job}, {level}, {jumping_character_state}, \
                 {consumption_jumping_character_creation_quota}, {showcase:?}"
            ),
        )
    }

    fn cancel_character_creation(&mut self, pcid: u64) -> Result<(), StoreError> {
        self.enter("usp_CancelCharacterCreation", format!("{pcid:#x}"))
    }

    fn try_character_deletion(&mut self, pcid: u64) -> Result<(), StoreError> {
        self.enter("usp_TryCharacterDeletion", format!("{pcid:#x}"))
    }

    fn finish_character_deletion(&mut self, pcid: u64, remain: i32) -> Result<i64, StoreError> {
        self.enter("usp_FinishCharacterDeletion", format!("{pcid:#x}, {remain}"))?;
        Ok(self.until)
    }

    fn cancel_character_deletion(&mut self, pcid: u64) -> Result<(), StoreError> {
        self.enter("usp_CancelCharacterDeletion", format!("{pcid:#x}"))
    }

    fn try_character_restoration(&mut self, pcid: u64) -> Result<(), StoreError> {
        self.enter("usp_TryCharacterRestoration", format!("{pcid:#x}"))
    }

    fn finish_character_restoration(&mut self, pcid: u64) -> Result<(), StoreError> {
        self.enter("usp_FinishCharacterRestoration", format!("{pcid:#x}"))
    }

    fn retrieve_expired_deletion_waiting_list(
        &mut self,
        concurrent_processing_count: i32,
    ) -> Result<Vec<EndWaitDeletionInfo>, StoreError> {
        self.enter(
            "usp_RetrieveExpiredDeletionWaitingList",
            format!("{concurrent_processing_count}"),
        )?;
        Ok(self.expired.clone())
    }

    fn expire_character_deletion_waiting(&mut self, pcid: u64) -> Result<(), StoreError> {
        self.enter("usp_ExpireCharacterDeletionWaiting", format!("{pcid:#x}"))
    }

    fn update_last_play_start(&mut self, pcid: u64, ipv4: u32) -> Result<(), StoreError> {
        self.enter("usp_UpdateLastPlayStart", format!("{pcid:#x}, {ipv4:#x}"))
    }

    fn update_character_data(
        &mut self,
        pcid: u64,
        job: i16,
        level: i16,
        showcase: &[u8],
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_UpdateCharacterData",
            format!("{pcid:#x}, {job}, {level}, {showcase:?}"),
        )
    }

    fn update_character_level(&mut self, pcid: u64, level: i16) -> Result<(), StoreError> {
        self.enter("usp_UpdateCharacterLevel", format!("{pcid:#x}, {level}"))
    }

    fn try_guild_registration(
        &mut self,
        cluster_id: i16,
        wid: i16,
        guild_type: i8,
        guildname: &[u16],
    ) -> Result<u64, StoreError> {
        self.enter(
            "usp_TryGuildRegistration",
            format!(
                "{cluster_id}, {wid}, {guild_type}, {}",
                String::from_utf16_lossy(guildname)
            ),
        )?;
        Ok(self.next_id)
    }

    fn finish_guild_registration(&mut self, guildid: u64) -> Result<(), StoreError> {
        self.enter("usp_FinishGuildRegistration", format!("{guildid:#x}"))
    }

    fn cancel_guild_registration(&mut self, guildid: u64) -> Result<(), StoreError> {
        self.enter("usp_CancelGuildRegistration", format!("{guildid:#x}"))
    }

    fn delete_guild(&mut self, guildid: u64, reuse_limit_duration: i32) -> Result<(), StoreError> {
        self.enter("usp_DeleteGuild", format!("{guildid:#x}, {reuse_limit_duration}"))
    }

    fn try_rename_guild(
        &mut self,
        guildid: u64,
        rename_guild_type: i32,
        new_guildname: &[u16],
        reuse_limit_duration: i32,
    ) -> Result<u64, StoreError> {
        self.enter(
            "usp_TryRenameGuild",
            format!(
                "{guildid:#x}, {rename_guild_type}, {}, {reuse_limit_duration}",
                String::from_utf16_lossy(new_guildname)
            ),
        )?;
        Ok(self.next_id)
    }

    fn finish_rename_guild(&mut self, guild_id: u64, renamekey: u64) -> Result<(), StoreError> {
        self.enter("usp_FinishRenameGuild", format!("{guild_id:#x}, {renamekey:#x}"))
    }

    fn cancel_rename_guild(&mut self, rename_key: u64) -> Result<(), StoreError> {
        self.enter("usp_CancelRenameGuild", format!("{rename_key:#x}"))
    }

    fn load_jumping_character_creation_quota(
        &mut self,
        game_account_id: &Id128,
    ) -> Result<Vec<JumpingCharacterCreationQuota>, StoreError> {
        self.enter(
            "usp_LoadJumpingCharacterCreationQuota",
            format!("{game_account_id}"),
        )?;
        Ok(self.quota.clone())
    }

    fn bind_character_slot(&mut self, pcid: u64, slotid: &Id128) -> Result<(), StoreError> {
        self.enter("usp_BindCharacterSlot", format!("{pcid:#x}, {slotid}"))
    }

    fn update_jumping_character_state_complete(
        &mut self,
        pcid: u64,
        with_creation_quota: bool,
    ) -> Result<(), StoreError> {
        if with_creation_quota {
            self.enter("usp_UpdateJumpingCharacterStateComplete", format!("{pcid:#x}"))
        } else {
            self.enter(
                "usp_UpdateJumpingCharacterStateCompleteWithoutQuota",
                format!("{pcid:#x}"),
            )
        }
    }

    fn load_game_account_exp_info(&mut self, game_account_id: &Id128) -> Result<Option<ExpInfo>, StoreError> {
        self.enter("usp_LoadGameAccountExp", format!("{game_account_id}"))?;
        Ok(self.exp)
    }

    fn register_game_account_exp_info(
        &mut self,
        game_account_id: &Id128,
        info: &ExpInfo,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_InsertGameAccountExp",
            format!(
                "{game_account_id}, {}, {}, {}",
                info.exp, info.exp_quota_per_day, info.last_update_time
            ),
        )
    }

    fn update_game_account_exp_info(
        &mut self,
        game_account_id: &Id128,
        info: &ExpInfo,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_UpdateGameAccountExp",
            format!(
                "{game_account_id}, {}, {}, {}",
                info.exp, info.exp_quota_per_day, info.last_update_time
            ),
        )
    }

    fn load_game_account_content_quota_list(
        &mut self,
        game_account_id: &Id128,
    ) -> Result<Vec<AccountContentQuota>, StoreError> {
        self.enter("usp_LoadGameAccountContentQuota", format!("{game_account_id}"))?;
        Ok(self.content_quota.clone())
    }

    fn update_game_account_content_quota(
        &mut self,
        game_account_id: &Id128,
        quota: &AccountContentQuota,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_UpdateGameAccountContentQuota",
            format!(
                "{game_account_id}, {}, {}, {}, {}",
                quota.data_id, quota.version, quota.quantity, quota.last_update_time
            ),
        )
    }

    fn try_extend_jumping_character_creation_quota(
        &mut self,
        game_account_id: &Id128,
        item_instance_id: u64,
        item_data_id: u32,
    ) -> Result<u64, StoreError> {
        self.enter(
            "usp_TryExtendJumpingCharacterCreationQuota",
            format!("{game_account_id}, {item_instance_id:#x}, {item_data_id}"),
        )?;
        Ok(self.next_id)
    }

    fn update_lobby_service_state_to_item_consumption_try_state_extend_jumping_character_creation_quota(
        &mut self,
        service_id: u64,
        game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_UpdateLobbyServiceStateToItemConsumptionTryState_ExtendJumpingCharacterCreationQuota",
            format!("{service_id:#x}, {game_account_id}"),
        )
    }

    fn update_lobby_service_state_to_task_done_state_extend_jumping_character_creation_quota(
        &mut self,
        service_id: u64,
        game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_UpdateLobbyServiceStateToTaskDoneState_ExtendJumpingCharacterCreationQuota",
            format!("{service_id:#x}, {game_account_id}"),
        )
    }

    fn update_lobby_service_state_to_item_consumption_finish_state_extend_jumping_character_creation_quota(
        &mut self,
        service_id: u64,
        game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_UpdateLobbyServiceStateToItemConsumptionFinishState_ExtendJumpingCharacterCreationQuota",
            format!("{service_id:#x}, {game_account_id}"),
        )
    }

    fn finish_extend_jumping_character_creation_quota(
        &mut self,
        service_id: u64,
        game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_FinishExtendJumpingCharacterCreationQuota",
            format!("{service_id:#x}, {game_account_id}"),
        )
    }

    fn try_change_character_sex_service(
        &mut self,
        game_account_id: &Id128,
        pcid: u64,
        item_instance_id: u64,
        item_data_id: u32,
        new_sex: i8,
        new_appearance_data: &[u8],
    ) -> Result<u64, StoreError> {
        self.enter(
            "usp_TryChangeCharacterSexService",
            format!(
                "{game_account_id}, {pcid:#x}, {item_instance_id:#x}, {item_data_id}, {new_sex}, {}",
                new_appearance_data.len()
            ),
        )?;
        Ok(self.next_id)
    }

    fn update_lobby_service_state_to_item_consumption_try_state_change_character_sex_service(
        &mut self,
        service_id: u64,
        game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_UpdateLobbyServiceStateToItemConsumptionTryState_ChangeCharacterSexService",
            format!("{service_id:#x}, {game_account_id}"),
        )
    }

    fn update_lobby_service_state_to_task_done_state_change_character_sex_service(
        &mut self,
        service_id: u64,
        game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_UpdateLobbyServiceStateToTaskDoneState_ChangeCharacterSexService",
            format!("{service_id:#x}, {game_account_id}"),
        )
    }

    fn update_lobby_service_state_to_item_consumption_finish_state_change_character_sex_service(
        &mut self,
        service_id: u64,
        game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_UpdateLobbyServiceStateToItemConsumptionFinishState_ChangeCharacterSexService",
            format!("{service_id:#x}, {game_account_id}"),
        )
    }

    fn finish_change_character_sex_service(
        &mut self,
        service_id: u64,
        game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_FinishChangeCharacterSexService",
            format!("{service_id:#x}, {game_account_id}"),
        )
    }

    fn try_change_character_race_service(
        &mut self,
        game_account_id: &Id128,
        pcid: u64,
        item_instance_id: u64,
        item_data_id: u32,
        new_race: i8,
        new_sex: i8,
        new_appearance_data: &[u8],
    ) -> Result<u64, StoreError> {
        self.enter("usp_TryChangeCharacterRaceService", format!("{game_account_id}, {pcid:#x}, {item_instance_id:#x}, {item_data_id}, {new_race}, {new_sex}, {}", new_appearance_data.len()))?;
        Ok(self.next_id)
    }

    fn update_lobby_service_state_to_item_consumption_try_state_change_character_race_service(
        &mut self,
        service_id: u64,
        game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_UpdateLobbyServiceStateToItemConsumptionTryState_ChangeCharacterRaceService",
            format!("{service_id:#x}, {game_account_id}"),
        )
    }

    fn update_lobby_service_state_to_task_done_state_change_character_race_service(
        &mut self,
        service_id: u64,
        game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_UpdateLobbyServiceStateToTaskDoneState_ChangeCharacterRaceService",
            format!("{service_id:#x}, {game_account_id}"),
        )
    }

    fn update_lobby_service_state_to_item_consumption_finish_state_change_character_race_service(
        &mut self,
        service_id: u64,
        game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_UpdateLobbyServiceStateToItemConsumptionFinishState_ChangeCharacterRaceService",
            format!("{service_id:#x}, {game_account_id}"),
        )
    }

    fn finish_change_character_race_service(
        &mut self,
        service_id: u64,
        game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_FinishChangeCharacterRaceService",
            format!("{service_id:#x}, {game_account_id}"),
        )
    }

    fn write_user_rename_service_log(
        &mut self,
        game_account_id: &Id128,
        item_instance_id: u64,
        item_data_id: u32,
        old_user_name: &[u16],
        new_user_name: &[u16],
    ) -> Result<(), StoreError> {
        self.enter(
            "usp_WriteUserRenameServiceLog",
            format!(
                "{game_account_id}, {item_instance_id:#x}, {item_data_id}, {}, {}",
                String::from_utf16_lossy(old_user_name),
                String::from_utf16_lossy(new_user_name)
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acc() -> Id128 {
        Id128::from_halves(1, 2)
    }

    fn slot() -> Id128 {
        Id128::from_halves(3, 4)
    }

    fn failing(proc: &'static str, error: StoreError) -> MemoryCharacterStore {
        MemoryCharacterStore {
            fail: vec![(proc, error)],
            ..Default::default()
        }
    }

    #[test]
    fn zero_account_id_fails_before_the_call() {
        let mut s = MemoryCharacterStore::default();
        let z = Id128::ZERO;
        assert_eq!(LobbyDb::load_game_account(&mut s, &z), Err(0));
        assert_eq!(
            LobbyDb::update_game_account_time_based_play_info(&mut s, &z, &TimeBasedPlayInfoList::default()),
            Err(0)
        );
        assert_eq!(LobbyDb::load_character_list(&mut s, &z), Err(0));
        assert_eq!(LobbyDb::load_jumping_character_creation_quota(&mut s, &z), Err(0));
        assert_eq!(LobbyDb::load_game_accoun_exp_info(&mut s, &z), Err(0));
        assert_eq!(
            LobbyDb::register_game_account_exp_info(&mut s, &z, &ExpInfo::default()),
            Err(0)
        );
        assert_eq!(
            LobbyDb::update_game_account_exp_info(&mut s, &z, &ExpInfo::default()),
            Err(0)
        );
        assert_eq!(LobbyDb::load_game_account_content_quota_list(&mut s, &z), Err(0));
        assert_eq!(
            LobbyDb::update_game_account_content_quota(&mut s, &z, &[]),
            Err(0)
        );
        assert!(s.calls.is_empty());
    }

    #[test]
    fn dbrtn_and_call_failures_give_the_code() {
        let mut s = failing("usp_TryCharacterDeletion", StoreError::Dbrtn(7));
        assert_eq!(LobbyDb::try_character_deletion(&mut s, 1), Err(7));
        let mut s = failing("usp_TryCharacterDeletion", StoreError::Call);
        assert_eq!(LobbyDb::try_character_deletion(&mut s, 1), Err(0));
        let mut s = MemoryCharacterStore::default();
        assert_eq!(LobbyDb::try_character_deletion(&mut s, 1), Ok(()));
        assert_eq!(s.calls, vec!["usp_TryCharacterDeletion(0x1)"]);
    }

    #[test]
    fn load_game_account_gives_the_row_or_none() {
        let mut s = MemoryCharacterStore::default();
        assert_eq!(LobbyDb::load_game_account(&mut s, &acc()), Ok(None));
        s.game_account = Some(GameAccountDb {
            bot_score: 3,
            ..Default::default()
        });
        assert_eq!(
            LobbyDb::load_game_account(&mut s, &acc()).map(|r| r.map(|a| a.bot_score)),
            Ok(Some(3))
        );
    }

    #[test]
    fn time_based_play_info_calls_each_target_type_and_stops_at_failure() {
        let mut s = MemoryCharacterStore::default();
        assert_eq!(
            LobbyDb::update_game_account_time_based_play_info(
                &mut s,
                &acc(),
                &TimeBasedPlayInfoList::default()
            ),
            Ok(())
        );
        assert_eq!(s.calls.len(), 2);
        assert!(s.calls[1].contains(", 0, 1, "));
        let mut s = failing("usp_UpdateGameAccountTimeBasedPlayInfo", StoreError::Dbrtn(2));
        assert_eq!(
            LobbyDb::update_game_account_time_based_play_info(
                &mut s,
                &acc(),
                &TimeBasedPlayInfoList::default()
            ),
            Err(2)
        );
        assert_eq!(s.calls.len(), 1);
    }

    #[test]
    fn load_character_list_cuts_the_showcase() {
        let mut s = MemoryCharacterStore::default();
        let mut row = crate::character::tests::character(5, crate::character::CharacterState::IN_NORMAL).db;
        row.showcase = vec![1; 600];
        s.characters = vec![row];
        let rows = LobbyDb::load_character_list(&mut s, &acc()).unwrap_or_default();
        assert_eq!(rows[0].showcase.len(), SHOWCASE_COLUMN_SIZE);
    }

    #[test]
    fn load_game_world_cluster_clamps_max_player_count() {
        let mut s = MemoryCharacterStore {
            clusters: vec![
                GameWorldClusterDb {
                    max_player_count: 10001,
                    ..Default::default()
                },
                GameWorldClusterDb {
                    max_player_count: 10000,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let rows = LobbyDb::load_game_world_cluster(&mut s).unwrap_or_default();
        assert_eq!(rows[0].max_player_count, 10000);
        assert_eq!(rows[1].max_player_count, 10000);
        assert_eq!(LobbyDb::load_game_world(&mut s), Ok(vec![]));
    }

    #[test]
    fn try_character_creation_checks_each_parameter() {
        let mut s = MemoryCharacterStore {
            next_id: 0x77,
            ..Default::default()
        };
        let name: Vec<u16> = "ab".encode_utf16().collect();
        assert_eq!(
            LobbyDb::try_character_creation(&mut s, &Id128::ZERO, &slot(), 1, &name, 1),
            Err(0)
        );
        assert_eq!(
            LobbyDb::try_character_creation(&mut s, &acc(), &Id128::ZERO, 1, &name, 1),
            Err(0)
        );
        assert_eq!(
            LobbyDb::try_character_creation(&mut s, &acc(), &slot(), 0, &name, 1),
            Err(0)
        );
        assert!(s.calls.is_empty());
        assert_eq!(
            LobbyDb::try_character_creation(&mut s, &acc(), &slot(), 1, &name, 1),
            Ok(0x77)
        );
    }

    #[test]
    fn finish_character_creation_checks_each_parameter() {
        let mut s = MemoryCharacterStore::default();
        assert_eq!(
            LobbyDb::finish_character_creation(&mut s, 1, -1, 1, 0, false, &[1]),
            Err(0)
        );
        assert_eq!(
            LobbyDb::finish_character_creation(&mut s, 1, 0, 0, 0, false, &[1]),
            Err(0)
        );
        assert_eq!(
            LobbyDb::finish_character_creation(&mut s, 1, 0, 1, 0, false, &[]),
            Err(0)
        );
        assert!(s.calls.is_empty());
        assert_eq!(
            LobbyDb::finish_character_creation(&mut s, 1, 0, 1, 0, true, &[1]),
            Ok(())
        );
    }

    #[test]
    fn pcid_calls_have_no_parameter_check() {
        let mut s = MemoryCharacterStore {
            until: 99,
            ..Default::default()
        };
        assert_eq!(LobbyDb::check_validity_of_character_name(&mut s, &[]), Ok(()));
        assert_eq!(LobbyDb::cancel_character_creation(&mut s, 0), Ok(()));
        assert_eq!(LobbyDb::finish_character_deletion(&mut s, 0, 5), Ok(99));
        assert_eq!(LobbyDb::cancel_character_deletion(&mut s, 0), Ok(()));
        assert_eq!(LobbyDb::try_character_restoration(&mut s, 0), Ok(()));
        assert_eq!(LobbyDb::finish_character_restoration(&mut s, 0), Ok(()));
        assert_eq!(LobbyDb::expire_character_deletion_waiting(&mut s, 0), Ok(()));
        assert_eq!(LobbyDb::update_last_play_start(&mut s, 0, 1), Ok(()));
        assert_eq!(LobbyDb::finish_guild_registration(&mut s, 0), Ok(()));
        assert_eq!(LobbyDb::cancel_guild_registration(&mut s, 0), Ok(()));
        assert_eq!(LobbyDb::delete_guild(&mut s, 0, 1), Ok(()));
        assert_eq!(s.calls.len(), 11);
    }

    #[test]
    fn retrieve_expired_list_failure_gives_no_rows() {
        let mut s = MemoryCharacterStore {
            expired: vec![EndWaitDeletionInfo::default()],
            ..Default::default()
        };
        assert_eq!(
            LobbyDb::retrieve_expired_deletion_waiting_list(&mut s, 4).map(|r| r.len()),
            Ok(1)
        );
        s.fail = vec![("usp_RetrieveExpiredDeletionWaitingList", StoreError::Dbrtn(1))];
        assert_eq!(LobbyDb::retrieve_expired_deletion_waiting_list(&mut s, 4), Err(1));
    }

    #[test]
    fn update_character_data_and_level_check_parameters() {
        let mut s = MemoryCharacterStore::default();
        assert_eq!(LobbyDb::update_character_data(&mut s, 0, 0, 1, &[1]), Err(0));
        assert_eq!(LobbyDb::update_character_data(&mut s, 1, -1, 1, &[1]), Err(0));
        assert_eq!(LobbyDb::update_character_data(&mut s, 1, 0, 0, &[1]), Err(0));
        assert_eq!(LobbyDb::update_character_data(&mut s, 1, 0, 1, &[]), Err(0));
        assert_eq!(LobbyDb::update_character_level(&mut s, 0, 1), Err(0));
        assert_eq!(LobbyDb::update_character_level(&mut s, 1, 0), Err(0));
        assert!(s.calls.is_empty());
        assert_eq!(LobbyDb::update_character_data(&mut s, 1, 0, 1, &[1]), Ok(()));
        assert_eq!(LobbyDb::update_character_level(&mut s, 1, 1), Ok(()));
    }

    #[test]
    fn guild_calls_check_parameters() {
        let mut s = MemoryCharacterStore {
            next_id: 9,
            ..Default::default()
        };
        let n: Vec<u16> = "g".encode_utf16().collect();
        assert_eq!(LobbyDb::try_guild_registration(&mut s, 1, 0, 1, &n), Err(0));
        assert_eq!(LobbyDb::try_guild_registration(&mut s, 1, 1, 0, &n), Err(0));
        assert_eq!(LobbyDb::try_guild_registration(&mut s, 1, 1, 1, &[]), Err(0));
        assert_eq!(LobbyDb::try_rename_guild(&mut s, 1, 0, &[], 0), Err(0));
        assert_eq!(LobbyDb::finish_rename_guild(&mut s, 0, 1), Err(0));
        assert_eq!(LobbyDb::cancel_rename_guild(&mut s, 0), Err(0));
        assert!(s.calls.is_empty());
        assert_eq!(LobbyDb::try_guild_registration(&mut s, 1, 1, 1, &n), Ok(9));
        assert_eq!(LobbyDb::try_rename_guild(&mut s, 1, 0, &n, 0), Ok(9));
        assert_eq!(LobbyDb::finish_rename_guild(&mut s, 1, 1), Ok(()));
        assert_eq!(LobbyDb::cancel_rename_guild(&mut s, 1), Ok(()));
    }

    #[test]
    fn jumping_quota_rejects_more_than_one_row() {
        let mut s = MemoryCharacterStore::default();
        assert_eq!(
            LobbyDb::load_jumping_character_creation_quota(&mut s, &acc()),
            Ok(JumpingCharacterCreationQuota::default())
        );
        let q = JumpingCharacterCreationQuota {
            creation_quota: 2,
            creation_count: 1,
        };
        s.quota = vec![q];
        assert_eq!(
            LobbyDb::load_jumping_character_creation_quota(&mut s, &acc()),
            Ok(q)
        );
        s.quota = vec![q, q];
        assert_eq!(
            LobbyDb::load_jumping_character_creation_quota(&mut s, &acc()),
            Err(0)
        );
    }

    #[test]
    fn bind_slot_and_jumping_state_select_the_procedure() {
        let mut s = MemoryCharacterStore::default();
        assert_eq!(LobbyDb::bind_character_slot(&mut s, 1, &Id128::ZERO), Err(0));
        assert_eq!(LobbyDb::bind_character_slot(&mut s, 1, &slot()), Ok(()));
        assert_eq!(
            LobbyDb::update_jumping_character_state_complete(&mut s, 1, true),
            Ok(())
        );
        assert_eq!(
            LobbyDb::update_jumping_character_state_complete(&mut s, 1, false),
            Ok(())
        );
        assert!(s.calls[1].starts_with("usp_UpdateJumpingCharacterStateComplete("));
        assert!(s.calls[2].starts_with("usp_UpdateJumpingCharacterStateCompleteWithoutQuota("));
        let mut s = failing("usp_UpdateJumpingCharacterStateComplete", StoreError::Call);
        assert_eq!(
            LobbyDb::update_jumping_character_state_complete(&mut s, 1, true),
            Err(0)
        );
    }

    #[test]
    fn exp_calls_check_negative_fields() {
        let mut s = MemoryCharacterStore {
            exp: Some(ExpInfo::default()),
            ..Default::default()
        };
        let neg = |f: fn(&mut ExpInfo)| {
            let mut e = ExpInfo::default();
            f(&mut e);
            e
        };
        assert_eq!(
            LobbyDb::register_game_account_exp_info(&mut s, &acc(), &neg(|e| e.exp = -1)),
            Err(0)
        );
        assert_eq!(
            LobbyDb::register_game_account_exp_info(&mut s, &acc(), &neg(|e| e.exp_quota_per_day = -1)),
            Err(0)
        );
        assert_eq!(
            LobbyDb::register_game_account_exp_info(&mut s, &acc(), &neg(|e| e.last_update_time = -1)),
            Err(0)
        );
        assert!(s.calls.is_empty());
        assert_eq!(
            LobbyDb::register_game_account_exp_info(&mut s, &acc(), &ExpInfo::default()),
            Ok(())
        );
        assert_eq!(
            LobbyDb::update_game_account_exp_info(&mut s, &acc(), &neg(|e| e.exp = -1)),
            Ok(())
        );
        assert_eq!(
            LobbyDb::load_game_accoun_exp_info(&mut s, &acc()),
            Ok(Some(ExpInfo::default()))
        );
    }

    #[test]
    fn content_quota_calls_each_entry_and_stops_at_failure() {
        let mut s = MemoryCharacterStore::default();
        let q = [AccountContentQuota::default(); 3];
        assert_eq!(
            LobbyDb::update_game_account_content_quota(&mut s, &acc(), &q),
            Ok(())
        );
        assert_eq!(s.calls.len(), 3);
        assert_eq!(
            LobbyDb::load_game_account_content_quota_list(&mut s, &acc()),
            Ok(vec![])
        );
        let mut s = failing("usp_UpdateGameAccountContentQuota", StoreError::Dbrtn(4));
        assert_eq!(
            LobbyDb::update_game_account_content_quota(&mut s, &acc(), &q),
            Err(4)
        );
        assert_eq!(s.calls.len(), 1);
    }

    #[test]
    fn call_run_gives_the_value() {
        let mut s = MemoryCharacterStore {
            next_id: 5,
            until: 6,
            ..Default::default()
        };
        let name: Vec<u16> = "ab".encode_utf16().collect();
        let create = LobbyDbCall::TryCharacterCreation {
            game_account_id: acc(),
            slotid: slot(),
            wid: 1,
            name,
            right: 1,
        };
        assert_eq!(create.run(&mut s), Ok(DbOut::Id(5)));
        assert_eq!(
            LobbyDbCall::FinishCharacterDeletion { pcid: 1, remain: 2 }.run(&mut s),
            Ok(DbOut::Until(6))
        );
        assert_eq!(
            LobbyDbCall::CancelCharacterCreation { pcid: 1 }.run(&mut s),
            Ok(DbOut::None)
        );
    }

    #[test]
    fn extend_jumping_character_creation_quota_calls_run() {
        let mut s = MemoryCharacterStore {
            next_id: 0x55,
            ..Default::default()
        };
        let call = LobbyDbCall::TryExtendJumpingCharacterCreationQuota {
            game_account_id: acc(),
            item_instance_id: 2,
            item_data_id: 3,
        };
        assert_eq!(call.run(&mut s), Ok(DbOut::Id(0x55)));
        let steps = [
            LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionTryStateExtendJumpingCharacterCreationQuota {
                service_id: 0x55,
                game_account_id: acc(),
            },
            LobbyDbCall::UpdateLobbyServiceStateToTaskDoneStateExtendJumpingCharacterCreationQuota {
                service_id: 0x55,
                game_account_id: acc(),
            },
            LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionFinishStateExtendJumpingCharacterCreationQuota {
                service_id: 0x55,
                game_account_id: acc(),
            },
            LobbyDbCall::FinishExtendJumpingCharacterCreationQuota {
                service_id: 0x55,
                game_account_id: acc(),
            },
        ];
        for step in &steps {
            assert_eq!(step.run(&mut s), Ok(DbOut::None));
        }
        assert_eq!(s.calls.len(), 5);
        assert_eq!(
            s.calls[0],
            format!("usp_TryExtendJumpingCharacterCreationQuota({}, 0x2, 3)", acc())
        );
        assert_eq!(
            s.calls[4],
            format!("usp_FinishExtendJumpingCharacterCreationQuota(0x55, {})", acc())
        );
        let mut s = failing(
            "usp_FinishExtendJumpingCharacterCreationQuota",
            StoreError::Dbrtn(4),
        );
        assert_eq!(steps[3].run(&mut s), Err(4));
        let mut s = failing("usp_TryExtendJumpingCharacterCreationQuota", StoreError::Call);
        assert_eq!(call.run(&mut s), Err(0));
    }

    #[test]
    fn change_character_sex_and_race_calls_run() {
        let mut s = MemoryCharacterStore {
            next_id: 0x66,
            ..Default::default()
        };
        let sex = LobbyDbCall::TryChangeCharacterSexService {
            game_account_id: acc(),
            pcid: 7,
            item_instance_id: 2,
            item_data_id: 3,
            new_sex: 1,
            new_appearance_data: vec![1, 2, 3],
        };
        let race = LobbyDbCall::TryChangeCharacterRaceService {
            game_account_id: acc(),
            pcid: 7,
            item_instance_id: 2,
            item_data_id: 3,
            new_race: 4,
            new_sex: 1,
            new_appearance_data: vec![1, 2],
        };
        assert_eq!(sex.run(&mut s), Ok(DbOut::Id(0x66)));
        assert_eq!(race.run(&mut s), Ok(DbOut::Id(0x66)));
        let steps = [
            LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionTryStateChangeCharacterSexService {
                service_id: 0x66,
                game_account_id: acc(),
            },
            LobbyDbCall::UpdateLobbyServiceStateToTaskDoneStateChangeCharacterSexService {
                service_id: 0x66,
                game_account_id: acc(),
            },
            LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionFinishStateChangeCharacterSexService {
                service_id: 0x66,
                game_account_id: acc(),
            },
            LobbyDbCall::FinishChangeCharacterSexService {
                service_id: 0x66,
                game_account_id: acc(),
            },
            LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionTryStateChangeCharacterRaceService {
                service_id: 0x66,
                game_account_id: acc(),
            },
            LobbyDbCall::UpdateLobbyServiceStateToTaskDoneStateChangeCharacterRaceService {
                service_id: 0x66,
                game_account_id: acc(),
            },
            LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionFinishStateChangeCharacterRaceService {
                service_id: 0x66,
                game_account_id: acc(),
            },
            LobbyDbCall::FinishChangeCharacterRaceService {
                service_id: 0x66,
                game_account_id: acc(),
            },
        ];
        for step in &steps {
            assert_eq!(step.run(&mut s), Ok(DbOut::None));
        }
        assert_eq!(s.calls.len(), 10);
        assert_eq!(
            s.calls[0],
            format!("usp_TryChangeCharacterSexService({}, 0x7, 0x2, 3, 1, 3)", acc())
        );
        assert_eq!(
            s.calls[1],
            format!(
                "usp_TryChangeCharacterRaceService({}, 0x7, 0x2, 3, 4, 1, 2)",
                acc()
            )
        );
        assert_eq!(
            s.calls[5],
            format!("usp_FinishChangeCharacterSexService(0x66, {})", acc())
        );
        assert_eq!(
            s.calls[9],
            format!("usp_FinishChangeCharacterRaceService(0x66, {})", acc())
        );
        let mut s = failing("usp_TryChangeCharacterSexService", StoreError::Call);
        assert_eq!(sex.run(&mut s), Err(0));
        let mut s = failing("usp_FinishChangeCharacterRaceService", StoreError::Dbrtn(4));
        assert_eq!(steps[7].run(&mut s), Err(4));
    }

    #[test]
    fn write_user_rename_service_log_runs() {
        let call = LobbyDbCall::WriteUserRenameServiceLog {
            game_account_id: acc(),
            item_instance_id: 2,
            item_data_id: 3,
            old_user_name: "old".encode_utf16().collect(),
            new_user_name: "new".encode_utf16().collect(),
        };
        let mut s = MemoryCharacterStore::default();
        assert_eq!(call.run(&mut s), Ok(DbOut::None));
        assert_eq!(
            s.calls,
            [format!(
                "usp_WriteUserRenameServiceLog({}, 0x2, 3, old, new)",
                acc()
            )]
        );
        let mut s = failing("usp_WriteUserRenameServiceLog", StoreError::Dbrtn(5));
        assert_eq!(call.run(&mut s), Err(5));
    }
}
