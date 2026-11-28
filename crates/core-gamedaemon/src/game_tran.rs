//! `*Tran.h` (lift files `guildtran_h.cpp`, `leaveworldtran_h.cpp` and the other `*tran_h.cpp` files): the
//! `GetDefinition` slot of the game transactions.
//!
//! LIFT: R15 asks for one module for each C++ file. The 19 lift files have only this one-line slot for these
//! classes. One module keeps them together. The logic of each transaction comes with the card of its packet
//! handler.
//!
//! Each `GetDefinition` gives the address of the class static `_def`. The lift has an empty placeholder for the
//! data (`struct GameTranDef {};` in GameDaemonFwd.h). The port keeps one static for each class.
//!
//! Lift files: `accountinventorytran_h.cpp`, `challengepartytran_h.cpp`, `changeweaponappearancetran_h.cpp`,
//! `charactermanagementtran_h.cpp`, `closettran_h.cpp`, `duelbottrainingroomtran_h.cpp`, `guildtran_h.cpp`,
//! `instantpaymenttran_h.cpp`, `leaveworldtran_h.cpp`, `lobbytokenauthtran_h.cpp`, `managementtran_h.cpp`,
//! `marketservicetran_h.cpp`, `mentoringtran_h.cpp`, `mileagedeposittran_h.cpp`, `npservicetran_h.cpp`,
//! `posttran_h.cpp`, `seasoncontentstran_h.cpp`, `takeachievementrewardtran_h.cpp`, `timebasedplaytran_h.cpp`.

/// PDB: `GameTranDef`. The state table of one game transaction.
// ❓ The lift has an empty placeholder. The real data (for example `LeaveWorldTran::_def` at 0xE7FA70) needs the
// state tables of each class. A later card ports them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameTranDef {
    /// LIFT: the name of the owner class. A lift helper: it tells the placeholder statics apart in the tests.
    pub owner: &'static str,
}

/// PDB: `GameTran`. The slot that all game transactions have.
pub trait GameTran {
    /// PDB: `GameTran::GetDefinition`. It gives the class static `_def`.
    fn get_definition(&self) -> &'static GameTranDef;
}

/// PDB: `LeaveWorldTran`. Only the `GetDefinition` slot (`leaveworldtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeaveWorldTran;

/// PDB: `LeaveWorldTran::_def`.
static LEAVE_WORLD_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "LeaveWorldTran",
};

impl GameTran for LeaveWorldTran {
    /// PDB: `LeaveWorldTran::GetDefinition` (GameDaemon 0x35fe0).
    fn get_definition(&self) -> &'static GameTranDef {
        &LEAVE_WORLD_TRAN_DEF
    }
}

/// PDB: `LogoutArenaTran`. Only the `GetDefinition` slot (`leaveworldtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogoutArenaTran;

/// PDB: `LogoutArenaTran::_def`.
static LOGOUT_ARENA_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "LogoutArenaTran",
};

impl GameTran for LogoutArenaTran {
    /// PDB: `LogoutArenaTran::GetDefinition` (GameDaemon 0x360f0).
    fn get_definition(&self) -> &'static GameTranDef {
        &LOGOUT_ARENA_TRAN_DEF
    }
}

/// PDB: `CreateChallengePartyTran`. Only the `GetDefinition` slot (`challengepartytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreateChallengePartyTran;

/// PDB: `CreateChallengePartyTran::_def`.
static CREATE_CHALLENGE_PARTY_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "CreateChallengePartyTran",
};

impl GameTran for CreateChallengePartyTran {
    /// PDB: `CreateChallengePartyTran::GetDefinition` (GameDaemon 0x65da0).
    fn get_definition(&self) -> &'static GameTranDef {
        &CREATE_CHALLENGE_PARTY_TRAN_DEF
    }
}

/// PDB: `ConfirmInvitationChallengePartyTran`. Only the `GetDefinition` slot (`challengepartytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConfirmInvitationChallengePartyTran;

/// PDB: `ConfirmInvitationChallengePartyTran::_def`.
static CONFIRM_INVITATION_CHALLENGE_PARTY_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "ConfirmInvitationChallengePartyTran",
};

impl GameTran for ConfirmInvitationChallengePartyTran {
    /// PDB: `ConfirmInvitationChallengePartyTran::GetDefinition` (GameDaemon 0x65db0).
    fn get_definition(&self) -> &'static GameTranDef {
        &CONFIRM_INVITATION_CHALLENGE_PARTY_TRAN_DEF
    }
}

/// PDB: `LeaveChallengePartyTran`. Only the `GetDefinition` slot (`challengepartytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeaveChallengePartyTran;

/// PDB: `LeaveChallengePartyTran::_def`.
static LEAVE_CHALLENGE_PARTY_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "LeaveChallengePartyTran",
};

impl GameTran for LeaveChallengePartyTran {
    /// PDB: `LeaveChallengePartyTran::GetDefinition` (GameDaemon 0x65dc0).
    fn get_definition(&self) -> &'static GameTranDef {
        &LEAVE_CHALLENGE_PARTY_TRAN_DEF
    }
}

/// PDB: `ChangeWeaponAppearanceTran`. Only the `GetDefinition` slot (`changeweaponappearancetran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeWeaponAppearanceTran;

/// PDB: `ChangeWeaponAppearanceTran::_def`.
static CHANGE_WEAPON_APPEARANCE_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "ChangeWeaponAppearanceTran",
};

impl GameTran for ChangeWeaponAppearanceTran {
    /// PDB: `ChangeWeaponAppearanceTran::GetDefinition` (GameDaemon 0x714c0).
    fn get_definition(&self) -> &'static GameTranDef {
        &CHANGE_WEAPON_APPEARANCE_TRAN_DEF
    }
}

/// PDB: `CreateCharacterTran`. Only the `GetDefinition` slot (`charactermanagementtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreateCharacterTran;

/// PDB: `CreateCharacterTran::_def`.
static CREATE_CHARACTER_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "CreateCharacterTran",
};

impl GameTran for CreateCharacterTran {
    /// PDB: `CreateCharacterTran::GetDefinition` (GameDaemon 0x72590).
    fn get_definition(&self) -> &'static GameTranDef {
        &CREATE_CHARACTER_TRAN_DEF
    }
}

/// PDB: `ChangeCharacterAppearanceTran`. Only the `GetDefinition` slot (`charactermanagementtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeCharacterAppearanceTran;

/// PDB: `ChangeCharacterAppearanceTran::_def`.
static CHANGE_CHARACTER_APPEARANCE_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "ChangeCharacterAppearanceTran",
};

