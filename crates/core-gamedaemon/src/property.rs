//! `*Property.cpp` (lift files `accessoryproperty.cpp`, `creatureproperty.cpp` and the other property files): the
//! type, version, name and field table getters of the property classes.
//!
//! LIFT: R15 asks for one module for each C++ file. The 30 property files have the same 4 to 7 one-line getters.
//! One module keeps them together; each class has its own type. Card gd-2 adds the 10 record classes
//! (`acquiredskill1.cpp`, `activatedteleport.cpp`, `clientoption_h.cpp`, `discoveryarea.cpp`,
//! `duelbottrainingroomscore.cpp`, `questlist.cpp`, `randomstore.cpp`, `seasoncontentscombatrecord.cpp`,
//! `seasoncontentstimeattackrecord.cpp`, `skillpage.cpp`).
//!
//! The field and sync tables are class statics. `Property::initInstance` sets them at start-up. That function is
//! not lifted, thus the lift leaves them at zero and null. [`PropertyStatics::default`] gives the same state.

/// PDB: `Field::Def`. One field of a property.
// ❓ The lift has an empty placeholder (`struct Def {};` in propertysync.h). The PDB layout is not ported yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldDef;

/// PDB: `SyncBuffer::Def`. One sync group of a property.
// ❓ The lift has an empty placeholder (`struct Def {};` in propertysync.h). The PDB layout is not ported yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SyncBufferDef;

/// LIFT: the 4 static data members of one property class (`fieldMax`, `fieldDefine`, `syncMax`, `syncDefine`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PropertyStatics {
    /// PDB: `fieldMax` (static, `int`).
    pub field_max: i32,
    /// PDB: `fieldDefine` (static, `Field::Def const *`). `None` is the null pointer.
    pub field_define: Option<&'static [FieldDef]>,
    /// PDB: `syncMax` (static, `int`).
    pub sync_max: i32,
    /// PDB: `syncDefine` (static, `SyncBuffer::Def const *`). `None` is the null pointer.
    pub sync_define: Option<&'static [SyncBufferDef]>,
}

/// PDB: `AccessoryProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccessoryProperty(pub PropertyStatics);

impl AccessoryProperty {
    /// PDB: `AccessoryProperty::TypeId` (GameDaemon 0x191d0).
    pub const TYPE_ID: i32 = 15;

    /// PDB: `AccessoryProperty::Version` (GameDaemon 0x191e0). The exe shares the code with `GameDaemon::GetTimerMaxTime`.
    pub const VERSION: i32 = 20;

    /// PDB: `AccessoryProperty::Name` (GameDaemon 0x191f0).
    pub const NAME: &'static str = "AccessoryProperty";

    /// PDB: `AccessoryProperty::TypeId` (GameDaemon 0x191d0).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `AccessoryProperty::Version` (GameDaemon 0x191e0).
    pub fn version(&self) -> i32 {
        Self::VERSION
    }

    /// PDB: `AccessoryProperty::Name` (GameDaemon 0x191f0).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `AccessoryProperty::FieldMax` (GameDaemon 0x19200).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `AccessoryProperty::FieldDefine` (GameDaemon 0x19210).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `AccessoryProperty::SyncMax` (GameDaemon 0x19220).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `AccessoryProperty::SyncDefine` (GameDaemon 0x19230).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `ChallengeListProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChallengeListProperty(pub PropertyStatics);

impl ChallengeListProperty {
    /// PDB: `ChallengeListProperty::TypeId` (GameDaemon 0x96c0).
    pub const TYPE_ID: i32 = 38;

    /// PDB: `ChallengeListProperty::TypeId` (GameDaemon 0x96c0).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `ChallengeListProperty::FieldMax` (GameDaemon 0x96e0).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `ChallengeListProperty::FieldDefine` (GameDaemon 0x96f0).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `ChallengeListProperty::SyncMax` (GameDaemon 0x9700).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `ChallengeListProperty::SyncDefine` (GameDaemon 0x9710).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `CollectingProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CollectingProperty(pub PropertyStatics);

impl CollectingProperty {
    /// PDB: `CollectingProperty::TypeId` (GameDaemon 0x19580).
    pub const TYPE_ID: i32 = 36;

