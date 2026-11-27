//! The database calls. C++ file: `LobbyDB.cpp`.
//!
//! The C++ calls the database from the handler thread and waits. The Rust core pushes a [`Job`]. The job pool
//! runs it on a [`LobbyStore`].

use contract::service::JobRunner;

use crate::character::CharacterDb;
use crate::cli_session::{ExpInfo, JumpingCharacterCreationQuota};
use crate::lobby_db_call::{
    AccountContentQuota, EndWaitDeletionInfo, GameAccountDb, GameWorldClusterDb, GameWorldDb,
    TimeBasedPlayInfo,
};
use crate::{Job, LobbyDaemon, Msg};
use bloodlib::string_util::Id128;

/// A failure of a store call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// The procedure gave a result code that is not 0. PDB: the `dbrtn` output parameter.
    #[error("db return code {0}")]
    Dbrtn(i32),
    /// The call did not run (for example no connection). PDB: the `false` result.
    #[error("db call fail")]
    Call,
}

/// The database of the LobbyDaemon. PDB: the static functions of `LobbyDB`.
///
/// A call may block. Only a [`JobRunner`] calls this trait.
pub trait LobbyStore: Send + 'static {
    /// PDB: `LobbyDB::UpdateLastLogout` (LobbyDaemon 0xa1580).
    fn update_last_logout(&mut self, game_account_id: &Id128, bot_score: i32) -> Result<(), StoreError>;

    /// PDB: `LobbyDB::UpdateLastPlayEnd` (LobbyDaemon 0xa5690).
    fn update_last_play_end(&mut self, pcid: u64) -> Result<(), StoreError>;

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::load_game_account`]: `usp_LoadGameAccount`. The default gives
    /// [`StoreError::Call`] (no database).
    fn load_game_account(&mut self, _game_account_id: &Id128) -> Result<Option<GameAccountDb>, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_game_account_time_based_play_info`]: `usp_UpdateGameAccountTimeBasedPlayInfo`. The default gives
    /// [`StoreError::Call`] (no database).
    fn update_game_account_time_based_play_info(
        &mut self,
        _game_account_id: &Id128,
        _target_type: i8,
        _info: &TimeBasedPlayInfo,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::load_character_list`]: `usp_LoadCharacterList`. The default gives
    /// [`StoreError::Call`] (no database).
    fn load_character_list(&mut self, _game_account_id: &Id128) -> Result<Vec<CharacterDb>, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::load_game_world_cluster`]: `usp_LoadGameWorldCluster`. The default gives
    /// [`StoreError::Call`] (no database).
    fn load_game_world_cluster(&mut self) -> Result<Vec<GameWorldClusterDb>, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::load_game_world`]: `usp_LoadGameWorld`. The default gives
    /// [`StoreError::Call`] (no database).
    fn load_game_world(&mut self) -> Result<Vec<GameWorldDb>, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::check_validity_of_character_name`]: `usp_CheckValidityOfCharacterName`. The default gives
    /// [`StoreError::Call`] (no database).
    fn check_validity_of_character_name(&mut self, _name: &[u16]) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::try_character_creation`]: `usp_TryCharacterCreation`. The default gives
    /// [`StoreError::Call`] (no database).
    fn try_character_creation(
        &mut self,
        _game_account_id: &Id128,
        _slotid: &Id128,
        _wid: i16,
        _name: &[u16],
        _right: i8,
    ) -> Result<u64, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::finish_character_creation`]: `usp_FinishCharacterCreation`. The default gives
    /// [`StoreError::Call`] (no database).
    fn finish_character_creation(
        &mut self,
        _pcid: u64,
        _job: i16,
        _level: i16,
        _jumping_character_state: i8,
        _consumption_jumping_character_creation_quota: bool,
        _showcase: &[u8],
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::cancel_character_creation`]: `usp_CancelCharacterCreation`. The default gives
    /// [`StoreError::Call`] (no database).
    fn cancel_character_creation(&mut self, _pcid: u64) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::try_character_deletion`]: `usp_TryCharacterDeletion`. The default gives
    /// [`StoreError::Call`] (no database).
    fn try_character_deletion(&mut self, _pcid: u64) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::finish_character_deletion`]: `usp_FinishCharacterDeletion`. The default gives
    /// [`StoreError::Call`] (no database).
    fn finish_character_deletion(&mut self, _pcid: u64, _remain: i32) -> Result<i64, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::cancel_character_deletion`]: `usp_CancelCharacterDeletion`. The default gives
    /// [`StoreError::Call`] (no database).
    fn cancel_character_deletion(&mut self, _pcid: u64) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::try_character_restoration`]: `usp_TryCharacterRestoration`. The default gives
    /// [`StoreError::Call`] (no database).
    fn try_character_restoration(&mut self, _pcid: u64) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::finish_character_restoration`]: `usp_FinishCharacterRestoration`. The default gives
    /// [`StoreError::Call`] (no database).
    fn finish_character_restoration(&mut self, _pcid: u64) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::retrieve_expired_deletion_waiting_list`]: `usp_RetrieveExpiredDeletionWaitingList`. The default gives
    /// [`StoreError::Call`] (no database).
    fn retrieve_expired_deletion_waiting_list(
        &mut self,
        _concurrent_processing_count: i32,
    ) -> Result<Vec<EndWaitDeletionInfo>, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::expire_character_deletion_waiting`]: `usp_ExpireCharacterDeletionWaiting`. The default gives
    /// [`StoreError::Call`] (no database).
    fn expire_character_deletion_waiting(&mut self, _pcid: u64) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_last_play_start`]: `usp_UpdateLastPlayStart`. The default gives
    /// [`StoreError::Call`] (no database).
    fn update_last_play_start(&mut self, _pcid: u64, _ipv4: u32) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_character_data`]: `usp_UpdateCharacterData`. The default gives
    /// [`StoreError::Call`] (no database).
    fn update_character_data(
        &mut self,
        _pcid: u64,
        _job: i16,
        _level: i16,
        _showcase: &[u8],
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_character_level`]: `usp_UpdateCharacterLevel`. The default gives
    /// [`StoreError::Call`] (no database).
    fn update_character_level(&mut self, _pcid: u64, _level: i16) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::try_guild_registration`]: `usp_TryGuildRegistration`. The default gives
    /// [`StoreError::Call`] (no database).
    fn try_guild_registration(
        &mut self,
        _cluster_id: i16,
        _wid: i16,
        _guild_type: i8,
        _guildname: &[u16],
    ) -> Result<u64, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::finish_guild_registration`]: `usp_FinishGuildRegistration`. The default gives
    /// [`StoreError::Call`] (no database).
    fn finish_guild_registration(&mut self, _guildid: u64) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::cancel_guild_registration`]: `usp_CancelGuildRegistration`. The default gives
    /// [`StoreError::Call`] (no database).
    fn cancel_guild_registration(&mut self, _guildid: u64) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::delete_guild`]: `usp_DeleteGuild`. The default gives
    /// [`StoreError::Call`] (no database).
    fn delete_guild(&mut self, _guildid: u64, _reuse_limit_duration: i32) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::try_rename_guild`]: `usp_TryRenameGuild`. The default gives
    /// [`StoreError::Call`] (no database).
    fn try_rename_guild(
        &mut self,
        _guildid: u64,
        _rename_guild_type: i32,
        _new_guildname: &[u16],
        _reuse_limit_duration: i32,
    ) -> Result<u64, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::finish_rename_guild`]: `usp_FinishRenameGuild`. The default gives
    /// [`StoreError::Call`] (no database).
    fn finish_rename_guild(&mut self, _guild_id: u64, _renamekey: u64) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::cancel_rename_guild`]: `usp_CancelRenameGuild`. The default gives
    /// [`StoreError::Call`] (no database).
    fn cancel_rename_guild(&mut self, _rename_key: u64) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::load_jumping_character_creation_quota`]: `usp_LoadJumpingCharacterCreationQuota`. The default gives
    /// [`StoreError::Call`] (no database).
    fn load_jumping_character_creation_quota(
        &mut self,
        _game_account_id: &Id128,
    ) -> Result<Vec<JumpingCharacterCreationQuota>, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::bind_character_slot`]: `usp_BindCharacterSlot`. The default gives
    /// [`StoreError::Call`] (no database).
    fn bind_character_slot(&mut self, _pcid: u64, _slotid: &Id128) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_jumping_character_state_complete`]: `usp_UpdateJumpingCharacterStateComplete` or `usp_UpdateJumpingCharacterStateCompleteWithoutQuota`. The default gives
    /// [`StoreError::Call`] (no database).
    fn update_jumping_character_state_complete(
        &mut self,
        _pcid: u64,
        _with_creation_quota: bool,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::load_game_accoun_exp_info`]: `usp_LoadGameAccountExp`. The default gives
    /// [`StoreError::Call`] (no database).
    fn load_game_account_exp_info(
        &mut self,
        _game_account_id: &Id128,
    ) -> Result<Option<ExpInfo>, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::register_game_account_exp_info`]: `usp_InsertGameAccountExp`. The default gives
    /// [`StoreError::Call`] (no database).
    fn register_game_account_exp_info(
        &mut self,
        _game_account_id: &Id128,
        _info: &ExpInfo,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_game_account_exp_info`]: `usp_UpdateGameAccountExp`. The default gives
    /// [`StoreError::Call`] (no database).
    fn update_game_account_exp_info(
        &mut self,
        _game_account_id: &Id128,
        _info: &ExpInfo,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::load_game_account_content_quota_list`]: `usp_LoadGameAccountContentQuota`. The default gives
    /// [`StoreError::Call`] (no database).
    fn load_game_account_content_quota_list(
        &mut self,
        _game_account_id: &Id128,
    ) -> Result<Vec<AccountContentQuota>, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_game_account_content_quota`]: `usp_UpdateGameAccountContentQuota`. The default gives
    /// [`StoreError::Call`] (no database).
    fn update_game_account_content_quota(
        &mut self,
        _game_account_id: &Id128,
        _quota: &AccountContentQuota,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::try_extend_jumping_character_creation_quota`]: `usp_TryExtendJumpingCharacterCreationQuota`. It gives the new service id. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xb2e40). The procedure name is a guess from the function name.
    fn try_extend_jumping_character_creation_quota(
        &mut self,
        _game_account_id: &Id128,
        _item_instance_id: u64,
        _item_data_id: u32,
    ) -> Result<u64, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_lobby_service_state_to_item_consumption_try_state_extend_jumping_character_creation_quota`]: `usp_UpdateLobbyServiceStateToItemConsumptionTryState_ExtendJumpingCharacterCreationQuota`. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xb33e0). The procedure name is a guess from the function name.
    fn update_lobby_service_state_to_item_consumption_try_state_extend_jumping_character_creation_quota(
        &mut self,
        _service_id: u64,
        _game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_lobby_service_state_to_task_done_state_extend_jumping_character_creation_quota`]: `usp_UpdateLobbyServiceStateToTaskDoneState_ExtendJumpingCharacterCreationQuota`. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xb3910). The procedure name is a guess from the function name.
    fn update_lobby_service_state_to_task_done_state_extend_jumping_character_creation_quota(
        &mut self,
        _service_id: u64,
        _game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_lobby_service_state_to_item_consumption_finish_state_extend_jumping_character_creation_quota`]: `usp_UpdateLobbyServiceStateToItemConsumptionFinishState_ExtendJumpingCharacterCreationQuota`. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xb3e40). The procedure name is a guess from the function name.
    fn update_lobby_service_state_to_item_consumption_finish_state_extend_jumping_character_creation_quota(
        &mut self,
        _service_id: u64,
        _game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::finish_extend_jumping_character_creation_quota`]: `usp_FinishExtendJumpingCharacterCreationQuota`. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xb4370). The procedure name is a guess from the function name.
    fn finish_extend_jumping_character_creation_quota(
        &mut self,
        _service_id: u64,
        _game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::try_change_character_sex_service`]: `usp_TryChangeCharacterSexService`. It gives the new service id. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xabdc0). The procedure name is a guess from the function name.
    fn try_change_character_sex_service(
        &mut self,
        _game_account_id: &Id128,
        _pcid: u64,
        _item_instance_id: u64,
        _item_data_id: u32,
        _new_sex: i8,
        _new_appearance_data: &[u8],
    ) -> Result<u64, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_lobby_service_state_to_item_consumption_try_state_change_character_sex_service`]: `usp_UpdateLobbyServiceStateToItemConsumptionTryState_ChangeCharacterSexService`. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xac5c0). The procedure name is a guess from the function name.
    fn update_lobby_service_state_to_item_consumption_try_state_change_character_sex_service(
        &mut self,
        _service_id: u64,
        _game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_lobby_service_state_to_task_done_state_change_character_sex_service`]: `usp_UpdateLobbyServiceStateToTaskDoneState_ChangeCharacterSexService`. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xac880). The procedure name is a guess from the function name.
    fn update_lobby_service_state_to_task_done_state_change_character_sex_service(
        &mut self,
        _service_id: u64,
        _game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_lobby_service_state_to_item_consumption_finish_state_change_character_sex_service`]: `usp_UpdateLobbyServiceStateToItemConsumptionFinishState_ChangeCharacterSexService`. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xacb40). The procedure name is a guess from the function name.
    fn update_lobby_service_state_to_item_consumption_finish_state_change_character_sex_service(
        &mut self,
        _service_id: u64,
        _game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::finish_change_character_sex_service`]: `usp_FinishChangeCharacterSexService`. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xace00). The procedure name is a guess from the function name.
    fn finish_change_character_sex_service(
        &mut self,
        _service_id: u64,
        _game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::try_change_character_race_service`]: `usp_TryChangeCharacterRaceService`. It gives the new service id. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xad650). The procedure name is a guess from the function name.
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    fn try_change_character_race_service(
        &mut self,
        _game_account_id: &Id128,
        _pcid: u64,
        _item_instance_id: u64,
        _item_data_id: u32,
        _new_race: i8,
        _new_sex: i8,
        _new_appearance_data: &[u8],
    ) -> Result<u64, StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_lobby_service_state_to_item_consumption_try_state_change_character_race_service`]: `usp_UpdateLobbyServiceStateToItemConsumptionTryState_ChangeCharacterRaceService`. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xadf10). The procedure name is a guess from the function name.
    fn update_lobby_service_state_to_item_consumption_try_state_change_character_race_service(
        &mut self,
        _service_id: u64,
        _game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_lobby_service_state_to_task_done_state_change_character_race_service`]: `usp_UpdateLobbyServiceStateToTaskDoneState_ChangeCharacterRaceService`. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xae1d0). The procedure name is a guess from the function name.
    fn update_lobby_service_state_to_task_done_state_change_character_race_service(
        &mut self,
        _service_id: u64,
        _game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::update_lobby_service_state_to_item_consumption_finish_state_change_character_race_service`]: `usp_UpdateLobbyServiceStateToItemConsumptionFinishState_ChangeCharacterRaceService`. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xae490). The procedure name is a guess from the function name.
    fn update_lobby_service_state_to_item_consumption_finish_state_change_character_race_service(
        &mut self,
        _service_id: u64,
        _game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::finish_change_character_race_service`]: `usp_FinishChangeCharacterRaceService`. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xae750). The procedure name is a guess from the function name.
    fn finish_change_character_race_service(
        &mut self,
        _service_id: u64,
        _game_account_id: &Id128,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    /// The SQL call of [`crate::lobby_db_call::LobbyDb::write_user_rename_service_log`]: `usp_WriteUserRenameServiceLog`. The
    /// default gives [`StoreError::Call`] (no database).
    // ❓ The C++ `LobbyDB` function is a LIFT_STUB (0xb2750). The procedure name is a guess from the function name.
    fn write_user_rename_service_log(
        &mut self,
        _game_account_id: &Id128,
        _item_instance_id: u64,
        _item_data_id: u32,
        _old_user_name: &[u16],
        _new_user_name: &[u16],
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }
}

/// Runs the jobs of the LobbyDaemon on one store.
#[derive(Debug)]
pub struct LobbyDbRunner<S> {
    /// The store. The host makes one for each pool thread.
    pub store: S,
}

impl<S: LobbyStore> JobRunner<LobbyDaemon> for LobbyDbRunner<S> {
    fn run(&mut self, job: Job) -> Option<Msg> {
        match job {
            Job::UpdateLastLogout {
                game_account_id,
                bot_score,
            } => {
                // PARITY: `CliSession::logout` (0x34750) does not use the result.
                // LIFT: the log is new. The C++ has no log at this point.
                if let Err(error) = self.store.update_last_logout(&game_account_id, bot_score) {
                    tracing::error!(%error, "update last logout fail");
                }
                None
            }
            Job::UpdateLastPlayEnd { pcid } => {
                if let Err(error) = self.store.update_last_play_end(pcid) {
                    let dbrtn = if let StoreError::Dbrtn(n) = error { n } else { 0 };
                    tracing::error!(dbrtn, pcid, "[pc], end game-world play exception; update db fail");
                }
                None
            }
            Job::LobbyDb { reply, call } => {
                let outcome = call.run(&mut self.store);
                reply.map(|reply| Msg::LobbyDbDone { reply, outcome })
            }
            Job::GamedDb { call, log } => {
                log.done(&call.run(&mut self.store));
                None
            }
            Job::GamedDbReply { call, reply } => Some(Msg::GamedDbDone {
                reply,
                outcome: call.run(&mut self.store),
            }),
        }
    }
}

/// A store in memory. It is for tests and for a run with no database.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryLobbyStore {
    /// Each `update_last_logout` call, in sequence.
    pub last_logout: Vec<(Id128, i32)>,
    /// Each `update_last_play_end` call, in sequence.
    pub last_play_end: Vec<u64>,
    /// If set, each call fails with this error.
    pub fail: Option<StoreError>,
}

impl LobbyStore for MemoryLobbyStore {
    fn update_last_logout(&mut self, game_account_id: &Id128, bot_score: i32) -> Result<(), StoreError> {
        self.fail.map_or(Ok(()), Err)?;
        self.last_logout.push((*game_account_id, bot_score));
        Ok(())
    }

    fn update_last_play_end(&mut self, pcid: u64) -> Result<(), StoreError> {
        self.fail.map_or(Ok(()), Err)?;
        self.last_play_end.push(pcid);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_update_last_logout_writes_store() {
        let mut runner = LobbyDbRunner {
            store: MemoryLobbyStore::default(),
        };
        let id = Id128::from_halves(7, 9);
        assert_eq!(
            runner.run(Job::UpdateLastLogout {
                game_account_id: id,
                bot_score: 3
            }),
            None
        );
        assert_eq!(runner.run(Job::UpdateLastPlayEnd { pcid: 0x11 }), None);
        assert_eq!(runner.store.last_logout, vec![(id, 3)]);
        assert_eq!(runner.store.last_play_end, vec![0x11]);
    }

    #[test]
    fn run_store_failure_gives_no_message() {
        let mut runner = LobbyDbRunner {
            store: MemoryLobbyStore {
                fail: Some(StoreError::Dbrtn(5)),
                ..Default::default()
            },
        };
        assert_eq!(
            runner.run(Job::UpdateLastLogout {
                game_account_id: Id128::ZERO,
                bot_score: 0
            }),
            None
        );
        assert_eq!(runner.run(Job::UpdateLastPlayEnd { pcid: 1 }), None);
        assert!(runner.store.last_logout.is_empty());
        assert!(runner.store.last_play_end.is_empty());
    }
}
