//! `ZoneBroadcast.cpp` (lift file `zonebroadcast_cpp.cpp`): the broadcast cube lists of a zone.
//!
//! LIFT: the C++ links the nodes with raw pointers (an intrusive doubly linked list). The port keeps the
//! cubes and the nodes in a [`ZoneBroadcastSlab`] that the shard owns. A link is an index in the slab.

/// PDB: `ZoneBroadcastCube`.
///
/// LIFT: only the list heads that the ported functions use. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ZoneBroadcastCube {
    /// PDB: `ZoneBroadcastCube::FieldItemHead` (+0x90). An index in [`ZoneBroadcastSlab::field_item_nodes`].
    pub field_item_head: Option<usize>,
    /// PDB: `ZoneBroadcastCube::CampfireHead` (+0x98). An index in [`ZoneBroadcastSlab::campfire_nodes`].
    pub campfire_head: Option<usize>,
}

/// PDB: `ZoneFieldItemNode`.
///
/// LIFT: the `fieldItem` field comes with later cards. The links are slab indices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ZoneFieldItemNode {
    /// PDB: `ZoneFieldItemNode::Cube` (+8). An index in [`ZoneBroadcastSlab::cubes`].
    pub cube: Option<usize>,
    /// PDB: `ZoneFieldItemNode::Next` (+16).
    pub next: Option<usize>,
    /// PDB: `ZoneFieldItemNode::Prev` (+24).
    pub prev: Option<usize>,
}

/// PDB: `ZoneCampfireNode`.
///
/// LIFT: the `campfire` field comes with later cards. The links are slab indices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ZoneCampfireNode {
    /// PDB: `ZoneCampfireNode::Cube` (+8). An index in [`ZoneBroadcastSlab::cubes`].
    pub cube: Option<usize>,
    /// PDB: `ZoneCampfireNode::Next` (+16).
    pub next: Option<usize>,
    /// PDB: `ZoneCampfireNode::Prev` (+24).
    pub prev: Option<usize>,
}

/// LIFT: the owner of the cubes and the nodes (no PDB name). It replaces the raw pointers of the C++.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ZoneBroadcastSlab {
    /// The broadcast cubes.
    pub cubes: Vec<ZoneBroadcastCube>,
    /// The field item nodes.
    pub field_item_nodes: Vec<ZoneFieldItemNode>,
    /// The campfire nodes.
    pub campfire_nodes: Vec<ZoneCampfireNode>,
}

impl ZoneFieldItemNode {
    /// PDB: `ZoneFieldItemNode::AddToCube` (GameDaemon 0x25a1e0).
    ///
    /// A null cube gives false. Else the node goes to the head of the field item list of the cube, and the
    /// function gives true. `node` is the `this` node.
    /// LIFT: a cube index or a node index out of the slab acts as null and gives false (R3).
    pub fn add_to_cube(slab: &mut ZoneBroadcastSlab, node: usize, cube: Option<usize>) -> bool {
        let Some(cube) = cube else {
            return false;
        };
        let Some(head) = slab.cubes.get(cube).map(|c| c.field_item_head) else {
            return false;
        };
        let Some(this) = slab.field_item_nodes.get_mut(node) else {
            return false;
        };
        this.cube = Some(cube);
        this.prev = None;
        this.next = head;
        if let Some(old) = head.and_then(|h| slab.field_item_nodes.get_mut(h)) {
            old.prev = Some(node);
        }
        if let Some(c) = slab.cubes.get_mut(cube) {
            c.field_item_head = Some(node);
        }
        true
    }
}

impl ZoneCampfireNode {
    /// PDB: `ZoneCampfireNode::AddToCube` (GameDaemon 0x25a2a0).
    ///
    /// A null cube gives false. Else the node goes to the head of the campfire list of the cube, and the
    /// function gives true. `node` is the `this` node.
    /// LIFT: a cube index or a node index out of the slab acts as null and gives false (R3).
    pub fn add_to_cube(slab: &mut ZoneBroadcastSlab, node: usize, cube: Option<usize>) -> bool {
        let Some(cube) = cube else {
            return false;
        };
        let Some(head) = slab.cubes.get(cube).map(|c| c.campfire_head) else {
            return false;
        };
        let Some(this) = slab.campfire_nodes.get_mut(node) else {
            return false;
        };
        this.cube = Some(cube);
        this.prev = None;
        this.next = head;
        if let Some(old) = head.and_then(|h| slab.campfire_nodes.get_mut(h)) {
            old.prev = Some(node);
        }
        if let Some(c) = slab.cubes.get_mut(cube) {
            c.campfire_head = Some(node);
        }
        true
    }
}