    /// PDB: `CollectingProperty::Name` (GameDaemon 0x195a0).
    pub const NAME: &'static str = "CollectingProperty";

    /// PDB: `CollectingProperty::TypeId` (GameDaemon 0x19580).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `CollectingProperty::Name` (GameDaemon 0x195a0).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `CollectingProperty::FieldMax` (GameDaemon 0x195b0).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `CollectingProperty::FieldDefine` (GameDaemon 0x195c0).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `CollectingProperty::SyncMax` (GameDaemon 0x195d0).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `CollectingProperty::SyncDefine` (GameDaemon 0x195e0).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `ContentQuotaProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContentQuotaProperty(pub PropertyStatics);

impl ContentQuotaProperty {
    /// PDB: `ContentQuotaProperty::Name` (GameDaemon 0x19620).
    pub const NAME: &'static str = "ContentQuotaProperty";

    /// PDB: `ContentQuotaProperty::Name` (GameDaemon 0x19620).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `ContentQuotaProperty::FieldMax` (GameDaemon 0x19630).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `ContentQuotaProperty::FieldDefine` (GameDaemon 0x19640).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `ContentQuotaProperty::SyncMax` (GameDaemon 0x19650).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `ContentQuotaProperty::SyncDefine` (GameDaemon 0x19660).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `CostumeProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CostumeProperty(pub PropertyStatics);

impl CostumeProperty {
    /// PDB: `CostumeProperty::Version` (GameDaemon 0x196b0).
    pub const VERSION: i32 = 29;

    /// PDB: `CostumeProperty::Name` (GameDaemon 0x196c0).
    pub const NAME: &'static str = "CostumeProperty";

    /// PDB: `CostumeProperty::Version` (GameDaemon 0x196b0).
    pub fn version(&self) -> i32 {
        Self::VERSION
    }

    /// PDB: `CostumeProperty::Name` (GameDaemon 0x196c0).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `CostumeProperty::FieldMax` (GameDaemon 0x196d0).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `CostumeProperty::FieldDefine` (GameDaemon 0x196e0).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `CostumeProperty::SyncMax` (GameDaemon 0x196f0).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `CostumeProperty::SyncDefine` (GameDaemon 0x19700).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `CreatureProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreatureProperty(pub PropertyStatics);

impl CreatureProperty {
    /// PDB: `CreatureProperty::Version` (GameDaemon 0x19350).
    pub const VERSION: i32 = 293;

    /// PDB: `CreatureProperty::Name` (GameDaemon 0x19360).
    pub const NAME: &'static str = "CreatureProperty";

    /// PDB: `CreatureProperty::Version` (GameDaemon 0x19350).
    pub fn version(&self) -> i32 {
        Self::VERSION
    }

    /// PDB: `CreatureProperty::Name` (GameDaemon 0x19360).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `CreatureProperty::FieldMax` (GameDaemon 0x19370).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `CreatureProperty::FieldDefine` (GameDaemon 0x19380).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `CreatureProperty::SyncMax` (GameDaemon 0x19390).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `CreatureProperty::SyncDefine` (GameDaemon 0x193a0).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `EffectProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectProperty(pub PropertyStatics);

impl EffectProperty {
    /// PDB: `EffectProperty::Name` (GameDaemon 0x19870).
    pub const NAME: &'static str = "EffectProperty";

    /// PDB: `EffectProperty::Name` (GameDaemon 0x19870).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `EffectProperty::FieldMax` (GameDaemon 0x19880).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `EffectProperty::FieldDefine` (GameDaemon 0x19890).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `EffectProperty::SyncMax` (GameDaemon 0x198a0).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `EffectProperty::SyncDefine` (GameDaemon 0x198b0).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `ExtraCreatureProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExtraCreatureProperty(pub PropertyStatics);

impl ExtraCreatureProperty {
    /// PDB: `ExtraCreatureProperty::TypeId` (GameDaemon 0x19950).
    pub const TYPE_ID: i32 = 17;

    /// PDB: `ExtraCreatureProperty::Name` (GameDaemon 0x19960).
    pub const NAME: &'static str = "ExtraCreatureProperty";

