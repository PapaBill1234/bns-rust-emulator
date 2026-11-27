//! LIFT: the parts of the daemon that the character jobs and services read: the character config keys, copies of
//! the game world registry and the gamed channel directory, and the service item lists. No C++ file.
//!
//! A job gets a copy of [`CharacterSeam`] in its constructor. [`CharacterSeam::DEFAULT`] does what the C++ does
//! when the part is missing: no world, no gamed channel, no service item lists. The gate handler of the extend
//! job adds the daemon config keys (`Config::character`) and the service item lists of the config key
//! ([`CharacterConfig::service_items`]). A test gives other values to reach the later branches. The NP and account inventory steps of the jobs go through the
//! real links ([`crate::np_service_channel::NpLink`] and
//! [`crate::account_inventory_channel::AccountInventoryLink`]).

use std::borrow::Cow;

use bloodlib::string_util::Id128;

use crate::Env;
use crate::character::{Character, ClientState};
use crate::cli_session::CliSession;
use crate::lobby_db_call::{DbReply, LobbyDbCall};
use crate::lobby_job::LobbyJob;
use crate::lobby_locale::LobbyLocaleSet;
use crate::rule_set::banned_word_filter_result::{SWF_ERROR, SWF_FORBIDDEN, SWF_INVALID_PARAMETER, SWF_OK};
use crate::service_items::{ServiceItemType, ServiceItems};

/// PDB: `LobbyConfig`, the keys of the character jobs (`crate::Config::character`).
///
/// LIFT: the C++ has one `LobbyConfig`. The port puts these keys in one struct, so that a job can hold a copy.
/// The host reads each key (`bin/lobbydaemon.rs`). [`CharacterConfig::DEFAULT`] has the C++ defaults of
/// `LobbyConfigDef.cpp`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterConfig {
    /// PDB: `LobbyConfig::_enableContentBan` (`enable-content-ban`).
    pub enable_content_ban: bool,
    /// PDB: `LobbyConfig::_contentBanIdForJumpingCharacter` (`content-ban-id-for-jumping-character`).
    pub content_ban_id_for_jumping_character: i32,
    /// PDB: `LobbyConfig::_allowedCharacterNameLenMin` (`allowed-min-character-name-length`).
    pub allowed_character_name_len_min: i32,
    /// PDB: `LobbyConfig::_allowedCharacterNameLenMax` (`allowed-max-character-name-length`).
    pub allowed_character_name_len_max: i32,
    /// PDB: `LobbyConfig::_allowedCharacterNameSpaceAmount` (`allowed-character-name-space-amount`).
    pub allowed_character_name_space_amount: i32,
    /// PDB: `LobbyConfig::_enableNumericForCharacterName` (`enable-numeric-for-character-name`).
    pub enable_numeric_for_character_name: bool,
    /// PDB: `LobbyConfig::_forceSentenceCaseForCharacterName` (`force-sentence-case-for-character-name`).
    pub force_sentence_case_for_character_name: bool,
    /// PDB: `LobbyConfig::_enableMultilingualCharacterName` (`enable-multilingual-for-character-name`).
    pub enable_multilingual_character_name: bool,
    /// PDB: `LobbyConfig::_forbiddenCharactersForCharacterName` (`forbidden-characters-for-character-name`).
    pub forbidden_characters_for_character_name: Vec<u16>,
    /// PDB: `LobbyConfig::_enableJumpingCharacterCreation` (`enable-jumping-character-creation`).
    pub enable_jumping_character_creation: bool,
    /// PDB: `LobbyConfig::_useJumpingCharacterCreationQuota` (`use-jumping-character-creation-quota`).
    pub use_jumping_character_creation_quota: bool,
    /// PDB: `LobbyConfig::_useJumpingCharacterCreationQuotaInWorld`
    /// (`use-jumping-character-creation-quota-in-world`).
    pub use_jumping_character_creation_quota_in_world: bool,
    /// PDB: `LobbyConfig::_tencentUICEnable` (`tencent-uic-enable`).
    pub tencent_uic_enable: bool,
    /// PDB: `LobbyConfig::_enableSecondPassword` (`enable-second-password`).
    pub enable_second_password: bool,
    /// PDB: `LobbyConfig::_secondPasswordType` (`second-password-type`).
    pub second_password_type: i32,
    /// PDB: `LobbyConfig::_useAccountInventory` (`use-account-inventory`).
    pub use_account_inventory: bool,
    /// PDB: `LobbyConfig::_checkCharacterGoodsForCharacterDeletion`
    /// (`check-character-goods-for-character-deletion`).
    pub check_character_goods_for_character_deletion: bool,
    /// PDB: `LobbyConfig::_waitCharacterDeletion` (`wait-character-deletion`).
    pub wait_character_deletion: bool,
    /// PDB: `LobbyConfig::_shortTermWaitCharacterDeletionTime` (`short-term-character-deletion-time`). Seconds.
    pub short_term_wait_character_deletion_time: i32,
    /// PDB: `LobbyConfig::_longTermWaitCharacterDeletionTime` (`long-term-character-deletion-time`). Seconds.
    pub long_term_wait_character_deletion_time: i32,
    /// PDB: `LobbyConfig::_longTermWaitCharacterDeletionCriteriaLevel`
    /// (`long-term-character-deletion-criteria-level`).
    pub long_term_wait_character_deletion_criteria_level: i32,
    /// PDB: `LobbyConfig::_itemDataIdsForExtendJumpingCharacterCreationQuota`
    /// (`extend-jumping-character-creation-quota-item-data-ids`).
    ///
    /// A string with ids and `;`. [`CharacterConfig::service_items`] parses it.
    pub item_data_ids_for_extend_jumping_character_creation_quota: Cow<'static, str>,
}

