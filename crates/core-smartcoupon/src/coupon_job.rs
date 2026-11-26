//! The job base and the job table. C++ file: `CouponJob.cpp`.

use std::collections::HashMap;

use crate::Cx;
use crate::event_noti_job::{EVENT_NOTI_JOB_DEF, EventNotiJob};
use crate::np_service_channel::NpResponse;
use crate::smart_coupon_daemon::SmartCouponDaemon;

/// The static facts of a job class. PDB: `JobDef`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobDef {
    /// PDB: `type`.
    pub job_type: i32,
    /// PDB: `fin`. The last state.
    pub fin: i32,
}

/// The base state of a job. PDB: `CouponJob`.
// LIFT: the C++ member `_lock` is not here. One shard owns all jobs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CouponJob {
    /// PDB: `_id`. 0 = not registered.
    pub id: u64,
    /// PDB: `_state`.
    pub state: i32,
    /// PDB: `_lastState`.
    pub last_state: i32,
}

impl CouponJob {
    /// Moves the job to `state`. A job cannot go back and cannot go past `fin`.
    ///
    /// PDB: `CouponJob::transit` (SmartCouponDaemon 0x6990).
    pub fn transit(&mut self, def: &JobDef, state: i32) -> bool {
        if state <= 0 || state > def.fin {
            tracing::error!(
                to = state,
                jobid = self.id,
                r#type = def.job_type,
                state = self.state,
                "== CRASH == [job], transit fail; state out of range"
            );
            false
        } else if state < self.state {
            tracing::error!(
                to = state,
                jobid = self.id,
                r#type = def.job_type,
                state = self.state,
                "== CRASH == [job], transit fail; roll back not allowed"
            );
            false
        } else {
            self.last_state = self.state;
            self.state = state;
            tracing::debug!(
                from = self.last_state,
                jobid = self.id,
                r#type = def.job_type,
                state,
                "[job], transit ok"
            );
            true
        }
    }
}

/// The table of the jobs that run. PDB: `JobManager`.
// LIFT: the C++ has `_hashCount` maps with one lock each (`JobManager::Initialize`,
// 0x6E10). One shard owns the table, so one map with no lock is the same.
#[derive(Debug, Default)]
pub struct JobManager {
    /// PDB: `__seed__` (SmartCouponDaemon.obj, 0x850A8), the counter of `GenerateJobid` (0x14B50).
    seed: u64,
    /// PDB: `_jobs`.
    jobs: HashMap<u64, EventNotiJob>,
}

impl JobManager {
    /// Gives the job an id and adds it to the table.
    ///
    /// PDB: `JobManager::Register` (SmartCouponDaemon 0x6F60), `JobManager::add` (0x7360).
    /// Returns the id. `None` = the table has a job with this id.
    pub fn register(&mut self, mut job: EventNotiJob) -> Option<u64> {
        self.seed = self.seed.wrapping_add(1);
        job.base.id = self.seed;
        if job.base.id == 0 || self.jobs.contains_key(&job.base.id) {
            tracing::error!(jobid = job.base.id, "[job-mgr], register fail; add fail");
            return None;
        }
        let id = job.base.id;
        self.jobs.insert(id, job);
        Some(id)
    }

    /// PDB: `JobManager::find` (SmartCouponDaemon 0x7540).
    #[must_use]
    pub fn find(&self, jobid: u64) -> Option<&EventNotiJob> {
        self.jobs.get(&jobid)
    }

    /// Takes a job out of the table.
    ///
    /// PDB: `JobManager::remove` (SmartCouponDaemon 0x7440).
    pub fn remove(&mut self, jobid: u64) -> Option<EventNotiJob> {
        self.jobs.remove(&jobid)
    }

    /// Puts a job back that `remove` gave.
    // LIFT: the Rust code takes a job out of the table while it runs. No PDB source.
    fn put_back(&mut self, job: EventNotiJob) {
        self.jobs.insert(job.base.id, job);
    }

    /// The number of jobs.
    #[must_use]
    pub fn len(&self) -> usize {
        self.jobs.len()
    }

    /// True when no job runs.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }

    /// Drops all jobs. PDB: `JobManager::Clear` (SmartCouponDaemon 0x6FF0).
    pub fn clear(&mut self) {
        self.jobs.clear();
    }
}

