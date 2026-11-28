//! `Zone.cpp` (lift file `zone_cpp_1.cpp`): the field item and campfire lookups of a zone.
//!
//! LIFT: a field item and a campfire go in as their `GameObject::Id` (a shard handle). A null pointer is `None`.

/// PDB: `Zone`.
///
/// LIFT: only the lists that the ported functions read. The other fields come with later cards. The C++ lists
/// (`FieldItemList`, `CampfireList`) have a count and a pointer array. The port keeps the ids in a `Vec` in the
/// same order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Zone {
    /// PDB: `Zone::fieldItemList` (+0x3FE0). `FieldItemList::FieldItems`, the first `Count` entries.
    pub field_item_list: Vec<u64>,
    /// PDB: `Zone::campfireList` (+0x4008). `CampfireList::Campfires`, the first `Count` entries.
    pub campfire_list: Vec<u64>,
}

/// LIFT: the inlined index search of the C++ (no PDB name, `Zone::GetFieldItem` 0x234380 and `Zone::GetCampfire`
/// 0x236630). It gives the first entry with the id.
fn find_by_id(list: &[u64], id: u64) -> Option<u64> {
    list.iter().copied().find(|e| *e == id)
}

impl Zone {
    /// PDB: `Zone::GetFieldItem` (GameDaemon 0x234380). It gives the field item with the id, or `None` (null).
    pub fn get_field_item(&self, id: u64) -> Option<u64> {
        find_by_id(&self.field_item_list, id)
    }

    /// PDB: `Zone::GetCampfire` (GameDaemon 0x236630). It gives the campfire with the id, or `None` (null).
    pub fn get_campfire(&self, id: u64) -> Option<u64> {
        find_by_id(&self.campfire_list, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone() -> Zone {
        Zone {
            field_item_list: vec![0x0005_0000_0000_0001, 0x0005_0000_0000_0002],
            campfire_list: vec![0x0007_0000_0000_0003],
        }
    }

    #[test]
    fn get_field_item_hit_and_miss() {
        let z = zone();
        assert_eq!(
            z.get_field_item(0x0005_0000_0000_0002),
            Some(0x0005_0000_0000_0002)
        );
        assert_eq!(z.get_field_item(0x0007_0000_0000_0003), None);
        assert_eq!(Zone::default().get_field_item(1), None);
    }

    #[test]
    fn get_campfire_hit_and_miss() {
        let z = zone();
        assert_eq!(z.get_campfire(0x0007_0000_0000_0003), Some(0x0007_0000_0000_0003));
        assert_eq!(z.get_campfire(0x0005_0000_0000_0001), None);
        assert_eq!(Zone::default().get_campfire(1), None);
    }
}
