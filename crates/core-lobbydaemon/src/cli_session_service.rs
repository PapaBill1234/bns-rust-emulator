//! The content bans, the lobby services and the character slot functions of `CliSession` (card ld-session). C++
//! file: `CliSession.cpp`.
//!
//! LIFT: the functions are in a separate module, so that parallel work on `cli_session.rs` has no conflicts.
//!
//! The C++ functions `BindCharacterSlot`, `UpdateCharacterData` and `UpdateCharacterLevel` call `LobbyDB` and
//! wait. Each Rust function has two halves (R6):
//!
//! | Half | Does |
//! | --- | --- |
//! | `x` | The checks of the C++ function before the call. It gives the [`LobbyDbCall`] to run. |
//! | `x_done` | The C++ code after the call. It gets the [`DbOutcome`] and finds the character again. |
//!
//! PARITY: the C++ holds `_lock` while it waits for the database, so no other event can change the character.
//! In Rust, other events can come between the two halves. If the character is gone at the `_done` half, the
//! half gives `LOBERR_NO_SUCH_CHARACTER`.

use bloodlib::string_util::Id128;

use crate::character::Character;
use crate::character_seam::find_character;
use crate::cli_session::{CliSession, ContentBan, LobbyError};
use crate::lobby_db_call::{DbOutcome, LobbyDbCall};
use crate::lobby_service::{LobbyServiceEntry, RenameUserService};

// LIFT: the two constants are in this module, so that parallel work on `cli_session.rs` has no conflicts.
impl LobbyError {
    /// PDB: `LOBERR_DB_FAIL`.
    pub const LOBERR_DB_FAIL: Self = Self(2);
    /// PDB: `LOBERR_NOT_FOUND`.
    pub const LOBERR_NOT_FOUND: Self = Self(24);
}

/// PDB: `CliSession::CONTENT_BAN_ID_RMS_INQUIRY` (`CliSession::ReservedContentBanID`).
pub const CONTENT_BAN_ID_RMS_INQUIRY: i32 = 7;

/// PDB: `StsMsgLib::UserBan`. The fields that `CliSession::setContentBans` reads.
///
/// ❓ [`crate::np_service_channel::NpMessageBody`] has no `_StsMsgResponseListUserBans` body yet, so no NP code
/// makes this type. The caller (`StartCliSessionWnpTokenJob`, step `ListUserBans`) is not ported.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserBan {
    /// PDB: `nContentBanId`.
    pub content_ban_id: i32,
    /// PDB: `pwszContenBanPolicyId`. `None` = null.
    pub content_ban_policy_id: Option<String>,
    /// PDB: `tEffectiveFrom`, in Unix seconds.
    pub effective_from: i64,
    /// PDB: `tEffectiveUntil`, in Unix seconds.
    pub effective_until: i64,
}

/// LIFT: the virtual call `LobbyService::IsServiceTarget(Character*)`. The C++ calls it in
/// `CliSession::queryLobbyService` (0x376b0).
///
/// - The base (`LobbyService`, 0xefb20, folded) gives false. `AddSlotService`,
///   `ExtendJumpingCharacterCreationQuotaService` and `RenameUserService` do not override it.
/// - ❓ The C++ lift has only stubs for the overrides: `ChangeCharacterRaceService`, `ChangeCharacterSexService`
///   and `CharacterCosmesisService` (0x6c760, folded) and `RenameCharacterService` (0x6e170). Only IDA can give
///   their bodies. Until then the Rust gives false for them.
const fn is_service_target(entry: &LobbyServiceEntry, _pc: &Character) -> bool {
    match entry {
        LobbyServiceEntry::AddSlot(s) => s.base.is_service_target(),
        LobbyServiceEntry::ExtendJumpingCharacterCreationQuota(s) => s.base.is_service_target(),
        LobbyServiceEntry::RenameUser(s) => s.base.is_service_target(),
        LobbyServiceEntry::ChangeCharacterRace(_)
        | LobbyServiceEntry::ChangeCharacterSex(_)
        | LobbyServiceEntry::CharacterCosmesis(_)
        | LobbyServiceEntry::RenameCharacter(_) => false,
    }
}

