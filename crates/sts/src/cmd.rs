//! STS client command ids. Copied from the bns-server `packet-ids` generated table
//! (`03-sts-commands.tsv`), so this crate does not depend on the game packet crate.

/// Commands from `Docs/Client/RE/03-sts-commands.tsv`.
#[allow(non_camel_case_types)]
#[repr(i16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StsCmd {
    /// C>S req `Sts/Connect`
    Sts_Connect = 1001,
    /// C>S req `Sts/Ping`
    Sts_Ping = 1002,
    /// S>C notify `COMMON_PRES_USER_INFO`
    COMMON_PRES_USER_INFO = 1201,
    /// C>S req `Slot/ListSlots`
    Slot_ListSlots = 1501,
    /// C>S req `Gate custom message`
    Gate_custom_message = 1601,
    /// C>S req `Auth/LoginStart`
    Auth_LoginStart = 3101,
    /// C>S req `Auth/KeyData`
    Auth_KeyData = 3102,
    /// C>S req `Auth/LoginFinish`
    Auth_LoginFinish = 3103,
    /// C>S req `Auth/Logout`
    Auth_Logout = 3105,
    /// C>S req `GameAccount/ListMyAccounts`
    GameAccount_ListMyAccounts = 3106,
    /// C>S req `Auth/RequestGameToken`
    Auth_RequestGameToken = 3107,
    /// C>S req `Auth/RequestToken`
    Auth_RequestToken = 3110,
    /// C>S req `Auth/LoginTokenStart`
    Auth_LoginTokenStart = 3111,
    /// C>S req `Auth/TokenKeyData`
    Auth_TokenKeyData = 3112,
    /// C>S req `Auth/VerifyMobiOtp`
    Auth_VerifyMobiOtp = 3113,
    /// C>S req `Auth/GetMyUserInfo`
    Auth_GetMyUserInfo = 3114,
    /// C>S req `Auth/VerifySecondaryAuth`
    Auth_VerifySecondaryAuth = 3116,
    /// C>S req `Auth/GetSecurityCardCodeIndex`
    Auth_GetSecurityCardCodeIndex = 3117,
    /// C>S req `Auth/RegisterSecondaryPassword`
    Auth_RegisterSecondaryPassword = 3118,
    /// S>C req, C>S reply `CLI_PRES_LOGOUT_USER`
    CLI_PRES_LOGOUT_USER = 3201,
    /// C>S req `COMMON_PRES_MESSAGE`
    COMMON_PRES_MESSAGE = 3202,
    /// C>S req `CLI_SLOT_SET_DATA`
    CLI_SLOT_SET_DATA = 3501,
    /// S>C notify `CLI_FRIEND_PROPOSAL_ACCEPTED`
    CLI_FRIEND_PROPOSAL_ACCEPTED = 3761,
}

impl StsCmd {
    /// Number of commands in the table.
    pub const COUNT: usize = 23;

    /// Command ID on the wire.
    pub const fn id(self) -> i16 {
        self as i16
    }

    /// Command for an ID, or `None` if the table has no such ID.
    pub fn from_id(id: i16) -> Option<Self> {
        match id {
            1001 => Some(Self::Sts_Connect),
            1002 => Some(Self::Sts_Ping),
            1201 => Some(Self::COMMON_PRES_USER_INFO),
            1501 => Some(Self::Slot_ListSlots),
            1601 => Some(Self::Gate_custom_message),
            3101 => Some(Self::Auth_LoginStart),
            3102 => Some(Self::Auth_KeyData),
            3103 => Some(Self::Auth_LoginFinish),
            3105 => Some(Self::Auth_Logout),
            3106 => Some(Self::GameAccount_ListMyAccounts),
            3107 => Some(Self::Auth_RequestGameToken),
            3110 => Some(Self::Auth_RequestToken),
            3111 => Some(Self::Auth_LoginTokenStart),
            3112 => Some(Self::Auth_TokenKeyData),
            3113 => Some(Self::Auth_VerifyMobiOtp),
            3114 => Some(Self::Auth_GetMyUserInfo),
            3116 => Some(Self::Auth_VerifySecondaryAuth),
            3117 => Some(Self::Auth_GetSecurityCardCodeIndex),
            3118 => Some(Self::Auth_RegisterSecondaryPassword),
            3201 => Some(Self::CLI_PRES_LOGOUT_USER),
            3202 => Some(Self::COMMON_PRES_MESSAGE),
            3501 => Some(Self::CLI_SLOT_SET_DATA),
            3761 => Some(Self::CLI_FRIEND_PROPOSAL_ACCEPTED),
            _ => None,
        }
    }

    /// Official name, as in the TSV.
    pub fn name(self) -> &'static str {
        match self {
            Self::Sts_Connect => "Sts/Connect",
            Self::Sts_Ping => "Sts/Ping",
            Self::COMMON_PRES_USER_INFO => "COMMON_PRES_USER_INFO",
            Self::Slot_ListSlots => "Slot/ListSlots",
            Self::Gate_custom_message => "Gate custom message",
            Self::Auth_LoginStart => "Auth/LoginStart",
            Self::Auth_KeyData => "Auth/KeyData",
            Self::Auth_LoginFinish => "Auth/LoginFinish",
            Self::Auth_Logout => "Auth/Logout",
            Self::GameAccount_ListMyAccounts => "GameAccount/ListMyAccounts",
            Self::Auth_RequestGameToken => "Auth/RequestGameToken",
            Self::Auth_RequestToken => "Auth/RequestToken",
            Self::Auth_LoginTokenStart => "Auth/LoginTokenStart",
            Self::Auth_TokenKeyData => "Auth/TokenKeyData",
            Self::Auth_VerifyMobiOtp => "Auth/VerifyMobiOtp",
            Self::Auth_GetMyUserInfo => "Auth/GetMyUserInfo",
            Self::Auth_VerifySecondaryAuth => "Auth/VerifySecondaryAuth",
            Self::Auth_GetSecurityCardCodeIndex => "Auth/GetSecurityCardCodeIndex",
            Self::Auth_RegisterSecondaryPassword => "Auth/RegisterSecondaryPassword",
            Self::CLI_PRES_LOGOUT_USER => "CLI_PRES_LOGOUT_USER",
            Self::COMMON_PRES_MESSAGE => "COMMON_PRES_MESSAGE",
            Self::CLI_SLOT_SET_DATA => "CLI_SLOT_SET_DATA",
            Self::CLI_FRIEND_PROPOSAL_ACCEPTED => "CLI_FRIEND_PROPOSAL_ACCEPTED",
        }
    }
}