impl GameTran for ChangeCharacterAppearanceTran {
    /// PDB: `ChangeCharacterAppearanceTran::GetDefinition` (GameDaemon 0x725a0).
    fn get_definition(&self) -> &'static GameTranDef {
        &CHANGE_CHARACTER_APPEARANCE_TRAN_DEF
    }
}

/// PDB: `ChangeCharacterSexTran`. Only the `GetDefinition` slot (`charactermanagementtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeCharacterSexTran;

/// PDB: `ChangeCharacterSexTran::_def`.
static CHANGE_CHARACTER_SEX_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "ChangeCharacterSexTran",
};

impl GameTran for ChangeCharacterSexTran {
    /// PDB: `ChangeCharacterSexTran::GetDefinition` (GameDaemon 0x725b0).
    fn get_definition(&self) -> &'static GameTranDef {
        &CHANGE_CHARACTER_SEX_TRAN_DEF
    }
}

/// PDB: `ChangeCharacterRaceTran`. Only the `GetDefinition` slot (`charactermanagementtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeCharacterRaceTran;

/// PDB: `ChangeCharacterRaceTran::_def`.
static CHANGE_CHARACTER_RACE_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "ChangeCharacterRaceTran",
};

impl GameTran for ChangeCharacterRaceTran {
    /// PDB: `ChangeCharacterRaceTran::GetDefinition` (GameDaemon 0x725c0).
    fn get_definition(&self) -> &'static GameTranDef {
        &CHANGE_CHARACTER_RACE_TRAN_DEF
    }
}

/// PDB: `RenameCharacterTran`. Only the `GetDefinition` slot (`charactermanagementtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenameCharacterTran;

/// PDB: `RenameCharacterTran::_def`.
static RENAME_CHARACTER_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "RenameCharacterTran",
};

impl GameTran for RenameCharacterTran {
    /// PDB: `RenameCharacterTran::GetDefinition` (GameDaemon 0x725d0).
    fn get_definition(&self) -> &'static GameTranDef {
        &RENAME_CHARACTER_TRAN_DEF
    }
}

/// PDB: `DeleteCharacterTran`. Only the `GetDefinition` slot (`charactermanagementtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeleteCharacterTran;

/// PDB: `DeleteCharacterTran::_def`.
static DELETE_CHARACTER_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "DeleteCharacterTran",
};

impl GameTran for DeleteCharacterTran {
    /// PDB: `DeleteCharacterTran::GetDefinition` (GameDaemon 0x725e0).
    fn get_definition(&self) -> &'static GameTranDef {
        &DELETE_CHARACTER_TRAN_DEF
    }
}

/// PDB: `RestoreCharacterTran`. Only the `GetDefinition` slot (`charactermanagementtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RestoreCharacterTran;

/// PDB: `RestoreCharacterTran::_def`.
static RESTORE_CHARACTER_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "RestoreCharacterTran",
};

impl GameTran for RestoreCharacterTran {
    /// PDB: `RestoreCharacterTran::GetDefinition` (GameDaemon 0x725f0).
    fn get_definition(&self) -> &'static GameTranDef {
        &RESTORE_CHARACTER_TRAN_DEF
    }
}

/// PDB: `PutItemIntoClosetTran`. Only the `GetDefinition` slot (`closettran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PutItemIntoClosetTran;

/// PDB: `PutItemIntoClosetTran::_def`.
static PUT_ITEM_INTO_CLOSET_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "PutItemIntoClosetTran",
};

impl GameTran for PutItemIntoClosetTran {
    /// PDB: `PutItemIntoClosetTran::GetDefinition` (GameDaemon 0x80070).
    fn get_definition(&self) -> &'static GameTranDef {
        &PUT_ITEM_INTO_CLOSET_TRAN_DEF
    }
}

/// PDB: `TakeItemFromClosetTran`. Only the `GetDefinition` slot (`closettran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TakeItemFromClosetTran;

/// PDB: `TakeItemFromClosetTran::_def`.
static TAKE_ITEM_FROM_CLOSET_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "TakeItemFromClosetTran",
};

impl GameTran for TakeItemFromClosetTran {
    /// PDB: `TakeItemFromClosetTran::GetDefinition` (GameDaemon 0x80080).
    fn get_definition(&self) -> &'static GameTranDef {
        &TAKE_ITEM_FROM_CLOSET_TRAN_DEF
    }
}

/// PDB: `DuelBotTrainingRoomResultTran`. Only the `GetDefinition` slot (`duelbottrainingroomtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelBotTrainingRoomResultTran;

/// PDB: `DuelBotTrainingRoomResultTran::_def`.
static DUEL_BOT_TRAINING_ROOM_RESULT_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "DuelBotTrainingRoomResultTran",
};

impl GameTran for DuelBotTrainingRoomResultTran {
    /// PDB: `DuelBotTrainingRoomResultTran::GetDefinition` (GameDaemon 0xaca50).
    fn get_definition(&self) -> &'static GameTranDef {
        &DUEL_BOT_TRAINING_ROOM_RESULT_TRAN_DEF
    }
}

/// PDB: `DuelBotTrainingRoomRewardTran`. Only the `GetDefinition` slot (`duelbottrainingroomtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelBotTrainingRoomRewardTran;

/// PDB: `DuelBotTrainingRoomRewardTran::_def`.
static DUEL_BOT_TRAINING_ROOM_REWARD_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "DuelBotTrainingRoomRewardTran",
};

impl GameTran for DuelBotTrainingRoomRewardTran {
    /// PDB: `DuelBotTrainingRoomRewardTran::GetDefinition` (GameDaemon 0xaca60).
    fn get_definition(&self) -> &'static GameTranDef {
        &DUEL_BOT_TRAINING_ROOM_REWARD_TRAN_DEF
    }
}

/// PDB: `InstantPaymentTran`. Only the `GetDefinition` slot (`instantpaymenttran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InstantPaymentTran;

/// PDB: `InstantPaymentTran::_def`.
static INSTANT_PAYMENT_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "InstantPaymentTran",
};

impl GameTran for InstantPaymentTran {
    /// PDB: `InstantPaymentTran::GetDefinition` (GameDaemon 0x1107c0).
    fn get_definition(&self) -> &'static GameTranDef {
        &INSTANT_PAYMENT_TRAN_DEF
    }
}

/// PDB: `MileageDepositTran`. Only the `GetDefinition` slot (`mileagedeposittran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MileageDepositTran;

/// PDB: `MileageDepositTran::_def`.
static MILEAGE_DEPOSIT_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "MileageDepositTran",
};

impl GameTran for MileageDepositTran {
    /// PDB: `MileageDepositTran::GetDefinition` (GameDaemon 0x1107e0).
    fn get_definition(&self) -> &'static GameTranDef {
        &MILEAGE_DEPOSIT_TRAN_DEF
    }
}