    /// PDB: `ExtraCreatureProperty::TypeId` (GameDaemon 0x19950).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `ExtraCreatureProperty::Name` (GameDaemon 0x19960).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `ExtraCreatureProperty::FieldMax` (GameDaemon 0x19970).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `ExtraCreatureProperty::FieldDefine` (GameDaemon 0x19980).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `ExtraCreatureProperty::SyncMax` (GameDaemon 0x19990).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `ExtraCreatureProperty::SyncDefine` (GameDaemon 0x199a0).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `FishingProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FishingProperty(pub PropertyStatics);

impl FishingProperty {
    /// PDB: `FishingProperty::TypeId` (GameDaemon 0x19a30).
    pub const TYPE_ID: i32 = 37;

    /// PDB: `FishingProperty::Name` (GameDaemon 0x19a40).
    pub const NAME: &'static str = "FishingProperty";

    /// PDB: `FishingProperty::TypeId` (GameDaemon 0x19a30).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `FishingProperty::Name` (GameDaemon 0x19a40).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `FishingProperty::FieldMax` (GameDaemon 0x19a50).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `FishingProperty::FieldDefine` (GameDaemon 0x19a60).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `FishingProperty::SyncMax` (GameDaemon 0x19a70).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `FishingProperty::SyncDefine` (GameDaemon 0x19a80).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `GemProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GemProperty(pub PropertyStatics);

impl GemProperty {
    /// PDB: `GemProperty::Name` (GameDaemon 0x19ac0).
    pub const NAME: &'static str = "GemProperty";

    /// PDB: `GemProperty::Name` (GameDaemon 0x19ac0).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `GemProperty::FieldMax` (GameDaemon 0x19ad0).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `GemProperty::FieldDefine` (GameDaemon 0x19ae0).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `GemProperty::SyncMax` (GameDaemon 0x19af0).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `GemProperty::SyncDefine` (GameDaemon 0x19b00).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `GroceryProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroceryProperty(pub PropertyStatics);

impl GroceryProperty {
    /// PDB: `GroceryProperty::Version` (GameDaemon 0x19b40).
    pub const VERSION: i32 = 18;

    /// PDB: `GroceryProperty::Name` (GameDaemon 0x19b50).
    pub const NAME: &'static str = "GroceryProperty";

    /// PDB: `GroceryProperty::Version` (GameDaemon 0x19b40).
    pub fn version(&self) -> i32 {
        Self::VERSION
    }

    /// PDB: `GroceryProperty::Name` (GameDaemon 0x19b50).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `GroceryProperty::FieldMax` (GameDaemon 0x19b60).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `GroceryProperty::FieldDefine` (GameDaemon 0x19b70).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `GroceryProperty::SyncMax` (GameDaemon 0x19b80).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `GroceryProperty::SyncDefine` (GameDaemon 0x19b90).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `MentoringProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MentoringProperty(pub PropertyStatics);

impl MentoringProperty {
    /// PDB: `MentoringProperty::Name` (GameDaemon 0x19be0).
    pub const NAME: &'static str = "MentoringProperty";

    /// PDB: `MentoringProperty::Name` (GameDaemon 0x19be0).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `MentoringProperty::FieldMax` (GameDaemon 0x19bf0).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `MentoringProperty::FieldDefine` (GameDaemon 0x19c00).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `MentoringProperty::SyncMax` (GameDaemon 0x19c10).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `MentoringProperty::SyncDefine` (GameDaemon 0x19c20).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `QuestProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuestProperty(pub PropertyStatics);

impl QuestProperty {
    /// PDB: `QuestProperty::Name` (GameDaemon 0x19d00).
    pub const NAME: &'static str = "QuestProperty";

    /// PDB: `QuestProperty::Name` (GameDaemon 0x19d00).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `QuestProperty::FieldMax` (GameDaemon 0x19d10).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `QuestProperty::FieldDefine` (GameDaemon 0x19d20).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `QuestProperty::SyncMax` (GameDaemon 0x19d30).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `QuestProperty::SyncDefine` (GameDaemon 0x19d40).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `RaidDungeonBindProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RaidDungeonBindProperty(pub PropertyStatics);

impl RaidDungeonBindProperty {
    /// PDB: `RaidDungeonBindProperty::Name` (GameDaemon 0x19d80).
    pub const NAME: &'static str = "RaidDungeonBindProperty";

