//! `TransactionChannel.cpp`: the transactions that a job sends to a peer, and their expiry.
//!
//! A channel to a peer (account inventory, post office, game daemon) owns one [`TransactionChannel`]. A job sends a
//! request with a [`LobbyJobTransaction`]. When no response comes in the life time, the transaction expires and
//! the job resumes. The channel owners are not ported yet; they call [`TransactionChannel::tick`] from the
//! `LobbyTick` of the shard.

use std::collections::VecDeque;

use contract::Cx;

use crate::lobby_job::LobbyJob;
use crate::{Job, LobbyDaemon, Msg};

/// PDB: `LobbyJobTransaction`. It is the only `TransactionChannel::Transaction` of the LobbyDaemon.
// LIFT: the C++ base class `TransactionChannel::Transaction` has only `_expire` and the two virtual functions.
// The port has one struct.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbyJobTransaction {
    /// PDB: `TransactionChannel::Transaction::_expire`: the expire time in ms since the host start.
    pub expire: i64,
    /// PDB: `LobbyJobTransaction::_jobid`.
    pub jobid: u64,
    /// PDB: `LobbyJobTransaction::_state`.
    pub state: i32,
    /// PDB: `LobbyJobTransaction::_task`.
    pub task: i32,
}

impl Default for LobbyJobTransaction {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl LobbyJobTransaction {
    /// LIFT: the constructor is not in the PDB. Its values are the values that `Expire` sets. A `const fn` job
    /// constructor uses this value.
    pub const EMPTY: Self = Self {
        expire: 0,
        jobid: 0,
        state: -1,
        task: 0,
    };

    /// PDB: `LobbyJobTransaction::GetTid` (LobbyDaemon 0x7b0d0).
    #[must_use]
    pub const fn get_tid(&self) -> u64 {
        self.jobid
    }

    /// PDB: `LobbyJobTransaction::Set` (LobbyDaemon 0x7b7e0). Keeps the job, its state and the task to resume.
    // LIFT: the "== CRASH == [lobby-job-tran], set context fail; invalid parameter" branch (null job) cannot occur.
    pub fn set(&mut self, job: &LobbyJob, task: i32) -> &mut Self {
        self.jobid = job.id;
        self.state = job.state;
        self.task = task;
        self
    }

    /// PDB: `LobbyJobTransaction::Expire` (LobbyDaemon 0x7b7a0). Resumes the job with the kept state and task.
    pub fn expire(&mut self, daemon: &mut LobbyDaemon, cx: &mut Cx<'_, Msg, Job>) {
        let _ = daemon.resume_job(cx, self.jobid, self.state, self.task);
        self.state = -1;
        self.jobid = 0;
        self.task = 0;
    }
}

/// PDB: `TransactionChannel::Manager`. The transactions in expire order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manager {
    /// PDB: `TransactionChannel::Manager::_tranlist`.
    tranlist: VecDeque<LobbyJobTransaction>,
}

impl Manager {
    /// PDB: `TransactionChannel::Manager::add` (LobbyDaemon 0x7b440). Adds at the end of the list.
    // LIFT: the "[tran-channel], add to manager fail; invalid parameter" branch (null input) cannot occur.
    pub fn add(&mut self, t: LobbyJobTransaction) -> bool {
        self.tranlist.push_back(t);
        true
    }

    /// PDB: `TransactionChannel::Manager::remove` (LobbyDaemon 0x7b4c0). Gives `None` (C++: false) when the list
    /// does not have the transaction.
    // LIFT: the C++ finds the transaction object by its address. The port finds the first transaction with the tid.
    // A job waits for one response at a time, so one tid has one transaction.
    // LIFT: the "[tran-channel], remove from manager fail; invalid parameter" branch (null input) cannot occur.
    pub fn remove(&mut self, tid: u64) -> Option<LobbyJobTransaction> {
        let at = self.tranlist.iter().position(|t| t.get_tid() == tid)?;
        self.tranlist.remove(at)
    }

    /// PDB: `TransactionChannel::Manager::Tick` (LobbyDaemon 0x7b540).
    ///
    /// Takes each transaction from the start of the list while `elapsed - _expire >= 0`. Then it gives each one
    /// to `expire` (`Transaction::Expire`).
    pub fn tick(&mut self, elapsed: i64, mut expire: impl FnMut(LobbyJobTransaction)) {
        let mut expiredlist = Vec::new();
        while let Some(t) = self.tranlist.front() {
            if elapsed.saturating_sub(t.expire) < 0 {
                break;
            }
            expiredlist.extend(self.tranlist.pop_front());
        }
        for t in expiredlist {
            tracing::error!(
                tid = format_args!("0x{:X}", t.get_tid()),
                "[tran-channel], transaction expired"
            );
            expire(t);
        }
    }