/// PDB: `TryRegisterGuildTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TryRegisterGuildTran;

/// PDB: `TryRegisterGuildTran::_def`.
static TRY_REGISTER_GUILD_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "TryRegisterGuildTran",
};

impl GameTran for TryRegisterGuildTran {
    /// PDB: `TryRegisterGuildTran::GetDefinition` (GameDaemon 0x121260).
    fn get_definition(&self) -> &'static GameTranDef {
        &TRY_REGISTER_GUILD_TRAN_DEF
    }
}

/// PDB: `RenameGuildTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenameGuildTran;

/// PDB: `RenameGuildTran::_def`.
static RENAME_GUILD_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "RenameGuildTran",
};

impl GameTran for RenameGuildTran {
    /// PDB: `RenameGuildTran::GetDefinition` (GameDaemon 0x121270).
    fn get_definition(&self) -> &'static GameTranDef {
        &RENAME_GUILD_TRAN_DEF
    }
}

/// PDB: `DeleteGuildTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeleteGuildTran;

/// PDB: `DeleteGuildTran::_def`.
static DELETE_GUILD_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "DeleteGuildTran",
};

impl GameTran for DeleteGuildTran {
    /// PDB: `DeleteGuildTran::GetDefinition` (GameDaemon 0x121280).
    fn get_definition(&self) -> &'static GameTranDef {
        &DELETE_GUILD_TRAN_DEF
    }
}

/// PDB: `DepositInGuildBankTranEx`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DepositInGuildBankTranEx;

/// PDB: `DepositInGuildBankTranEx::_def`.
static DEPOSIT_IN_GUILD_BANK_TRAN_EX_DEF: GameTranDef = GameTranDef {
    owner: "DepositInGuildBankTranEx",
};

impl GameTran for DepositInGuildBankTranEx {
    /// PDB: `DepositInGuildBankTranEx::GetDefinition` (GameDaemon 0x121290).
    fn get_definition(&self) -> &'static GameTranDef {
        &DEPOSIT_IN_GUILD_BANK_TRAN_EX_DEF
    }
}

/// PDB: `ContractGuildCraftTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContractGuildCraftTran;

/// PDB: `ContractGuildCraftTran::_def`.
static CONTRACT_GUILD_CRAFT_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "ContractGuildCraftTran",
};

impl GameTran for ContractGuildCraftTran {
    /// PDB: `ContractGuildCraftTran::GetDefinition` (GameDaemon 0x1212a0).
    fn get_definition(&self) -> &'static GameTranDef {
        &CONTRACT_GUILD_CRAFT_TRAN_DEF
    }
}

/// PDB: `AssentGuildCraftTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AssentGuildCraftTran;

/// PDB: `AssentGuildCraftTran::_def`.
static ASSENT_GUILD_CRAFT_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "AssentGuildCraftTran",
};

impl GameTran for AssentGuildCraftTran {
    /// PDB: `AssentGuildCraftTran::GetDefinition` (GameDaemon 0x1212b0).
    fn get_definition(&self) -> &'static GameTranDef {
        &ASSENT_GUILD_CRAFT_TRAN_DEF
    }
}

/// PDB: `MakeGuildCraftTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MakeGuildCraftTran;

/// PDB: `MakeGuildCraftTran::_def`.
static MAKE_GUILD_CRAFT_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "MakeGuildCraftTran",
};

impl GameTran for MakeGuildCraftTran {
    /// PDB: `MakeGuildCraftTran::GetDefinition` (GameDaemon 0x1212c0).
    fn get_definition(&self) -> &'static GameTranDef {
        &MAKE_GUILD_CRAFT_TRAN_DEF
    }
}

/// PDB: `DonateGuildCraftNormalMaterialTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DonateGuildCraftNormalMaterialTran;

/// PDB: `DonateGuildCraftNormalMaterialTran::_def`.
static DONATE_GUILD_CRAFT_NORMAL_MATERIAL_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "DonateGuildCraftNormalMaterialTran",
};

impl GameTran for DonateGuildCraftNormalMaterialTran {
    /// PDB: `DonateGuildCraftNormalMaterialTran::GetDefinition` (GameDaemon 0x1212d0).
    fn get_definition(&self) -> &'static GameTranDef {
        &DONATE_GUILD_CRAFT_NORMAL_MATERIAL_TRAN_DEF
    }
}

/// PDB: `DonateGuildCraftBrandMaterialTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DonateGuildCraftBrandMaterialTran;

/// PDB: `DonateGuildCraftBrandMaterialTran::_def`.
static DONATE_GUILD_CRAFT_BRAND_MATERIAL_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "DonateGuildCraftBrandMaterialTran",
};

impl GameTran for DonateGuildCraftBrandMaterialTran {
    /// PDB: `DonateGuildCraftBrandMaterialTran::GetDefinition` (GameDaemon 0x1212e0).
    fn get_definition(&self) -> &'static GameTranDef {
        &DONATE_GUILD_CRAFT_BRAND_MATERIAL_TRAN_DEF
    }
}

/// PDB: `UpdateGuildLevelTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UpdateGuildLevelTran;

/// PDB: `UpdateGuildLevelTran::_def`.
static UPDATE_GUILD_LEVEL_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "UpdateGuildLevelTran",
};

impl GameTran for UpdateGuildLevelTran {
    /// PDB: `UpdateGuildLevelTran::GetDefinition` (GameDaemon 0x1212f0).
    fn get_definition(&self) -> &'static GameTranDef {
        &UPDATE_GUILD_LEVEL_TRAN_DEF
    }
}

/// PDB: `ContractGuildUniformTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContractGuildUniformTran;

/// PDB: `ContractGuildUniformTran::_def`.
static CONTRACT_GUILD_UNIFORM_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "ContractGuildUniformTran",
};

impl GameTran for ContractGuildUniformTran {
    /// PDB: `ContractGuildUniformTran::GetDefinition` (GameDaemon 0x121300).
    fn get_definition(&self) -> &'static GameTranDef {
        &CONTRACT_GUILD_UNIFORM_TRAN_DEF
    }
}

/// PDB: `DonateGuildUniformTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DonateGuildUniformTran;

/// PDB: `DonateGuildUniformTran::_def`.
static DONATE_GUILD_UNIFORM_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "DonateGuildUniformTran",
};

impl GameTran for DonateGuildUniformTran {
    /// PDB: `DonateGuildUniformTran::GetDefinition` (GameDaemon 0x121310).
    fn get_definition(&self) -> &'static GameTranDef {
        &DONATE_GUILD_UNIFORM_TRAN_DEF
    }
}

/// PDB: `MakeGuildUniformTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MakeGuildUniformTran;