    /// PDB: `RaidDungeonBindProperty::Name` (GameDaemon 0x19d80).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `RaidDungeonBindProperty::FieldMax` (GameDaemon 0x19d90).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `RaidDungeonBindProperty::FieldDefine` (GameDaemon 0x19da0).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `RaidDungeonBindProperty::SyncMax` (GameDaemon 0x19db0).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `RaidDungeonBindProperty::SyncDefine` (GameDaemon 0x19dc0).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `RaidDungeonUnbindProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RaidDungeonUnbindProperty(pub PropertyStatics);

impl RaidDungeonUnbindProperty {
    /// PDB: `RaidDungeonUnbindProperty::TypeId` (GameDaemon 0x19e00).
    pub const TYPE_ID: i32 = 30;

    /// PDB: `RaidDungeonUnbindProperty::Name` (GameDaemon 0x19e10).
    pub const NAME: &'static str = "RaidDungeonUnbindProperty";

    /// PDB: `RaidDungeonUnbindProperty::TypeId` (GameDaemon 0x19e00).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `RaidDungeonUnbindProperty::Name` (GameDaemon 0x19e10).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `RaidDungeonUnbindProperty::FieldMax` (GameDaemon 0x19e20).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `RaidDungeonUnbindProperty::FieldDefine` (GameDaemon 0x19e30).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `RaidDungeonUnbindProperty::SyncMax` (GameDaemon 0x19e40).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `RaidDungeonUnbindProperty::SyncDefine` (GameDaemon 0x19e50).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `RecycleTimeProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecycleTimeProperty(pub PropertyStatics);

impl RecycleTimeProperty {
    /// PDB: `RecycleTimeProperty::Name` (GameDaemon 0x19f40).
    pub const NAME: &'static str = "RecycleTimeProperty";

    /// PDB: `RecycleTimeProperty::Name` (GameDaemon 0x19f40).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `RecycleTimeProperty::FieldMax` (GameDaemon 0x19f50).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `RecycleTimeProperty::FieldDefine` (GameDaemon 0x19f60).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `RecycleTimeProperty::SyncMax` (GameDaemon 0x19f70).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `RecycleTimeProperty::SyncDefine` (GameDaemon 0x19f80).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `SkillSkinProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkillSkinProperty(pub PropertyStatics);

impl SkillSkinProperty {
    /// PDB: `SkillSkinProperty::TypeId` (GameDaemon 0x1a190).
    pub const TYPE_ID: i32 = 34;

    /// PDB: `SkillSkinProperty::Name` (GameDaemon 0x1a1a0).
    pub const NAME: &'static str = "SkillSkinProperty";

    /// PDB: `SkillSkinProperty::TypeId` (GameDaemon 0x1a190).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `SkillSkinProperty::Name` (GameDaemon 0x1a1a0).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `SkillSkinProperty::FieldMax` (GameDaemon 0x1a1b0).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `SkillSkinProperty::FieldDefine` (GameDaemon 0x1a1c0).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `SkillSkinProperty::SyncMax` (GameDaemon 0x1a1d0).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `SkillSkinProperty::SyncDefine` (GameDaemon 0x1a1e0).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `SlateProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlateProperty(pub PropertyStatics);

impl SlateProperty {
    /// PDB: `SlateProperty::TypeId` (GameDaemon 0x9750).
    pub const TYPE_ID: i32 = 39;

    /// PDB: `SlateProperty::TypeId` (GameDaemon 0x9750).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `SlateProperty::FieldMax` (GameDaemon 0x9770).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `SlateProperty::FieldDefine` (GameDaemon 0x9780).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `SlateProperty::SyncMax` (GameDaemon 0x9790).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `SlateProperty::SyncDefine` (GameDaemon 0x97a0).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `SummonedProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SummonedProperty(pub PropertyStatics);

impl SummonedProperty {
    /// PDB: `SummonedProperty::Name` (GameDaemon 0x1a240).
    pub const NAME: &'static str = "SummonedProperty";

