//! Database calls as jobs. C++ source: `PostOfficeDB.cpp`.
//!
//! The C++ calls the stored procedures on the handler thread. The port makes
//! each call a [`Job`]. The host runs it with [`StoreRunner`] on the job pool
//! and gives the result back as a [`Msg`].

use std::collections::BTreeMap;

use contract::SessionId;
use contract::service::JobRunner;

use crate::post_context::{MAX_ATTACHED_ITEMS, PostInfo, PostStatus};
use crate::post_office_daemon::{ManagementRequest, Msg, PostOfficeDaemon, PostOrigin};

/// The `dbRetValue` of a failed call. 2 from `usp_RegisterPost` means a
/// duplicated invoice id. 0 means that the call itself failed.
pub type DbRetValue = i32;

/// PDB: `dbRetValue` 2 of `usp_RegisterPost`.
pub const DB_RET_DUPLICATED_INVOICE_ID: DbRetValue = 2;

/// Blocking work of PostOfficeDaemon. One variant for each stored procedure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    /// PDB: `PostOfficeDB::LoadPostList` (`usp_LoadPostList`).
    LoadPostList,
    /// PDB: `PostOfficeDB::LoadSinglePost` (`usp_LoadSinglePost`).
    LoadSinglePost {
        /// The post to load.
        post_id: i64,
        /// The unsent list that had the post.
        recipient_wid: u16,
    },
    /// PDB: `PostOfficeDB::RegisterPost` (`usp_RegisterPost`).
    RegisterPost {
        /// Who gets the reply.
        origin: PostOrigin,
        /// The checked post.
        post: Box<PostInfo>,
    },
    /// PDB: `PostOfficeDB::UpdateStatusToDeliverySuccess`.
    UpdateStatusToDeliverySuccess {
        /// The post.
        post_id: i64,
    },
    /// PDB: `PostOfficeDB::UpdateStatusToDeliveryFailure`.
    UpdateStatusToDeliveryFailure {
        /// The post.
        post_id: i64,
    },
    /// PDB: `PostOfficeDB::UpdateStatusToRetryReady`.
    UpdateStatusToRetryReady {
        /// The management request.
        request: ManagementRequest,
    },
    /// PDB: `PostOfficeDB::LoadRetryReadySinglePost`.
    LoadRetryReadySinglePost {
        /// The management request.
        request: ManagementRequest,
    },
    /// PDB: `PostOfficeDB::LoadRetryReadyPostList`.
    LoadRetryReadyPostList {
        /// The management session.
        session: SessionId,
    },
    /// PDB: `PostOfficeDB::ResetAllDeliveryFailurePost`.
    ResetAllDeliveryFailurePost {
        /// The management session.
        session: SessionId,
    },
}

/// The database of PostOfficeDaemon. PDB: `PostOfficeDB`.
///
/// Each method is one stored procedure. `Err` holds the `dbRetValue`.
pub trait PostOfficeStore: Send + 'static {
    /// `usp_LoadPostList`: all posts that are not delivered.
    fn load_post_list(&mut self) -> Result<Vec<PostInfo>, DbRetValue>;
    /// `usp_LoadSinglePost`.
    fn load_single_post(&mut self, post_id: i64) -> Result<PostInfo, DbRetValue>;
    /// `usp_RegisterPost`. Returns the new post id.
    fn register_post(&mut self, post: &PostInfo) -> Result<i64, DbRetValue>;
    /// `usp_UpdateStatusToDeliverySuccess`.
    fn update_status_to_delivery_success(&mut self, post_id: i64) -> Result<(), DbRetValue>;
    /// `usp_UpdateStatusToDeliveryFailure`.
    fn update_status_to_delivery_failure(&mut self, post_id: i64) -> Result<(), DbRetValue>;
    /// `usp_UpdateStatusToRetryReady`.
    fn update_status_to_retry_ready(
        &mut self,
        post_id: i64,
        invoice_id: i64,
        recipient_pc_id: i64,
    ) -> Result<(), DbRetValue>;
    /// `usp_LoadRetryReadySinglePost`.
    fn load_retry_ready_single_post(
        &mut self,
        post_id: i64,
        invoice_id: i64,
        recipient_pc_id: i64,
    ) -> Result<PostInfo, DbRetValue>;
    /// `usp_LoadRetryReadyPostList`.
    fn load_retry_ready_post_list(&mut self) -> Result<Vec<PostInfo>, DbRetValue>;
    /// `usp_ResetAllDeliveryFailurePost`.
    fn reset_all_delivery_failure_post(&mut self) -> Result<(), DbRetValue>;
}