impl CharacterConfig {
    /// The C++ defaults (`LobbyConfigDef.cpp`).
    pub const DEFAULT: Self = Self {
        enable_content_ban: false,
        content_ban_id_for_jumping_character: 5,
        allowed_character_name_len_min: 1,
        allowed_character_name_len_max: 12,
        allowed_character_name_space_amount: 2,
        // Required key, no default (`LobbyConfigDef.cpp`): the host refuses a file without it. Test value.
        enable_numeric_for_character_name: false,
        // Required key, no default (`LobbyConfigDef.cpp`): the host refuses a file without it. Test value.
        force_sentence_case_for_character_name: false,
        enable_multilingual_character_name: true,
        forbidden_characters_for_character_name: Vec::new(),
        enable_jumping_character_creation: true,
        use_jumping_character_creation_quota: false,
        use_jumping_character_creation_quota_in_world: false,
        tencent_uic_enable: false,
        // Required key, no default (`LobbyConfigDef.cpp`): the host refuses a file without it. Test value.
        enable_second_password: false,
        second_password_type: 3,
        // Required key, no default (`LobbyConfigDef.cpp`): the host refuses a file without it. Test value.
        use_account_inventory: false,
        check_character_goods_for_character_deletion: false,
        // Required key, no default (`LobbyConfigDef.cpp`): the host refuses a file without it. Test value.
        wait_character_deletion: true,
        short_term_wait_character_deletion_time: 600,
        long_term_wait_character_deletion_time: 86400,
        long_term_wait_character_deletion_criteria_level: 10,
        item_data_ids_for_extend_jumping_character_creation_quota: Cow::Borrowed("111"),
    };

    /// LIFT: the test `_useJumpingCharacterCreationQuota && !_useJumpingCharacterCreationQuotaInWorld`. The C++
    /// repeats it inline in `CreateCharacterJob`.
    #[must_use]
    pub const fn uses_lobby_quota(&self) -> bool {
        self.use_jumping_character_creation_quota && !self.use_jumping_character_creation_quota_in_world
    }