    /// PDB: `SummonedProperty::Name` (GameDaemon 0x1a240).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `SummonedProperty::FieldMax` (GameDaemon 0x1a250).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `SummonedProperty::FieldDefine` (GameDaemon 0x1a260).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `SummonedProperty::SyncMax` (GameDaemon 0x1a270).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `SummonedProperty::SyncDefine` (GameDaemon 0x1a280).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `WeaponProperty`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponProperty(pub PropertyStatics);

impl WeaponProperty {
    /// PDB: `WeaponProperty::Name` (GameDaemon 0x1a2d0).
    pub const NAME: &'static str = "WeaponProperty";

    /// PDB: `WeaponProperty::Name` (GameDaemon 0x1a2d0).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `WeaponProperty::FieldMax` (GameDaemon 0x1a2e0).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `WeaponProperty::FieldDefine` (GameDaemon 0x1a2f0).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `WeaponProperty::SyncMax` (GameDaemon 0x1a300).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `WeaponProperty::SyncDefine` (GameDaemon 0x1a310).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `AcquiredSkill1`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AcquiredSkill1(pub PropertyStatics);

impl AcquiredSkill1 {
    /// PDB: `AcquiredSkill1::TypeId` (GameDaemon 0x19280).
    pub const TYPE_ID: i32 = 21;

    /// PDB: `AcquiredSkill1::Version` (GameDaemon 0x6f86d0).
    ///
    /// The exe shares the code with `QuestTableImpl::GetTableType` (return 11).
    pub const VERSION: i32 = 11;

    /// PDB: `AcquiredSkill1::Name` (GameDaemon 0x19290).
    pub const NAME: &'static str = "AcquiredSkill1";

    /// PDB: `AcquiredSkill1::TypeId` (GameDaemon 0x19280).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `AcquiredSkill1::Version` (GameDaemon 0x6f86d0).
    pub fn version(&self) -> i32 {
        Self::VERSION
    }

    /// PDB: `AcquiredSkill1::Name` (GameDaemon 0x19290).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `AcquiredSkill1::FieldMax` (GameDaemon 0x192a0).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `AcquiredSkill1::FieldDefine` (GameDaemon 0x192b0).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `AcquiredSkill1::SyncMax` (GameDaemon 0x192c0).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `AcquiredSkill1::SyncDefine` (GameDaemon 0x192d0).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `ActivatedTeleport`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActivatedTeleport(pub PropertyStatics);

impl ActivatedTeleport {
    /// PDB: `ActivatedTeleport::TypeId` (GameDaemon 0x193f0).
    pub const TYPE_ID: i32 = 13;

    /// PDB: `ActivatedTeleport::Name` (GameDaemon 0x19400).
    pub const NAME: &'static str = "ActivatedTeleport";

    /// PDB: `ActivatedTeleport::TypeId` (GameDaemon 0x193f0).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `ActivatedTeleport::Name` (GameDaemon 0x19400).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `ActivatedTeleport::FieldMax` (GameDaemon 0x19410).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `ActivatedTeleport::FieldDefine` (GameDaemon 0x19420).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `ActivatedTeleport::SyncMax` (GameDaemon 0x19430).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `ActivatedTeleport::SyncDefine` (GameDaemon 0x19440).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `ClientOption`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClientOption(pub PropertyStatics);

impl ClientOption {
    /// PDB: `ClientOption::TypeId` (GameDaemon 0x19490).
    pub const TYPE_ID: i32 = 14;

    /// PDB: `ClientOption::Name` (GameDaemon 0x194a0).
    pub const NAME: &'static str = "ClientOption";

    /// PDB: `ClientOption::TypeId` (GameDaemon 0x19490).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `ClientOption::Name` (GameDaemon 0x194a0).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `ClientOption::FieldMax` (GameDaemon 0x194b0).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `ClientOption::FieldDefine` (GameDaemon 0x194c0).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `ClientOption::SyncMax` (GameDaemon 0x194d0).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `ClientOption::SyncDefine` (GameDaemon 0x194e0).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `DiscoveryArea`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiscoveryArea(pub PropertyStatics);

impl DiscoveryArea {
    /// PDB: `DiscoveryArea::TypeId` (GameDaemon 0x19750).
    pub const TYPE_ID: i32 = 12;