/// Runs the jobs on a store. The host gives one runner to each job thread.
#[derive(Debug)]
pub struct StoreRunner<T>(pub T);

impl<T: PostOfficeStore> JobRunner<PostOfficeDaemon> for StoreRunner<T> {
    fn run(&mut self, job: Job) -> Option<Msg> {
        let db = &mut self.0;
        match job {
            Job::LoadPostList => Some(Msg::PostListLoaded {
                result: db.load_post_list(),
            }),
            Job::LoadSinglePost {
                post_id,
                recipient_wid,
            } => Some(Msg::SinglePostLoaded {
                post_id,
                recipient_wid,
                result: db.load_single_post(post_id).map(Box::new),
            }),
            Job::RegisterPost { origin, post } => {
                let result = db.register_post(&post);
                Some(Msg::RegisterPostDone { origin, post, result })
            }
            Job::UpdateStatusToDeliverySuccess { post_id } => db
                .update_status_to_delivery_success(post_id)
                .err()
                .map(|db_ret_value| Msg::UpdateStatusFailed {
                    post_id,
                    success: true,
                    db_ret_value,
                }),
            Job::UpdateStatusToDeliveryFailure { post_id } => db
                .update_status_to_delivery_failure(post_id)
                .err()
                .map(|db_ret_value| Msg::UpdateStatusFailed {
                    post_id,
                    success: false,
                    db_ret_value,
                }),
            Job::UpdateStatusToRetryReady { request } => Some(Msg::RetryReadyUpdated {
                request,
                result: db.update_status_to_retry_ready(
                    request.post_id,
                    request.invoice_id,
                    request.recipient_pc_id,
                ),
            }),
            Job::LoadRetryReadySinglePost { request } => Some(Msg::RetryReadySinglePostLoaded {
                request,
                result: db
                    .load_retry_ready_single_post(
                        request.post_id,
                        request.invoice_id,
                        request.recipient_pc_id,
                    )
                    .map(Box::new),
            }),
            Job::LoadRetryReadyPostList { session } => Some(Msg::RetryReadyPostListLoaded {
                session,
                result: db.load_retry_ready_post_list(),
            }),
            Job::ResetAllDeliveryFailurePost { session } => Some(Msg::AllDeliveryFailureReset {
                session,
                result: db.reset_all_delivery_failure_post(),
            }),
        }
    }
}

/// A store in memory for tests and for a host with no database.
///
// LIFT: the SQL text of the procedures is not in the lift. The rules here
// come from the C++ callers: status 1 after register, 4 and 5 after a
// delivery result, 2 after a retry reset. ❓ The exact SQL filters.
#[derive(Debug, Default)]
pub struct MemoryStore {
    posts: BTreeMap<i64, PostInfo>,
    next_post_id: i64,
    /// When set, each call fails with this `dbRetValue`.
    pub fail: Option<DbRetValue>,
}

impl MemoryStore {
    /// Makes an empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads one post. For tests.
    #[must_use]
    pub fn post(&self, post_id: i64) -> Option<&PostInfo> {
        self.posts.get(&post_id)
    }

    fn check(&self) -> Result<(), DbRetValue> {
        self.fail.map_or(Ok(()), Err)
    }

    fn set_status(&mut self, post_id: i64, status: PostStatus) -> Result<(), DbRetValue> {
        self.check()?;
        let post = self.posts.get_mut(&post_id).ok_or(1)?;
        post.post_status = status;
        Ok(())
    }

    fn retry_ready(
        &self,
        post_id: i64,
        invoice_id: i64,
        recipient_pc_id: i64,
        status: PostStatus,
    ) -> Option<&PostInfo> {
        self.posts.get(&post_id).filter(|p| {
            p.invoice_id == invoice_id && p.recipient_pc_id == recipient_pc_id && p.post_status == status
        })
    }
}

impl PostOfficeStore for MemoryStore {
    fn load_post_list(&mut self) -> Result<Vec<PostInfo>, DbRetValue> {
        self.check()?;
        let unsent = |p: &&PostInfo| p.post_status.0 >= 1 && p.post_status.0 <= 3;
        Ok(self.posts.values().filter(unsent).cloned().collect())
    }

    fn load_single_post(&mut self, post_id: i64) -> Result<PostInfo, DbRetValue> {
        self.check()?;
        // "there is no such post"
        self.posts.get(&post_id).cloned().ok_or(0)
    }