/// PDB: `MakeGuildUniformTran::_def`.
static MAKE_GUILD_UNIFORM_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "MakeGuildUniformTran",
};

impl GameTran for MakeGuildUniformTran {
    /// PDB: `MakeGuildUniformTran::GetDefinition` (GameDaemon 0x121320).
    fn get_definition(&self) -> &'static GameTranDef {
        &MAKE_GUILD_UNIFORM_TRAN_DEF
    }
}

/// PDB: `RegisterGuildUniformTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegisterGuildUniformTran;

/// PDB: `RegisterGuildUniformTran::_def`.
static REGISTER_GUILD_UNIFORM_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "RegisterGuildUniformTran",
};

impl GameTran for RegisterGuildUniformTran {
    /// PDB: `RegisterGuildUniformTran::GetDefinition` (GameDaemon 0x121330).
    fn get_definition(&self) -> &'static GameTranDef {
        &REGISTER_GUILD_UNIFORM_TRAN_DEF
    }
}

/// PDB: `PutOnGuildUniformTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PutOnGuildUniformTran;

/// PDB: `PutOnGuildUniformTran::_def`.
static PUT_ON_GUILD_UNIFORM_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "PutOnGuildUniformTran",
};

impl GameTran for PutOnGuildUniformTran {
    /// PDB: `PutOnGuildUniformTran::GetDefinition` (GameDaemon 0x121340).
    fn get_definition(&self) -> &'static GameTranDef {
        &PUT_ON_GUILD_UNIFORM_TRAN_DEF
    }
}

/// PDB: `RegisterGuildUniformWithDeletionTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegisterGuildUniformWithDeletionTran;

/// PDB: `RegisterGuildUniformWithDeletionTran::_def`.
static REGISTER_GUILD_UNIFORM_WITH_DELETION_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "RegisterGuildUniformWithDeletionTran",
};

impl GameTran for RegisterGuildUniformWithDeletionTran {
    /// PDB: `RegisterGuildUniformWithDeletionTran::GetDefinition` (GameDaemon 0x121350).
    fn get_definition(&self) -> &'static GameTranDef {
        &REGISTER_GUILD_UNIFORM_WITH_DELETION_TRAN_DEF
    }
}

/// PDB: `IncreaseUniformRegistrationQuotaTran`. Only the `GetDefinition` slot (`guildtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IncreaseUniformRegistrationQuotaTran;

/// PDB: `IncreaseUniformRegistrationQuotaTran::_def`.
static INCREASE_UNIFORM_REGISTRATION_QUOTA_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "IncreaseUniformRegistrationQuotaTran",
};

impl GameTran for IncreaseUniformRegistrationQuotaTran {
    /// PDB: `IncreaseUniformRegistrationQuotaTran::GetDefinition` (GameDaemon 0x121360).
    fn get_definition(&self) -> &'static GameTranDef {
        &INCREASE_UNIFORM_REGISTRATION_QUOTA_TRAN_DEF
    }
}

/// PDB: `NPRegisterServiceTran`. Only the `GetDefinition` slot (`npservicetran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NPRegisterServiceTran;

/// PDB: `NPRegisterServiceTran::_def`.
static NP_REGISTER_SERVICE_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "NPRegisterServiceTran",
};

impl GameTran for NPRegisterServiceTran {
    /// PDB: `NPRegisterServiceTran::GetDefinition` (GameDaemon 0x121950).
    fn get_definition(&self) -> &'static GameTranDef {
        &NP_REGISTER_SERVICE_TRAN_DEF
    }
}

/// PDB: `NPValidateGroupTran`. Only the `GetDefinition` slot (`npservicetran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NPValidateGroupTran;

/// PDB: `NPValidateGroupTran::_def`.
static NP_VALIDATE_GROUP_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "NPValidateGroupTran",
};

impl GameTran for NPValidateGroupTran {
    /// PDB: `NPValidateGroupTran::GetDefinition` (GameDaemon 0x121960).
    fn get_definition(&self) -> &'static GameTranDef {
        &NP_VALIDATE_GROUP_TRAN_DEF
    }
}

/// PDB: `NPGetChannelPropertyTran`. Only the `GetDefinition` slot (`npservicetran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NPGetChannelPropertyTran;

/// PDB: `NPGetChannelPropertyTran::_def`.
static NP_GET_CHANNEL_PROPERTY_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "NPGetChannelPropertyTran",
};

impl GameTran for NPGetChannelPropertyTran {
    /// PDB: `NPGetChannelPropertyTran::GetDefinition` (GameDaemon 0x121970).
    fn get_definition(&self) -> &'static GameTranDef {
        &NP_GET_CHANNEL_PROPERTY_TRAN_DEF
    }
}

/// PDB: `NPGroupInfoTran`. Only the `GetDefinition` slot (`npservicetran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NPGroupInfoTran;

/// PDB: `NPGroupInfoTran::_def`.
static NP_GROUP_INFO_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "NPGroupInfoTran",
};

impl GameTran for NPGroupInfoTran {
    /// PDB: `NPGroupInfoTran::GetDefinition` (GameDaemon 0x121980).
    fn get_definition(&self) -> &'static GameTranDef {
        &NP_GROUP_INFO_TRAN_DEF
    }
}

/// PDB: `ReturnToArenaLobbyTran`. Only the `GetDefinition` slot (`leaveworldtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReturnToArenaLobbyTran;

/// PDB: `ReturnToArenaLobbyTran::_def`.
static RETURN_TO_ARENA_LOBBY_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "ReturnToArenaLobbyTran",
};

impl GameTran for ReturnToArenaLobbyTran {
    /// PDB: `ReturnToArenaLobbyTran::GetDefinition` (GameDaemon 0x1397e0).
    fn get_definition(&self) -> &'static GameTranDef {
        &RETURN_TO_ARENA_LOBBY_TRAN_DEF
    }
}

/// PDB: `LobbyTokenAuthTran`. Only the `GetDefinition` slot (`lobbytokenauthtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LobbyTokenAuthTran;

/// PDB: `LobbyTokenAuthTran::_def`.
static LOBBY_TOKEN_AUTH_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "LobbyTokenAuthTran",
};

impl GameTran for LobbyTokenAuthTran {
    /// PDB: `LobbyTokenAuthTran::GetDefinition` (GameDaemon 0x13e270).
    fn get_definition(&self) -> &'static GameTranDef {
        &LOBBY_TOKEN_AUTH_TRAN_DEF
    }
}

/// PDB: `DepositInGuildBankTran`. Only the `GetDefinition` slot (`managementtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DepositInGuildBankTran;

