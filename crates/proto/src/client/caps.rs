//! What content a client knows.
//!
//! A core asks [`ClientCaps`] before it sends 2019-only content (a class, a
//! zone, an item) to a client. No core uses it yet. The first use comes with
//! the `kr167` dialect (`docs/plan/client-167-target.md`, step 4).
//!
//! GM rights are not here: they are an account check on the server (default
//! off, the server logs each GM command), not a client capability.
// LIFT: no PDB name for the types of this file. The 2019 server sends all content.

use super::ids::{GeoZoneId, GoodsId, ItemId, JobId, RaceId, SexId, WorldId};

/// The ids of one kind that a client knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Known<T> {
    /// The client knows each id.
    All,
    /// The client knows only these ids. The slice is sorted and has no
    /// duplicates. Make it with [`Known::only`].
    Only(Box<[T]>),
}

impl<T: Ord> Known<T> {
    /// Makes an `Only` set. It sorts the ids and removes duplicates.
    #[must_use]
    pub fn only(mut ids: Vec<T>) -> Self {
        ids.sort_unstable();
        ids.dedup();
        Self::Only(ids.into_boxed_slice())
    }

    /// True when the client knows `id`. A binary search on `Only`.
    #[must_use]
    pub fn contains(&self, id: &T) -> bool {
        match self {
            Self::All => true,
            Self::Only(ids) => ids.binary_search(id).is_ok(),
        }
    }
}

/// The content that a client knows, one set for each id kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientCaps {
    /// The races.
    pub races: Known<RaceId>,
    /// The sexes.
    pub sexes: Known<SexId>,
    /// The jobs (classes).
    pub jobs: Known<JobId>,
    /// The worlds (servers).
    pub worlds: Known<WorldId>,
    /// The geo zones.
    pub geo_zones: Known<GeoZoneId>,
    /// The item kinds.
    pub items: Known<ItemId>,
    /// The goods.
    pub goods: Known<GoodsId>,
}

impl ClientCaps {
    /// A client that knows all content. The `r2019` dialect uses it.
    pub const ALL: Self = Self {
        races: Known::All,
        sexes: Known::All,
        jobs: Known::All,
        worlds: Known::All,
        geo_zones: Known::All,
        items: Known::All,
        goods: Known::All,
    };

    /// True when the client knows the race.
    #[must_use]
    pub fn knows_race(&self, id: RaceId) -> bool {
        self.races.contains(&id)
    }

    /// True when the client knows the sex.
    #[must_use]
    pub fn knows_sex(&self, id: SexId) -> bool {
        self.sexes.contains(&id)
    }

    /// True when the client knows the job.
    #[must_use]
    pub fn knows_job(&self, id: JobId) -> bool {
        self.jobs.contains(&id)
    }

    /// True when the client knows the world.
    #[must_use]
    pub fn knows_world(&self, id: WorldId) -> bool {
        self.worlds.contains(&id)
    }

    /// True when the client knows the geo zone.
    #[must_use]
    pub fn knows_geo_zone(&self, id: GeoZoneId) -> bool {
        self.geo_zones.contains(&id)
    }

    /// True when the client knows the item kind.
    #[must_use]
    pub fn knows_item(&self, id: ItemId) -> bool {
        self.items.contains(&id)
    }

    /// True when the client knows the goods.
    #[must_use]
    pub fn knows_goods(&self, id: GoodsId) -> bool {
        self.goods.contains(&id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_all_contains_each_id() {
        let k: Known<JobId> = Known::All;
        assert!(k.contains(&JobId(i16::MIN)));
        assert!(k.contains(&JobId(i16::MAX)));
    }

    #[test]
    fn known_only_sorts_and_removes_duplicates() {
        let k = Known::only(vec![JobId(9), JobId(1), JobId(5), JobId(1)]);
        assert_eq!(
            k,
            Known::Only(vec![JobId(1), JobId(5), JobId(9)].into_boxed_slice())
        );
        assert!(k.contains(&JobId(1)));
        assert!(k.contains(&JobId(5)));
        assert!(k.contains(&JobId(9)));
        assert!(!k.contains(&JobId(0)));
        assert!(!k.contains(&JobId(6)));
        assert!(!k.contains(&JobId(10)));
    }

    #[test]
    fn known_only_empty_contains_nothing() {
        let k: Known<ItemId> = Known::only(Vec::new());
        assert!(!k.contains(&ItemId(0)));
    }

    #[test]
    fn client_caps_all_knows_everything() {
        let caps = ClientCaps::ALL;
        assert!(caps.knows_race(RaceId(1)));
        assert!(caps.knows_sex(SexId(2)));
        assert!(caps.knows_job(JobId(11)));
        assert!(caps.knows_world(WorldId(1101)));
        assert!(caps.knows_geo_zone(GeoZoneId(3)));
        assert!(caps.knows_item(ItemId(7)));
        assert!(caps.knows_goods(GoodsId(8)));
    }

    #[test]
    fn client_caps_only_refuses_an_unknown_job() {
        let caps = ClientCaps {
            jobs: Known::only(vec![JobId(1), JobId(2)]),
            ..ClientCaps::ALL
        };
        assert!(caps.knows_job(JobId(2)));
        assert!(!caps.knows_job(JobId(3)));
        assert!(caps.knows_world(WorldId(1)));
    }
}