    /// LIFT: the test `_useAccountInventory && _checkCharacterGoodsForCharacterDeletion`. The C++ repeats it
    /// inline in `DeleteCharacterJob`.
    #[must_use]
    pub const fn checks_character_goods(&self) -> bool {
        self.use_account_inventory && self.check_character_goods_for_character_deletion
    }

    /// LIFT: the `ServiceItems` part of `LobbyDaemon::initialize` (LobbyDaemon 0x9b300), for the one list that
    /// the character jobs read (`SERVICEITEMTYPE_EXTEND_JUMPING_CHARACTER_CREATION_QUOTA`). The daemon does not
    /// hold `_serviceItems` yet, so a caller makes the lists from the config key.
    ///
    /// PARITY: if `ServiceItems::Add` fails, the C++ `initialize` fails and the daemon does not start. This
    /// function gives `None` (the C++ null), so `CheckServiceItemDataId` fails.
    #[must_use]
    pub fn service_items(&self) -> Option<ServiceItems> {
        let mut items = ServiceItems::default();
        items
            .add(
                ServiceItemType::EXTEND_JUMPING_CHARACTER_CREATION_QUOTA,
                Some(&self.item_data_ids_for_extend_jumping_character_creation_quota),
            )
            .then_some(items)
    }
}

/// PDB: `GameWorld` and `GameWorldRegistry`. The port is in [`crate::game_world`].
pub use crate::game_world::{GameWorld, GameWorldRegistry};
/// PDB: `GamedChannel` and `GamedChannelManager`. The port is in [`crate::gamed_channel`].
pub use crate::gamed_channel::{GamedChannel, GamedChannelManager};

/// PDB: `LobbyService`, the type of the entries in `CliSession::_serviceEntries`. The port is in
/// [`crate::lobby_service`].
pub use crate::lobby_service::LobbyServiceEntry;

/// LIFT: stand-in for `TencentUIC` (`LobbyDaemon::_tencentUIC`). The port drops the class: it wraps the Tencent
/// TSS SDK (`tencent-uic-enable`, China service only), and the port has no SDK. See
/// `tools/coverage/overrides/r4-ld-session.tsv`. The production value denies each name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TencentUic {
    /// The result of `TencentUIC::CheckNameFilter`.
    pub name_ok: bool,
}

impl TencentUic {
    /// LIFT: stand-in for `TencentUIC::CheckNameFilter` (LobbyDaemon 0x7ae80, dropped).
    #[must_use]
    pub const fn check_name_filter(&self, _qqid: u32, _name: &[u16]) -> bool {
        self.name_ok
    }
}

/// LIFT: stand-in for the `BannedWordFilter` of `LobbyDaemon::_bannedWordFilter`. `None` = not ready (the
/// production value). The real filter is `bloodlib::banned_word_filter_lib::BannedWordFilterLib`, but
/// `LobbyDaemon::initialize` (0x9b300), which loads it, is not ported. The library type has no `PartialEq`, and
/// the jobs that hold this seam need it. Replace this stand-in when the daemon loads the filter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BannedWordFilter {
    /// The words that the filter finds.
    pub words: Vec<Vec<u16>>,
}

/// LIFT: stand-in for `LobbyDaemon::FilterBannedWord` (LobbyDaemon 0x9f240) on the stand-in filter. The port is
/// [`crate::banned_word::filter_banned_word`]. This copy keeps the same branches.
#[must_use]
pub fn filter_banned_word(filter: Option<&BannedWordFilter>, word: &[u16]) -> i32 {
    if word.is_empty() {
        return SWF_INVALID_PARAMETER;
    }
    let Some(filter) = filter else {
        tracing::error!(
            word = %String::from_utf16_lossy(word),
            "[lobby], filter word fail;not ready"
        );
        return SWF_ERROR;
    };
    if filter.words.iter().any(|w| w == word) {
        tracing::debug!(name = %String::from_utf16_lossy(word), "[lobby], forbidden word");
        return SWF_FORBIDDEN;
    }
    SWF_OK
}