    /// The number of transactions that wait.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tranlist.len()
    }

    /// True when no transaction waits.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tranlist.is_empty()
    }
}

/// PDB: `TransactionChannel`. The part of a peer channel that keeps the transactions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TransactionChannel {
    /// PDB: `TransactionChannel::_mgr`. `None` before `InitializeTransactionChannel`.
    pub mgr: Option<Manager>,
    /// PDB: `TransactionChannel::_tranLifetime`, in ms.
    pub tran_lifetime: i32,
}

impl TransactionChannel {
    /// PDB: `TransactionChannel::InitializeTransactionChannel` (LobbyDaemon 0x7b170).
    ///
    /// A life time of 0 or less makes a manager that is not in the `LobbyTick`: its transactions never expire.
    // LIFT: the "[tran-channel], initialize fail; add manager to lobby tick fail" branch cannot occur. The owner
    // calls `tick`.
    pub fn initialize_transaction_channel(&mut self, transaction_lifetime: i32) -> bool {
        if self.mgr.is_some() {
            tracing::error!("[tran-channel], initialize fail; already initialized");
            return false;
        }
        self.mgr = Some(Manager::default());
        self.tran_lifetime = transaction_lifetime;
        true
    }

    /// LIFT: the `LobbyTick` call of the manager (`LobbyTick::process`, LobbyDaemon 0x5a7f0, then
    /// `TransactionChannel::Manager::Tick`). It does nothing when the manager is not in the tick.
    pub fn tick(&mut self, elapsed: i64, expire: impl FnMut(LobbyJobTransaction)) {
        if self.tran_lifetime <= 0 {
            return;
        }
        if let Some(mgr) = self.mgr.as_mut() {
            mgr.tick(elapsed, expire);
        }
    }
}

impl LobbyDaemon {
    /// LIFT: expires the transactions that [`TransactionChannel::tick`] gave. No PDB name: the C++ calls
    /// `Transaction::Expire` in `TransactionChannel::Manager::Tick` (LobbyDaemon 0x7b540).
    pub fn expire_transactions(&mut self, cx: &mut Cx<'_, Msg, Job>, expired: Vec<LobbyJobTransaction>) {
        for mut t in expired {
            t.expire(self, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tran(jobid: u64, expire: i64) -> LobbyJobTransaction {
        LobbyJobTransaction {
            expire,
            jobid,
            state: 2,
            task: 7,
        }
    }

    fn expired(mgr: &mut Manager, elapsed: i64) -> Vec<u64> {
        let mut out = Vec::new();
        mgr.tick(elapsed, |t| out.push(t.get_tid()));
        out
    }

    #[test]
    fn new_transaction_has_no_job() {
        let t = LobbyJobTransaction::default();
        assert_eq!((t.get_tid(), t.state, t.task), (0, -1, 0));
    }

    #[test]
    fn initialize_twice_fails() {
        let mut c = TransactionChannel::default();
        assert!(c.initialize_transaction_channel(3000));
        assert_eq!(c.tran_lifetime, 3000);
        assert!(!c.initialize_transaction_channel(5000));
        assert_eq!(c.tran_lifetime, 3000);
    }

    #[test]
    fn remove_finds_tid_or_fails() {
        let mut mgr = Manager::default();
        assert!(mgr.add(tran(1, 10)));
        assert!(mgr.add(tran(2, 20)));
        assert_eq!(mgr.remove(3), None);
        assert_eq!(mgr.remove(1), Some(tran(1, 10)));
        assert_eq!(mgr.remove(1), None);
        assert_eq!(mgr.len(), 1);
    }

    #[test]
    fn tick_expires_from_start_while_due() {
        let mut mgr = Manager::default();
        for (id, at) in [(1, 10), (2, 20), (3, 15)] {
            mgr.add(tran(id, at));
        }
        assert_eq!(expired(&mut mgr, 9), Vec::<u64>::new());
        // The list is in add order. Transaction 3 waits behind transaction 2.
        assert_eq!(expired(&mut mgr, 15), vec![1]);
        assert_eq!(expired(&mut mgr, 20), vec![2, 3]);
        assert!(mgr.is_empty());
    }

    #[test]
    fn channel_tick_needs_init_and_life_time() {
        let mut c = TransactionChannel::default();
        let mut n = 0;
        c.tick(100, |_| n += 1);
        assert!(c.initialize_transaction_channel(0));
        c.mgr.as_mut().map(|m| m.add(tran(1, 0)));
        c.tick(100, |_| n += 1);
        assert_eq!(n, 0);
        let mut c = TransactionChannel::default();
        assert!(c.initialize_transaction_channel(1000));
        c.mgr.as_mut().map(|m| m.add(tran(1, 0)));
        c.tick(100, |_| n += 1);
        assert_eq!(n, 1);
    }
}