/// PDB: `ZoneObjectIdList`.
///
/// LIFT: the four C++ arrays are `Vec`s. The length of a `Vec` is the C++ `Size` (the capacity).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ZoneObjectIdList {
    /// PDB: `ZoneObjectIdList::Count` (+4).
    pub count: u32,
    /// PDB: `ZoneObjectIdList::Ids` (+8).
    pub ids: Vec<u64>,
    /// PDB: `ZoneObjectIdList::Datas` (+16).
    pub datas: Vec<i8>,
    /// PDB: `ZoneObjectIdList::Datas2` (+24).
    pub datas2: Vec<i64>,
    /// PDB: `ZoneObjectIdList::Datas3` (+32).
    pub datas3: Vec<u8>,
}

impl ZoneObjectIdList {
    /// PDB: `ZoneObjectIdList::Clear` (GameDaemon 0x25a430).
    ///
    /// It sets the first `count` entries of the four arrays to 0, then `count` to 0.
    /// LIFT: an entry after the end of a `Vec` is skipped (R3).
    pub fn clear(&mut self) {
        let n = usize::try_from(self.count).unwrap_or(usize::MAX);
        self.ids.iter_mut().take(n).for_each(|v| *v = 0);
        self.datas.iter_mut().take(n).for_each(|v| *v = 0);
        self.datas2.iter_mut().take(n).for_each(|v| *v = 0);
        self.datas3.iter_mut().take(n).for_each(|v| *v = 0);
        self.count = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slab() -> ZoneBroadcastSlab {
        ZoneBroadcastSlab {
            cubes: vec![ZoneBroadcastCube::default(); 2],
            field_item_nodes: vec![ZoneFieldItemNode::default(); 3],
            campfire_nodes: vec![ZoneCampfireNode::default(); 3],
        }
    }

    #[test]
    fn add_to_cube_null_cube() {
        let mut s = slab();
        assert!(!ZoneFieldItemNode::add_to_cube(&mut s, 0, None));
        assert!(!ZoneCampfireNode::add_to_cube(&mut s, 0, None));
        assert!(!ZoneFieldItemNode::add_to_cube(&mut s, 0, Some(9)));
        assert!(!ZoneCampfireNode::add_to_cube(&mut s, 9, Some(0)));
        assert_eq!(s, slab());
    }

    #[test]
    fn add_to_cube_empty_list() {
        let mut s = slab();
        assert!(ZoneFieldItemNode::add_to_cube(&mut s, 1, Some(0)));
        assert_eq!(s.cubes[0].field_item_head, Some(1));
        assert_eq!(s.cubes[0].campfire_head, None);
        assert_eq!(
            s.field_item_nodes[1],
            ZoneFieldItemNode {
                cube: Some(0),
                next: None,
                prev: None
            }
        );
    }

    #[test]
    fn add_to_cube_pushes_head() {
        let mut s = slab();
        assert!(ZoneFieldItemNode::add_to_cube(&mut s, 0, Some(1)));
        assert!(ZoneFieldItemNode::add_to_cube(&mut s, 2, Some(1)));
        assert_eq!(s.cubes[1].field_item_head, Some(2));
        assert_eq!(
            s.field_item_nodes[2],
            ZoneFieldItemNode {
                cube: Some(1),
                next: Some(0),
                prev: None
            }
        );
        assert_eq!(s.field_item_nodes[0].prev, Some(2));
    }

    #[test]
    fn campfire_add_to_cube_pushes_head() {
        let mut s = slab();
        assert!(ZoneCampfireNode::add_to_cube(&mut s, 0, Some(0)));
        assert_eq!(
            s.campfire_nodes[0],
            ZoneCampfireNode {
                cube: Some(0),
                next: None,
                prev: None
            }
        );
        assert!(ZoneCampfireNode::add_to_cube(&mut s, 1, Some(0)));
        assert_eq!(s.cubes[0].campfire_head, Some(1));
        assert_eq!(s.cubes[0].field_item_head, None);
        assert_eq!(
            s.campfire_nodes[1],
            ZoneCampfireNode {
                cube: Some(0),
                next: Some(0),
                prev: None
            }
        );
        assert_eq!(s.campfire_nodes[0].prev, Some(1));
    }

    #[test]
    fn clear_zeroes_first_count_entries() {
        let mut l = ZoneObjectIdList {
            count: 2,
            ids: vec![1, 2, 3],
            datas: vec![4, 5, 6],
            datas2: vec![7, 8, 9],
            datas3: vec![10, 11, 12],
        };
        l.clear();
        assert_eq!(l.count, 0);
        assert_eq!(l.ids, vec![0, 0, 3]);
        assert_eq!(l.datas, vec![0, 0, 6]);
        assert_eq!(l.datas2, vec![0, 0, 9]);
        assert_eq!(l.datas3, vec![0, 0, 12]);
    }

    #[test]
    fn clear_count_over_size() {
        let mut l = ZoneObjectIdList {
            count: 5,
            ids: vec![1],
            datas: vec![2],
            datas2: vec![3],
            datas3: vec![4],
        };
        l.clear();
        assert_eq!(
            l,
            ZoneObjectIdList {
                count: 0,
                ids: vec![0],
                datas: vec![0],
                datas2: vec![0],
                datas3: vec![0]
            }
        );
    }
}