impl SmartCouponDaemon {
    /// Runs one task of a job. Returns true when the job is at its last state.
    ///
    /// PDB: `CouponJob::execute` (SmartCouponDaemon 0x6B50).
    pub(crate) fn coupon_job_execute(
        &mut self,
        cx: &mut Cx<'_>,
        job: &mut EventNotiJob,
        task: i32,
        param: Option<&NpResponse>,
    ) -> bool {
        let def = &EVENT_NOTI_JOB_DEF;
        if job.base.state == def.fin {
            return false;
        }
        if !self.event_noti_job_work(cx, job, task, param) && job.base.state != def.fin {
            job.base.transit(def, def.fin);
        }
        job.base.state == def.fin
    }

    /// Runs one task of a job that waits in `state`. Returns true when the
    /// job is at its last state.
    ///
    /// PDB: `CouponJob::resume` (SmartCouponDaemon 0x6C10).
    pub(crate) fn coupon_job_resume(
        &mut self,
        cx: &mut Cx<'_>,
        job: &mut EventNotiJob,
        state: i32,
        task: i32,
    ) -> bool {
        let def = &EVENT_NOTI_JOB_DEF;
        if job.base.state == def.fin || job.base.state != state {
            return false;
        }
        if !self.event_noti_job_work(cx, job, task, None) && job.base.state != def.fin {
            job.base.transit(def, def.fin);
        }
        job.base.state == def.fin
    }

    /// PDB: `JobManager::ExecuteW` (SmartCouponDaemon 0x7220), `JobManager::Execute` (0x71A0).
    pub(crate) fn job_manager_execute_w(
        &mut self,
        cx: &mut Cx<'_>,
        jobid: u64,
        task: i32,
        param: Option<&NpResponse>,
    ) -> bool {
        let Some(mut job) = self.job_mgr.remove(jobid) else {
            tracing::error!(jobid, "[job-mgr], execute fail; no such job");
            return false;
        };
        if self.coupon_job_execute(cx, &mut job, task, param) {
            self.event_noti_job_finalize(cx, job);
        } else {
            self.job_mgr.put_back(job);
        }
        true
    }

    /// PDB: `JobManager::ResumeW` (SmartCouponDaemon 0x72B0).
    // BUG(fixed): 0x72B0: the C++ gives `resume` a parameter that it did not
    // set. `resume` does not read it. Fix: no parameter. Client sees: same.
    pub(crate) fn job_manager_resume_w(
        &mut self,
        cx: &mut Cx<'_>,
        jobid: u64,
        state: i32,
        task: i32,
    ) -> bool {
        let Some(mut job) = self.job_mgr.remove(jobid) else {
            tracing::error!(jobid, "[job-mgr], resume fail; no such job");
            return false;
        };
        if self.coupon_job_resume(cx, &mut job, state, task) {
            self.event_noti_job_finalize(cx, job);
        } else {
            self.job_mgr.put_back(job);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEF: JobDef = JobDef { job_type: 1, fin: 2 };

    #[test]
    fn transit_state_out_of_range() {
        let mut job = CouponJob::default();
        assert!(!job.transit(&DEF, 0));
        assert!(!job.transit(&DEF, -1));
        assert!(!job.transit(&DEF, 3));
        assert_eq!(job.state, 0);
    }

    #[test]
    fn transit_roll_back_not_allowed() {
        let mut job = CouponJob {
            id: 1,
            state: 2,
            last_state: 1,
        };
        assert!(!job.transit(&DEF, 1));
        assert_eq!((job.state, job.last_state), (2, 1));
    }

    #[test]
    fn transit_ok_keeps_last_state() {
        let mut job = CouponJob::default();
        assert!(job.transit(&DEF, 1));
        assert!(job.transit(&DEF, 1));
        assert!(job.transit(&DEF, 2));
        assert_eq!((job.state, job.last_state), (2, 1));
    }

    #[test]
    fn register_gives_ids_from_one() {
        let mut mgr = JobManager::default();
        assert_eq!(mgr.register(EventNotiJob::new()), Some(1));
        assert_eq!(mgr.register(EventNotiJob::new()), Some(2));
        assert_eq!(mgr.find(2).map(|j| j.base.id), Some(2));
        assert!(mgr.remove(1).is_some());
        assert!(mgr.find(1).is_none());
        assert_eq!(mgr.len(), 1);
        mgr.clear();
        assert!(mgr.is_empty());
    }

    #[test]
    fn register_id_zero_fails() {
        let mut mgr = JobManager {
            seed: u64::MAX,
            jobs: HashMap::new(),
        };
        assert_eq!(mgr.register(EventNotiJob::new()), None);
    }
}
