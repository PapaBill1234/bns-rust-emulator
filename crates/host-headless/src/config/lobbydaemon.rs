//! The `[daemon]` section of `lobbydaemon.toml`.
//!
//! PDB: `LobbyConfig::_Def` (bns-lift `src/Server/LobbyDaemon/LobbyConfigDef.cpp`). Each field is one row of
//! the C++ table: the PDB member name in Rust case, the C++ key as the TOML key and
//! the C++ default. The doc line gives the C++ description text.

use std::net::Ipv4Addr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// PDB: `LobbyConfig`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct LobbyDaemonSection {
    // ---- path ----
    /// PDB: `LobbyConfig::_rootPath`. C++ text: "full root path".
    #[serde(rename = "root-path")]
    pub root_path: PathBuf,
    /// PDB: `LobbyConfig::_logPath`. C++ text: "full log path".
    #[serde(rename = "log-path")]
    pub log_path: PathBuf,
    /// PDB: `LobbyConfig::_configPath`. C++ text: "full config path".
    #[serde(rename = "config-path")]
    pub config_path: PathBuf,
    /// PDB: `LobbyConfig::_dataPath`. C++ text: "full data path".
    #[serde(rename = "data-path")]
    pub data_path: PathBuf,
    // ---- certification ----
    /// PDB: `LobbyConfig::_certFile`. C++ text: "certification file path".
    #[serde(rename = "cert")]
    pub cert_file: String,
    // ---- system configuration ----
    /// PDB: `LobbyConfig::_workerThreadCount`. C++ text: "0 is system recommend".
    #[serde(rename = "worker-thread")]
    pub worker_thread_count: i32,
    /// PDB: `LobbyConfig::_dumpType`. C++ text: "0: no dump, 1: minimal dump(default), 2: full dump".
    #[serde(rename = "dump-type")]
    pub dump_type: i32,
    /// PDB: `LobbyConfig::_timerInterval`. C++ text: "interval of timer(msec)".
    #[serde(rename = "timer-interval")]
    pub timer_interval: i32,
    /// PDB: `LobbyConfig::_timerMaxTime`. C++ text: "max time of timer(sec)".
    #[serde(rename = "timer-max-time")]
    pub timer_max_time: i32,
    /// PDB: `LobbyConfig::_reuseWaitTime`. C++ text: "msec. for debugging. 0 means pool object be reused immediately. caution, in service mode, pool object do not wait for reuse".
    #[serde(rename = "wait-time-for-reuse-pool-object")]
    pub reuse_wait_time: i32,
    /// PDB: `LobbyConfig::_reservedMinLobbyGateWidRange`. C++ text: "min. of reserved lobby-gate world id range".
    #[serde(rename = "reserved-lobby-gate-wid-range-min")]
    pub reserved_min_lobby_gate_wid_range: i32,
    /// PDB: `LobbyConfig::_reservedMaxLobbyGateWidRange`. C++ text: "max. of reserved lobby-gate world id range".
    #[serde(rename = "reserved-lobby-gate-wid-range-max")]
    pub reserved_max_lobby_gate_wid_range: i32,
    /// PDB: `LobbyConfig::_reservedMinGameWorldWidRange`. C++ text: "min. of reserved game-world world id range".
    #[serde(rename = "reserved-game-world-wid-range-min")]
    pub reserved_min_game_world_wid_range: i32,
    /// PDB: `LobbyConfig::_reservedMaxGameWorldWidRange`. C++ text: "max. of reserved game-world world id range".
    #[serde(rename = "reserved-game-world-wid-range-max")]
    pub reserved_max_game_world_wid_range: i32,
    /// PDB: `LobbyConfig::_reservedMinInfoGateWidRange`. C++ text: "min. of reserved info-gate world id range".
    #[serde(rename = "reserved-info-gate-wid-range-min")]
    pub reserved_min_info_gate_wid_range: i32,
    /// PDB: `LobbyConfig::_reservedMaxInfoGateWidRange`. C++ text: "max. of reserved info-gate world id range".
    #[serde(rename = "reserved-info-gate-wid-range-max")]
    pub reserved_max_info_gate_wid_range: i32,
    /// PDB: `LobbyConfig::_typeForFailedEventObjectLog`. C++ text: "event object bit flag for writing failed event object log, 3:session, 5:timer. default 40(101000 session and timer)".
    #[serde(rename = "type-for-failed-event-object-log")]
    pub type_for_failed_event_object_log: i32,
    // ---- session configuration ----
    /// PDB: `LobbyConfig::_maxNPSessionCount`. C++ text: "0 means default internal session count".
    #[serde(rename = "max-np-session-count")]
    pub max_np_session_count: i32,
    /// PDB: `LobbyConfig::_maxLobbyGateSessionCount`. C++ text: "0 means default internal session count".
    #[serde(rename = "max-lobby-gate-session-count")]
    pub max_lobby_gate_session_count: i32,
    /// PDB: `LobbyConfig::_maxInfoGateSessionCount`. C++ text: "0 means default internal session count".
    #[serde(rename = "max-info-gate-session-count")]
    pub max_info_gate_session_count: i32,
    /// PDB: `LobbyConfig::_maxGameWorldSessionCount`. C++ text: "0 means default internal session count".
    #[serde(rename = "max-game-world-session-count")]
    pub max_game_world_session_count: i32,
    /// PDB: `LobbyConfig::_maxManageSessionCount`. C++ text: "0 means default manage session count".
    #[serde(rename = "max-management-session-count")]
    pub max_manage_session_count: i32,
    /// PDB: `LobbyConfig::_maxPostOfficeSessionCount`. C++ text: "0 means default internal session count".
    #[serde(rename = "max-postoffice-session-count")]
    pub max_post_office_session_count: i32,
    // ---- network configuration ----
    /// PDB: `LobbyConfig::_npAddr`. C++ text: "np ip address".
    #[serde(rename = "np-address")]
    pub np_addr: Ipv4Addr,
    /// PDB: `LobbyConfig::_npPort`. C++ text: "np port".
    #[serde(rename = "np-port")]
    pub np_port: i32,
    /// PDB: `LobbyConfig::_worldPort`. C++ text: "world port".
    #[serde(rename = "world-port")]
    pub world_port: i32,
    /// PDB: `LobbyConfig::_lobbyGatePort`. C++ text: "lobby gate port".
    #[serde(rename = "lobby-gate-port")]
    pub lobby_gate_port: i32,
    /// PDB: `LobbyConfig::_managePort`. C++ text: "manage port".
    #[serde(rename = "manage-port")]
    pub manage_port: i32,
    /// PDB: `LobbyConfig::_postOfficeAddr`. C++ text: "post-office ip address".
    #[serde(rename = "post-office-address")]
    pub post_office_addr: Ipv4Addr,
    /// PDB: `LobbyConfig::_postOfficePort`. C++ text: "post-office port".
    #[serde(rename = "post-office-port")]
    pub post_office_port: i32,
    // ---- locale configuration ----
    /// PDB: `LobbyConfig::_supportLanguages`. C++ text: "support languages. sperated by ';'. supports:[default(alphabet&korean)|korean|english|japanese|chineses|chineset|russian|french|german|thai|vietnamese|bportuguese]".
    #[serde(rename = "support-languages")]
    pub support_languages: String,
    // ---- lobby configuration ----
    /// PDB: `LobbyConfig::_worldId`. C++ text: "world-id of lobby daemon".
    #[serde(rename = "lobby-world-id")]
    pub world_id: i32,
    /// PDB: `LobbyConfig::_cliSessionHashCount`. C++ text: "cli-session hash count. 0 means system default.".
    #[serde(rename = "cli-session-hash-count")]
    pub cli_session_hash_count: i32,
    /// PDB: `LobbyConfig::_initCliSessionCount`. C++ text: "cli-session initial object pool size. 0 means no preparance".
    #[serde(rename = "init-client-session-count")]
    pub init_cli_session_count: i32,
    /// PDB: `LobbyConfig::_lobbyJobHashCount`. C++ text: "lobby-job hash count. 0 means system default.".
    #[serde(rename = "lobby-job-hash-count")]
    pub lobby_job_hash_count: i32,
    /// PDB: `LobbyConfig::_initLobbyJobCount`. C++ text: "lobby-job initial object pool size. 0 means no preparance".
    #[serde(rename = "init-lobby-job-count")]
    pub init_lobby_job_count: i32,
    /// PDB: `LobbyConfig::_accountHashCount`. C++ text: "account hash count. 0 means system default.".
    #[serde(rename = "account-hash-count")]
    pub account_hash_count: i32,
    /// PDB: `LobbyConfig::_lobbyJobTransactionLifeTime`. C++ text: "msec. life time of lobby job's transaction".
    #[serde(rename = "lobby-job-transaction-life-time")]
    pub lobby_job_transaction_life_time: i32,
    /// PDB: `LobbyConfig::_lobbyTokenLifeTime`. C++ text: "msec. life time of lobby token".
    #[serde(rename = "lobby-token-life-time")]
    pub lobby_token_life_time: i32,
    /// PDB: `LobbyConfig::_worldInfoListUpdatePeriod`. C++ text: "msec. update period of world-info-list".
    #[serde(rename = "world-info-list-update-period")]
    pub world_info_list_update_period: i32,
    /// PDB: `LobbyConfig::_stopPlayGameWorldTimeout`. C++ text: "msec. timeout of waiting stop play game-world".
    #[serde(rename = "stop-play-game-world-timeout")]
    pub stop_play_game_world_timeout: i32,
    /// PDB: `LobbyConfig::_checkIpMismatch`. C++ text: "whether check ip mismatch or not".
    #[serde(rename = "check-ip-mismatch")]
    pub check_ip_mismatch: bool,
    /// PDB: `LobbyConfig::_storeUserIpAddress`. C++ text: "사용자의 IP 주소를 D/B에 수집할지 여부. yes이면, 수집한다. 한국의 경우 '정보통신망법 시행령 개정에 따른 개인정보 유효기간 단축'으로 수집하지 않도록 설정(no)하여야 한다.".
    #[serde(rename = "store-user-ip-address")]
    pub store_user_ip_address: bool,
    /// PDB: `LobbyConfig::_storeGameAccountName`. C++ text: "사용자의 계정명을 D/B에 수집할지 여부. yes이면, 수집한다. 한국의 경우 '정보통신망법 시행령 개정에 따른 개인정보 유효기간 단축'으로 수집하지 않도록 설정(no)하여야 한다.".
    #[serde(rename = "store-game-account-name")]
    pub store_game_account_name: bool,
    /// PDB: `LobbyConfig::_enableFriendMessageNotification`. C++ text: "whether enable friend message notification or not".
    /// Required key with no C++ default: `None` = not in the file, and the start fails.
    #[serde(
        rename = "enable-friend-message-notification",
        skip_serializing_if = "Option::is_none"
    )]
    pub enable_friend_message_notification: Option<bool>,
    /// PDB: `LobbyConfig::_friendMessageRecipientAppIdListString`. C++ text: "GUID. recipient app-id list for broadcasting message to friends. seperate by ';'. bnsclient:B0D42105-0CB6-BC9F-3CB2-BE28A0662340, bnstestclient:2F12DCE2-A63E-DF2C-1944-F2BF61049C05, plaync:206A130F-BF96-667A-4E4B-FE1A62583117, ncmessenger:452EB954-F453-3690-7C37-A810D2CC1BE5.".
    #[serde(rename = "friend-message-recipient-app-id-list")]
    pub friend_message_recipient_app_id_list_string: String,
    /// PDB: `LobbyConfig::_enableSecondPassword`. C++ text: "whether enable second-password or not".
    /// Required key with no C++ default: `None` = not in the file, and the start fails.
    #[serde(rename = "enable-second-password", skip_serializing_if = "Option::is_none")]
    pub enable_second_password: Option<bool>,
    /// PDB: `LobbyConfig::_secondPasswordType`. C++ text: "type of second-password for lobby.".
    #[serde(rename = "second-password-type")]
    pub second_password_type: i32,
    /// PDB: `LobbyConfig::_enableActivityStatus`. C++ text: "whether enable activity status or not".
    #[serde(rename = "enable-activity-status")]
    pub enable_activity_status: bool,
    /// PDB: `LobbyConfig::_activityRestingStatusPeriod`. C++ text: "sec. period to decide resting activity status.".
    #[serde(rename = "activity-resting-status-period")]
    pub activity_resting_status_period: i32,
    /// PDB: `LobbyConfig::_activityPreRestingStatusPeriod`. C++ text: "sec. period to decide pre-resting activity status.".
    #[serde(rename = "activity-pre-resting-status-period")]
    pub activity_pre_resting_status_period: i32,
    /// PDB: `LobbyConfig::_enableContentBan`. C++ text: "whether enable content-ban or not.".
    #[serde(rename = "enable-content-ban")]
    pub enable_content_ban: bool,
    /// PDB: `LobbyConfig::_enableRMSInquiry`. C++ text: "whether enable rms-inquery or not.".
    #[serde(rename = "enable-rms-inquiry")]
    pub enable_rms_inquiry: bool,
    /// PDB: `LobbyConfig::_contentBanIdForJumpingCharacter`. C++ text: "content ban id for restricting to create jumping character. 0 means no restriction".
    #[serde(rename = "content-ban-id-for-jumping-character")]
    pub content_ban_id_for_jumping_character: i32,
    /// PDB: `LobbyConfig::_enableGameTimeSchedule`. C++ text: "whether enable game-time-schedule service or not".
    #[serde(rename = "enable-game-time-schedule")]
    pub enable_game_time_schedule: bool,
    /// PDB: `LobbyConfig::_teenAgeBoundary`. C++ text: "age. users under this age are classified as teen. 0 means no classification needed.".
    #[serde(rename = "teen-age-boundary")]
    pub teen_age_boundary: i32,
    /// PDB: `LobbyConfig::_enableNpRecvCompletionLog`. C++ text: "whether enable np recv completion log or not.".
    #[serde(rename = "enable-np-recv-completion-log")]
    pub enable_np_recv_completion_log: bool,
    // ---- character configuration ----
    /// PDB: `LobbyConfig::_allowedCharacterNameLenMin`. C++ text: "allowed minimum length of character name".
    #[serde(rename = "allowed-min-character-name-length")]
    pub allowed_character_name_len_min: i32,
    /// PDB: `LobbyConfig::_allowedCharacterNameLenMax`. C++ text: "allowed maximum length of character name".
    #[serde(rename = "allowed-max-character-name-length")]
    pub allowed_character_name_len_max: i32,
    /// PDB: `LobbyConfig::_allowedCharacterNameSpaceAmount`. C++ text: "allowed space amount of character name".
    #[serde(rename = "allowed-character-name-space-amount")]
    pub allowed_character_name_space_amount: i32,
    /// PDB: `LobbyConfig::_characterNameReuseLimitDuration`. C++ text: "sec. duration of forbiding recycle renamed character name".
    #[serde(rename = "character-name-reuse-limit-duration")]
    pub character_name_reuse_limit_duration: i32,
    /// PDB: `LobbyConfig::_waitCharacterDeletion`. C++ text: "yes:wait deletion, no:direct deletion".
    /// Required key with no C++ default: `None` = not in the file, and the start fails.
    #[serde(rename = "wait-character-deletion", skip_serializing_if = "Option::is_none")]
    pub wait_character_deletion: Option<bool>,
    /// PDB: `LobbyConfig::_shortTermWaitCharacterDeletionTime`. C++ text: "sec. short term wait character deletion time. below level criteria".
    #[serde(rename = "short-term-character-deletion-time")]
    pub short_term_wait_character_deletion_time: i32,
    /// PDB: `LobbyConfig::_longTermWaitCharacterDeletionTime`. C++ text: "sec. long term wait character deletion time. equal to or above level criteria".
    #[serde(rename = "long-term-character-deletion-time")]
    pub long_term_wait_character_deletion_time: i32,
    /// PDB: `LobbyConfig::_longTermWaitCharacterDeletionCriteriaLevel`. C++ text: "criteria level for wait for short term or long term.".
    #[serde(rename = "long-term-character-deletion-criteria-level")]
    pub long_term_wait_character_deletion_criteria_level: i32,
    /// PDB: `LobbyConfig::_characterDeletionSchedulerPeriod`. C++ text: "sec. period of character deletion scheduler.".
    #[serde(rename = "character-deletion-scheduler-period")]
    pub character_deletion_scheduler_period: i32,
    /// PDB: `LobbyConfig::_characterDeletionSchedulerConcurrentProcessingCount`. C++ text: "concurrent processing count of character deletion scheduler.".
    #[serde(rename = "character-deletion-scheduler-concurrent-processing-count")]
    pub character_deletion_scheduler_concurrent_processing_count: i32,
    /// PDB: `LobbyConfig::_checkCharacterGoodsForCharacterDeletion`. C++ text: "enable/disable check character goods for character deletion.".
    #[serde(rename = "check-character-goods-for-character-deletion")]
    pub check_character_goods_for_character_deletion: bool,
    /// PDB: `LobbyConfig::_maxSlotCount`. C++ text: "max slot count.".
    #[serde(rename = "max-slot-count")]
    pub max_slot_count: i32,
    /// PDB: `LobbyConfig::_enableNumericForCharacterName`. C++ text: "enable/disable numeric characters for name of character.".
    /// Required key with no C++ default: `None` = not in the file, and the start fails.
    #[serde(
        rename = "enable-numeric-for-character-name",
        skip_serializing_if = "Option::is_none"
    )]
    pub enable_numeric_for_character_name: Option<bool>,
    /// PDB: `LobbyConfig::_forceSentenceCaseForCharacterName`. C++ text: "force sentence case for name of character.".
    /// Required key with no C++ default: `None` = not in the file, and the start fails.
    #[serde(
        rename = "force-sentence-case-for-character-name",
        skip_serializing_if = "Option::is_none"
    )]
    pub force_sentence_case_for_character_name: Option<bool>,
    /// PDB: `LobbyConfig::_enableMultilingualCharacterName`. C++ text: "enable/disable multilingual for name of character.".
    #[serde(rename = "enable-multilingual-for-character-name")]
    pub enable_multilingual_character_name: bool,
    /// PDB: `LobbyConfig::_forbiddenCharactersForCharacterName`. C++ text: "forbidden characters for name of character.".
    #[serde(rename = "forbidden-characters-for-character-name")]
    pub forbidden_characters_for_character_name: String,
    /// PDB: `LobbyConfig::_enableJumpingCharacterCreation`. C++ text: "enable/disable jumping character creation".
    #[serde(rename = "enable-jumping-character-creation")]
    pub enable_jumping_character_creation: bool,
    /// PDB: `LobbyConfig::_useJumpingCharacterCreationQuota`. C++ text: "enable/disable use of jumping character creation quota. including quota checking, quota consumption".
    #[serde(rename = "use-jumping-character-creation-quota")]
    pub use_jumping_character_creation_quota: bool,
    /// PDB: `LobbyConfig::_useJumpingCharacterCreationQuotaInWorld`. C++ text: "enable/disable use of jumping character creation quota in world.".
    #[serde(rename = "use-jumping-character-creation-quota-in-world")]
    pub use_jumping_character_creation_quota_in_world: bool,
    // ---- guild configuration ----
    /// PDB: `LobbyConfig::_allowedGuildNameLenMin`. C++ text: "allowed minimum length of guild name".
    #[serde(rename = "allowed-min-guild-name-length")]
    pub allowed_guild_name_len_min: i32,
    /// PDB: `LobbyConfig::_allowedGuildNameLenMax`. C++ text: "allowed maximum length of guild name".
    #[serde(rename = "allowed-max-guild-name-length")]
    pub allowed_guild_name_len_max: i32,
    /// PDB: `LobbyConfig::_allowedGuildNameSpaceAmount`. C++ text: "allowed space amount of guild name".
    #[serde(rename = "allowed-guild-name-space-amount")]
    pub allowed_guild_name_space_amount: i32,
    /// PDB: `LobbyConfig::_guildNameReuseLimitDuration`. C++ text: "sec. duration of forbiding recycle renamed guild name".
    #[serde(rename = "guild-name-reuse-limit-duration")]
    pub guild_name_reuse_limit_duration: i32,
    /// PDB: `LobbyConfig::_enableNumericForGuildName`. C++ text: "enable/disable numeric characters for name of guild name.".
    /// Required key with no C++ default: `None` = not in the file, and the start fails.
    #[serde(
        rename = "enable-numeric-for-guild-name",
        skip_serializing_if = "Option::is_none"
    )]
    pub enable_numeric_for_guild_name: Option<bool>,
    /// PDB: `LobbyConfig::_forceSentenceCaseForGuildName`. C++ text: "force sentence case for name of guild name.".
    /// Required key with no C++ default: `None` = not in the file, and the start fails.
    #[serde(
        rename = "force-sentence-case-for-guild-name",
        skip_serializing_if = "Option::is_none"
    )]
    pub force_sentence_case_for_guild_name: Option<bool>,
    /// PDB: `LobbyConfig::_enableMultilingualGuildName`. C++ text: "enable/disable multilingual for name of guild name.".
    #[serde(rename = "enable-multilingual-for-guild-name")]
    pub enable_multilingual_guild_name: bool,
    /// PDB: `LobbyConfig::_forbiddenCharactersForGuildName`. C++ text: "forbidden characters for name of guild name.".
    #[serde(rename = "forbidden-characters-for-guild-name")]
    pub forbidden_characters_for_guild_name: String,
    // ---- user-name configuration ----
    /// PDB: `LobbyConfig::_enableInitialUserName`. C++ text: "enable/disable initial user name. Default no".
    #[serde(rename = "initial-user-name-enable")]
    pub enable_initial_user_name: bool,
    /// PDB: `LobbyConfig::_initialUserNamePrefixString`. C++ text: "initial user-name prefix list. seperated by ';'".
    #[serde(rename = "initial-user-name-prefix-list")]
    pub initial_user_name_prefix_string: String,
    /// PDB: `LobbyConfig::_allowedUserNameLenMin`. C++ text: "allowed minimum length of user name".
    #[serde(rename = "allowed-min-user-name-length")]
    pub allowed_user_name_len_min: i32,
    /// PDB: `LobbyConfig::_allowedUserNameLenMax`. C++ text: "allowed maximum length of user name".
    #[serde(rename = "allowed-max-user-name-length")]
    pub allowed_user_name_len_max: i32,
    /// PDB: `LobbyConfig::_forceSentenceCaseForUserName`. C++ text: "force sentence case for name of user name.".
    #[serde(rename = "force-sentence-case-for-user-name")]
    pub force_sentence_case_for_user_name: bool,
    /// PDB: `LobbyConfig::_enableMultilingualUserName`. C++ text: "enable/disable multilingual for name of user name.".
    #[serde(rename = "enable-multilingual-for-user-name")]
    pub enable_multilingual_user_name: bool,
    // ---- account inventory configuration ----
    /// PDB: `LobbyConfig::_useAccountInventory`. C++ text: "whether use account inventory or not".
    /// Required key with no C++ default: `None` = not in the file, and the start fails.
    #[serde(rename = "use-account-inventory", skip_serializing_if = "Option::is_none")]
    pub use_account_inventory: Option<bool>,
    /// PDB: `LobbyConfig::_accountInventoryAddr`. C++ text: "account inventory ip address".
    #[serde(rename = "account-inventory-adress")]
    pub account_inventory_addr: Ipv4Addr,
    /// PDB: `LobbyConfig::_accountInventoryPort`. C++ text: "account inventory port".
    #[serde(rename = "account-inventory-port")]
    pub account_inventory_port: i32,
    /// PDB: `LobbyConfig::_accountInventoryMaxSessionCount`. C++ text: "0 means default account inventory session count".
    #[serde(rename = "account-inventory-max-session-count")]
    pub account_inventory_max_session_count: i32,
    // ---- info-gate configuration ----
    /// PDB: `LobbyConfig::_useInfoGate`. C++ text: "whether use info-gate or not".
    #[serde(rename = "use-info-gate")]
    pub use_info_gate: bool,
    /// PDB: `LobbyConfig::_infoGatePort`. C++ text: "info-gate listen port for lobby accept".
    #[serde(rename = "info-gate-port")]
    pub info_gate_port: i32,
    /// PDB: `LobbyConfig::_infoGatePubAddr`. C++ text: "info-gate public ip address for client access".
    #[serde(rename = "info-gate-public-address")]
    pub info_gate_pub_addr: Ipv4Addr,
    /// PDB: `LobbyConfig::_infoGatePubPort`. C++ text: "info-gate public port for client access".
    #[serde(rename = "info-gate-public-port")]
    pub info_gate_pub_port: i32,
    // ---- charge configuration ----
    /// PDB: `LobbyConfig::_applyCharge`. C++ text: "whether apply charge process or not".
    /// Required key with no C++ default: `None` = not in the file, and the start fails.
    #[serde(rename = "apply-charge", skip_serializing_if = "Option::is_none")]
    pub apply_charge: Option<bool>,
    /// PDB: `LobbyConfig::_freePlayType`. C++ text: "free play type. 0:none, 1:trial, 2:F2P".
    #[serde(rename = "free-play-type")]
    pub free_play_type: i32,
    /// PDB: `LobbyConfig::_trialPlayLimitLv`. C++ text: "level limitation of trial play".
    #[serde(rename = "trial-play-limit-level")]
    pub trial_play_limit_lv: i32,
    /// PDB: `LobbyConfig::_limitNoChargeInPcCafe`. C++ text: "whether enter world (no charge and in pc cafe and f2p) or not".
    #[serde(rename = "limit-not-charge-pc-cafe")]
    pub limit_no_charge_in_pc_cafe: bool,
    // ---- grade configuration ----
    /// PDB: `LobbyConfig::_useGrade`. C++ text: "whether use grade(yes or no)".
    #[serde(rename = "use-grade")]
    pub use_grade: bool,
    /// PDB: `LobbyConfig::_useGradeLevel`. C++ text: "whether use grade level(yes or no)".
    #[serde(rename = "use-grade-level")]
    pub use_grade_level: bool,
    /// PDB: `LobbyConfig::_gradeLevelGroupId`. C++ text: "grade level group id for getting grade level info. either 'grade-level-group-id' or 'game-grade-key-for-get-level' must be defined when 'use-grade-level' is 'yes'".
    #[serde(rename = "grade-level-group-id")]
    pub grade_level_group_id: i32,
    /// PDB: `LobbyConfig::_gameGradeKeyForGetLevel`. C++ text: "game grade key for getting grade level info. either 'grade-level-group-id' or 'game-grade-key-for-get-level' must be defined when 'use-grade-level' is 'yes'".
    #[serde(rename = "game-grade-key-for-get-level")]
    pub game_grade_key_for_get_level: i32,
    /// PDB: `LobbyConfig::_useGradePriorityQueue`. C++ text: "whether use grade priority queue(yes or no)".
    #[serde(rename = "use-grade-priority-queue")]
    pub use_grade_priority_queue: bool,
    /// PDB: `LobbyConfig::_gradePriorityQueueGameGradeKey`. C++ text: "game grade key for using grade priority queue".
    #[serde(rename = "grade-priority-queue-game-grade-key")]
    pub grade_priority_queue_game_grade_key: i32,
    /// PDB: `LobbyConfig::_enableReloadGradeWhileReturnToLobby`. C++ text: "whether enable reload grade-list while return to lobby or not".
    #[serde(rename = "enable-reload-grade-while-return-to-lobby")]
    pub enable_reload_grade_while_return_to_lobby: bool,
    // ---- service configuration ----
    /// PDB: `LobbyConfig::_minLobbyServiceItemDataId`. C++ text: "min. of lobby-service-item data-id".
    #[serde(rename = "min-lobby-service-item-data-id")]
    pub min_lobby_service_item_data_id: i32,
    /// PDB: `LobbyConfig::_maxLobbyServiceItemDataId`. C++ text: "max. of lobby-service-item data-id".
    #[serde(rename = "max-lobby-service-item-data-id")]
    pub max_lobby_service_item_data_id: i32,
    /// PDB: `LobbyConfig::_itemDataIdsForChangeCharacterAppearance`. C++ text: "item data id candidates for change character appearance service. seperate by ';'".
    #[serde(rename = "change-character-appearance-item-data-ids")]
    pub item_data_ids_for_change_character_appearance: String,
    /// PDB: `LobbyConfig::_itemDataIdsForChangeCharacterSex`. C++ text: "item data id candidates for change character sex service. seperate by ';'".
    #[serde(rename = "change-character-sex-item-data-ids")]
    pub item_data_ids_for_change_character_sex: String,
    /// PDB: `LobbyConfig::_itemDataIdsForChangeCharacterRace`. C++ text: "item data id candidates for change character race service. seperate by ';'".
    #[serde(rename = "change-character-race-item-data-ids")]
    pub item_data_ids_for_change_character_race: String,
    /// PDB: `LobbyConfig::_permitEnterWorldInChangeCharacterAppearance`. C++ text: "whether permit enter world or not for stuck character by change character appearance service".
    #[serde(rename = "permit-enter-world-in-change-character-appearance")]
    pub permit_enter_world_in_change_character_appearance: bool,
    /// PDB: `LobbyConfig::_itemDataIdsForRenameCharacter`. C++ text: "item data id candidates for rename character service. seperate by ';'".
    #[serde(rename = "rename-character-item-data-ids")]
    pub item_data_ids_for_rename_character: String,
    /// PDB: `LobbyConfig::_itemDataIdsForRenameCharacterBySystem`. C++ text: "item data id candidates for rename character service by system . seperate by ';'".
    #[serde(rename = "rename-character-by-system-item-data-ids")]
    pub item_data_ids_for_rename_character_by_system: String,
    /// PDB: `LobbyConfig::_itemDataIdsForAddSlot`. C++ text: "item data id candidates for add slot service. seperate by ';'".
    #[serde(rename = "add-slot-item-data-ids")]
    pub item_data_ids_for_add_slot: String,
    /// PDB: `LobbyConfig::_enableChangeUserNameService`. C++ text: "whether enable change user name service or not.".
    #[serde(rename = "enable-change-user-name-service")]
    pub enable_change_user_name_service: bool,
    /// PDB: `LobbyConfig::_itemDataIdsForChangeUserName`. C++ text: "item data id candidates for change user name. seperate by ';'".
    #[serde(rename = "change-user-name-item-data-ids")]
    pub item_data_ids_for_change_user_name: String,
    /// PDB: `LobbyConfig::_checkSlotCapacity`. C++ text: "whether check max capacity of slot for add slot service or not.".
    #[serde(rename = "check-slot-capacity")]
    pub check_slot_capacity: bool,
    /// PDB: `LobbyConfig::_enableAuctionEscrowService`. C++ text: "whether enable auction escrow service or not.".
    #[serde(rename = "enable-auction-escrow-service")]
    pub enable_auction_escrow_service: bool,
    /// PDB: `LobbyConfig::_auctionEscrowMinMoney`. C++ text: "minimum money for auction escrow".
    #[serde(rename = "auction-escrow-min-money")]
    pub auction_escrow_min_money: i32,
    /// PDB: `LobbyConfig::_auctionEscrowUnitMoney`. C++ text: "unit money for auction escrow".
    #[serde(rename = "auction-escrow-unit-money")]
    pub auction_escrow_unit_money: i32,
    /// PDB: `LobbyConfig::_auctionEscrowMoneyItemKey`. C++ text: "money item key for auction escrow".
    #[serde(rename = "auction-escrow-money-item-key")]
    pub auction_escrow_money_item_key: String,
    /// PDB: `LobbyConfig::_itemDataIdsForExtendJumpingCharacterCreationQuota`. C++ text: "item data id candidates for extend jumping character creation quota service. seperate by ';'".
    #[serde(rename = "extend-jumping-character-creation-quota-item-data-ids")]
    pub item_data_ids_for_extend_jumping_character_creation_quota: String,
    // ---- mileage configuration ----
    /// PDB: `LobbyConfig::_enableMileage`. C++ text: "whether enable mileage service or not.".
    #[serde(rename = "enable-mileage")]
    pub enable_mileage: bool,
    /// PDB: `LobbyConfig::_mileageDepositRequestCode`. C++ text: "mileage deposit request-code for virtual currency service. default '9'".
    #[serde(rename = "mileage-deposit-request-code")]
    pub mileage_deposit_request_code: i32,
    /// PDB: `LobbyConfig::_mileageDepositReason`. C++ text: "mileage deposit-reason-code for virtual currency service. default '5'".
    #[serde(rename = "mileage-deposit-reason")]
    pub mileage_deposit_reason: i32,
    /// PDB: `LobbyConfig::_mileageDepositPeriod`. C++ text: "min. deposit period of mileage. 'pc-cafe' mileage only. default 30 minutes.".
    #[serde(rename = "mileage-deposit-period")]
    pub mileage_deposit_period: i32,
    /// PDB: `LobbyConfig::_mileageScheduleWeekCount`. C++ text: "week. scheduling weeks for mileage. default 4 weeks.".
    #[serde(rename = "mileage-schedule-week-count")]
    pub mileage_schedule_week_count: i32,
    /// PDB: `LobbyConfig::_enableMileageDepositNotification`. C++ text: "whether enable mileage deposit notification via np or not. 'pc-cafe' mileage only.".
    #[serde(rename = "enable-mileage-deposit-notification")]
    pub enable_mileage_deposit_notification: bool,
    /// PDB: `LobbyConfig::_enableMileageBatchRetryOnStartup`. C++ text: "whether mileage deposit batch retry on startup or not.".
    #[serde(rename = "enable-mileage-batch-retry-on-startup")]
    pub enable_mileage_batch_retry_on_startup: bool,
    /// PDB: `LobbyConfig::_mileageBatchRetryConcurrentCount`. C++ text: "count per tick(=timer-interval) for mileage deposit batch retry.".
    #[serde(rename = "mileage-batch-retry-concurrent-count")]
    pub mileage_batch_retry_concurrent_count: i32,
    /// PDB: `LobbyConfig::_enableGameMileage`. C++ text: "whether enable game-mileage or not.".
    #[serde(rename = "enable-game-mileage")]
    pub enable_game_mileage: bool,
    /// PDB: `LobbyConfig::_gameMileageVirtualCurrencyId`. C++ text: "virtual-currency-id for game mileage.".
    #[serde(rename = "game-mileage-virtual-currency-id")]
    pub game_mileage_virtual_currency_id: i32,
    /// PDB: `LobbyConfig::_gameMileageDepositRequestCode`. C++ text: "deposit-request-code for game mileage.".
    #[serde(rename = "game-mileage-deposit-request-code")]
    pub game_mileage_deposit_request_code: i32,
    /// PDB: `LobbyConfig::_gameMileageDepositReasonCode`. C++ text: "deposit-reason-code for game mileage".
    #[serde(rename = "game-mileage-deposit-reason-code")]
    pub game_mileage_deposit_reason_code: i32,
    /// PDB: `LobbyConfig::_gameMileageEffectiveDurationInDays`. C++ text: "days. effectivate-duration for game-mileage. 0 means unlimited.".
    #[serde(rename = "game-mileage-effective-duration-in-days")]
    pub game_mileage_effective_duration_in_days: i32,
    // ---- F2P configuration ----
    /// PDB: `LobbyConfig::_gameCashVirtualCurrencyId`. C++ text: "virtual-currency-id for game cash(bcoin free).".
    #[serde(rename = "game-cash-virtual-currency-id")]
    pub game_cash_virtual_currency_id: i32,
    // ---- misc. configuration ----
    /// PDB: `LobbyConfig::_exportLobbyStatsFilePeriod`. C++ text: "sec. export lobby stats file period. 0 means no export.".
    #[serde(rename = "export-lobby-stats-file-period")]
    pub export_lobby_stats_file_period: i32,
    /// PDB: `LobbyConfig::_exportLobbyStatsFilePath`. C++ text: "sec. full directory path of lobby stats file.".
    #[serde(rename = "export-lobby-stats-file-path")]
    pub export_lobby_stats_file_path: PathBuf,
    /// PDB: `LobbyConfig::_usePerfMonitor`. C++ text: "where use performance monitor or not".
    #[serde(rename = "use-perf-monitor")]
    pub use_perf_monitor: bool,
    // ---- tencent uic ----
    /// PDB: `LobbyConfig::_tencentUICEnable`. C++ text: "enable/disable tencent uic or not. Default no".
    #[serde(rename = "tencent-uic-enable")]
    pub tencent_uic_enable: bool,
    /// PDB: `LobbyConfig::_tencentUICConfigFile`. C++ text: "full config file name".
    #[serde(rename = "tencent-uic-config")]
    pub tencent_uic_config_file: String,
    /// PDB: `LobbyConfig::_tencentUICInterval`. C++ text: "tencent uic check interval : Default 10 ms".
    #[serde(rename = "tencent-uic-inverval")]
    pub tencent_uic_interval: i32,
    // ---- Configuration for logs ----
    /// PDB: `LobbyConfig::_allowClientIPAddressInLogs`. C++ text: "allow client ip address in logs".
    #[serde(rename = "allow-client-ip-address-in-logs")]
    pub allow_client_ip_address_in_logs: bool,
}

