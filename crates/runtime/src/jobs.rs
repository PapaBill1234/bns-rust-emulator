//! The job pool: threads that run the blocking work of a stack.

use crate::queue::{Inbound, JobItem, Peer};
use contract::Origin;
use crossbeam_channel::Receiver;
use std::sync::Arc;

/// Runs the jobs of a stack on one job thread. The host makes one runner for
/// each thread (for example one database connection each).
///
/// This is the `contract::service::JobRunner` at the stack level: `J` is
/// `Stack::Job` and `M` is `Stack::Msg`.
pub trait StackJobRunner<J, M>: Send + 'static {
    /// Runs one job. It may block. A `Some` result goes back to the shard
    /// that gave the job, as `Stack::message` with `Origin::Job`.
    fn run(&mut self, job: J) -> Option<M>;
}

impl<J, M, F> StackJobRunner<J, M> for F
where
    F: FnMut(J) -> Option<M> + Send + 'static,
{
    fn run(&mut self, job: J) -> Option<M> {
        self(job)
    }
}

/// The runner for a stack that has no jobs. It drops each job.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoJobs;

impl<J, M> StackJobRunner<J, M> for NoJobs {
    fn run(&mut self, _job: J) -> Option<M> {
        tracing::error!("a job arrived, but the host gave no job runner; dropped");
        None
    }
}

/// The body of one job thread. It returns when all shards stopped and the
/// job queue is empty, so no accepted job is lost at shutdown.
pub(crate) fn worker<J, M, K>(
    jobs: &Receiver<JobItem<J>>,
    peers: &Arc<[Peer<M, K>]>,
    mut runner: impl StackJobRunner<J, M>,
) {
    while let Ok(JobItem { origin, job }) = jobs.recv() {
        let Some(msg) = runner.run(job) else {
            continue;
        };
        let Some(peer) = peers.get(usize::from(origin.0)) else {
            continue;
        };
        // This thread may wait for space: the shard always drains its inbox.
        // An error means that the shard stopped; the result has no reader.
        if peer
            .tx
            .send(Inbound::Message {
                from: Origin::Job,
                msg,
            })
            .is_ok()
        {
            peer.wake.notify();
        }
    }
}
