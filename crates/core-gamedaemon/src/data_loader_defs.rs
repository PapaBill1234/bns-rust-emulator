//! `DataManager.cpp` of card gd-9 (lift file `datamanager_cpp_1.cpp`): the constructor of `Data::DataManager`
//! with its table of 260 loader definitions.
//!
//! LIFT: the C++ constructor registers each table loader in `_loaderDefs` (`DrLoaderDef`). The table here has
//! the same entries: the loader index, the table name (the `Data::<Name>TableDef` global), the root path kind,
//! the XML file pattern and the name of the post processor. The loader functions of this crate take their
//! tables through [`crate::data_hidden_zone::RawTables`], so the `DrTable` pointer is not in the entry.

use crate::data_load;
use crate::data_manager::DataManager;

/// Which root path a loader reads its XML files from (`_rootDataPath` and the other `*RootDataPath` members).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoaderPath {
    /// PDB: `Data::DataManager::_rootDataPath`.
    Root,
    /// PDB: `Data::DataManager::_zoneRootDataPath`.
    Zone,
    /// PDB: `Data::DataManager::_scriptRootDataPath`.
    Script,
    /// PDB: `Data::DataManager::_questRootDataPath`.
    Quest,
    /// PDB: `Data::DataManager::_socialRootDataPath`.
    Social,
}

/// PDB: `DrLoaderDef`. Only the fields that the constructor sets with a value.
// ❓ The lift writes the xsd name as `L""` for all loaders (the original has one shared literal). The sub
// directory flag is `false` for all loaders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoaderDef {
    /// The slot in `_loaderDefs`.
    pub index: u16,
    /// The name of the `Data::<Name>TableDef` global without the `TableDef` suffix.
    // ❓ The name that `DrTableDef::name` holds is in the data of the exe. The lift gives only the symbol.
    pub table: &'static str,
    /// The root path kind.
    pub path: LoaderPath,
    /// The XML file pattern.
    pub xml: &'static str,
    /// The PDB name of the post processor (`Data::postproc*`), or `None`.
    pub postproc: Option<&'static str>,
}