    /// PDB: `DiscoveryArea::Name` (GameDaemon 0x19760).
    pub const NAME: &'static str = "DiscoveryArea";

    /// PDB: `DiscoveryArea::TypeId` (GameDaemon 0x19750).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `DiscoveryArea::Name` (GameDaemon 0x19760).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `DiscoveryArea::FieldMax` (GameDaemon 0x19770).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `DiscoveryArea::FieldDefine` (GameDaemon 0x19780).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `DiscoveryArea::SyncMax` (GameDaemon 0x19790).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `DiscoveryArea::SyncDefine` (GameDaemon 0x197a0).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `DuelBotTrainingRoomScore`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelBotTrainingRoomScore(pub PropertyStatics);

impl DuelBotTrainingRoomScore {
    /// PDB: `DuelBotTrainingRoomScore::TypeId` (GameDaemon 0x1a050).
    pub const TYPE_ID: i32 = 33;

    /// PDB: `DuelBotTrainingRoomScore::Name` (GameDaemon 0x197e0).
    pub const NAME: &'static str = "DuelBotTrainingRoomScore";

    /// PDB: `DuelBotTrainingRoomScore::TypeId` (GameDaemon 0x1a050).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `DuelBotTrainingRoomScore::Name` (GameDaemon 0x197e0).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `DuelBotTrainingRoomScore::FieldMax` (GameDaemon 0x197f0).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `DuelBotTrainingRoomScore::FieldDefine` (GameDaemon 0x19800).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `DuelBotTrainingRoomScore::SyncMax` (GameDaemon 0x19810).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `DuelBotTrainingRoomScore::SyncDefine` (GameDaemon 0x19820).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `QuestList`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuestList(pub PropertyStatics);

impl QuestList {
    /// PDB: `QuestList::Name` (GameDaemon 0x19c70).
    pub const NAME: &'static str = "QuestList";

    /// PDB: `QuestList::Name` (GameDaemon 0x19c70).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `QuestList::FieldMax` (GameDaemon 0x19c80).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `QuestList::FieldDefine` (GameDaemon 0x19c90).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `QuestList::SyncMax` (GameDaemon 0x19ca0).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `QuestList::SyncDefine` (GameDaemon 0x19cb0).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `RandomStore`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RandomStore(pub PropertyStatics);

impl RandomStore {
    /// PDB: `RandomStore::TypeId` (GameDaemon 0x19ea0).
    pub const TYPE_ID: i32 = 28;

    /// PDB: `RandomStore::Name` (GameDaemon 0x19eb0).
    pub const NAME: &'static str = "RandomStore";

    /// PDB: `RandomStore::TypeId` (GameDaemon 0x19ea0).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `RandomStore::Name` (GameDaemon 0x19eb0).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `RandomStore::FieldMax` (GameDaemon 0x19ec0).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `RandomStore::FieldDefine` (GameDaemon 0x19ed0).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `RandomStore::SyncMax` (GameDaemon 0x19ee0).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `RandomStore::SyncDefine` (GameDaemon 0x19ef0).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `SeasonContentsCombatRecord`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeasonContentsCombatRecord(pub PropertyStatics);

impl SeasonContentsCombatRecord {
    /// PDB: `SeasonContentsCombatRecord::TypeId` (GameDaemon 0x19fc0).
    pub const TYPE_ID: i32 = 32;

    /// PDB: `SeasonContentsCombatRecord::Name` (GameDaemon 0x19fd0).
    pub const NAME: &'static str = "SeasonContentsCombatRecord";

    /// PDB: `SeasonContentsCombatRecord::TypeId` (GameDaemon 0x19fc0).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `SeasonContentsCombatRecord::Name` (GameDaemon 0x19fd0).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `SeasonContentsCombatRecord::FieldMax` (GameDaemon 0x19fe0).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `SeasonContentsCombatRecord::FieldDefine` (GameDaemon 0x19ff0).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `SeasonContentsCombatRecord::SyncMax` (GameDaemon 0x1a000).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `SeasonContentsCombatRecord::SyncDefine` (GameDaemon 0x1a010).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `SeasonContentsTimeAttackRecord`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeasonContentsTimeAttackRecord(pub PropertyStatics);

impl SeasonContentsTimeAttackRecord {
    /// PDB: `SeasonContentsTimeAttackRecord::Name` (GameDaemon 0x1a060).
    pub const NAME: &'static str = "SeasonContentsTimeAttackRecord";