/// LIFT: the parts of the daemon that the character jobs read and that are not ported. A job holds a copy.
///
/// PARITY: the C++ reads the live config and the live registries at each step. The job reads the copy that it
/// got at its start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterSeam {
    /// The config keys.
    pub config: CharacterConfig,
    /// PDB: `LobbyDaemon::_localeset`.
    pub localeset: LobbyLocaleSet,
    /// PDB: `LobbyDaemon::_bannedWordFilter`.
    pub banned_word_filter: Option<BannedWordFilter>,
    /// PDB: `LobbyDaemon::_tencentUIC`.
    pub tencent_uic: TencentUic,
    /// PDB: `LobbyDaemon::_gameWorldRegistry`.
    ///
    /// LIFT: the create, delete, recover and cancel-wait jobs have no gate handler yet (card ld-char), so only
    /// the tests fill it. A handler copies `LobbyDaemon::game_world_registry` here.
    pub game_world_registry: GameWorldRegistry,
    /// PDB: `LobbyDaemon::_gamedchmgr`. As `game_world_registry`: a handler copies `LobbyDaemon::gamedchmgr`.
    pub gamedchmgr: GamedChannelManager,
    /// PDB: `LobbyDaemon::_serviceItems`. `None` = null. Only `ExtendJumpingCharacterCreationQuotaJob` reads it.
    pub service_items: Option<ServiceItems>,
}

impl CharacterSeam {
    /// The production value: C++ config defaults, no locale, no filter, no world, no gamed and no service item
    /// lists.
    pub const DEFAULT: Self = Self {
        config: CharacterConfig::DEFAULT,
        localeset: LobbyLocaleSet {
            locales: Vec::new(),
            languages: [false; crate::lobby_locale::LanguageType::LANGUAGE_MAX],
        },
        banned_word_filter: None,
        tencent_uic: TencentUic { name_ok: false },
        game_world_registry: GameWorldRegistry::new(),
        gamedchmgr: GamedChannelManager::new(),
        service_items: None,
    };
}

/// LIFT: `CliSession::getCharacterInSlot` is inline in the PDB (no body). The C++ finds the first character with
/// the slot id. A zero slot id finds nothing.
#[must_use]
pub fn get_character_in_slot<'a>(owner: &'a CliSession, slotid: &Id128) -> Option<&'a Character> {
    if slotid.is_zero() {
        return None;
    }
    owner.characters.iter().find(|c| c.db.slotid == *slotid)
}

/// LIFT: the search of `CliSession::getCharacter` (LobbyDaemon 0x35cf0), which the jobs inline. A pcid of 0 finds
/// nothing.
pub fn find_character(owner: &mut CliSession, pcid: u64) -> Option<&mut Character> {
    if pcid == 0 {
        return None;
    }
    owner.characters.iter_mut().find(|c| c.db.pcid == pcid)
}

/// LIFT: the free-function form that ld-char callers use. It calls [`CliSession::remove_character`].
pub fn remove_character(owner: &mut CliSession, pcid: u64) {
    owner.remove_character(pcid);
}

/// LIFT: the free-function form that ld-char callers use. It calls [`CliSession::get_lobby_service_by_type`].
#[must_use]
pub fn get_lobby_service_by_type(
    owner: &CliSession,
    service_id: u64,
    r#type: i32,
) -> Option<&LobbyServiceEntry> {
    owner.get_lobby_service_by_type(service_id, r#type)
}

/// LIFT: [`get_lobby_service_by_type`] for a change of the entry. The C++ gives a pointer that the caller can
/// change.
pub fn get_lobby_service_by_type_mut(
    owner: &mut CliSession,
    service_id: u64,
    r#type: i32,
) -> Option<&mut LobbyServiceEntry> {
    owner
        .service_entries
        .iter_mut()
        .find(|e| e.get_db().service_id == service_id)
        .filter(|e| i32::from(e.get_db().service_type) == r#type)
}

/// LIFT: the free-function form that ld-char callers use. It calls [`CliSession::add_lobby_service`].
pub fn add_lobby_service(owner: &mut CliSession, service_entry: LobbyServiceEntry) {
    let _ = owner.add_lobby_service(service_entry);
}

/// LIFT: the free-function form that ld-char callers use. It calls [`CliSession::remove_lobby_service`].
pub fn remove_lobby_service(owner: &mut CliSession, service_id: u64) {
    owner.remove_lobby_service(service_id);
}

/// LIFT: the free-function form that ld-char callers use. It calls [`CliSession::query_lobby_service`].
#[must_use]
pub fn query_lobby_service<'a>(owner: &'a CliSession, pc: &Character) -> Option<&'a LobbyServiceEntry> {
    owner.query_lobby_service(pc)
}

