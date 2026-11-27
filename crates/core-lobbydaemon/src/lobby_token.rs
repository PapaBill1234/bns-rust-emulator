//! The tokens that let a client move between the lobby and a game world. C++ file: `LobbyToken.cpp`.

use std::collections::BTreeMap;

use contract::{Millis, ShardId};

use crate::lobby_job::shard_key;

/// PDB: `LobbyToken::Kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind(pub i32);

impl Kind {
    /// PDB: `TOKEN_ENTER_GAME_WORLD`.
    pub const TOKEN_ENTER_GAME_WORLD: Self = Self(1);
    /// PDB: `TOKEN_LEAVE_GAME_WORLD`.
    pub const TOKEN_LEAVE_GAME_WORLD: Self = Self(2);
}

/// PDB: `LobbyToken`.
///
/// LIFT: the kind is a field, not a class. The two target fields of `EnterGameWorldToken` are in the one struct.
/// They are 0 in a token of another kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbyToken {
    /// PDB: `GetKind`.
    pub kind: Kind,
    /// PDB: `_clisession`. LIFT: the cli-key.
    pub clikey: u64,
    /// PDB: `_expire`.
    pub expire: Millis,
    /// PDB: `EnterGameWorldToken::_targetGameWorld`.
    pub target_game_world: i16,
    /// PDB: `EnterGameWorldToken::_targetPcid`.
    pub target_pcid: u64,
}

/// LIFT: the fail result of [`LobbyTokenDesk::verify_token`]. PDB: the `expired` out parameter of
/// `LobbyTokenDesk::Verify` (true = `Expired`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerifyFail {
    /// The key is not known, or the kind or the cli-key does not agree.
    Fail,
    /// The token is too old.
    Expired,
}

/// PDB: `LobbyTokenDesk`.
#[derive(Debug)]
pub struct LobbyTokenDesk {
    /// PDB: `_tokenLifeTime`. Milliseconds.
    token_life_time: u64,
    /// PDB: the static counter of `GenerateLobbyTokenkey` (LobbyDaemon 0x99460).
    seed: u64,
    /// LIFT: the high bits of each token key.
    shard: ShardId,
    /// PDB: `_tokenmap`. LIFT: `_tokenlist` has the same sequence as the keys, so the map is sufficient.
    tokenmap: BTreeMap<u64, LobbyToken>,
}

impl LobbyTokenDesk {
    /// PDB: `LobbyTokenDesk::LobbyTokenDesk` (LobbyDaemon 0x96c30).
    #[must_use]
    pub const fn new(token_life_time: u64, shard: ShardId) -> Self {
        Self {
            token_life_time,
            seed: 0,
            shard,
            tokenmap: BTreeMap::new(),
        }
    }

    /// PDB: `GenerateLobbyTokenkey` (LobbyDaemon 0x99460).
    ///
    /// PARITY: the C++ has one counter for the process. Each shard has its own counter, and the shard id is in
    /// the high bits.
    fn keygen(&mut self) -> u64 {
        self.seed = self.seed.wrapping_add(1);
        if shard_key(ShardId(0), self.seed) == 0 {
            tracing::error!("[lobby], token-key overflow");
            self.seed = 1;
        }
        shard_key(self.shard, self.seed)
    }

    /// LIFT: a test hook. The next key is the last key again, so the next issue fails. No PDB name.
    #[cfg(test)]
    pub(crate) const fn rewind(&mut self) {
        self.seed = self.seed.wrapping_sub(1);
    }