/// PDB: `DepositInGuildBankTran::_def`.
static DEPOSIT_IN_GUILD_BANK_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "DepositInGuildBankTran",
};

impl GameTran for DepositInGuildBankTran {
    /// PDB: `DepositInGuildBankTran::GetDefinition` (GameDaemon 0x156b20).
    fn get_definition(&self) -> &'static GameTranDef {
        &DEPOSIT_IN_GUILD_BANK_TRAN_DEF
    }
}

/// PDB: `WithdrawFromGuildBankTran`. Only the `GetDefinition` slot (`managementtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WithdrawFromGuildBankTran;

/// PDB: `WithdrawFromGuildBankTran::_def`.
static WITHDRAW_FROM_GUILD_BANK_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "WithdrawFromGuildBankTran",
};

impl GameTran for WithdrawFromGuildBankTran {
    /// PDB: `WithdrawFromGuildBankTran::GetDefinition` (GameDaemon 0x156b30).
    fn get_definition(&self) -> &'static GameTranDef {
        &WITHDRAW_FROM_GUILD_BANK_TRAN_DEF
    }
}

/// PDB: `RegisterPurchaseTran`. Only the `GetDefinition` slot (`marketservicetran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegisterPurchaseTran;

/// PDB: `RegisterPurchaseTran::_def`.
static REGISTER_PURCHASE_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "RegisterPurchaseTran",
};

impl GameTran for RegisterPurchaseTran {
    /// PDB: `RegisterPurchaseTran::GetDefinition` (GameDaemon 0x15af00).
    fn get_definition(&self) -> &'static GameTranDef {
        &REGISTER_PURCHASE_TRAN_DEF
    }
}

/// PDB: `RegisterBidTran`. Only the `GetDefinition` slot (`marketservicetran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegisterBidTran;

/// PDB: `RegisterBidTran::_def`.
static REGISTER_BID_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "RegisterBidTran",
};

impl GameTran for RegisterBidTran {
    /// PDB: `RegisterBidTran::GetDefinition` (GameDaemon 0x15af10).
    fn get_definition(&self) -> &'static GameTranDef {
        &REGISTER_BID_TRAN_DEF
    }
}

/// PDB: `UpdateBidTran`. Only the `GetDefinition` slot (`marketservicetran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UpdateBidTran;

/// PDB: `UpdateBidTran::_def`.
static UPDATE_BID_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "UpdateBidTran",
};

impl GameTran for UpdateBidTran {
    /// PDB: `UpdateBidTran::GetDefinition` (GameDaemon 0x15af20).
    fn get_definition(&self) -> &'static GameTranDef {
        &UPDATE_BID_TRAN_DEF
    }
}

/// PDB: `ConfirmInvitationMentoringTran`. Only the `GetDefinition` slot (`mentoringtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConfirmInvitationMentoringTran;

/// PDB: `ConfirmInvitationMentoringTran::_def`.
static CONFIRM_INVITATION_MENTORING_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "ConfirmInvitationMentoringTran",
};

impl GameTran for ConfirmInvitationMentoringTran {
    /// PDB: `ConfirmInvitationMentoringTran::GetDefinition` (GameDaemon 0x16a300).
    fn get_definition(&self) -> &'static GameTranDef {
        &CONFIRM_INVITATION_MENTORING_TRAN_DEF
    }
}

/// PDB: `LeaveMentoringTran`. Only the `GetDefinition` slot (`mentoringtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeaveMentoringTran;

/// PDB: `LeaveMentoringTran::_def`.
static LEAVE_MENTORING_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "LeaveMentoringTran",
};

impl GameTran for LeaveMentoringTran {
    /// PDB: `LeaveMentoringTran::GetDefinition` (GameDaemon 0x16a310).
    fn get_definition(&self) -> &'static GameTranDef {
        &LEAVE_MENTORING_TRAN_DEF
    }
}

/// PDB: `PartyBattleResultTran`. Only the `GetDefinition` slot (`seasoncontentstran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartyBattleResultTran;

/// PDB: `PartyBattleResultTran::_def`.
static PARTY_BATTLE_RESULT_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "PartyBattleResultTran",
};

impl GameTran for PartyBattleResultTran {
    /// PDB: `PartyBattleResultTran::GetDefinition` (GameDaemon 0x180c70).
    fn get_definition(&self) -> &'static GameTranDef {
        &PARTY_BATTLE_RESULT_TRAN_DEF
    }
}

/// PDB: `DuelResultTran`. Only the `GetDefinition` slot (`seasoncontentstran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelResultTran;

/// PDB: `DuelResultTran::_def`.
static DUEL_RESULT_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "DuelResultTran",
};

impl GameTran for DuelResultTran {
    /// PDB: `DuelResultTran::GetDefinition` (GameDaemon 0x180c80).
    fn get_definition(&self) -> &'static GameTranDef {
        &DUEL_RESULT_TRAN_DEF
    }
}

/// PDB: `TimeAttackRecordResultTran`. Only the `GetDefinition` slot (`seasoncontentstran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimeAttackRecordResultTran;

/// PDB: `TimeAttackRecordResultTran::_def`.
static TIME_ATTACK_RECORD_RESULT_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "TimeAttackRecordResultTran",
};

impl GameTran for TimeAttackRecordResultTran {
    /// PDB: `TimeAttackRecordResultTran::GetDefinition` (GameDaemon 0x180c90).
    fn get_definition(&self) -> &'static GameTranDef {
        &TIME_ATTACK_RECORD_RESULT_TRAN_DEF
    }
}

/// PDB: `MarkExpressPostTran`. Only the `GetDefinition` slot (`posttran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarkExpressPostTran;

/// PDB: `MarkExpressPostTran::_def`.
static MARK_EXPRESS_POST_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "MarkExpressPostTran",
};

impl GameTran for MarkExpressPostTran {
    /// PDB: `MarkExpressPostTran::GetDefinition` (GameDaemon 0x1960e0).
    fn get_definition(&self) -> &'static GameTranDef {
        &MARK_EXPRESS_POST_TRAN_DEF
    }
}

/// PDB: `DetachPostAttachmentTran_IndetachFixed`. Only the `GetDefinition` slot (`posttran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(
    non_camel_case_types,
    reason = "PDB name `DetachPostAttachmentTran_IndetachFixed` has an underscore"
)]
pub struct DetachPostAttachmentTran_IndetachFixed;

/// PDB: `DetachPostAttachmentTran_IndetachFixed::_def`.
static DETACH_POST_ATTACHMENT_TRAN_INDETACH_FIXED_DEF: GameTranDef = GameTranDef {
    owner: "DetachPostAttachmentTran_IndetachFixed",
};

