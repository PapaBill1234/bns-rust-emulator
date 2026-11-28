//! `TransactionExpireChecker.cpp` (lift file `transactionexpirechecker.cpp`): the transaction id of the expire
//! token of a game transaction.

/// PDB: `GameTranExpireToken`.
///
/// LIFT: only the field that the ported function reads. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameTranExpireToken {
    /// LIFT: the field at +0x38 that `GetTid` reads.
    // ❓ The lift declares no members for `GameTranExpireToken`. The PDB name and the type of the field at +0x38
    // are not looked up. The folded body (0x1ee470) gives an `__int64`.
    pub tid: i64,
}

impl GameTranExpireToken {
    /// PDB: `GameTranExpireToken::GetTid` (GameDaemon 0x1ee470).
    // LIFT: the exe folds this body with `LeadTheBallManager::Context2` (a load of +0x38). The lift has the
    // body only under the second name (leadtheballmanager_h.cpp).
    pub fn get_tid(&self) -> i64 {
        self.tid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_tid_value() {
        let t = GameTranExpireToken {
            tid: 0x7766_5544_3322,
        };
        assert_eq!(t.get_tid(), 0x7766_5544_3322);
    }
}