    /// The number of tokens.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tokenmap.len()
    }

    /// True if the desk has no token.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tokenmap.is_empty()
    }

    /// PDB: `LobbyTokenDesk::Issue` (LobbyDaemon 0x96e20). Returns the token key.
    ///
    /// LIFT: `LobbyTokenDesk::Tick` (0x97240) is not lifted. To keep the map small, this function first removes
    /// the tokens that are too old. It does not call `LobbyToken::Expire` (0x96b00, not lifted).
    pub fn issue(&mut self, kind: Kind, clikey: u64, now: Millis) -> Option<u64> {
        self.issue_token(kind, clikey, 0, 0, now)
    }

    /// PDB: `LobbyTokenDesk::Issue` (LobbyDaemon 0x96e20) with an `EnterGameWorldToken(owner, wid, pcid)`.
    /// Returns the token key.
    pub fn issue_enter_game_world(&mut self, clikey: u64, wid: i16, pcid: u64, now: Millis) -> Option<u64> {
        self.issue_token(Kind::TOKEN_ENTER_GAME_WORLD, clikey, wid, pcid, now)
    }

    // LIFT: the body of `LobbyTokenDesk::Issue` (0x96e20) for each token class. No PDB name.
    fn issue_token(&mut self, kind: Kind, clikey: u64, wid: i16, pcid: u64, now: Millis) -> Option<u64> {
        while let Some(entry) = self.tokenmap.first_entry() {
            if entry.get().expire.0 > now.0 {
                break;
            }
            entry.remove();
        }
        let tokenkey = self.keygen();
        let expire = Millis(now.0.saturating_add(self.token_life_time));
        if self
            .tokenmap
            .insert(
                tokenkey,
                LobbyToken {
                    kind,
                    clikey,
                    expire,
                    target_game_world: wid,
                    target_pcid: pcid,
                },
            )
            .is_some()
        {
            tracing::error!(
                kind = kind.0,
                token_key = tokenkey,
                cli_key = clikey,
                "[token-desk], issue token fail"
            );
            return None;
        }
        tracing::debug!(
            kind = kind.0,
            token_key = tokenkey,
            cli_key = clikey,
            "[token-desk], issue token ok"
        );
        Some(tokenkey)
    }

    /// PDB: `LobbyTokenDesk::Verify` (LobbyDaemon 0x96fb0).
    ///
    /// ❓ The C++ body is not lifted. This is the smallest safe check: the key must exist, the kind and the
    /// cli-key must agree, and the token must not be too old. A token that agrees is used one time only. The
    /// C++ also gets an IP address; this function does not compare it. The log texts are not from the C++.
    pub fn verify(&mut self, kind: Kind, tokenkey: u64, clikey: u64, now: Millis) -> bool {
        self.verify_token(kind, tokenkey, clikey, now).is_ok()
    }

    /// PDB: `LobbyTokenDesk::Verify` (LobbyDaemon 0x96fb0) with the token and the `expired` result.
    ///
    /// ❓ The C++ body is not lifted. See [`Self::verify`] for the checks.
    ///
    /// # Errors
    /// [`VerifyFail::Expired`] if the token is too old, else [`VerifyFail::Fail`].
    pub fn verify_token(
        &mut self,
        kind: Kind,
        tokenkey: u64,
        clikey: u64,
        now: Millis,
    ) -> Result<LobbyToken, VerifyFail> {
        let Some(token) = self.tokenmap.get(&tokenkey).copied() else {
            tracing::error!(
                kind = kind.0,
                token_key = tokenkey,
                cli_key = clikey,
                "verify token fail; no such token"
            );
            return Err(VerifyFail::Fail);
        };
        if token.kind != kind || token.clikey != clikey {
            tracing::error!(
                kind = kind.0,
                token_key = tokenkey,
                cli_key = clikey,
                "verify token fail; mismatch"
            );
            return Err(VerifyFail::Fail);
        }
        let expired = token.expire.0 <= now.0;
        self.tokenmap.remove(&tokenkey);
        if expired {
            tracing::error!(
                kind = kind.0,
                token_key = tokenkey,
                cli_key = clikey,
                "verify token fail; expired"
            );
            return Err(VerifyFail::Expired);
        }
        Ok(token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KIND: Kind = Kind::TOKEN_LEAVE_GAME_WORLD;

    #[test]
    fn verify_ok_one_time_only() {
        let mut desk = LobbyTokenDesk::new(1000, ShardId(1));
        let key = desk.issue(KIND, 7, Millis(10)).unwrap_or(0);
        assert_eq!(key, shard_key(ShardId(1), 1));
        assert!(desk.verify(KIND, key, 7, Millis(20)));
        assert!(!desk.verify(KIND, key, 7, Millis(20)));
    }

    #[test]
    fn verify_rejects_wrong_kind_and_wrong_clikey_and_keeps_token() {
        let mut desk = LobbyTokenDesk::new(1000, ShardId(0));
        let key = desk.issue(KIND, 7, Millis(0)).unwrap_or(0);
        assert!(!desk.verify(Kind::TOKEN_ENTER_GAME_WORLD, key, 7, Millis(1)));
        assert!(!desk.verify(KIND, key, 8, Millis(1)));
        assert!(!desk.verify(KIND, key + 1, 7, Millis(1)));
        assert!(desk.verify(KIND, key, 7, Millis(1)));
    }

    #[test]
    fn verify_rejects_expired() {
        let mut desk = LobbyTokenDesk::new(1000, ShardId(0));
        let key = desk.issue(KIND, 7, Millis(0)).unwrap_or(0);
        assert!(!desk.verify(KIND, key, 7, Millis(1000)));
        assert!(desk.is_empty());
    }

    #[test]
    fn verify_token_gives_the_targets_and_the_fail_kind() {
        let mut desk = LobbyTokenDesk::new(1000, ShardId(0));
        let enter = Kind::TOKEN_ENTER_GAME_WORLD;
        let key = desk
            .issue_enter_game_world(7, 1101, 0x100, Millis(0))
            .unwrap_or(0);
        assert_eq!(desk.verify_token(enter, key, 8, Millis(1)), Err(VerifyFail::Fail));
        let token = desk.verify_token(enter, key, 7, Millis(1));
        assert_eq!(
            token.map(|t| (t.target_game_world, t.target_pcid)),
            Ok((1101, 0x100))
        );
        let key = desk
            .issue_enter_game_world(7, 1101, 0x100, Millis(0))
            .unwrap_or(0);
        assert_eq!(
            desk.verify_token(enter, key, 7, Millis(1000)),
            Err(VerifyFail::Expired)
        );
    }

    #[test]
    fn issue_removes_old_tokens() {
        let mut desk = LobbyTokenDesk::new(1000, ShardId(0));
        desk.issue(KIND, 1, Millis(0));
        desk.issue(KIND, 2, Millis(500));
        desk.issue(KIND, 3, Millis(1000));
        assert_eq!(desk.len(), 2);
    }
}