/// The loader definitions that `Data::DataManager::DataManager` sets (260 entries, in the order of the C++).
pub const LOADER_DEFS: [LoaderDef; 260] = [
    LoaderDef {
        index: 1,
        table: "AccountLevel",
        path: LoaderPath::Root,
        xml: "AccountLevelData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 2,
        table: "AccountPostCharge",
        path: LoaderPath::Root,
        xml: "AccountPostChargeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 3,
        table: "Achievement",
        path: LoaderPath::Root,
        xml: "AchievementData*.xml",
        postproc: Some("postprocAchievement"),
    },
    LoaderDef {
        index: 4,
        table: "AchievementRegister",
        path: LoaderPath::Root,
        xml: "AchievementRegisterData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 5,
        table: "ActSequence",
        path: LoaderPath::Script,
        xml: "ActSequenceData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 6,
        table: "ArenaMatchingRule",
        path: LoaderPath::Root,
        xml: "ArenaMatchingRule*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 7,
        table: "ArenaPortal",
        path: LoaderPath::Root,
        xml: "ArenaPortalData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 8,
        table: "AttractionGroup",
        path: LoaderPath::Root,
        xml: "AttractionGroupData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 9,
        table: "AttractionReward",
        path: LoaderPath::Root,
        xml: "AttractionRewardData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 10,
        table: "BadgeSetItem",
        path: LoaderPath::Root,
        xml: "BadgeSetItemData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 11,
        table: "BadgeSynthesisCost",
        path: LoaderPath::Root,
        xml: "BadgeSynthesisCostData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 12,
        table: "BadgeSynthesisRecipe",
        path: LoaderPath::Root,
        xml: "BadgeSynthesisRecipeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 13,
        table: "BattleFieldGrade",
        path: LoaderPath::Root,
        xml: "BattleFieldGradeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 14,
        table: "BattleRoyalField",
        path: LoaderPath::Root,
        xml: "BattleRoyalFieldData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 15,
        table: "BattleRoyalFieldEffectPouch",
        path: LoaderPath::Root,
        xml: "BattleRoyalFieldEffectPouchData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 16,
        table: "BattleRoyalFieldEvent",
        path: LoaderPath::Root,
        xml: "BattleRoyalFieldEventData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 17,
        table: "BattleRoyalFieldItemSpawnPosition",
        path: LoaderPath::Root,
        xml: "BattleRoyalFieldItemSpawnPositionData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 18,
        table: "BattleRoyalFieldScoreConversion",
        path: LoaderPath::Root,
        xml: "BattleRoyalFieldScoreConversionData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 20,
        table: "BoardGacha",
        path: LoaderPath::Root,
        xml: "BoardGachaData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 21,
        table: "BoardGachaReward",
        path: LoaderPath::Root,
        xml: "BoardGachaRewardData*.xml",
        postproc: Some("postprocBoardGachaReward"),
    },
    LoaderDef {
        index: 22,
        table: "BoastEvent",
        path: LoaderPath::Root,
        xml: "BoastEventData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 23,
        table: "BossChallenge",
        path: LoaderPath::Root,
        xml: "BossChallengeData.xml",
        postproc: None,
    },
    LoaderDef {
        index: 24,
        table: "BossChallengeRound",
        path: LoaderPath::Root,
        xml: "BossChallengeRoundData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 25,
        table: "BossGroundAttackTargetPattern",
        path: LoaderPath::Root,
        xml: "BossGroundAttackTargetPatternData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 26,
        table: "BossNpc",
        path: LoaderPath::Root,
        xml: "BossNpcData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 27,
        table: "BotScoringCondition",
        path: LoaderPath::Root,
        xml: "BotScoringConditionData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 28,
        table: "BotScoringDestination",
        path: LoaderPath::Root,
        xml: "BotScoringDestinationData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 29,
        table: "BotScoringLevel",
        path: LoaderPath::Root,
        xml: "BotScoringLevelData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 30,
        table: "Campfire",
        path: LoaderPath::Root,
        xml: "CampfireData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 31,
        table: "Cave2",
        path: LoaderPath::Root,
        xml: "Cave2Data*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 32,
        table: "Cave",
        path: LoaderPath::Root,
        xml: "CaveData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 33,
        table: "ChallengeList",
        path: LoaderPath::Root,
        xml: "ChallengeListData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 34,
        table: "ChallengeListReward",
        path: LoaderPath::Root,
        xml: "ChallengeListRewardData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 35,
        table: "ChallengeParty",
        path: LoaderPath::Root,
        xml: "ChallengePartyData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 36,
        table: "Cinematic",
        path: LoaderPath::Root,
        xml: "CinematicData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 37,
        table: "ClassicFieldZone",
        path: LoaderPath::Root,
        xml: "ClassicFieldZoneData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 38,
        table: "ClosetCollectingGrade",
        path: LoaderPath::Root,
        xml: "ClosetCollectingGradeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 39,
        table: "ClosetGroup",
        path: LoaderPath::Root,
        xml: "ClosetGroupData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 40,
        table: "Collecting",
        path: LoaderPath::Root,
        xml: "CollectingData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 41,
        table: "CombatSequence",
        path: LoaderPath::Script,
        xml: "CombatSequenceData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 42,
        table: "ContentQuota",
        path: LoaderPath::Root,
        xml: "ContentQuotaData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 43,
        table: "ContentRestriction",
        path: LoaderPath::Root,
        xml: "ContentRestrictionData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 44,
        table: "ContentsReset",
        path: LoaderPath::Root,
        xml: "ContentsResetData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 45,
        table: "ContributionReward",
        path: LoaderPath::Root,
        xml: "ContributionRewardData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 46,
        table: "CostGroup",
        path: LoaderPath::Root,
        xml: "CostGroupData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 47,
        table: "CraftCaseRecipe",
        path: LoaderPath::Root,
        xml: "CraftCaseRecipeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 48,
        table: "CraftGroupRecipe",
        path: LoaderPath::Root,
        xml: "CraftGroupRecipeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 49,
        table: "CraftRecipe",
        path: LoaderPath::Root,
        xml: "CraftRecipeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 50,
        table: "CraftRecipeStep",
        path: LoaderPath::Root,
        xml: "CraftRecipeStepData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 51,
        table: "CustomDressDesignCost",
        path: LoaderPath::Root,
        xml: "CustomDressDesignCostData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 52,
        table: "CustomDressDesignTypeInfo",
        path: LoaderPath::Root,
        xml: "CustomDressDesignTypeInfoData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 53,
        table: "CustomizingDetailIcon",
        path: LoaderPath::Root,
        xml: "CustomizingDetailIconData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 54,
        table: "CustomizingDetailSlider",
        path: LoaderPath::Root,
        xml: "CustomizingDetailSliderData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 55,
        table: "DefaultRatingScoreGroup",
        path: LoaderPath::Root,
        xml: "DefaultRatingScoreGroupData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 56,
        table: "DifficultyType",
        path: LoaderPath::Root,
        xml: "DifficultyTypeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 57,
        table: "DifficultyTypeModify",
        path: LoaderPath::Root,
        xml: "DifficultyTypeModifyData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 58,
        table: "DiscoveryArea",
        path: LoaderPath::Root,
        xml: "DiscoveryAreaData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 59,
        table: "District",
        path: LoaderPath::Root,
        xml: "DistrictData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 60,
        table: "DuelBotAbility",
        path: LoaderPath::Root,
        xml: "DuelBotAbilityData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 61,
        table: "DuelBotChallenge",
        path: LoaderPath::Root,
        xml: "DuelBotChallengeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 62,
        table: "DuelBotChallengeFloor",
        path: LoaderPath::Root,
        xml: "DuelBotChallengeFloorData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 63,
        table: "DuelBotChallengeStrategicTool",
        path: LoaderPath::Root,
        xml: "DuelBotChallengeStrategicToolData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 64,
        table: "DuelBot",
        path: LoaderPath::Root,
        xml: "DuelBotData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 65,
        table: "DuelBotEquippedItem",
        path: LoaderPath::Root,
        xml: "DuelBotEquippedItemData*.xml",
        postproc: Some("postprocDuelBotEquippedItem"),
    },
    LoaderDef {
        index: 66,
        table: "DuelBotGroup",
        path: LoaderPath::Root,
        xml: "DuelBotGroupData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 67,
        table: "DuelBotTrainedSkill",
        path: LoaderPath::Root,
        xml: "DuelBotTrainedSkillData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 68,
        table: "DuelBotTrainingRoom",
        path: LoaderPath::Root,
        xml: "DuelBotTrainingRoomData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 69,
        table: "DuelBotTrainingRoomReward",
        path: LoaderPath::Root,
        xml: "DuelBotTrainingRoomRewardData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 70,
        table: "DuelBotTrainingRoomVersion",
        path: LoaderPath::Root,
        xml: "DuelBotTrainingRoomVersion*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 71,
        table: "Duel",
        path: LoaderPath::Root,
        xml: "DuelData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 72,
        table: "DuelGrade",
        path: LoaderPath::Root,
        xml: "DuelGradeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 73,
        table: "DuelMemberDisplaySkill",
        path: LoaderPath::Root,
        xml: "DuelMemberDisplaySkillData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 74,
        table: "Dungeon",
        path: LoaderPath::Root,
        xml: "DungeonData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 75,
        table: "Effect",
        path: LoaderPath::Root,
        xml: "EffectData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 76,
        table: "EffectGroup",
        path: LoaderPath::Root,
        xml: "EffectGroupData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 77,
        table: "EquipGemPiece",
        path: LoaderPath::Root,
        xml: "EquipGemPieceData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 78,
        table: "EventSkill",
        path: LoaderPath::Root,
        xml: "EventSkillData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 79,
        table: "ExpandInventory",
        path: LoaderPath::Root,
        xml: "ExpandInventoryData.xml",
        postproc: Some("postprocExpandInventoryData"),
    },
    LoaderDef {
        index: 80,
        table: "ExpandRandomStore",
        path: LoaderPath::Root,
        xml: "ExpandRandomStoreData.xml",
        postproc: Some("postprocExpandRandomStore"),
    },
    LoaderDef {
        index: 81,
        table: "ExpandSkillPage",
        path: LoaderPath::Root,
        xml: "ExpandSkillPageData.xml",
        postproc: None,
    },
    LoaderDef {
        index: 82,
        table: "FactionBattleFieldZone",
        path: LoaderPath::Root,
        xml: "FactionBattleFieldZoneData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 83,
        table: "Faction",
        path: LoaderPath::Root,
        xml: "FactionData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 84,
        table: "FactionLevel",
        path: LoaderPath::Root,
        xml: "FactionLevelData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 85,
        table: "Fielditem",
        path: LoaderPath::Root,
        xml: "FielditemData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 86,
        table: "FielditemDrop",
        path: LoaderPath::Root,
        xml: "FielditemDropData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 87,
        table: "FieldZone",
        path: LoaderPath::Root,
        xml: "FieldZoneData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 88,
        table: "Filter",
        path: LoaderPath::Root,
        xml: "FilterData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 89,
        table: "Fish",
        path: LoaderPath::Root,
        xml: "FishData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 90,
        table: "FishingField",
        path: LoaderPath::Root,
        xml: "FishingFieldData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 91,
        table: "FishingPaste",
        path: LoaderPath::Root,
        xml: "FishingPasteData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 92,
        table: "FormulaConstant",
        path: LoaderPath::Root,
        xml: "FormulaConstantData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 93,
        table: "FriendNotiLocation",
        path: LoaderPath::Root,
        xml: "FriendNotiLocation*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 94,
        table: "GatherSource",
        path: LoaderPath::Root,
        xml: "GatherSourceData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 97,
        table: "GradeBenefits",
        path: LoaderPath::Root,
        xml: "GradeBenefitsData*.xml",
        postproc: Some("postprocGrade"),
    },
    LoaderDef {
        index: 98,
        table: "GuildAction",
        path: LoaderPath::Root,
        xml: "GuildActionData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 99,
        table: "GuildBankItem",
        path: LoaderPath::Root,
        xml: "GuildBankItemData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 100,
        table: "GuildBattleFieldZone",
        path: LoaderPath::Root,
        xml: "GuildBattleFieldZoneData.xml",
        postproc: None,
    },
    LoaderDef {
        index: 101,
        table: "GuildCombat",
        path: LoaderPath::Root,
        xml: "GuildCombatData.xml",
        postproc: None,
    },
    LoaderDef {
        index: 102,
        table: "GuildCraftRecipe",
        path: LoaderPath::Root,
        xml: "GuildCraftRecipeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 103,
        table: "GuildDiscount",
        path: LoaderPath::Root,
        xml: "GuildDiscountData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 104,
        table: "Guildlevel",
        path: LoaderPath::Root,
        xml: "GuildLevelData.xml",
        postproc: None,
    },
    LoaderDef {
        index: 105,
        table: "GuildMemberGradeAuthority",
        path: LoaderPath::Root,
        xml: "GuildMemberGradeAuthorityData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 106,
        table: "GuildUniformComponent",
        path: LoaderPath::Root,
        xml: "GuildUniformComponentData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 107,
        table: "GuildUniformParamTypeCategory",
        path: LoaderPath::Root,
        xml: "GuildUniformParamTypeCategoryData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 108,
        table: "GuildUniformRecipe",
        path: LoaderPath::Root,
        xml: "GuildUniformRecipeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 109,
        table: "GuildUniformRegistrationQuota",
        path: LoaderPath::Root,
        xml: "GuildUniformRegistrationQuotaData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 110,
        table: "GuildUniformSlider",
        path: LoaderPath::Root,
        xml: "GuildUniformSliderData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 111,
        table: "InterDungeonList",
        path: LoaderPath::Root,
        xml: "InterDungeonListData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 112,
        table: "ItemBrand",
        path: LoaderPath::Root,
        xml: "ItemBrandData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 113,
        table: "ItemBuyPrice",
        path: LoaderPath::Root,
        xml: "ItemBuyPriceData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 114,
        table: "Item",
        path: LoaderPath::Root,
        xml: "WeaponData*.xml;CostumeData*.xml;GroceryData*.xml;GemData*.xml;AccessoryData*.xml;EnchantData*.xml;QuestItemData*.xml;PetData*.xml",
        postproc: Some("postprocItem"),
    },
    LoaderDef {
        index: 115,
        table: "ItemEvent",
        path: LoaderPath::Root,
        xml: "ItemEventData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 116,
        table: "ItemExchange",
        path: LoaderPath::Root,
        xml: "ItemExchangeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 117,
        table: "ItemFusion",
        path: LoaderPath::Root,
        xml: "ItemFusionData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 118,
        table: "ItemGrowth",
        path: LoaderPath::Root,
        xml: "ItemGrowthData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 119,
        table: "ItemRandomAbilitySection",
        path: LoaderPath::Root,
        xml: "ItemRandomAbilitySection*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 120,
        table: "ItemRandomAbilitySlot",
        path: LoaderPath::Root,
        xml: "ItemRandomAbilitySlot*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 121,
        table: "ItemRandomEffectGroup",
        path: LoaderPath::Root,
        xml: "ItemRandomEffectGroupData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 122,
        table: "ItemRandomOption",
        path: LoaderPath::Root,
        xml: "ItemRandomOptionData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 123,
        table: "ItemRandomOptionGroup",
        path: LoaderPath::Root,
        xml: "ItemRandomOptionGroupData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 124,
        table: "ItemSkill",
        path: LoaderPath::Root,
        xml: "ItemSkillData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 125,
        table: "ItemSpirit",
        path: LoaderPath::Root,
        xml: "ItemSpiritData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 126,
        table: "ItemTransformRecipe",
        path: LoaderPath::Root,
        xml: "ItemTransformRecipeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 127,
        table: "ItemTransformRetryCost",
        path: LoaderPath::Root,
        xml: "ItemTransformRetryCostData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 128,
        table: "ItemTransformUpgradeItem",
        path: LoaderPath::Root,
        xml: "ItemTransformUpgradeItemData*.xml",
        postproc: Some("postprocItemTransformUpgradeItem"),
    },
    LoaderDef {
        index: 129,
        table: "ItemUsableGroup",
        path: LoaderPath::Root,
        xml: "ItemUsableGroup*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 130,
        table: "ItemUsableRelation",
        path: LoaderPath::Root,
        xml: "ItemUsableRelation*.xml",
        postproc: Some("postprocItemUsableRelation"),
    },
    LoaderDef {
        index: 131,
        table: "JackpotBossZone",
        path: LoaderPath::Root,
        xml: "JackpotBossZoneData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 132,
        table: "Job",
        path: LoaderPath::Root,
        xml: "JobData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 133,
        table: "JobStyle",
        path: LoaderPath::Root,
        xml: "JobStyleData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 134,
        table: "JumpingCharacter2",
        path: LoaderPath::Root,
        xml: "JumpingCharacter2Data.xml",
        postproc: None,
    },
    LoaderDef {
        index: 135,
        table: "JumpingCharacter",
        path: LoaderPath::Root,
        xml: "JumpingCharacterData.xml",
        postproc: None,
    },
    LoaderDef {
        index: 136,
        table: "JumpingQuest2",
        path: LoaderPath::Root,
        xml: "JumpingQuest2Data*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 137,
        table: "JumpingQuest",
        path: LoaderPath::Root,
        xml: "JumpingQuestData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 138,
        table: "JumpingTeleport2",
        path: LoaderPath::Root,
        xml: "JumpingTeleport2Data*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 139,
        table: "JumpingTeleport",
        path: LoaderPath::Root,
        xml: "JumpingTeleportData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 140,
        table: "Level",
        path: LoaderPath::Root,
        xml: "LevelData.xml",
        postproc: None,
    },
    LoaderDef {
        index: 141,
        table: "MarketRegisterAmountTaxRate",
        path: LoaderPath::Root,
        xml: "MarketRegisterAmountTaxRateData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 142,
        table: "MasteryAbility",
        path: LoaderPath::Root,
        xml: "MasteryAbilityData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 143,
        table: "MasteryLevel",
        path: LoaderPath::Root,
        xml: "MasteryLevelData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 144,
        table: "MasteryStatPoint",
        path: LoaderPath::Root,
        xml: "MasteryStatPointData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 145,
        table: "MasteryStatPointPick",
        path: LoaderPath::Root,
        xml: "MasteryStatPointPickData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 146,
        table: "Mentoring",
        path: LoaderPath::Root,
        xml: "MentoringData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 147,
        table: "MessageByItemDistrict",
        path: LoaderPath::Root,
        xml: "MessageByItemDistrictData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 148,
        table: "MileagePlan",
        path: LoaderPath::Root,
        xml: "MileagePlanData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 149,
        table: "MysteriousStore",
        path: LoaderPath::Root,
        xml: "MysteriousStoreData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 150,
        table: "MysteriousStoreItemGroup",
        path: LoaderPath::Root,
        xml: "MysteriousStoreItemGroupData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 151,
        table: "NewbieCare",
        path: LoaderPath::Root,
        xml: "NewbieCareData.xml",
        postproc: Some("postprocNewbieCare"),
    },
    LoaderDef {
        index: 152,
        table: "NpcBrainParameters",
        path: LoaderPath::Root,
        xml: "NpcBrainParametersData*.xml",
        postproc: Some("postprocNpcBrainParameters"),
    },
    LoaderDef {
        index: 153,
        table: "NpcConvoy",
        path: LoaderPath::Root,
        xml: "NpcConvoyData*.xml",
        postproc: Some("postprocNpcConvoy"),
    },
    LoaderDef {
        index: 154,
        table: "Npc",
        path: LoaderPath::Root,
        xml: "NpcData*.xml",
        postproc: Some("postprocNpc"),
    },
    LoaderDef {
        index: 155,
        table: "NpcResetStage",
        path: LoaderPath::Root,
        xml: "NpcResetStageData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 156,
        table: "NpcSquadCombatPattern",
        path: LoaderPath::Root,
        xml: "NpcSquadCombatPatternData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 157,
        table: "PartyBattleFieldZone",
        path: LoaderPath::Root,
        xml: "PartyBattleFieldZoneData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 158,
        table: "Partymatch",
        path: LoaderPath::Root,
        xml: "PartyMatchData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 159,
        table: "PcCafeBenefits",
        path: LoaderPath::Root,
        xml: "PcCafeBenefitsData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 160,
        table: "Pc",
        path: LoaderPath::Root,
        xml: "PcData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 161,
        table: "PcInitialSetting",
        path: LoaderPath::Root,
        xml: "PcInitialSettingData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 162,
        table: "PcRaceSexJob",
        path: LoaderPath::Root,
        xml: "PcRaceSexJobData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 163,
        table: "PcSkill3",
        path: LoaderPath::Root,
        xml: "PcSkill3Data*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 164,
        table: "PetFoodRecovery",
        path: LoaderPath::Root,
        xml: "PetFoodRecoveryData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 165,
        table: "PublicRaid",
        path: LoaderPath::Root,
        xml: "PublicRaidData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 166,
        table: "PublicRaidEvent",
        path: LoaderPath::Root,
        xml: "PublicRaidEventData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 167,
        table: "Quest",
        path: LoaderPath::Quest,
        xml: "QuestData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 168,
        table: "QuestReward",
        path: LoaderPath::Root,
        xml: "QuestRewardData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 169,
        table: "QuestRewardSkill3",
        path: LoaderPath::Root,
        xml: "QuestRewardSkill3Data*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 170,
        table: "RaidDungeon",
        path: LoaderPath::Root,
        xml: "RaidDungeonData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 171,
        table: "RandomDistribution",
        path: LoaderPath::Root,
        xml: "RandomDistribution*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 172,
        table: "RandomStore",
        path: LoaderPath::Root,
        xml: "RandomStoreData*.xml",
        postproc: Some("postprocRandomStore"),
    },
    LoaderDef {
        index: 173,
        table: "RandomStoreDrawReward",
        path: LoaderPath::Root,
        xml: "RandomStoreDrawRewardData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 174,
        table: "RandomStoreItem",
        path: LoaderPath::Root,
        xml: "RandomStoreItemData*.xml",
        postproc: Some("postprocRandomStoreItem"),
    },
    LoaderDef {
        index: 175,
        table: "RandomStoreItemGroup",
        path: LoaderPath::Root,
        xml: "RandomStoreItemGroupData*.xml",
        postproc: Some("postprocRandomStoreItemGroup"),
    },
    LoaderDef {
        index: 176,
        table: "RandomStoreProbGroup",
        path: LoaderPath::Root,
        xml: "RandomStoreProbGroupData*.xml",
        postproc: Some("postprocRandomStoreProbGroup"),
    },
    LoaderDef {
        index: 177,
        table: "RankingPvEStage",
        path: LoaderPath::Root,
        xml: "RankingPvEStageData*.xml",
        postproc: Some("postprocRankingPvEStage"),
    },
    LoaderDef {
        index: 178,
        table: "RankingReward",
        path: LoaderPath::Root,
        xml: "RankingRewardData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 179,
        table: "RankingRewardGroup",
        path: LoaderPath::Root,
        xml: "RankingRewardGroupData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 180,
        table: "Reward",
        path: LoaderPath::Root,
        xml: "RewardData*.xml",
        postproc: Some("postprocReward"),
    },
    LoaderDef {
        index: 181,
        table: "Script",
        path: LoaderPath::Script,
        xml: "ScriptData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 183,
        table: "SeasonContentsSchedule",
        path: LoaderPath::Root,
        xml: "SeasonContentsSchedule*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 184,
        table: "SecondaryStat",
        path: LoaderPath::Root,
        xml: "SecondaryStatData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 185,
        table: "SecretTreasure",
        path: LoaderPath::Root,
        xml: "SecretTreasure*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 186,
        table: "SetItem",
        path: LoaderPath::Root,
        xml: "SetItemData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 187,
        table: "SimpleField",
        path: LoaderPath::Root,
        xml: "SimpleFieldData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 188,
        table: "Skill3",
        path: LoaderPath::Root,
        xml: "Skill3Data*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 189,
        table: "SkillAttributeRule",
        path: LoaderPath::Root,
        xml: "SkillAttributeRuleData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 190,
        table: "SkillBuildUp",
        path: LoaderPath::Root,
        xml: "SkillBuildUpData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 191,
        table: "SkillByEquipment",
        path: LoaderPath::Root,
        xml: "SkillByEquipmentData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 192,
        table: "SkillCastCondition3",
        path: LoaderPath::Root,
        xml: "SkillCastCondition3Data*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 193,
        table: "SkillCasterFunctionControl",
        path: LoaderPath::Root,
        xml: "SKillCasterFunctionControlData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 194,
        table: "SkillDashAttribute3",
        path: LoaderPath::Root,
        xml: "SkillDashAttribute3Data*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 196,
        table: "SkillGatherRange3",
        path: LoaderPath::Root,
        xml: "SkillGatherRange3Data*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 197,
        table: "SkillInheritance",
        path: LoaderPath::Root,
        xml: "SkillInheritanceData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 198,
        table: "SkillLevelModify",
        path: LoaderPath::Root,
        xml: "SkillLevelModifyData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 199,
        table: "SkillMasteryLevelModify",
        path: LoaderPath::Root,
        xml: "SkillMasteryLevelModifyData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 200,
        table: "SkillModifyInfo",
        path: LoaderPath::Root,
        xml: "SkillModifyInfoData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 201,
        table: "SkillModifyInfoGroup",
        path: LoaderPath::Root,
        xml: "SkillModifyInfoGroupData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 202,
        table: "SkillModifyLimit",
        path: LoaderPath::Root,
        xml: "SkillModifyLimitData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 203,
        table: "SkillResultControll3",
        path: LoaderPath::Root,
        xml: "SkillResultControll3Data*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 204,
        table: "SkillSkin",
        path: LoaderPath::Root,
        xml: "SkillSkinData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 205,
        table: "SkillSystematization",
        path: LoaderPath::Root,
        xml: "SkillSystematizationData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 206,
        table: "SkillTargetFilter3",
        path: LoaderPath::Root,
        xml: "SkillTargetFilter3Data*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 207,
        table: "SkillTrainCategory",
        path: LoaderPath::Root,
        xml: "SkillTrainCategoryData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 208,
        table: "SkillTrainingRoom",
        path: LoaderPath::Root,
        xml: "SkillTrainingRoomData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 209,
        table: "SkillTrainingRoomGroup",
        path: LoaderPath::Root,
        xml: "SkillTrainingRoomGroupData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 210,
        table: "SkillTrainingRoomSubject",
        path: LoaderPath::Root,
        xml: "SkillTrainingRoomSubjectData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 211,
        table: "SkillTrait",
        path: LoaderPath::Root,
        xml: "SkillTraitData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 212,
        table: "SlateScroll",
        path: LoaderPath::Root,
        xml: "SlateScrollData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 213,
        table: "SlateScrollStone",
        path: LoaderPath::Root,
        xml: "SlateScrollStoneData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 214,
        table: "SlateStone",
        path: LoaderPath::Root,
        xml: "SlateStoneData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 215,
        table: "Social",
        path: LoaderPath::Social,
        xml: "SocialData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 216,
        table: "SoulMaskSet",
        path: LoaderPath::Root,
        xml: "SoulMaskSetData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 217,
        table: "SoulNpcSkill",
        path: LoaderPath::Root,
        xml: "SoulNpcSkillData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 218,
        table: "SpecialSkillGauge",
        path: LoaderPath::Root,
        xml: "SpecialSkillGaugeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 219,
        table: "Stance",
        path: LoaderPath::Root,
        xml: "StanceData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 220,
        table: "Store2",
        path: LoaderPath::Root,
        xml: "Store2Data*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 221,
        table: "StoreByItem",
        path: LoaderPath::Root,
        xml: "StoreByItemData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 222,
        table: "Store",
        path: LoaderPath::Root,
        xml: "StoreData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 223,
        table: "SummonedBeautyShop",
        path: LoaderPath::Root,
        xml: "SummonedBeautyShopData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 224,
        table: "Summoned",
        path: LoaderPath::Root,
        xml: "SummonedData*.xml",
        postproc: Some("postprocSummoned"),
    },
    LoaderDef {
        index: 225,
        table: "SummonedDesignerPreset",
        path: LoaderPath::Root,
        xml: "SummonedDesignerPresetData*.xml",
        postproc: Some("postprocSummonedDesignerPreset"),
    },
    LoaderDef {
        index: 226,
        table: "SummonedLevel",
        path: LoaderPath::Root,
        xml: "SummonedLevelData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 227,
        table: "SummonedMasteryLevel",
        path: LoaderPath::Root,
        xml: "SummonedMasteryLevelData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 228,
        table: "SummonedPreset",
        path: LoaderPath::Root,
        xml: "SummonedPresetData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 229,
        table: "Survey",
        path: LoaderPath::Root,
        xml: "SurveyData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 230,
        table: "Teleport",
        path: LoaderPath::Root,
        xml: "TeleportData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 231,
        table: "TencentQuest",
        path: LoaderPath::Root,
        xml: "TencentQuestData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 232,
        table: "TendencyField",
        path: LoaderPath::Root,
        xml: "TendencyFieldData.xml",
        postproc: None,
    },
    LoaderDef {
        index: 233,
        table: "Terrain",
        path: LoaderPath::Root,
        xml: "TerrainData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 234,
        table: "TrainSkillVersion",
        path: LoaderPath::Root,
        xml: "TrainSkillVersionData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 235,
        table: "UnlocatedStore",
        path: LoaderPath::Root,
        xml: "UnlocatedStoreData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 236,
        table: "WarField",
        path: LoaderPath::Root,
        xml: "WarFieldData.xml",
        postproc: None,
    },
    LoaderDef {
        index: 237,
        table: "WeaponAppearanceChangeCost",
        path: LoaderPath::Root,
        xml: "WeaponAppearanceChangeCostData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 238,
        table: "WeaponGemSlot",
        path: LoaderPath::Root,
        xml: "WeaponGemSlotData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 239,
        table: "WeaponGemTransformResult",
        path: LoaderPath::Root,
        xml: "WeaponGemTransformResultData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 240,
        table: "WeeklyTimeTable",
        path: LoaderPath::Root,
        xml: "WeeklyTimeTableData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 241,
        table: "ZoneArea",
        path: LoaderPath::Zone,
        xml: "ZoneAreaData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 242,
        table: "ZoneAreaGroup",
        path: LoaderPath::Root,
        xml: "ZoneAreaGroupData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 243,
        table: "ZoneBaseCamp",
        path: LoaderPath::Zone,
        xml: "ZoneBaseCampData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 244,
        table: "ZoneCampfire",
        path: LoaderPath::Zone,
        xml: "ZoneCampfireData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 245,
        table: "ZoneCellAttribute",
        path: LoaderPath::Root,
        xml: "ZoneCellAttributeData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 246,
        table: "ZoneConvoy",
        path: LoaderPath::Root,
        xml: "ZoneConvoyData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 247,
        table: "Zone",
        path: LoaderPath::Zone,
        xml: "ZoneData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 248,
        table: "ZoneEnv2",
        path: LoaderPath::Root,
        xml: "ZoneEnv2Data*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 249,
        table: "ZoneEnv2Place",
        path: LoaderPath::Zone,
        xml: "ZoneEnv2PlaceData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 250,
        table: "ZoneEnv2Spawn",
        path: LoaderPath::Root,
        xml: "ZoneEnv2SpawnData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 251,
        table: "ZoneEvent",
        path: LoaderPath::Root,
        xml: "ZoneEventData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 252,
        table: "ZoneGatherSource",
        path: LoaderPath::Zone,
        xml: "ZoneGatherSourceData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 253,
        table: "ZoneNpcRandomSpawn",
        path: LoaderPath::Root,
        xml: "ZoneNpcRandomSpawnData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 254,
        table: "ZoneNpcSpawn",
        path: LoaderPath::Root,
        xml: "ZoneNpcSpawnData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 255,
        table: "ZoneNpcSpawnEvent",
        path: LoaderPath::Root,
        xml: "ZoneNpcSpawnEventData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 256,
        table: "ZoneNpcSquad",
        path: LoaderPath::Root,
        xml: "ZoneNpcSquadData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 257,
        table: "ZonePathway",
        path: LoaderPath::Zone,
        xml: "ZonePathwayData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 258,
        table: "ZonePcSpawn",
        path: LoaderPath::Zone,
        xml: "ZonePcSpawnData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 259,
        table: "ZoneRespawn",
        path: LoaderPath::Zone,
        xml: "ZoneRespawnData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 260,
        table: "ZoneRule",
        path: LoaderPath::Root,
        xml: "ZoneRuleData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 261,
        table: "ZoneSpring",
        path: LoaderPath::Zone,
        xml: "ZoneSpringData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 262,
        table: "ZoneTeleportPosition",
        path: LoaderPath::Zone,
        xml: "ZoneTeleportPositionData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 263,
        table: "ZoneTeleportSwitch",
        path: LoaderPath::Zone,
        xml: "ZoneTeleportSwitchData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 264,
        table: "ZoneTriggerEventCond",
        path: LoaderPath::Root,
        xml: "ZoneTriggerEventCondData*.xml",
        postproc: None,
    },
    LoaderDef {
        index: 265,
        table: "ZoneTriggerEventStage",
        path: LoaderPath::Root,
        xml: "ZoneTriggerEventStageData*.xml",
        postproc: Some("postprocZoneTriggerEventStage"),
    },
];