impl CliSession {
    /// PDB: `CliSession::setContentBans` (LobbyDaemon 0x366e0).
    ///
    /// The function clears `_bans` and adds each valid ban of the NP response. `None` is the C++ null pointer. A
    /// ban with an id of 0 or less is not added. A second ban with the same id keeps the first `from` and takes
    /// the later `to`.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "caller StartCliSessionWnpTokenJob (step ListUserBans) not ported"
        )
    )]
    pub(crate) fn set_content_bans(&mut self, bans: Option<&[UserBan]>) {
        self.bans.clear();
        // LIFT: `nUserBanCount <= 0` is an empty slice. The C++ `reserve` call has no effect on the result.
        let Some(bans) = bans else {
            return;
        };
        for ban in bans {
            let policy_id = ban.content_ban_policy_id.as_deref().unwrap_or("(null)");
            if ban.content_ban_id <= 0 {
                tracing::error!(
                    id = ban.content_ban_id, policy_id, from = ban.effective_from, to = ban.effective_until,
                    cli_key = self.clikey, cli_state = %self.state,
                    "[cs], set content-ban fail; invalid content-ban-id"
                );
                continue;
            }
            match self.bans.iter_mut().find(|b| b.id == ban.content_ban_id) {
                None => self.bans.push(ContentBan {
                    id: ban.content_ban_id,
                    from: ban.effective_from,
                    to: ban.effective_until,
                }),
                Some(item) => {
                    if item.to < ban.effective_until {
                        item.to = ban.effective_until;
                    }
                }
            }
            tracing::debug!(
                id = ban.content_ban_id, policy_id, from = ban.effective_from, to = ban.effective_until,
                cli_key = self.clikey, cli_state = %self.state,
                "[cs], set content-ban"
            );
        }
    }

    /// PDB: `CliSession::setRMSInquiryResult` (LobbyDaemon 0x36960).
    ///
    /// `result` is `resp->pszResult`. `None` is a null `resp` or a null `pszResult`. The result `decline` adds the
    /// ban `CONTENT_BAN_ID_RMS_INQUIRY` with no end, if the session does not have it yet.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "caller StartCliSessionWnpTokenJob (step GetRmsInquiry) not ported"
        )
    )]
    pub(crate) fn set_rms_inquiry_result(&mut self, result: Option<&str>) {
        if result != Some("decline") {
            return;
        }
        if let Some(ban) = self.bans.iter().find(|b| b.id == CONTENT_BAN_ID_RMS_INQUIRY) {
            tracing::error!(
                content_ban_id = ban.id,
                "[rms], rms inquiry failed, content ban id already exists"
            );
            return;
        }
        self.bans.push(ContentBan {
            id: CONTENT_BAN_ID_RMS_INQUIRY,
            from: 0,
            to: i64::MAX,
        });
    }

    /// PDB: `CliSession::fetchContentBans` (LobbyDaemon 0x36df0).
    ///
    /// LIFT: the C++ writes a repeat block to the packet: one item (`id`, `from`, `to`; 20 bytes) for each ban.
    /// This function gives the bans to write, in order. The caller writes the packet. The C++ branches have no
    /// Rust form here: a null `fp` (`LOBERR_INVALID_PARAMETER`) cannot occur, and a compose failure
    /// (`LOBERR_SYSTEM`) comes from the encode step of the caller.
    ///
    /// ❓ The C++ caller of 0x36df0 is not in the lift. The packet, its command and its format string are not
    /// known.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller of CliSession::fetchContentBans not ported")
    )]
    pub(crate) fn fetch_content_bans(&self) -> &[ContentBan] {
        &self.bans
    }

    /// PDB: `CliSession::addLobbyService` (LobbyDaemon 0x373a0).
    ///
    /// LIFT: the C++ tests `serviceEntry == nullptr` and logs `[cs], add lobby-service fail; invalid param`. A
    /// Rust value is never null, so the function always adds the entry and gives true. The C++ callers test the
    /// result, so the Rust function keeps it.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "callers AddSlotJob, RenameCharacterJob and the other service jobs not ported"
        )
    )]
    pub(crate) fn add_lobby_service(&mut self, service_entry: LobbyServiceEntry) -> bool {
        let db = *service_entry.get_db();
        self.service_entries.push(service_entry);
        tracing::debug!(
            lobby_service_id = db.service_id, r#type = db.service_type, state = db.service_state,
            item_instance_id = db.item_instance_id, cli_key = self.clikey, cli_state = %self.state,
            "[cs], add lobby-service ok"
        );
        true
    }

    /// PDB: `CliSession::removeLobbyService` (LobbyDaemon 0x37530).
    ///
    /// A service id of 0 does nothing. Only the first entry with the service id goes.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "callers AddSlotJob, RenameCharacterJob and the other service jobs not ported"
        )
    )]
    pub(crate) fn remove_lobby_service(&mut self, service_id: u64) {
        if service_id == 0 {
            tracing::error!(
                cli_key = self.clikey, cli_state = %self.state,
                "[cs], remove service entry fail; invalid parameter"
            );
            return;
        }
        // LIFT: the C++ skips a null entry. The Rust vector has no null entry.
        if let Some(i) = self
            .service_entries
            .iter()
            .position(|e| e.get_db().service_id == service_id)
        {
            self.service_entries.remove(i);
            tracing::debug!(
                lobby_service_id = service_id, cli_key = self.clikey, cli_state = %self.state,
                "[cs], remove service entry ok"
            );
            return;
        }
        tracing::error!(
            lobby_service_id = service_id, cli_key = self.clikey, cli_state = %self.state,
            "[cs], remove service entry fail; no such entry exists"
        );
    }

    /// PDB: `CliSession::getLobbyServiceByType` (LobbyDaemon 0x37670).
    ///
    /// The first entry with the service id decides: the function gives it if its type is `type`, else `None`.
    #[must_use]
    pub fn get_lobby_service_by_type(&self, service_id: u64, r#type: i32) -> Option<&LobbyServiceEntry> {
        self.service_entries
            .iter()
            .find(|e| e.get_db().service_id == service_id)
            .filter(|e| i32::from(e.get_db().service_type) == r#type)
    }

    /// PDB: `CliSession::queryLobbyService` (LobbyDaemon 0x376b0).
    ///
    /// It gives the first entry for which `LobbyService::IsServiceTarget(pc)` is true.
    ///
    /// LIFT: the C++ tests `pc == nullptr` and logs `[cs], query service entry fail; invalid parameter`. A Rust
    /// reference is never null.
    ///
    /// ❓ The overrides of `IsServiceTarget(Character*)` are stubs in the C++ lift (see [`is_service_target`]).
    /// Until IDA gives their bodies, the function gives `None`.
    #[must_use]
    pub fn query_lobby_service(&self, pc: &Character) -> Option<&LobbyServiceEntry> {
        self.service_entries.iter().find(|e| is_service_target(e, pc))
    }

    /// PDB: `CliSession::addRenameUserService` (LobbyDaemon 0x37790).
    ///
    /// The session holds one rename-user service. A second one gives false.
    ///
    /// LIFT: the C++ tests `serviceEntry == nullptr` and logs `[cs], add rename user service fail; invalid param`.
    /// A Rust value is never null.
    #[cfg_attr(not(test), expect(dead_code, reason = "caller ChangeUserNameJob not ported"))]
    pub(crate) fn add_rename_user_service(&mut self, service_entry: RenameUserService) -> bool {
        if self.rename_user_service_entry.is_some() {
            tracing::error!(
                cli_key = self.clikey, cli_state = %self.state,
                "[cs], add rename user service fail; already exists"
            );
            return false;
        }
        let db = *service_entry.base.get_db();
        self.rename_user_service_entry = Some(service_entry);
        tracing::debug!(
            lobby_service_id = db.service_id, r#type = db.service_type, state = db.service_state,
            item_instance_id = db.item_instance_id, cli_key = self.clikey, cli_state = %self.state,
            "[cs], add rename user service ok"
        );
        true
    }

    /// PDB: `CliSession::BindCharacterSlot` (LobbyDaemon 0x37eb0). The first half: the checks before
    /// `LobbyDB::BindCharacterSlot`.
    ///
    /// # Errors
    /// `LOBERR_INVALID_PARAMETER` (a pcid of 0 or a zero slot id), `LOBERR_NO_SUCH_CHARACTER` or
    /// `LOBERR_NOT_FOUND` (the character has a slot already).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller BindCharacterSlotJob not ported")
    )]
    pub(crate) fn bind_character_slot(&self, pcid: u64, slotid: &Id128) -> Result<LobbyDbCall, LobbyError> {
        if pcid == 0 || slotid.is_zero() {
            tracing::error!(
                pcid, slot_id = %slotid, cli_key = self.clikey, cli_state = %self.state,
                "[cs], bind character slot fail; invalid parameter"
            );
            return Err(LobbyError::LOBERR_INVALID_PARAMETER);
        }
        // LIFT: no lock; the shard owns the session (C++ `_lock`, 0x37eb0). 0x37eb0 inlines the pcid search.
        let Some(pc) = self.characters.iter().find(|c| c.db.pcid == pcid) else {
            return Err(LobbyError::LOBERR_NO_SUCH_CHARACTER);
        };
        if !pc.db.slotid.is_zero() {
            return Err(LobbyError::LOBERR_NOT_FOUND);
        }
        Ok(LobbyDbCall::BindCharacterSlot {
            pcid,
            slotid: *slotid,
        })
    }

    /// PDB: `CliSession::BindCharacterSlot` (LobbyDaemon 0x37eb0). The second half: the code after
    /// `LobbyDB::BindCharacterSlot`.
    ///
    /// # Errors
    /// `LOBERR_DB_FAIL` if the call fails. `LOBERR_NO_SUCH_CHARACTER` if the character is gone (PARITY, see the
    /// module doc).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller BindCharacterSlotJob not ported")
    )]
    pub(crate) fn bind_character_slot_done(
        &mut self,
        pcid: u64,
        slotid: &Id128,
        outcome: DbOutcome,
    ) -> Result<(), LobbyError> {
        if let Err(dbrtn) = outcome {
            tracing::error!(dbrtn, pcid, slot_id = %slotid, "[cs], bind character slot db fail");
            return Err(LobbyError::LOBERR_DB_FAIL);
        }
        let Some(pc) = find_character(self, pcid) else {
            return Err(LobbyError::LOBERR_NO_SUCH_CHARACTER);
        };
        pc.set_slot_id(slotid);
        Ok(())
    }

    /// PDB: `CliSession::UpdateCharacterData` (LobbyDaemon 0x381c0). The first half: the checks before
    /// `LobbyDB::UpdateCharacterData`.
    ///
    /// # Errors
    /// `LOBERR_INVALID_PARAMETER` or `LOBERR_NO_SUCH_CHARACTER`.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "caller HandleLobbyGame_UpdateCharacterDataNotify not ported"
        )
    )]
    pub(crate) fn update_character_data(
        &self,
        pcid: u64,
        level: i16,
        showcase: &[u8],
    ) -> Result<LobbyDbCall, LobbyError> {
        // LIFT: the original tests only `showcaseSize != 0` (0x381c0). The C++ lift adds the range guard of
        // `Character::SetShowcase` (1..=512). The Rust keeps the original test; a slice has no negative size.
        if pcid == 0 || level <= 0 || showcase.is_empty() {
            tracing::error!(
                pcid, level, showcase_size = showcase.len(), cli_key = self.clikey, cli_state = %self.state,
                "[cs], update pc showcase fail; invalid parameter"
            );
            return Err(LobbyError::LOBERR_INVALID_PARAMETER);
        }
        // LIFT: no lock; the shard owns the session (C++ `_lock`, 0x381c0).
        let Some(pc) = self.get_character(pcid) else {
            return Err(LobbyError::LOBERR_NO_SUCH_CHARACTER);
        };
        Ok(LobbyDbCall::UpdateCharacterData {
            pcid,
            job: pc.db.job,
            level,
            showcase: showcase.to_vec(),
        })
    }

    /// PDB: `CliSession::UpdateCharacterData` (LobbyDaemon 0x381c0). The second half: the code after
    /// `LobbyDB::UpdateCharacterData`.
    ///
    /// BUG: 0x381c0: a showcase of more than 512 bytes goes to the database. Then `Character::SetShowcase`
    /// refuses it and the character keeps the old showcase, but the result is still true. Client sees: the old
    /// showcase until the next character list load.
    ///
    /// # Errors
    /// `LOBERR_DB_FAIL` (the call fails with a `dbrtn` other than 0), `LOBERR_SYSTEM` (the call fails with
    /// `dbrtn` 0) or `LOBERR_NO_SUCH_CHARACTER` (PARITY, see the module doc).
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "caller HandleLobbyGame_UpdateCharacterDataNotify not ported"
        )
    )]
    pub(crate) fn update_character_data_done(
        &mut self,
        pcid: u64,
        level: i16,
        showcase: &[u8],
        outcome: DbOutcome,
    ) -> Result<(), LobbyError> {
        if let Err(dbrtn) = outcome {
            return Err(if dbrtn != 0 {
                LobbyError::LOBERR_DB_FAIL
            } else {
                LobbyError::LOBERR_SYSTEM
            });
        }
        let Some(pc) = find_character(self, pcid) else {
            return Err(LobbyError::LOBERR_NO_SUCH_CHARACTER);
        };
        // The C++ does not test the two results.
        pc.set_level(level);
        pc.set_showcase(showcase);
        Ok(())
    }

    /// PDB: `CliSession::UpdateCharacterLevel` (LobbyDaemon 0x38380). The first half: the checks before
    /// `LobbyDB::UpdateCharacterLevel`.
    ///
    /// LIFT: the R-4 card text says that the C++ has an empty loop and always gives true. The C++ lift (commit
    /// 2aa818f and later) has the full body: the pcid search, `LobbyDB::UpdateCharacterLevel` and
    /// `Character::SetLevel`. The Rust ports that body.
    ///
    /// # Errors
    /// `LOBERR_INVALID_PARAMETER` or `LOBERR_NO_SUCH_CHARACTER`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller of CliSession::UpdateCharacterLevel not ported")
    )]
    pub(crate) fn update_character_level(&self, pcid: u64, level: i16) -> Result<LobbyDbCall, LobbyError> {
        if pcid == 0 || level <= 0 {
            tracing::error!(
                pcid, level, cli_key = self.clikey, cli_state = %self.state,
                "[cs], update character level fail; invalid parameter"
            );
            return Err(LobbyError::LOBERR_INVALID_PARAMETER);
        }
        // LIFT: no lock; the shard owns the session (C++ `_lock`, 0x38380). 0x38380 inlines the pcid search.
        if !self.characters.iter().any(|c| c.db.pcid == pcid) {
            return Err(LobbyError::LOBERR_NO_SUCH_CHARACTER);
        }
        Ok(LobbyDbCall::UpdateCharacterLevel { pcid, level })
    }

    /// PDB: `CliSession::UpdateCharacterLevel` (LobbyDaemon 0x38380). The second half: the code after
    /// `LobbyDB::UpdateCharacterLevel`.
    ///
    /// # Errors
    /// `LOBERR_DB_FAIL` (the call fails with a `dbrtn` other than 0), `LOBERR_SYSTEM` (the call fails with
    /// `dbrtn` 0) or `LOBERR_NO_SUCH_CHARACTER` (PARITY, see the module doc).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller of CliSession::UpdateCharacterLevel not ported")
    )]
    pub(crate) fn update_character_level_done(
        &mut self,
        pcid: u64,
        level: i16,
        outcome: DbOutcome,
    ) -> Result<(), LobbyError> {
        if let Err(dbrtn) = outcome {
            return Err(if dbrtn != 0 {
                LobbyError::LOBERR_DB_FAIL
            } else {
                LobbyError::LOBERR_SYSTEM
            });
        }
        let Some(pc) = find_character(self, pcid) else {
            return Err(LobbyError::LOBERR_NO_SUCH_CHARACTER);
        };
        // The C++ does not test the result.
        pc.set_level(level);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::CharacterState;
    use crate::character::tests::character;
    use crate::lobby_db_call::DbOut;
    use crate::lobby_service::tests::entry;
    use crate::lobby_service::{LobbyServiceDb, RenameCharacterService};

    const PCID: u64 = 0x100;

    fn ban(id: i32, from: i64, until: i64) -> UserBan {
        UserBan {
            content_ban_id: id,
            content_ban_policy_id: None,
            effective_from: from,
            effective_until: until,
        }
    }

    fn cb(id: i32, from: i64, to: i64) -> ContentBan {
        ContentBan { id, from, to }
    }

    fn session_with_pc() -> CliSession {
        let mut cs = CliSession::new(1);
        cs.characters = vec![character(PCID, CharacterState::IN_NORMAL)];
        cs
    }

    fn rename_user(service_id: u64) -> RenameUserService {
        let mut s = RenameUserService::default();
        s.base.setup(&LobbyServiceDb {
            service_id,
            service_type: 4,
            ..LobbyServiceDb::default()
        });
        s
    }

    #[test]
    fn set_content_bans_null_clears() {
        let mut cs = CliSession::new(1);
        cs.bans = vec![cb(1, 2, 3)];
        cs.set_content_bans(None);
        assert!(cs.bans.is_empty());
    }

    #[test]
    fn set_content_bans_empty_clears() {
        let mut cs = CliSession::new(1);
        cs.bans = vec![cb(1, 2, 3)];
        cs.set_content_bans(Some(&[]));
        assert!(cs.bans.is_empty());
    }

    #[test]
    fn set_content_bans_skips_invalid_id() {
        let mut cs = CliSession::new(1);
        cs.set_content_bans(Some(&[ban(0, 1, 2), ban(-3, 1, 2), ban(4, 10, 20)]));
        assert_eq!(cs.bans, [cb(4, 10, 20)]);
    }

    #[test]
    fn set_content_bans_same_id_takes_later_to() {
        let mut cs = CliSession::new(1);
        cs.set_content_bans(Some(&[
            ban(4, 10, 20),
            ban(5, 1, 2),
            ban(4, 5, 30),
            ban(4, 0, 25),
        ]));
        // The first `from` stays. The `to` grows only.
        assert_eq!(cs.bans, [cb(4, 10, 30), cb(5, 1, 2)]);
    }

    #[test]
    fn set_rms_inquiry_result_not_decline_does_nothing() {
        let mut cs = CliSession::new(1);
        cs.set_rms_inquiry_result(None);
        cs.set_rms_inquiry_result(Some("accept"));
        cs.set_rms_inquiry_result(Some("Decline"));
        assert!(cs.bans.is_empty());
    }

    #[test]
    fn set_rms_inquiry_result_decline_adds_ban() {
        let mut cs = CliSession::new(1);
        cs.bans = vec![cb(4, 10, 20)];
        cs.set_rms_inquiry_result(Some("decline"));
        assert_eq!(
            cs.bans,
            [cb(4, 10, 20), cb(CONTENT_BAN_ID_RMS_INQUIRY, 0, i64::MAX)]
        );
    }

    #[test]
    fn set_rms_inquiry_result_decline_twice_adds_one_ban() {
        let mut cs = CliSession::new(1);
        cs.bans = vec![cb(CONTENT_BAN_ID_RMS_INQUIRY, 5, 6)];
        cs.set_rms_inquiry_result(Some("decline"));
        assert_eq!(cs.bans, [cb(CONTENT_BAN_ID_RMS_INQUIRY, 5, 6)]);
    }

    #[test]
    fn fetch_content_bans_gives_bans_in_order() {
        let mut cs = CliSession::new(1);
        assert!(cs.fetch_content_bans().is_empty());
        cs.bans = vec![cb(4, 10, 20), cb(1, 2, 3)];
        assert_eq!(cs.fetch_content_bans(), [cb(4, 10, 20), cb(1, 2, 3)]);
    }

    #[test]
    fn add_lobby_service_ok_appends() {
        let mut cs = CliSession::new(1);
        assert!(cs.add_lobby_service(entry(7, 2)));
        assert!(cs.add_lobby_service(entry(7, 3)));
        assert_eq!(cs.service_entries, [entry(7, 2), entry(7, 3)]);
    }

    #[test]
    fn remove_lobby_service_zero_id_does_nothing() {
        let mut cs = CliSession::new(1);
        cs.service_entries = vec![entry(0, 2)];
        cs.remove_lobby_service(0);
        assert_eq!(cs.service_entries.len(), 1);
    }

    #[test]
    fn remove_lobby_service_removes_first_match_only() {
        let mut cs = CliSession::new(1);
        cs.service_entries = vec![entry(7, 2), entry(8, 2), entry(7, 3)];
        cs.remove_lobby_service(7);
        assert_eq!(cs.service_entries, [entry(8, 2), entry(7, 3)]);
    }

    #[test]
    fn remove_lobby_service_no_such_entry() {
        let mut cs = CliSession::new(1);
        cs.service_entries = vec![entry(8, 2)];
        cs.remove_lobby_service(9);
        assert_eq!(cs.service_entries, [entry(8, 2)]);
    }

    #[test]
    fn get_lobby_service_by_type_first_id_match_decides() {
        let mut cs = CliSession::new(1);
        cs.service_entries = vec![entry(7, 2), entry(7, 1)];
        assert_eq!(cs.get_lobby_service_by_type(7, 2), Some(&entry(7, 2)));
        // The first entry with id 7 has type 2, so type 1 finds nothing.
        assert_eq!(cs.get_lobby_service_by_type(7, 1), None);
        assert_eq!(cs.get_lobby_service_by_type(8, 2), None);
    }

    #[test]
    fn query_lobby_service_no_target() {
        let mut cs = session_with_pc();
        let pc = cs.characters[0].clone();
        assert_eq!(cs.query_lobby_service(&pc), None);
        // ❓ The stubbed overrides give false, so an entry of each kind finds nothing.
        cs.service_entries = vec![
            entry(1, 6),
            LobbyServiceEntry::RenameUser(rename_user(2)),
            LobbyServiceEntry::RenameCharacter(RenameCharacterService::default()),
        ];
        assert_eq!(cs.query_lobby_service(&pc), None);
    }

    #[test]
    fn add_rename_user_service_ok() {
        let mut cs = CliSession::new(1);
        assert!(cs.add_rename_user_service(rename_user(5)));
        assert_eq!(cs.rename_user_service_entry, Some(rename_user(5)));
    }

    #[test]
    fn add_rename_user_service_already_exists() {
        let mut cs = CliSession::new(1);
        cs.rename_user_service_entry = Some(rename_user(5));
        assert!(!cs.add_rename_user_service(rename_user(6)));
        assert_eq!(cs.rename_user_service_entry, Some(rename_user(5)));
    }

    #[test]
    fn bind_character_slot_invalid_parameter() {
        let cs = session_with_pc();
        let slot = Id128::from_halves(3, 4);
        assert_eq!(
            cs.bind_character_slot(0, &slot),
            Err(LobbyError::LOBERR_INVALID_PARAMETER)
        );
        assert_eq!(
            cs.bind_character_slot(PCID, &Id128::ZERO),
            Err(LobbyError::LOBERR_INVALID_PARAMETER)
        );
    }

    #[test]
    fn bind_character_slot_no_such_character() {
        let cs = session_with_pc();
        assert_eq!(
            cs.bind_character_slot(PCID + 1, &Id128::from_halves(3, 4)),
            Err(LobbyError::LOBERR_NO_SUCH_CHARACTER)
        );
    }

    #[test]
    fn bind_character_slot_slot_already_bound() {
        // The test character has a slot id.
        let cs = session_with_pc();
        assert_eq!(
            cs.bind_character_slot(PCID, &Id128::from_halves(3, 4)),
            Err(LobbyError::LOBERR_NOT_FOUND)
        );
    }

    #[test]
    fn bind_character_slot_ok_then_done_sets_slot() {
        let mut cs = session_with_pc();
        cs.characters[0].db.slotid = Id128::ZERO;
        let slot = Id128::from_halves(3, 4);
        assert_eq!(
            cs.bind_character_slot(PCID, &slot),
            Ok(LobbyDbCall::BindCharacterSlot {
                pcid: PCID,
                slotid: slot
            })
        );
        assert_eq!(cs.bind_character_slot_done(PCID, &slot, Ok(DbOut::None)), Ok(()));
        assert_eq!(cs.characters[0].db.slotid, slot);
    }

    #[test]
    fn bind_character_slot_done_db_fail() {
        let mut cs = session_with_pc();
        cs.characters[0].db.slotid = Id128::ZERO;
        let slot = Id128::from_halves(3, 4);
        assert_eq!(
            cs.bind_character_slot_done(PCID, &slot, Err(0)),
            Err(LobbyError::LOBERR_DB_FAIL)
        );
        assert_eq!(
            cs.bind_character_slot_done(PCID, &slot, Err(-5)),
            Err(LobbyError::LOBERR_DB_FAIL)
        );
        assert!(cs.characters[0].db.slotid.is_zero());
    }

    #[test]
    fn bind_character_slot_done_character_gone() {
        let mut cs = CliSession::new(1);
        assert_eq!(
            cs.bind_character_slot_done(PCID, &Id128::from_halves(3, 4), Ok(DbOut::None)),
            Err(LobbyError::LOBERR_NO_SUCH_CHARACTER)
        );
    }

    #[test]
    fn update_character_data_invalid_parameter() {
        let cs = session_with_pc();
        for (pcid, level, showcase) in [
            (0, 5, &[1u8][..]),
            (PCID, 0, &[1]),
            (PCID, -1, &[1]),
            (PCID, 5, &[]),
        ] {
            assert_eq!(
                cs.update_character_data(pcid, level, showcase),
                Err(LobbyError::LOBERR_INVALID_PARAMETER)
            );
        }
    }

    #[test]
    fn update_character_data_no_such_character() {
        let cs = session_with_pc();
        assert_eq!(
            cs.update_character_data(PCID + 1, 5, &[1]),
            Err(LobbyError::LOBERR_NO_SUCH_CHARACTER)
        );
    }

    #[test]
    fn update_character_data_ok_then_done_sets_level_and_showcase() {
        let mut cs = session_with_pc();
        assert_eq!(
            cs.update_character_data(PCID, 50, &[9, 8]),
            Ok(LobbyDbCall::UpdateCharacterData {
                pcid: PCID,
                job: 1,
                level: 50,
                showcase: vec![9, 8],
            })
        );
        assert_eq!(
            cs.update_character_data_done(PCID, 50, &[9, 8], Ok(DbOut::None)),
            Ok(())
        );
        assert_eq!(cs.characters[0].db.level, 50);
        assert_eq!(cs.characters[0].db.showcase, [9, 8]);
    }

    #[test]
    fn update_character_data_oversized_showcase_keeps_old() {
        // BUG: 0x381c0: the call goes to the database and the result is true, but `SetShowcase` refuses the data.
        let mut cs = session_with_pc();
        let big = vec![7u8; 0x201];
        assert!(cs.update_character_data(PCID, 50, &big).is_ok());
        assert_eq!(
            cs.update_character_data_done(PCID, 50, &big, Ok(DbOut::None)),
            Ok(())
        );
        assert_eq!(cs.characters[0].db.level, 50);
        assert_eq!(cs.characters[0].db.showcase, [1, 2, 3]);
    }

    #[test]
    fn update_character_data_done_db_fail_and_system() {
        let mut cs = session_with_pc();
        assert_eq!(
            cs.update_character_data_done(PCID, 50, &[9], Err(-2)),
            Err(LobbyError::LOBERR_DB_FAIL)
        );
        assert_eq!(
            cs.update_character_data_done(PCID, 50, &[9], Err(0)),
            Err(LobbyError::LOBERR_SYSTEM)
        );
        assert_eq!(cs.characters[0].db.level, 45);
        assert_eq!(cs.characters[0].db.showcase, [1, 2, 3]);
    }

    #[test]
    fn update_character_data_done_character_gone() {
        let mut cs = CliSession::new(1);
        assert_eq!(
            cs.update_character_data_done(PCID, 50, &[9], Ok(DbOut::None)),
            Err(LobbyError::LOBERR_NO_SUCH_CHARACTER)
        );
    }

    #[test]
    fn update_character_level_invalid_parameter() {
        let cs = session_with_pc();
        assert_eq!(
            cs.update_character_level(0, 5),
            Err(LobbyError::LOBERR_INVALID_PARAMETER)
        );
        assert_eq!(
            cs.update_character_level(PCID, 0),
            Err(LobbyError::LOBERR_INVALID_PARAMETER)
        );
    }

    #[test]
    fn update_character_level_no_such_character() {
        let cs = session_with_pc();
        assert_eq!(
            cs.update_character_level(PCID + 1, 5),
            Err(LobbyError::LOBERR_NO_SUCH_CHARACTER)
        );
    }

    #[test]
    fn update_character_level_ok_then_done_sets_level() {
        let mut cs = session_with_pc();
        assert_eq!(
            cs.update_character_level(PCID, 46),
            Ok(LobbyDbCall::UpdateCharacterLevel {
                pcid: PCID,
                level: 46
            })
        );
        assert_eq!(cs.update_character_level_done(PCID, 46, Ok(DbOut::None)), Ok(()));
        assert_eq!(cs.characters[0].db.level, 46);
    }

    #[test]
    fn update_character_level_done_db_fail_and_system() {
        let mut cs = session_with_pc();
        assert_eq!(
            cs.update_character_level_done(PCID, 46, Err(3)),
            Err(LobbyError::LOBERR_DB_FAIL)
        );
        assert_eq!(
            cs.update_character_level_done(PCID, 46, Err(0)),
            Err(LobbyError::LOBERR_SYSTEM)
        );
        assert_eq!(cs.characters[0].db.level, 45);
    }

    #[test]
    fn update_character_level_done_character_gone() {
        let mut cs = CliSession::new(1);
        assert_eq!(
            cs.update_character_level_done(PCID, 46, Ok(DbOut::None)),
            Err(LobbyError::LOBERR_NO_SUCH_CHARACTER)
        );
    }
}