impl GameTran for DetachPostAttachmentTran_IndetachFixed {
    /// PDB: `DetachPostAttachmentTran_IndetachFixed::GetDefinition` (GameDaemon 0x1960f0).
    fn get_definition(&self) -> &'static GameTranDef {
        &DETACH_POST_ATTACHMENT_TRAN_INDETACH_FIXED_DEF
    }
}

/// PDB: `DeliverPostTran`. Only the `GetDefinition` slot (`posttran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeliverPostTran;

/// PDB: `DeliverPostTran::_def`.
static DELIVER_POST_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "DeliverPostTran",
};

impl GameTran for DeliverPostTran {
    /// PDB: `DeliverPostTran::GetDefinition` (GameDaemon 0x196100).
    fn get_definition(&self) -> &'static GameTranDef {
        &DELIVER_POST_TRAN_DEF
    }
}

/// PDB: `AccountInventoryGetGoodsCountTran`. Only the `GetDefinition` slot (`accountinventorytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountInventoryGetGoodsCountTran;

/// PDB: `AccountInventoryGetGoodsCountTran::_def`.
static ACCOUNT_INVENTORY_GET_GOODS_COUNT_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "AccountInventoryGetGoodsCountTran",
};

impl GameTran for AccountInventoryGetGoodsCountTran {
    /// PDB: `AccountInventoryGetGoodsCountTran::GetDefinition` (GameDaemon 0x1c30b0).
    fn get_definition(&self) -> &'static GameTranDef {
        &ACCOUNT_INVENTORY_GET_GOODS_COUNT_TRAN_DEF
    }
}

/// PDB: `AccountInventoryListGoodsTran`. Only the `GetDefinition` slot (`accountinventorytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountInventoryListGoodsTran;

/// PDB: `AccountInventoryListGoodsTran::_def`.
static ACCOUNT_INVENTORY_LIST_GOODS_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "AccountInventoryListGoodsTran",
};

impl GameTran for AccountInventoryListGoodsTran {
    /// PDB: `AccountInventoryListGoodsTran::GetDefinition` (GameDaemon 0x1c30c0).
    fn get_definition(&self) -> &'static GameTranDef {
        &ACCOUNT_INVENTORY_LIST_GOODS_TRAN_DEF
    }
}

/// PDB: `AccountInventoryTakeGoodsTran`. Only the `GetDefinition` slot (`accountinventorytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountInventoryTakeGoodsTran;

/// PDB: `AccountInventoryTakeGoodsTran::_def`.
static ACCOUNT_INVENTORY_TAKE_GOODS_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "AccountInventoryTakeGoodsTran",
};

impl GameTran for AccountInventoryTakeGoodsTran {
    /// PDB: `AccountInventoryTakeGoodsTran::GetDefinition` (GameDaemon 0x1c30d0).
    fn get_definition(&self) -> &'static GameTranDef {
        &ACCOUNT_INVENTORY_TAKE_GOODS_TRAN_DEF
    }
}

/// PDB: `AccountInventoryRetrieveWarehouseLobbyServiceItemListTran`. Only the `GetDefinition` slot (`accountinventorytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountInventoryRetrieveWarehouseLobbyServiceItemListTran;

/// PDB: `AccountInventoryRetrieveWarehouseLobbyServiceItemListTran::_def`.
static ACCOUNT_INVENTORY_RETRIEVE_WAREHOUSE_LOBBY_SERVICE_ITEM_LIST_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "AccountInventoryRetrieveWarehouseLobbyServiceItemListTran",
};

impl GameTran for AccountInventoryRetrieveWarehouseLobbyServiceItemListTran {
    /// PDB: `AccountInventoryRetrieveWarehouseLobbyServiceItemListTran::GetDefinition` (GameDaemon 0x1c30e0).
    fn get_definition(&self) -> &'static GameTranDef {
        &ACCOUNT_INVENTORY_RETRIEVE_WAREHOUSE_LOBBY_SERVICE_ITEM_LIST_TRAN_DEF
    }
}

/// PDB: `AccountInventoryRetrieveWarehouseItemListTran`. Only the `GetDefinition` slot (`accountinventorytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountInventoryRetrieveWarehouseItemListTran;

/// PDB: `AccountInventoryRetrieveWarehouseItemListTran::_def`.
static ACCOUNT_INVENTORY_RETRIEVE_WAREHOUSE_ITEM_LIST_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "AccountInventoryRetrieveWarehouseItemListTran",
};

impl GameTran for AccountInventoryRetrieveWarehouseItemListTran {
    /// PDB: `AccountInventoryRetrieveWarehouseItemListTran::GetDefinition` (GameDaemon 0x1c30f0).
    fn get_definition(&self) -> &'static GameTranDef {
        &ACCOUNT_INVENTORY_RETRIEVE_WAREHOUSE_ITEM_LIST_TRAN_DEF
    }
}

/// PDB: `AccountInventoryTakeWarehouseItemTran`. Only the `GetDefinition` slot (`accountinventorytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountInventoryTakeWarehouseItemTran;

/// PDB: `AccountInventoryTakeWarehouseItemTran::_def`.
static ACCOUNT_INVENTORY_TAKE_WAREHOUSE_ITEM_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "AccountInventoryTakeWarehouseItemTran",
};

impl GameTran for AccountInventoryTakeWarehouseItemTran {
    /// PDB: `AccountInventoryTakeWarehouseItemTran::GetDefinition` (GameDaemon 0x1c3100).
    fn get_definition(&self) -> &'static GameTranDef {
        &ACCOUNT_INVENTORY_TAKE_WAREHOUSE_ITEM_TRAN_DEF
    }
}

/// PDB: `AccountInventoryJumpingCharacter2TicketTran`. Only the `GetDefinition` slot (`accountinventorytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountInventoryJumpingCharacter2TicketTran;

/// PDB: `AccountInventoryJumpingCharacter2TicketTran::_def`.
static ACCOUNT_INVENTORY_JUMPING_CHARACTER2_TICKET_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "AccountInventoryJumpingCharacter2TicketTran",
};

impl GameTran for AccountInventoryJumpingCharacter2TicketTran {
    /// PDB: `AccountInventoryJumpingCharacter2TicketTran::GetDefinition` (GameDaemon 0x1c3110).
    fn get_definition(&self) -> &'static GameTranDef {
        &ACCOUNT_INVENTORY_JUMPING_CHARACTER2_TICKET_TRAN_DEF
    }
}

/// PDB: `AccountInventoryBoardGachaParticipationCountPerSeasonTran`. Only the `GetDefinition` slot (`accountinventorytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountInventoryBoardGachaParticipationCountPerSeasonTran;