/// The loader definition of a slot, or `None` for a slot that the constructor leaves zero.
pub fn loader_def(index: u16) -> Option<&'static LoaderDef> {
    LOADER_DEFS.iter().find(|def| def.index == index)
}

/// The path members of `Data::DataManager` that the constructor sets from the root data path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DataPaths {
    /// PDB: `Data::DataManager::_rootDataPath` (`MAX_PATH` wide chars).
    pub root_data_path: String,
    /// PDB: `Data::DataManager::_zoneRootDataPath`.
    pub zone_root_data_path: String,
    /// PDB: `Data::DataManager::_scriptRootDataPath`.
    pub script_root_data_path: String,
    /// PDB: `Data::DataManager::_questRootDataPath`.
    pub quest_root_data_path: String,
    /// PDB: `Data::DataManager::_terrainRootDataPath`.
    pub terrain_root_data_path: String,
    /// PDB: `Data::DataManager::_socialRootDataPath`.
    pub social_root_data_path: String,
    /// PDB: `Data::DataManager::_zipFileDataPath`.
    pub zip_file_data_path: String,
}

impl DataPaths {
    /// The path setup of `Data::DataManager::DataManager`.
    ///
    /// `canonical_root` is `Some(path)` when `rootDataPath` is a directory (`PathIsDirectoryW`) and `path` is
    /// the result of `PathCanonicalizeW`. Else the root path is empty, the paths are relative and
    /// `root_data_path` is the zip file name (the argument of the constructor).
    // LIFT: the Windows shell path functions are not in the port. The caller does them (the host owns the
    // file system).
    pub fn new(root_data_path: &str, canonical_root: Option<&str>) -> Self {
        match canonical_root {
            Some(canonical) => {
                let mut root = canonical.to_owned();
                // `PathAddBackslashW`: adds one only when the path has none at the end.
                if !root.ends_with('\\') {
                    root.push('\\');
                }
                Self {
                    zone_root_data_path: format!("{root}zone\\*"),
                    script_root_data_path: format!("{root}script\\"),
                    quest_root_data_path: format!("{root}quest\\"),
                    terrain_root_data_path: format!("{root}terrain\\*"),
                    social_root_data_path: format!("{root}social\\*"),
                    root_data_path: root,
                    zip_file_data_path: String::new(),
                }
            }
            None => Self {
                root_data_path: String::new(),
                zone_root_data_path: "zone\\*".to_owned(),
                script_root_data_path: "script\\".to_owned(),
                quest_root_data_path: "quest\\".to_owned(),
                terrain_root_data_path: "terrain\\".to_owned(),
                social_root_data_path: "social\\*".to_owned(),
                zip_file_data_path: root_data_path.to_owned(),
            },
        }
    }
}