/// LIFT: the `stateCode` of `LobbyGateChannel::SendCancelWaitCharacterDeletionFail` (LobbyDaemon 0xbd330) and
/// `LobbyGateChannel::SendRecoverCharacterFail` (LobbyDaemon 0xbe2d0). The card ld-session ports the two send
/// functions.
#[must_use]
pub const fn client_state_code(state: ClientState) -> u8 {
    match state {
        ClientState::CLIENTSTATE_IN_USUAL => 1,
        ClientState::CLIENTSTATE_IN_WAIT_DELETION => 2,
        ClientState::CLIENTSTATE_IN_STUCK => 3,
        _ => 0,
    }
}

/// LIFT: sends a `LobbyDB` call of a job to the job pool. The result comes back to the job as task `task` with
/// `TaskParam::Db`. The C++ calls the database in the step and waits.
pub fn call_lobby_db(
    job: &LobbyJob,
    owner: &CliSession,
    env: &mut Env<'_, '_>,
    task: i32,
    call: LobbyDbCall,
) {
    env.cx.job(crate::Job::LobbyDb {
        reply: Some(DbReply {
            clikey: owner.clikey,
            jobid: job.id,
            task,
        }),
        call,
    });
}

/// Test helpers for the character jobs.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use crate::account_inventory_channel::AccountInventoryLink;
    use crate::cli_session::LobbyError;
    use crate::lobby_db_call::GameWorldDb;
    use crate::lobby_job::{CliSessionJob, CliSessionJobKind, JobCx, TaskParam};
    use crate::lobby_locale::{LanguageType, LobbyLocale};
    use crate::np_service_channel::{NpLink, NpLobbyJobTransaction};
    use crate::tests::{H, Rec, config, daemon, drive};
    use crate::tests_np::{NP_LINK, Sent, np_config, sent};
    use contract::testing::{Recorded, session};
    use contract::{Event, SessionId};
    use proto::account_inventory_lobby::AccountInventoryLobbyMainPacketCommand;
    use shared::np_channel2::{ECommand, EMessageType};

    /// A seam that reaches each later branch: Korean names, an empty word filter, world 1101 that permits, a
    /// gamed channel that sends, and the service item lists of the config defaults.
    pub(crate) fn seam() -> CharacterSeam {
        let mut seam = CharacterSeam::DEFAULT;
        seam.localeset
            .locales
            .push(LobbyLocale::create_locale(LanguageType::LANGUAGE_KOREAN));
        seam.localeset.languages[usize::try_from(LanguageType::LANGUAGE_KOREAN.0).unwrap_or(0)] = true;
        seam.banned_word_filter = Some(BannedWordFilter::default());
        assert!(seam.game_world_registry.insert_for_test(world_db(1101)));
        assert!(seam.gamedchmgr.initialize(1, i16::MAX));
        assert!(seam.gamedchmgr.add(gamed_channel()));
        seam.service_items = seam.config.service_items();
        seam
    }

    /// The row of a world that permits each operation.
    pub(crate) fn world_db(wid: i16) -> GameWorldDb {
        GameWorldDb {
            wid,
            cluster_id: 1,
            r#use: true,
            entrance: true,
            ..GameWorldDb::default()
        }
    }

    /// The session of the gamed of world 1101 in [`seam`].
    pub(crate) fn gamed_session() -> SessionId {
        session(60)
    }

    /// Checks that `rec` is one send of `cmd` to the gamed of world 1101.
    pub(crate) fn assert_gamed_sent(rec: &[Rec], cmd: u16) {
        assert!(
            matches!(rec, [Recorded::Send { session: s, cmd: c, .. }] if *s == gamed_session() && *c == cmd),
            "{rec:?}"
        );
    }

    /// The gamed channel of world 1101 in [`seam`].
    pub(crate) fn gamed_channel() -> GamedChannel {
        GamedChannel {
            session: gamed_session(),
            wid: 1101,
        }
    }

    /// Makes world 1101 of the seam deny with `error`: `LOBERR_GAMEWORLD_NOT_USABLE`,
    /// `LOBERR_GAMEWORLD_CHARACTER_MANAGEMENT_NOT_ALLOWED` or `LOBERR_GAMEWORLD_NEW_ACCOUNT_CHARACTER_CREATION_NOT_ALLOWED`
    /// (the last one only for a creation by an owner with no character in the world).
    pub(crate) fn deny_world(seam: &mut CharacterSeam, error: LobbyError) {
        let Some(db) = seam.game_world_registry.get_mut(1101).map(GameWorld::db_mut) else {
            return;
        };
        match error {
            LobbyError::LOBERR_GAMEWORLD_NOT_USABLE => db.r#use = false,
            LobbyError::LOBERR_GAMEWORLD_CHARACTER_MANAGEMENT_NOT_ALLOWED => {
                db.character_creation_limited = true
            }
            _ => db.character_creation_limited_on_new_account = true,
        }
    }

    /// The session of the account inventory channel in [`link_daemon`].
    pub(crate) fn acciv_session() -> SessionId {
        session(9)
    }

    /// A daemon on shard 0 with a gate, an NP link and an account inventory link.
    ///
    /// `np`: `None` = no NP config (no channel), `Some(false)` = a channel with no session, `Some(true)` = a
    /// connected channel. `acciv` is the same for the account inventory channel. A connected account inventory
    /// channel did its hello.
    pub(crate) fn link_daemon(np: Option<bool>, acciv: Option<bool>) -> H {
        let mut c = crate::Config {
            np: np.and_then(|_| np_config(false).np),
            ..config()
        };
        c.character.use_account_inventory = acciv.is_some();
        let mut h = daemon(&c);
        if np == Some(true) {
            let rec = h.feed(Event::Connected {
                session: session(50),
                link: NP_LINK,
                first: true,
            });
            assert!(rec.iter().all(|r| !matches!(r, Recorded::Close { .. })));
        }
        if acciv == Some(true) {
            let _ = h.feed(Event::Connected {
                session: acciv_session(),
                link: c.account_inventory_link,
                first: true,
            });
            let _ = h.packet(
                acciv_session(),
                AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_HELLO_OK_CMD.0,
                &[],
            );
        }
        let _ = sent();
        h
    }

    /// The number of transactions of the account inventory channel.
    pub(crate) fn acciv_tran_count(h: &H) -> usize {
        h.service
            .acciv
            .as_ref()
            .and_then(|ch| ch.tran.mgr.as_ref())
            .map_or(0, |m| m.len())
    }

    /// A daemon on shard 0 with an NP link and a gate. If `connected` is false, the NP session is not up, so
    /// each NP send fails.
    pub(crate) fn np_daemon(connected: bool) -> H {
        let mut h = daemon(&crate::Config {
            np: np_config(false).np,
            ..config()
        });
        if connected {
            let rec = h.feed(Event::Connected {
                session: session(50),
                link: NP_LINK,
                first: true,
            });
            assert!(rec.iter().all(|r| !matches!(r, Recorded::Close { .. })));
        }
        let _ = sent();
        h
    }

    /// Takes the one NP request that a job sent. Returns the request and its transaction. `rec` must be the one
    /// send to the NP session.
    pub(crate) fn np_request(h: &H, rec: &[Rec], command: ECommand) -> (Sent, Option<NpLobbyJobTransaction>) {
        assert!(
            matches!(rec, [Recorded::Send { session: s, .. }] if *s == session(50)),
            "{rec:?}"
        );
        let mut s = sent();
        assert_eq!(s.len(), 1);
        let request = s.remove(0);
        assert_eq!((request.0, request.2), (command, EMessageType::Request));
        let tran = h
            .service
            .npservchmgr
            .game_serv_channel
            .as_ref()
            .and_then(|ch| ch.base.tran_registry().find(request.1))
            .and_then(|item| item.context);
        (request, tran)
    }

    /// Starts a job with a task parameter. Returns the job id and the actions.
    pub(crate) fn start(
        h: &mut H,
        clikey: u64,
        kind: CliSessionJobKind,
        task: i32,
        param: TaskParam<'_>,
    ) -> (u64, Vec<Rec>) {
        drive(h, |d, cx| {
            let mut jc = JobCx {
                acciv: AccountInventoryLink::new(
                    &mut d.acciv,
                    d.config.character.use_account_inventory,
                    d.shard.id,
                ),
                cx,
                config: &d.config,
                table: &mut d.clisessions,
                gates: &d.lgatechmgr,
                world: crate::WorldLink::new(&mut d.token_desk, &d.gamedchmgr),
                np: NpLink::new(&mut d.npservchmgr, d.config.np.is_some(), d.shard.id),
            };
            d.job_mgr
                .start(CliSessionJob::new(clikey, kind), &mut jc, task, param)
        })
    }

    /// Runs a task of a job that waits. Returns the actions.
    pub(crate) fn exec(h: &mut H, jobid: u64, task: i32, param: TaskParam<'_>) -> Vec<Rec> {
        let (found, rec) = drive(h, |d, cx| d.execute_job(cx, jobid, task, param));
        assert!(found, "the job waits");
        rec
    }

    /// The session of the test.
    pub(crate) fn owner(h: &mut H, clikey: u64) -> &mut CliSession {
        h.service
            .clisessions
            .sessions
            .get_mut(&clikey)
            .unwrap_or_else(|| unreachable!("the session exists"))
    }

    /// The `LobbyDB` call that a job sent, with its reply.
    pub(crate) fn db(clikey: u64, jobid: u64, task: i32, call: LobbyDbCall) -> Rec {
        Rec::Job {
            job: crate::Job::LobbyDb {
                reply: Some(DbReply { clikey, jobid, task }),
                call,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::CharacterState;
    use crate::character::tests::character;

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn filter_banned_word_keeps_each_branch() {
        let filter = BannedWordFilter {
            words: vec![w("bad")],
        };
        assert_eq!(filter_banned_word(Some(&filter), &[]), SWF_INVALID_PARAMETER);
        assert_eq!(filter_banned_word(None, &w("ok")), SWF_ERROR);
        assert_eq!(filter_banned_word(Some(&filter), &w("bad")), SWF_FORBIDDEN);
        assert_eq!(filter_banned_word(Some(&filter), &w("ok")), SWF_OK);
    }

    #[test]
    fn get_character_in_slot_ignores_zero_slot() {
        let mut s = CliSession::new(1);
        s.characters = vec![character(0x100, CharacterState::IN_NORMAL)];
        let slot = s.characters[0].db.slotid;
        assert_eq!(get_character_in_slot(&s, &slot).map(|c| c.db.pcid), Some(0x100));
        assert!(get_character_in_slot(&s, &Id128::ZERO).is_none());
    }

    #[test]
    fn remove_character_removes_first_match_only() {
        let mut s = CliSession::new(1);
        s.characters = vec![
            character(0x100, CharacterState::IN_NORMAL),
            character(0x100, CharacterState::IN_DELETED),
        ];
        remove_character(&mut s, 0);
        assert_eq!(s.characters.len(), 2);
        remove_character(&mut s, 0x100);
        assert_eq!(s.characters.len(), 1);
        assert_eq!(s.characters[0].db.state, CharacterState::IN_DELETED);
        assert!(find_character(&mut s, 0).is_none());
    }

    #[test]
    fn get_lobby_service_by_type_first_id_match_decides() {
        let mut s = CliSession::new(1);
        s.service_entries = vec![
            crate::lobby_service::tests::entry(7, 2),
            crate::lobby_service::tests::entry(7, 1),
        ];
        assert!(get_lobby_service_by_type(&s, 7, 1).is_none());
        assert!(get_lobby_service_by_type(&s, 7, 2).is_some());
        assert!(get_lobby_service_by_type(&s, 8, 2).is_none());
    }

    #[test]
    fn get_lobby_service_by_type_mut_first_id_match_decides() {
        let mut s = CliSession::new(1);
        s.service_entries = vec![
            crate::lobby_service::tests::entry(7, 2),
            crate::lobby_service::tests::entry(7, 1),
        ];
        assert!(get_lobby_service_by_type_mut(&mut s, 7, 1).is_none());
        assert!(get_lobby_service_by_type_mut(&mut s, 7, 2).is_some());
        assert!(get_lobby_service_by_type_mut(&mut s, 8, 2).is_none());
    }

    #[test]
    fn add_and_remove_lobby_service_keep_each_branch() {
        let mut s = CliSession::new(1);
        add_lobby_service(&mut s, crate::lobby_service::tests::entry(7, 6));
        add_lobby_service(&mut s, crate::lobby_service::tests::entry(7, 2));
        assert_eq!(s.service_entries.len(), 2);
        remove_lobby_service(&mut s, 0);
        assert_eq!(s.service_entries.len(), 2);
        remove_lobby_service(&mut s, 8);
        assert_eq!(s.service_entries.len(), 2);
        remove_lobby_service(&mut s, 7);
        assert_eq!(s.service_entries.len(), 1);
        assert_eq!(s.service_entries[0].get_db().service_type, 2);
    }

    #[test]
    fn service_items_parse_the_config_key() {
        let ty = ServiceItemType::EXTEND_JUMPING_CHARACTER_CREATION_QUOTA;
        let items = CharacterConfig::DEFAULT.service_items();
        assert_eq!(items.as_ref().map(|i| i.id_list[4].clone()), Some(vec![111]));
        assert!(crate::service_items::check_service_item_data_id(
            items.as_ref(),
            ty,
            111
        ));
        assert!(!crate::service_items::check_service_item_data_id(
            items.as_ref(),
            ty,
            112
        ));
        let mut config = CharacterConfig::DEFAULT;
        config.item_data_ids_for_extend_jumping_character_creation_quota = Cow::Borrowed("111;x");
        assert_eq!(config.service_items(), None);
    }

    #[test]
    fn client_state_code_maps_each_state() {
        assert_eq!(client_state_code(ClientState::CLIENTSTATE_UNKNOWN), 0);
        assert_eq!(client_state_code(ClientState::CLIENTSTATE_IN_USUAL), 1);
        assert_eq!(client_state_code(ClientState::CLIENTSTATE_IN_WAIT_DELETION), 2);
        assert_eq!(client_state_code(ClientState::CLIENTSTATE_IN_STUCK), 3);
        assert_eq!(client_state_code(ClientState(7)), 0);
    }

    #[test]
    fn registries_find_by_wid() {
        let seam = CharacterSeam::DEFAULT;
        assert!(seam.game_world_registry.iter().next().is_none());
        assert!(seam.gamedchmgr.acquire(1101).is_none());
        let seam = testing::seam();
        assert!(seam.game_world_registry.get(1101).is_some());
        assert_eq!(seam.gamedchmgr.acquire(1101).map(|c| c.wid), Some(1101));
    }
}
