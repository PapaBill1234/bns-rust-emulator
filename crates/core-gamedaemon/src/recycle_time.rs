//! `RecycleTimeManager.cpp`: the global recycle time and the db group confirm.

/// PDB: `RecycleTimeManager::RecycleTime`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecycleTime {
    /// PDB: `RecycleTimeManager::RecycleTime::time`.
    pub time: i64,
    /// PDB: `RecycleTimeManager::RecycleTime::confirmed`.
    pub confirmed: bool,
    /// PDB: `RecycleTimeManager::RecycleTime::actualTime`.
    pub actual_time: i64,
}

/// PDB: `RecycleTimeManager` (the global group and the db group).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecycleTimeGroups {
    /// PDB: `RecycleTimeManager::_grobalRecycleGroup`.
    pub grobal_recycle_group: [RecycleTime; 20],
    /// PDB: `RecycleTimeManager::_dbGroup` (the C++ reaches it through `_recycleGroup[4]`).
    pub db_group: [RecycleTime; 25],
}

impl RecycleTimeGroups {
    /// PDB: `RecycleTimeManager::SetGlobalRecycleTime2` (GameDaemon 0x6101c0).
    ///
    /// Group id 1 to 20: the time is `duration + now`. `now` is the tick from the daemon start (ms).
    // LIFT: the C++ inlines `setGlobalRecycleTime2` (id range 1..GLOBAL_RECYCLE_GROUP_COUNT = 20).
    pub fn set_global_recycle_time2(&mut self, id: i16, duration: i32, now: i64) {
        let time = i64::from(duration) + now;
        let index = usize::try_from(id).ok().filter(|i| (1..=20).contains(i));
        if let Some(group) = index.and_then(|i| self.grobal_recycle_group.get_mut(i - 1)) {
            group.time = time;
        }
    }

    /// PDB: `RecycleTimeManager::confirmRecycleTime2` (GameDaemon 0x610fd0).
    ///
    /// The index `(id - 1) as char` in 0..25 confirms the db group entry. Else an error log.
    pub fn confirm_recycle_time2(&mut self, id: i16) {
        // PARITY: the C++ casts `id - 1` to char.
        #[allow(clippy::cast_possible_truncation)]
        let index = id.wrapping_sub(1) as i8;
        match usize::try_from(index).ok().and_then(|i| self.db_group.get_mut(i)) {
            Some(group) => group.confirmed = true,
            None => tracing::error!("[recycle time manager], confirmRecycleTime, invalid groupId {id}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_recycle_time_range() {
        let mut r = RecycleTimeGroups::default();
        r.set_global_recycle_time2(1, 500, 1000);
        r.set_global_recycle_time2(20, -5, 1000);
        r.set_global_recycle_time2(0, 1, 1);
        r.set_global_recycle_time2(21, 1, 1);
        assert_eq!(r.grobal_recycle_group[0].time, 1500);
        assert_eq!(r.grobal_recycle_group[19].time, 995);
        assert_eq!(r.grobal_recycle_group.iter().filter(|g| g.time != 0).count(), 2);
    }

    #[test]
    fn confirm_recycle_time_range() {
        let mut r = RecycleTimeGroups::default();
        r.confirm_recycle_time2(1);
        r.confirm_recycle_time2(25);
        r.confirm_recycle_time2(0);
        r.confirm_recycle_time2(26);
        assert!(r.db_group[0].confirmed && r.db_group[24].confirmed);
        assert_eq!(r.db_group.iter().filter(|g| g.confirmed).count(), 2);
        // The char cast wraps: id 257 gives index 0.
        let mut r = RecycleTimeGroups::default();
        r.confirm_recycle_time2(257);
        assert!(r.db_group[0].confirmed);
    }
}