/// The number of `_arenaDungeonZoneIds` and `_arenaDuelZoneIds` slots that the constructor allocates.
const ARENA_ZONE_ID_CAPACITY: usize = 128;
/// The size of `_expTable` (284 bytes of `int`).
const EXP_TABLE_LEN: usize = 71;
/// The size of `_masteryExpTable` (408 bytes of `int64`).
const MASTERY_EXP_TABLE_LEN: usize = 51;
/// The size of `_accountExpTable` (8008 bytes of `int64`).
const ACCOUNT_EXP_TABLE_LEN: usize = 1001;
/// The size of `_quotaKeyRecordList` (1200 bytes of pointers).
const QUOTA_KEY_RECORD_LIST_LEN: usize = 150;

impl DataManager {
    /// PDB: `Data::DataManager::DataManager` (GameDaemon 0x618710).
    ///
    /// Gives a `DataManager` with the state that the constructor sets for the members of this crate: the 2
    /// arena zone id lists with the capacity 128, the empty exp tables (71, 51 and 1001 entries), the quota
    /// record list (150 empty slots), the additional service items and the zero counters. The loader table is
    /// [`LOADER_DEFS`] and the paths are [`DataPaths`].
    // LIFT: the C++ constructor sets `Data::DataManager::Instance` (a global; the port has no global state) and
    // logs a CRASH line when the instance is not null. The port has no such check.
    // LIFT: the 4 `LogFile` members (`dataReader`, `scriptLoader`, `loadError`, `dataValidation`) are not in the
    // port. `tracing` replaces them (`write_data_validation_failure_log`).
    // LIFT: the allocations of `GeoWorld`, `FilterFactory`, `ReactionFactory`, `_levelDataTable` (568 bytes),
    // `_exceedLevelDataList` (420 bytes), `_accountLevelDataTable`, `_soulNpcSkills` (40 bytes) and
    // `_maxItemFusionScores` (160 bytes) belong to members that the port keeps in other types
    // ([`crate::data_soul_exceed::SoulNpcSkillState`], [`crate::data_soul_exceed::ExceedLevelState`]).
    pub fn new() -> Self {
        Self {
            arena_dungeon_zone_ids: Vec::with_capacity(ARENA_ZONE_ID_CAPACITY),
            arena_duel_zone_ids: Vec::with_capacity(ARENA_ZONE_ID_CAPACITY),
            exp_table: vec![0; EXP_TABLE_LEN],
            mastery_exp_table: vec![0; MASTERY_EXP_TABLE_LEN],
            account_exp_table: vec![0; ACCOUNT_EXP_TABLE_LEN],
            quota_key_record_list: vec![None; QUOTA_KEY_RECORD_LIST_LEN],
            additional_service_items: Some(data_load::AdditionalServiceItems {
                id_list: vec![Vec::new()],
            }),
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_has_260_distinct_slots_with_their_post_processors() {
        let mut seen = std::collections::BTreeSet::new();
        for def in &LOADER_DEFS {
            assert!(seen.insert(def.index), "slot {} twice", def.index);
        }
        assert_eq!(LOADER_DEFS.iter().filter(|d| d.postproc.is_some()).count(), 22);
        assert_eq!(loader_def(3).map(|d| d.table), Some("Achievement"));
        assert_eq!(
            loader_def(3).and_then(|d| d.postproc),
            Some("postprocAchievement")
        );
        assert_eq!(loader_def(247).map(|d| d.path), Some(LoaderPath::Zone));
        assert_eq!(loader_def(167).map(|d| d.path), Some(LoaderPath::Quest));
        assert_eq!(loader_def(0), None);
    }

    #[test]
    fn paths_follow_the_root_directory_or_the_zip_file() {
        let dir = DataPaths::new("d:\\data", Some("D:\\data"));
        assert_eq!(dir.root_data_path, "D:\\data\\");
        assert_eq!(dir.zone_root_data_path, "D:\\data\\zone\\*");
        assert_eq!(dir.script_root_data_path, "D:\\data\\script\\");
        assert_eq!(dir.terrain_root_data_path, "D:\\data\\terrain\\*");
        assert_eq!(dir.zip_file_data_path, "");
        let again = DataPaths::new("x", Some("D:\\data\\"));
        assert_eq!(again.root_data_path, "D:\\data\\");
        let zip = DataPaths::new("data.zip", None);
        assert_eq!(zip.root_data_path, "");
        assert_eq!(zip.zone_root_data_path, "zone\\*");
        assert_eq!(zip.terrain_root_data_path, "terrain\\");
        assert_eq!(zip.zip_file_data_path, "data.zip");
    }

    #[test]
    fn the_constructor_sets_the_table_sizes() {
        let dm = DataManager::new();
        assert!(dm.arena_dungeon_zone_ids.capacity() >= 128);
        assert!(dm.arena_duel_zone_ids.is_empty());
        assert_eq!(
            (
                dm.exp_table.len(),
                dm.mastery_exp_table.len(),
                dm.account_exp_table.len()
            ),
            (71, 51, 1001)
        );
        assert_eq!(dm.quota_key_record_list.len(), 150);
        assert!(dm.additional_service_items.is_some());
    }
}