    fn register_post(&mut self, post: &PostInfo) -> Result<i64, DbRetValue> {
        self.check()?;
        if post.items.len() > MAX_ATTACHED_ITEMS {
            return Err(1);
        }
        if post.invoice_id != 0 && self.posts.values().any(|p| p.invoice_id == post.invoice_id) {
            return Err(DB_RET_DUPLICATED_INVOICE_ID);
        }
        self.next_post_id += 1;
        let mut stored = post.clone();
        stored.post_id = self.next_post_id;
        stored.post_status = PostStatus::REGISTERED;
        self.posts.insert(stored.post_id, stored);
        Ok(self.next_post_id)
    }

    fn update_status_to_delivery_success(&mut self, post_id: i64) -> Result<(), DbRetValue> {
        self.set_status(post_id, PostStatus::DELIVERY_SUCCESS)
    }

    fn update_status_to_delivery_failure(&mut self, post_id: i64) -> Result<(), DbRetValue> {
        self.set_status(post_id, PostStatus::DELIVERY_FAILURE)
    }

    fn update_status_to_retry_ready(
        &mut self,
        post_id: i64,
        invoice_id: i64,
        recipient_pc_id: i64,
    ) -> Result<(), DbRetValue> {
        self.check()?;
        if self
            .retry_ready(post_id, invoice_id, recipient_pc_id, PostStatus::DELIVERY_FAILURE)
            .is_none()
        {
            return Err(1);
        }
        self.set_status(post_id, PostStatus::RETRY_READY)
    }

    fn load_retry_ready_single_post(
        &mut self,
        post_id: i64,
        invoice_id: i64,
        recipient_pc_id: i64,
    ) -> Result<PostInfo, DbRetValue> {
        self.check()?;
        self.retry_ready(post_id, invoice_id, recipient_pc_id, PostStatus::RETRY_READY)
            .cloned()
            .ok_or(0)
    }

    fn load_retry_ready_post_list(&mut self) -> Result<Vec<PostInfo>, DbRetValue> {
        self.check()?;
        Ok(self
            .posts
            .values()
            .filter(|p| p.post_status == PostStatus::RETRY_READY)
            .cloned()
            .collect())
    }

    fn reset_all_delivery_failure_post(&mut self) -> Result<(), DbRetValue> {
        self.check()?;
        for post in self
            .posts
            .values_mut()
            .filter(|p| p.post_status == PostStatus::DELIVERY_FAILURE)
        {
            post.post_status = PostStatus::RETRY_READY;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::post_context::tests::sample_post;

    #[test]
    fn memory_store_register_and_status_flow() {
        let mut db = MemoryStore::new();
        let post = sample_post(1020);
        assert_eq!(db.register_post(&post), Ok(1));
        assert_eq!(db.register_post(&post), Err(DB_RET_DUPLICATED_INVOICE_ID));
        assert_eq!(db.load_post_list().unwrap().len(), 1);
        assert_eq!(
            db.load_single_post(1).unwrap().post_status,
            PostStatus::REGISTERED
        );
        assert_eq!(db.load_single_post(9), Err(0));
        assert_eq!(db.update_status_to_retry_ready(1, 77, 5), Err(1));
        db.update_status_to_delivery_failure(1).unwrap();
        assert!(db.load_post_list().unwrap().is_empty());
        assert_eq!(db.update_status_to_retry_ready(1, 78, 5), Err(1));
        db.update_status_to_retry_ready(1, 77, 5).unwrap();
        assert_eq!(db.load_retry_ready_single_post(1, 77, 5).unwrap().post_id, 1);
        assert_eq!(db.load_retry_ready_post_list().unwrap().len(), 1);
        db.update_status_to_delivery_failure(1).unwrap();
        db.reset_all_delivery_failure_post().unwrap();
        assert_eq!(db.post(1).unwrap().post_status, PostStatus::RETRY_READY);
        db.update_status_to_delivery_success(1).unwrap();
        db.fail = Some(7);
        assert_eq!(db.load_post_list(), Err(7));
        assert_eq!(db.update_status_to_delivery_success(1), Err(7));
    }

    #[test]
    fn store_runner_maps_jobs_to_messages() {
        let mut runner = StoreRunner(MemoryStore::new());
        assert_eq!(
            runner.run(Job::LoadPostList),
            Some(Msg::PostListLoaded { result: Ok(vec![]) })
        );
        assert_eq!(
            runner.run(Job::UpdateStatusToDeliverySuccess { post_id: 3 }),
            Some(Msg::UpdateStatusFailed {
                post_id: 3,
                success: true,
                db_ret_value: 1
            })
        );
        assert!(matches!(
            runner.run(Job::LoadSinglePost {
                post_id: 3,
                recipient_wid: 1
            }),
            Some(Msg::SinglePostLoaded {
                post_id: 3,
                recipient_wid: 1,
                result: Err(0)
            })
        ));
    }
}