    /// PDB: `SeasonContentsTimeAttackRecord::Name` (GameDaemon 0x1a060).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `SeasonContentsTimeAttackRecord::FieldMax` (GameDaemon 0x1a070).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `SeasonContentsTimeAttackRecord::FieldDefine` (GameDaemon 0x1a080).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `SeasonContentsTimeAttackRecord::SyncMax` (GameDaemon 0x1a090).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `SeasonContentsTimeAttackRecord::SyncDefine` (GameDaemon 0x1a0a0).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

/// PDB: `SkillPage`. The class statics of the property (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkillPage(pub PropertyStatics);

impl SkillPage {
    /// PDB: `SkillPage::TypeId` (GameDaemon 0x1a0f0).
    pub const TYPE_ID: i32 = 26;

    /// PDB: `SkillPage::Name` (GameDaemon 0x1a100).
    pub const NAME: &'static str = "SkillPage";

    /// PDB: `SkillPage::TypeId` (GameDaemon 0x1a0f0).
    pub fn type_id(&self) -> i32 {
        Self::TYPE_ID
    }

    /// PDB: `SkillPage::Name` (GameDaemon 0x1a100).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `SkillPage::FieldMax` (GameDaemon 0x1a110).
    pub fn field_max(&self) -> i32 {
        self.0.field_max
    }

    /// PDB: `SkillPage::FieldDefine` (GameDaemon 0x1a120).
    pub fn field_define(&self) -> Option<&'static [FieldDef]> {
        self.0.field_define
    }

    /// PDB: `SkillPage::SyncMax` (GameDaemon 0x1a130).
    pub fn sync_max(&self) -> i32 {
        self.0.sync_max
    }

    /// PDB: `SkillPage::SyncDefine` (GameDaemon 0x1a140).
    pub fn sync_define(&self) -> Option<&'static [SyncBufferDef]> {
        self.0.sync_define
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_values() {
        let names = [
            AccessoryProperty::NAME,
            CollectingProperty::NAME,
            ContentQuotaProperty::NAME,
            CostumeProperty::NAME,
            CreatureProperty::NAME,
            EffectProperty::NAME,
            ExtraCreatureProperty::NAME,
            FishingProperty::NAME,
            GemProperty::NAME,
            GroceryProperty::NAME,
            MentoringProperty::NAME,
            QuestProperty::NAME,
            RaidDungeonBindProperty::NAME,
            RaidDungeonUnbindProperty::NAME,
            RecycleTimeProperty::NAME,
            SkillSkinProperty::NAME,
            SummonedProperty::NAME,
            WeaponProperty::NAME,
        ];
        assert_eq!(names.len(), 18);
        let want = [
            "AccessoryProperty",
            "CollectingProperty",
            "ContentQuotaProperty",
            "CostumeProperty",
            "CreatureProperty",
            "EffectProperty",
            "ExtraCreatureProperty",
            "FishingProperty",
            "GemProperty",
            "GroceryProperty",
            "MentoringProperty",
            "QuestProperty",
            "RaidDungeonBindProperty",
            "RaidDungeonUnbindProperty",
            "RecycleTimeProperty",
            "SkillSkinProperty",
            "SummonedProperty",
            "WeaponProperty",
        ];
        assert_eq!(names, want);
        assert_eq!(WeaponProperty::default().name(), "WeaponProperty");
    }

    #[test]
    fn type_id_values() {
        let ids = [
            AccessoryProperty::TYPE_ID,
            ChallengeListProperty::TYPE_ID,
            CollectingProperty::TYPE_ID,
            ExtraCreatureProperty::TYPE_ID,
            FishingProperty::TYPE_ID,
            RaidDungeonUnbindProperty::TYPE_ID,
            SkillSkinProperty::TYPE_ID,
            SlateProperty::TYPE_ID,
        ];
        assert_eq!(ids, [15, 38, 36, 17, 37, 30, 34, 39]);
        assert_eq!(SlateProperty::default().type_id(), 39);
    }