impl LobbyDaemonSection {
    /// LIFT: a helper for the tests and the sample. Sets each required key with no C++ default to `value`.
    pub fn set_required_keys(&mut self, value: bool) {
        self.enable_friend_message_notification = Some(value);
        self.enable_second_password = Some(value);
        self.wait_character_deletion = Some(value);
        self.enable_numeric_for_character_name = Some(value);
        self.force_sentence_case_for_character_name = Some(value);
        self.enable_numeric_for_guild_name = Some(value);
        self.force_sentence_case_for_guild_name = Some(value);
        self.use_account_inventory = Some(value);
        self.apply_charge = Some(value);
    }
}

impl Default for LobbyDaemonSection {
    fn default() -> Self {
        Self {
            root_path: PathBuf::new(),
            log_path: PathBuf::new(),
            config_path: PathBuf::new(),
            data_path: PathBuf::new(),
            cert_file: String::new(),
            worker_thread_count: 0,
            dump_type: 1,
            timer_interval: 500,
            timer_max_time: 20,
            reuse_wait_time: 0,
            reserved_min_lobby_gate_wid_range: 0,
            reserved_max_lobby_gate_wid_range: 0,
            reserved_min_game_world_wid_range: 0,
            reserved_max_game_world_wid_range: 0,
            reserved_min_info_gate_wid_range: 0,
            reserved_max_info_gate_wid_range: 0,
            type_for_failed_event_object_log: 40,
            max_np_session_count: 0,
            max_lobby_gate_session_count: 0,
            max_info_gate_session_count: 0,
            max_game_world_session_count: 0,
            max_manage_session_count: 0,
            max_post_office_session_count: 0,
            np_addr: Ipv4Addr::LOCALHOST,
            np_port: 6_601,
            world_port: 21_800,
            lobby_gate_port: 21_801,
            manage_port: 31_800,
            post_office_addr: Ipv4Addr::LOCALHOST,
            post_office_port: 20_500,
            support_languages: "default".to_owned(),
            world_id: 10_050,
            cli_session_hash_count: 0,
            init_cli_session_count: 0,
            lobby_job_hash_count: 0,
            init_lobby_job_count: 0,
            account_hash_count: 0,
            lobby_job_transaction_life_time: 30_000,
            lobby_token_life_time: 600_000,
            world_info_list_update_period: 5_000,
            stop_play_game_world_timeout: 30_000,
            check_ip_mismatch: false,
            store_user_ip_address: false,
            store_game_account_name: false,
            enable_friend_message_notification: None,
            friend_message_recipient_app_id_list_string: String::new(),
            enable_second_password: None,
            second_password_type: 3,
            enable_activity_status: false,
            activity_resting_status_period: 2_592_000,
            activity_pre_resting_status_period: 1_296_000,
            enable_content_ban: false,
            enable_rms_inquiry: false,
            content_ban_id_for_jumping_character: 5,
            enable_game_time_schedule: false,
            teen_age_boundary: 0,
            enable_np_recv_completion_log: false,
            allowed_character_name_len_min: 1,
            allowed_character_name_len_max: 12,
            allowed_character_name_space_amount: 2,
            character_name_reuse_limit_duration: 31_536_000,
            wait_character_deletion: None,
            short_term_wait_character_deletion_time: 600,
            long_term_wait_character_deletion_time: 86_400,
            long_term_wait_character_deletion_criteria_level: 10,
            character_deletion_scheduler_period: 300,
            character_deletion_scheduler_concurrent_processing_count: 50,
            check_character_goods_for_character_deletion: false,
            max_slot_count: 7,
            enable_numeric_for_character_name: None,
            force_sentence_case_for_character_name: None,
            enable_multilingual_character_name: true,
            forbidden_characters_for_character_name: String::new(),
            enable_jumping_character_creation: true,
            use_jumping_character_creation_quota: false,
            use_jumping_character_creation_quota_in_world: false,
            allowed_guild_name_len_min: 1,
            allowed_guild_name_len_max: 32,
            allowed_guild_name_space_amount: 2,
            guild_name_reuse_limit_duration: 604_800,
            enable_numeric_for_guild_name: None,
            force_sentence_case_for_guild_name: None,
            enable_multilingual_guild_name: true,
            forbidden_characters_for_guild_name: String::new(),
            enable_initial_user_name: false,
            initial_user_name_prefix_string: "QQID_".to_owned(),
            allowed_user_name_len_min: 2,
            allowed_user_name_len_max: 10,
            force_sentence_case_for_user_name: false,
            enable_multilingual_user_name: true,
            use_account_inventory: None,
            account_inventory_addr: Ipv4Addr::LOCALHOST,
            account_inventory_port: 21_700,
            account_inventory_max_session_count: 0,
            use_info_gate: false,
            info_gate_port: 21_802,
            info_gate_pub_addr: Ipv4Addr::LOCALHOST,
            info_gate_pub_port: 12_100,
            apply_charge: None,
            free_play_type: 0,
            trial_play_limit_lv: 0,
            limit_no_charge_in_pc_cafe: false,
            use_grade: false,
            use_grade_level: false,
            grade_level_group_id: 0,
            game_grade_key_for_get_level: 0,
            use_grade_priority_queue: false,
            grade_priority_queue_game_grade_key: 0,
            enable_reload_grade_while_return_to_lobby: false,
            min_lobby_service_item_data_id: 1,
            max_lobby_service_item_data_id: 999,
            item_data_ids_for_change_character_appearance: "102;106".to_owned(),
            item_data_ids_for_change_character_sex: "112".to_owned(),
            item_data_ids_for_change_character_race: "113".to_owned(),
            permit_enter_world_in_change_character_appearance: true,
            item_data_ids_for_rename_character: "105;109".to_owned(),
            item_data_ids_for_rename_character_by_system: "114".to_owned(),
            item_data_ids_for_add_slot: "104;108".to_owned(),
            enable_change_user_name_service: false,
            item_data_ids_for_change_user_name: "110".to_owned(),
            check_slot_capacity: true,
            enable_auction_escrow_service: false,
            auction_escrow_min_money: 10_000,
            auction_escrow_unit_money: 10_000,
            auction_escrow_money_item_key: "66001".to_owned(),
            item_data_ids_for_extend_jumping_character_creation_quota: "111".to_owned(),
            enable_mileage: false,
            mileage_deposit_request_code: 9,
            mileage_deposit_reason: 5,
            mileage_deposit_period: 30,
            mileage_schedule_week_count: 4,
            enable_mileage_deposit_notification: false,
            enable_mileage_batch_retry_on_startup: false,
            mileage_batch_retry_concurrent_count: 50,
            enable_game_mileage: false,
            game_mileage_virtual_currency_id: 0,
            game_mileage_deposit_request_code: 0,
            game_mileage_deposit_reason_code: 0,
            game_mileage_effective_duration_in_days: 0,
            game_cash_virtual_currency_id: 0,
            export_lobby_stats_file_period: 300,
            export_lobby_stats_file_path: PathBuf::new(),
            use_perf_monitor: false,
            tencent_uic_enable: false,
            tencent_uic_config_file: "./bin/tss_sdk_plugin_uic_config.xml".to_owned(),
            tencent_uic_interval: 10,
            allow_client_ip_address_in_logs: true,
        }
    }
}