/// PDB: `AccountInventoryBoardGachaParticipationCountPerSeasonTran::_def`.
static ACCOUNT_INVENTORY_BOARD_GACHA_PARTICIPATION_COUNT_PER_SEASON_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "AccountInventoryBoardGachaParticipationCountPerSeasonTran",
};

impl GameTran for AccountInventoryBoardGachaParticipationCountPerSeasonTran {
    /// PDB: `AccountInventoryBoardGachaParticipationCountPerSeasonTran::GetDefinition` (GameDaemon 0x1c3120).
    fn get_definition(&self) -> &'static GameTranDef {
        &ACCOUNT_INVENTORY_BOARD_GACHA_PARTICIPATION_COUNT_PER_SEASON_TRAN_DEF
    }
}

/// PDB: `AccountInventoryBoardGachaParticipationInfoPerPcTran`. Only the `GetDefinition` slot (`accountinventorytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountInventoryBoardGachaParticipationInfoPerPcTran;

/// PDB: `AccountInventoryBoardGachaParticipationInfoPerPcTran::_def`.
static ACCOUNT_INVENTORY_BOARD_GACHA_PARTICIPATION_INFO_PER_PC_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "AccountInventoryBoardGachaParticipationInfoPerPcTran",
};

impl GameTran for AccountInventoryBoardGachaParticipationInfoPerPcTran {
    /// PDB: `AccountInventoryBoardGachaParticipationInfoPerPcTran::GetDefinition` (GameDaemon 0x1c3130).
    fn get_definition(&self) -> &'static GameTranDef {
        &ACCOUNT_INVENTORY_BOARD_GACHA_PARTICIPATION_INFO_PER_PC_TRAN_DEF
    }
}

/// PDB: `AccountInventoryBoardGachaDrawByItemTran`. Only the `GetDefinition` slot (`accountinventorytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountInventoryBoardGachaDrawByItemTran;

/// PDB: `AccountInventoryBoardGachaDrawByItemTran::_def`.
static ACCOUNT_INVENTORY_BOARD_GACHA_DRAW_BY_ITEM_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "AccountInventoryBoardGachaDrawByItemTran",
};

impl GameTran for AccountInventoryBoardGachaDrawByItemTran {
    /// PDB: `AccountInventoryBoardGachaDrawByItemTran::GetDefinition` (GameDaemon 0x1c3140).
    fn get_definition(&self) -> &'static GameTranDef {
        &ACCOUNT_INVENTORY_BOARD_GACHA_DRAW_BY_ITEM_TRAN_DEF
    }
}

/// PDB: `AccountInventoryBoardGachaDrawByInstantPaymentTran`. Only the `GetDefinition` slot (`accountinventorytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountInventoryBoardGachaDrawByInstantPaymentTran;

/// PDB: `AccountInventoryBoardGachaDrawByInstantPaymentTran::_def`.
static ACCOUNT_INVENTORY_BOARD_GACHA_DRAW_BY_INSTANT_PAYMENT_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "AccountInventoryBoardGachaDrawByInstantPaymentTran",
};

impl GameTran for AccountInventoryBoardGachaDrawByInstantPaymentTran {
    /// PDB: `AccountInventoryBoardGachaDrawByInstantPaymentTran::GetDefinition` (GameDaemon 0x1c3150).
    fn get_definition(&self) -> &'static GameTranDef {
        &ACCOUNT_INVENTORY_BOARD_GACHA_DRAW_BY_INSTANT_PAYMENT_TRAN_DEF
    }
}

/// PDB: `AccountInventoryBoardGachaParticipationRewardStateTran`. Only the `GetDefinition` slot (`accountinventorytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountInventoryBoardGachaParticipationRewardStateTran;

/// PDB: `AccountInventoryBoardGachaParticipationRewardStateTran::_def`.
static ACCOUNT_INVENTORY_BOARD_GACHA_PARTICIPATION_REWARD_STATE_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "AccountInventoryBoardGachaParticipationRewardStateTran",
};

impl GameTran for AccountInventoryBoardGachaParticipationRewardStateTran {
    /// PDB: `AccountInventoryBoardGachaParticipationRewardStateTran::GetDefinition` (GameDaemon 0x1c3160).
    fn get_definition(&self) -> &'static GameTranDef {
        &ACCOUNT_INVENTORY_BOARD_GACHA_PARTICIPATION_REWARD_STATE_TRAN_DEF
    }
}

/// PDB: `AccountInventoryBoardGachaTakeParticipationRewardTran`. Only the `GetDefinition` slot (`accountinventorytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountInventoryBoardGachaTakeParticipationRewardTran;

/// PDB: `AccountInventoryBoardGachaTakeParticipationRewardTran::_def`.
static ACCOUNT_INVENTORY_BOARD_GACHA_TAKE_PARTICIPATION_REWARD_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "AccountInventoryBoardGachaTakeParticipationRewardTran",
};

impl GameTran for AccountInventoryBoardGachaTakeParticipationRewardTran {
    /// PDB: `AccountInventoryBoardGachaTakeParticipationRewardTran::GetDefinition` (GameDaemon 0x1c3170).
    fn get_definition(&self) -> &'static GameTranDef {
        &ACCOUNT_INVENTORY_BOARD_GACHA_TAKE_PARTICIPATION_REWARD_TRAN_DEF
    }
}

/// PDB: `TakeAchievementRewardTran`. Only the `GetDefinition` slot (`takeachievementrewardtran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TakeAchievementRewardTran;

/// PDB: `TakeAchievementRewardTran::_def`.
static TAKE_ACHIEVEMENT_REWARD_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "TakeAchievementRewardTran",
};

impl GameTran for TakeAchievementRewardTran {
    /// PDB: `TakeAchievementRewardTran::GetDefinition` (GameDaemon 0x1d77b0).
    fn get_definition(&self) -> &'static GameTranDef {
        &TAKE_ACHIEVEMENT_REWARD_TRAN_DEF
    }
}

/// PDB: `TakeTimeBasedPlayRewardTran`. Only the `GetDefinition` slot (`timebasedplaytran_h.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TakeTimeBasedPlayRewardTran;

/// PDB: `TakeTimeBasedPlayRewardTran::_def`.
static TAKE_TIME_BASED_PLAY_REWARD_TRAN_DEF: GameTranDef = GameTranDef {
    owner: "TakeTimeBasedPlayRewardTran",
};

