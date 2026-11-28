//! `*Property.cpp` (lift files `accessoryproperty.cpp`, `creatureproperty.cpp` and the other property files): the
//! type, version, name and field table getters of the property classes.
//!
//! LIFT: R15 asks for one module for each C++ file. The 20 property files have the same 4 to 7 one-line getters.
//! One module keeps them together; each class has its own type.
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
}
