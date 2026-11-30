//! `ItemPouch.cpp` (lift file `itempouch.cpp`): the start state of an item pouch.

/// LIFT: the length of `ItemPouch::item` (itempouch.h, `MAX_ITEM_COUNT`).
pub const MAX_ITEM_COUNT: usize = 16;

/// PDB: `DroppedItem` (size 0x18). One item slot of a pouch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DroppedItem {
    /// PDB: `DroppedItem::valid` (+0x0).
    pub valid: i8,
    /// PDB: `DroppedItem::count` (+0x2).
    pub count: i16,
    /// PDB: `DroppedItem::dataKey` (+0x8).
    pub data_key: u64,
    /// PDB: `DroppedItem::index` (+0x10).
    pub index: i8,
    /// PDB: `DroppedItem::additionalInfo` (+0x11).
    pub additional_info: i8,
}

/// PDB: `ItemPouch` (size 0x1E0).
///
/// LIFT: the seven `Data::RewardRecordPtr` fields (+0x1A0 to +0x1D0) come with the record tables. Their default
/// constructor sets them to null. A pouch owner is its `GameObject::Id`; a null owner is `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemPouch {
    /// PDB: `ItemPouch::money` (+0x0).
    pub money: i32,
    /// PDB: `ItemPouch::itemCount` (+0x4).
    pub item_count: i32,
    /// PDB: `ItemPouch::totalItemCount` (+0x8).
    pub total_item_count: i32,
    /// PDB: `ItemPouch::item` (+0x10).
    pub item: [DroppedItem; MAX_ITEM_COUNT],
    /// PDB: `ItemPouch::pouchId` (+0x190).
    pub pouch_id: i16,
    /// PDB: `ItemPouch::owner` (+0x198).
    pub owner: Option<u64>,
    /// PDB: `ItemPouch::_appearance` (+0x1D8).
    pub appearance: u8,
    /// PDB: `ItemPouch::_maxAppearancePrioirty` (+0x1DA). The PDB name has the spelling "Prioirty".
    pub max_appearance_prioirty: u16,
    /// PDB: `ItemPouch::_itemPouchAdditionalInfo` (+0x1DC).
    pub item_pouch_additional_info: i8,
    /// PDB: `ItemPouch::_diceResult` (+0x1DD).
    pub dice_result: i8,
    /// PDB: `ItemPouch::_reward`, `ItemPouch::_eventReward`, `ItemPouch::_additionalReward`,
    /// `ItemPouch::_additionalReward2`, `ItemPouch::_additionalReward3`, `ItemPouch::_additionalReward4` and
    /// `ItemPouch::_additionalReward5` (+0x1A0 to +0x1D0), in this order. The value is the record key. `None`
    /// is a null record pointer.
    pub rewards: [Option<u64>; REWARD_SLOT_COUNT],
}

/// LIFT: no PDB name. The number of reward record pointers of `ItemPouch` (`rewards`).
pub const REWARD_SLOT_COUNT: usize = 7;

/// LIFT: the index of a reward record pointer in `ItemPouch::rewards`.
pub mod reward_slot {
    /// `ItemPouch::_reward`.
    pub const REWARD: usize = 0;
    /// `ItemPouch::_eventReward`.
    pub const EVENT_REWARD: usize = 1;
    /// `ItemPouch::_additionalReward`.
    pub const ADDITIONAL_REWARD: usize = 2;
    /// `ItemPouch::_additionalReward2`.
    pub const ADDITIONAL_REWARD2: usize = 3;
    /// `ItemPouch::_additionalReward3`.
    pub const ADDITIONAL_REWARD3: usize = 4;
    /// `ItemPouch::_additionalReward4`.
    pub const ADDITIONAL_REWARD4: usize = 5;
    /// `ItemPouch::_additionalReward5`.
    pub const ADDITIONAL_REWARD5: usize = 6;
}

impl Default for ItemPouch {
    fn default() -> Self {
        Self::new()
    }
}

impl ItemPouch {
    /// PDB: `ItemPouch::ItemPouch` (GameDaemon 0x40d810).
    ///
    /// All counts, ids and slots are zero. The owner is null. The dice result is -1.
    pub fn new() -> Self {
        Self {
            money: 0,
            item_count: 0,
            total_item_count: 0,
            item: [DroppedItem::default(); MAX_ITEM_COUNT],
            pouch_id: 0,
            owner: None,
            appearance: 0,
            max_appearance_prioirty: 0,
            item_pouch_additional_info: 0,
            dice_result: -1,
            rewards: [None; REWARD_SLOT_COUNT],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_pouch_new_values() {
        let p = ItemPouch::new();
        assert_eq!(p.money, 0);
        assert_eq!(p.item_count, 0);
        assert_eq!(p.total_item_count, 0);
        assert_eq!(p.pouch_id, 0);
        assert_eq!(p.owner, None);
        assert_eq!(p.appearance, 0);
        assert_eq!(p.max_appearance_prioirty, 0);
        assert_eq!(p.item_pouch_additional_info, 0);
        assert_eq!(p.dice_result, -1);
        assert!(p.item.iter().all(|i| *i == DroppedItem::default()));
        assert_eq!(ItemPouch::default(), p);
    }
}