impl GameTran for TakeTimeBasedPlayRewardTran {
    /// PDB: `TakeTimeBasedPlayRewardTran::GetDefinition` (GameDaemon 0x224250).
    fn get_definition(&self) -> &'static GameTranDef {
        &TAKE_TIME_BASED_PLAY_REWARD_TRAN_DEF
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_definition_owner() {
        let all: [&dyn GameTran; 70] = [
            &LeaveWorldTran,
            &LogoutArenaTran,
            &CreateChallengePartyTran,
            &ConfirmInvitationChallengePartyTran,
            &LeaveChallengePartyTran,
            &ChangeWeaponAppearanceTran,
            &CreateCharacterTran,
            &ChangeCharacterAppearanceTran,
            &ChangeCharacterSexTran,
            &ChangeCharacterRaceTran,
            &RenameCharacterTran,
            &DeleteCharacterTran,
            &RestoreCharacterTran,
            &PutItemIntoClosetTran,
            &TakeItemFromClosetTran,
            &DuelBotTrainingRoomResultTran,
            &DuelBotTrainingRoomRewardTran,
            &InstantPaymentTran,
            &MileageDepositTran,
            &TryRegisterGuildTran,
            &RenameGuildTran,
            &DeleteGuildTran,
            &DepositInGuildBankTranEx,
            &ContractGuildCraftTran,
            &AssentGuildCraftTran,
            &MakeGuildCraftTran,
            &DonateGuildCraftNormalMaterialTran,
            &DonateGuildCraftBrandMaterialTran,
            &UpdateGuildLevelTran,
            &ContractGuildUniformTran,
            &DonateGuildUniformTran,
            &MakeGuildUniformTran,
            &RegisterGuildUniformTran,
            &PutOnGuildUniformTran,
            &RegisterGuildUniformWithDeletionTran,
            &IncreaseUniformRegistrationQuotaTran,
            &NPRegisterServiceTran,
            &NPValidateGroupTran,
            &NPGetChannelPropertyTran,
            &NPGroupInfoTran,
            &ReturnToArenaLobbyTran,
            &LobbyTokenAuthTran,
            &DepositInGuildBankTran,
            &WithdrawFromGuildBankTran,
            &RegisterPurchaseTran,
            &RegisterBidTran,
            &UpdateBidTran,
            &ConfirmInvitationMentoringTran,
            &LeaveMentoringTran,
            &PartyBattleResultTran,
            &DuelResultTran,
            &TimeAttackRecordResultTran,
            &MarkExpressPostTran,
            &DetachPostAttachmentTran_IndetachFixed,
            &DeliverPostTran,
            &AccountInventoryGetGoodsCountTran,
            &AccountInventoryListGoodsTran,
            &AccountInventoryTakeGoodsTran,
            &AccountInventoryRetrieveWarehouseLobbyServiceItemListTran,
            &AccountInventoryRetrieveWarehouseItemListTran,
            &AccountInventoryTakeWarehouseItemTran,
            &AccountInventoryJumpingCharacter2TicketTran,
            &AccountInventoryBoardGachaParticipationCountPerSeasonTran,
            &AccountInventoryBoardGachaParticipationInfoPerPcTran,
            &AccountInventoryBoardGachaDrawByItemTran,
            &AccountInventoryBoardGachaDrawByInstantPaymentTran,
            &AccountInventoryBoardGachaParticipationRewardStateTran,
            &AccountInventoryBoardGachaTakeParticipationRewardTran,
            &TakeAchievementRewardTran,
            &TakeTimeBasedPlayRewardTran,
        ];
        let owners: Vec<&str> = all.iter().map(|t| t.get_definition().owner).collect();
        let want = [
            "LeaveWorldTran",
            "LogoutArenaTran",
            "CreateChallengePartyTran",
            "ConfirmInvitationChallengePartyTran",
            "LeaveChallengePartyTran",
            "ChangeWeaponAppearanceTran",
            "CreateCharacterTran",
            "ChangeCharacterAppearanceTran",
            "ChangeCharacterSexTran",
            "ChangeCharacterRaceTran",
            "RenameCharacterTran",
            "DeleteCharacterTran",
            "RestoreCharacterTran",
            "PutItemIntoClosetTran",
            "TakeItemFromClosetTran",
            "DuelBotTrainingRoomResultTran",
            "DuelBotTrainingRoomRewardTran",
            "InstantPaymentTran",
            "MileageDepositTran",
            "TryRegisterGuildTran",
            "RenameGuildTran",
            "DeleteGuildTran",
            "DepositInGuildBankTranEx",
            "ContractGuildCraftTran",
            "AssentGuildCraftTran",
            "MakeGuildCraftTran",
            "DonateGuildCraftNormalMaterialTran",
            "DonateGuildCraftBrandMaterialTran",
            "UpdateGuildLevelTran",
            "ContractGuildUniformTran",
            "DonateGuildUniformTran",
            "MakeGuildUniformTran",
            "RegisterGuildUniformTran",
            "PutOnGuildUniformTran",
            "RegisterGuildUniformWithDeletionTran",
            "IncreaseUniformRegistrationQuotaTran",
            "NPRegisterServiceTran",
            "NPValidateGroupTran",
            "NPGetChannelPropertyTran",
            "NPGroupInfoTran",
            "ReturnToArenaLobbyTran",
            "LobbyTokenAuthTran",
            "DepositInGuildBankTran",
            "WithdrawFromGuildBankTran",
            "RegisterPurchaseTran",
            "RegisterBidTran",
            "UpdateBidTran",
            "ConfirmInvitationMentoringTran",
            "LeaveMentoringTran",
            "PartyBattleResultTran",
            "DuelResultTran",
            "TimeAttackRecordResultTran",
            "MarkExpressPostTran",
            "DetachPostAttachmentTran_IndetachFixed",
            "DeliverPostTran",
            "AccountInventoryGetGoodsCountTran",
            "AccountInventoryListGoodsTran",
            "AccountInventoryTakeGoodsTran",
            "AccountInventoryRetrieveWarehouseLobbyServiceItemListTran",
            "AccountInventoryRetrieveWarehouseItemListTran",
            "AccountInventoryTakeWarehouseItemTran",
            "AccountInventoryJumpingCharacter2TicketTran",
            "AccountInventoryBoardGachaParticipationCountPerSeasonTran",
            "AccountInventoryBoardGachaParticipationInfoPerPcTran",
            "AccountInventoryBoardGachaDrawByItemTran",
            "AccountInventoryBoardGachaDrawByInstantPaymentTran",
            "AccountInventoryBoardGachaParticipationRewardStateTran",
            "AccountInventoryBoardGachaTakeParticipationRewardTran",
            "TakeAchievementRewardTran",
            "TakeTimeBasedPlayRewardTran",
        ];
        assert_eq!(owners, want);
        let mut unique = owners.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), 70);
    }

    #[test]
    fn get_definition_same_static() {
        assert!(std::ptr::eq(
            LeaveWorldTran.get_definition(),
            LeaveWorldTran.get_definition()
        ));
    }
}