    #[test]
    fn version_values() {
        let versions = [
            AccessoryProperty::VERSION,
            CostumeProperty::VERSION,
            CreatureProperty::VERSION,
            GroceryProperty::VERSION,
        ];
        assert_eq!(versions, [20, 29, 293, 18]);
        assert_eq!(CreatureProperty::default().version(), 293);
    }

    #[test]
    fn field_max_before_init_instance() {
        let p = QuestProperty::default();
        assert_eq!((p.field_max(), p.sync_max()), (0, 0));
        assert!(p.field_define().is_none());
        assert!(p.sync_define().is_none());
    }

    #[test]
    fn field_define_after_init() {
        static FIELDS: [FieldDef; 3] = [FieldDef; 3];
        static SYNCS: [SyncBufferDef; 2] = [SyncBufferDef; 2];
        let p = EffectProperty(PropertyStatics {
            field_max: 3,
            field_define: Some(&FIELDS),
            sync_max: 2,
            sync_define: Some(&SYNCS),
        });
        assert_eq!(p.field_max(), 3);
        assert_eq!(p.field_define().map(<[FieldDef]>::len), Some(3));
        assert_eq!(p.sync_max(), 2);
        assert_eq!(p.sync_define().map(<[SyncBufferDef]>::len), Some(2));
    }

    #[test]
    fn record_name_values() {
        let names = [
            AcquiredSkill1::NAME,
            ActivatedTeleport::NAME,
            ClientOption::NAME,
            DiscoveryArea::NAME,
            DuelBotTrainingRoomScore::NAME,
            QuestList::NAME,
            RandomStore::NAME,
            SeasonContentsCombatRecord::NAME,
            SeasonContentsTimeAttackRecord::NAME,
            SkillPage::NAME,
        ];
        let want = [
            "AcquiredSkill1",
            "ActivatedTeleport",
            "ClientOption",
            "DiscoveryArea",
            "DuelBotTrainingRoomScore",
            "QuestList",
            "RandomStore",
            "SeasonContentsCombatRecord",
            "SeasonContentsTimeAttackRecord",
            "SkillPage",
        ];
        assert_eq!(names, want);
        assert_eq!(QuestList::default().name(), "QuestList");
        assert_eq!(
            SeasonContentsTimeAttackRecord::default().name(),
            "SeasonContentsTimeAttackRecord"
        );
    }

    #[test]
    fn record_type_id_values() {
        let ids = [
            AcquiredSkill1::TYPE_ID,
            ActivatedTeleport::TYPE_ID,
            ClientOption::TYPE_ID,
            DiscoveryArea::TYPE_ID,
            DuelBotTrainingRoomScore::TYPE_ID,
            RandomStore::TYPE_ID,
            SeasonContentsCombatRecord::TYPE_ID,
            SkillPage::TYPE_ID,
        ];
        assert_eq!(ids, [21, 13, 14, 12, 33, 28, 32, 26]);
        assert_eq!(DuelBotTrainingRoomScore::default().type_id(), 33);
    }

    #[test]
    fn record_version_value() {
        assert_eq!(AcquiredSkill1::VERSION, 11);
        assert_eq!(AcquiredSkill1::default().version(), 11);
    }

    #[test]
    fn record_field_define_before_and_after_init() {
        static FIELDS: [FieldDef; 2] = [FieldDef; 2];
        static SYNCS: [SyncBufferDef; 1] = [SyncBufferDef; 1];
        let empty = SkillPage::default();
        assert_eq!((empty.field_max(), empty.sync_max()), (0, 0));
        assert!(empty.field_define().is_none() && empty.sync_define().is_none());
        let statics = PropertyStatics {
            field_max: 2,
            field_define: Some(&FIELDS),
            sync_max: 1,
            sync_define: Some(&SYNCS),
        };
        let q = QuestList(statics);
        assert_eq!((q.field_max(), q.sync_max()), (2, 1));
        assert_eq!(q.field_define().map(<[FieldDef]>::len), Some(2));
        assert_eq!(q.sync_define().map(<[SyncBufferDef]>::len), Some(1));
        let r = RandomStore(statics);
        assert_eq!((r.field_max(), r.sync_max()), (2, 1));
    }
}
