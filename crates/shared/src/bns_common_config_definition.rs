//! `BnsCommonConfigDefinition.cpp`: the config that all BnS daemons share.
//!
//! File: `bns.common.config.xml`. The host reads the file. The functions here
//! take the text. The C++ keeps the result in the global
//! `BnsCommonConfig::Config`; here the caller owns the value.
//!
//! | Option | Type | Default | Limits | Reload |
//! | --- | --- | --- | --- | --- |
//! | `p-type` | text, required | `live` | | no |
//! | `np-program-id` | number | 303 | 0 to 10000 | no |
//! | `np-game-code` | text | `bnsprog` | | no |
//! | `np-app-id` | GUID | `AFACDF37-7714-474A-BEAD-B289447B5A2B` | valid GUID | yes |
//! | `np-client-app-id` | GUID | `6E599F8E-415E-4A4C-9999-07E9BBFFD17A` | valid GUID | yes |

use bloodlib::daemon_config::{self, CfgDefault, CfgType, ReqOption, XmlCfgDef};
use bloodlib::string_util::Id128;

use crate::error::ConfigError;

/// PDB: `BnsCommonConfig::FILE_NAME`.
pub const BNS_COMMON_CONFIG_FILE: &str = "bns.common.config.xml";
/// PDB: `BnsCommonConfig::MODULE_NAME`.
pub const BNS_COMMON_CONFIG_MODULE: &str = "bns-common-config";
/// PDB: `BnsCommonConfig::VERSION`.
pub const BNS_COMMON_CONFIG_VERSION: u32 = 2;

const P_TYPE: &str = "p-type";
const NP_PROGRAM_ID: &str = "np-program-id";
const NP_GAME_CODE: &str = "np-game-code";
const NP_APP_ID: &str = "np-app-id";
const NP_CLIENT_APP_ID: &str = "np-client-app-id";

const NP_PROGRAM_ID_MIN: i64 = 0;
const NP_PROGRAM_ID_MAX: i64 = 10000;
const NP_PROGRAM_ID_DEFAULT: i32 = 303;
const NP_GAME_CODE_DEFAULT: &str = "bnsprog";
const NP_APP_ID_DEFAULT: &str = "AFACDF37-7714-474A-BEAD-B289447B5A2B";
const NP_CLIENT_APP_ID_DEFAULT: &str = "6E599F8E-415E-4A4C-9999-07E9BBFFD17A";

const NP_APP_ID_DESC: &str = "NP app-id";
const NP_CLIENT_APP_ID_DESC: &str = "NP client app-id";

/// PDB: `BnsCommonConfigLoad::_Def` (CacheGate 0x595f0).
// LIFT: the two GUID descriptions are short forms. The C++ text is `NP_APP_ID_DESC` and
// `NP_CLIENT_APP_ID_DESC` of `Server/Shared/BnsCommonConfigDefinition.cpp`.
const LOAD_DEF: &[XmlCfgDef] = &[
    XmlCfgDef::option(
        P_TYPE,
        CfgType::Str,
        ReqOption::Required,
        Some(CfgDefault::Text("live")),
        "product-type. live / remaster !!IF YOU HAVE ANY QUESTION ABOUT THIS CONFIG, PLEASE ASK TO STEAKY!!",
    ),
    XmlCfgDef::option(
        NP_PROGRAM_ID,
        CfgType::Int,
        ReqOption::Optional,
        Some(CfgDefault::Int(NP_PROGRAM_ID_DEFAULT)),
        "NP program-id. 302:live(QA), 303:program, 304:internal, 305:branch (0 ~ 10000)",
    ),
    XmlCfgDef::option(
        NP_GAME_CODE,
        CfgType::Str,
        ReqOption::Optional,
        Some(CfgDefault::Text(NP_GAME_CODE_DEFAULT)),
        "NP game-code. bns:live(QA), bnsprog:program, bnsintr:internal, bnsbr:branch",
    ),
    XmlCfgDef::option(
        NP_APP_ID,
        CfgType::Str,
        ReqOption::Optional,
        Some(CfgDefault::Text(NP_APP_ID_DEFAULT)),
        NP_APP_ID_DESC,
    ),
    XmlCfgDef::option(
        NP_CLIENT_APP_ID,
        CfgType::Str,
        ReqOption::Optional,
        Some(CfgDefault::Text(NP_CLIENT_APP_ID_DEFAULT)),
        NP_CLIENT_APP_ID_DESC,
    ),
];

/// PDB: `BnsCommonConfigReload::_Def` (CacheGate 0x59460).
const RELOAD_DEF: &[XmlCfgDef] = &[
    XmlCfgDef::option(
        NP_APP_ID,
        CfgType::Str,
        ReqOption::Optional,
        Some(CfgDefault::Text(NP_APP_ID_DEFAULT)),
        NP_APP_ID_DESC,
    ),
    XmlCfgDef::option(
        NP_CLIENT_APP_ID,
        CfgType::Str,
        ReqOption::Optional,
        Some(CfgDefault::Text(NP_CLIENT_APP_ID_DEFAULT)),
        NP_CLIENT_APP_ID_DESC,
    ),
];

// LIFT: helper. Reads a text option of a loaded table.
fn text_of(config: &daemon_config::Config<'_>, name: &str) -> String {
    config.text(name).unwrap_or_default().to_owned()
}

/// The values that the first load reads. PDB: `BnsCommonConfigLoad`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BnsCommonConfigLoad {
    /// `p-type`: `live` or `remaster`.
    pub p_type: String,
    /// `np-program-id`.
    pub np_program_id: i64,
    /// `np-game-code`.
    pub np_game_code: String,
    /// `np-app-id` as text.
    pub np_app_id_str: String,
    /// `np-client-app-id` as text.
    pub np_client_app_id_str: String,
}

impl BnsCommonConfigLoad {
    /// Reads all options. An option that this module does not know is ignored.
    ///
    /// PDB: `BnsCommonConfigLoad::Load` (CacheGate 0x12a0).
    // ❓ `p-type` has the required flag and also a default (`live`). The
    // `bloodlib` reader refuses a file with no `p-type`.
    pub fn load(text: &str) -> Result<Self, ConfigError> {
        let o = daemon_config::load(LOAD_DEF, text, BNS_COMMON_CONFIG_MODULE)?;
        Ok(Self {
            p_type: text_of(&o, P_TYPE),
            np_program_id: i64::from(o.int(NP_PROGRAM_ID).unwrap_or(NP_PROGRAM_ID_DEFAULT)),
            np_game_code: text_of(&o, NP_GAME_CODE),
            np_app_id_str: text_of(&o, NP_APP_ID),
            np_client_app_id_str: text_of(&o, NP_CLIENT_APP_ID),
        })
    }
}

/// The values that a reload reads. PDB: `BnsCommonConfigReload`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BnsCommonConfigReload {
    /// `np-app-id` as text.
    pub np_app_id_str: String,
    /// `np-client-app-id` as text.
    pub np_client_app_id_str: String,
}

impl BnsCommonConfigReload {
    /// Reads the two options that a reload can change.
    ///
    /// PDB: `BnsCommonConfigReload::Load` (CacheGate 0x1340).
    pub fn load(text: &str) -> Result<Self, ConfigError> {
        let o = daemon_config::load(RELOAD_DEF, text, BNS_COMMON_CONFIG_MODULE)?;
        Ok(Self {
            np_app_id_str: text_of(&o, NP_APP_ID),
            np_client_app_id_str: text_of(&o, NP_CLIENT_APP_ID),
        })
    }
}

/// The config in the form that the daemons use. PDB: `BnsCommonConfig`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BnsCommonConfig {
    /// `p-type`.
    pub p_type: String,
    /// `np-program-id`. The NP channel setup refuses 0.
    pub np_program_id: u32,
    /// `np-game-code`.
    pub np_game_code: String,
    /// `np-app-id` as an id.
    pub np_app_id: Id128,
    /// `np-app-id` as text.
    pub np_app_id_str: String,
    /// `np-client-app-id` as an id.
    pub np_client_app_id: Id128,
    /// `np-client-app-id` as text.
    pub np_client_app_id_str: String,
}

fn check_guid(name: &'static str, value: &str) -> Result<Id128, ConfigError> {
    Id128::from_guid_string(value).ok_or_else(|| {
        tracing::error!(
            name,
            value,
            "[BnsCommonConfig::CheckMinMaxBoundary], guid value invalid"
        );
        ConfigError::Guid { name }
    })
}

impl BnsCommonConfig {
    /// Checks the limits of a loaded file.
    ///
    /// PDB: `BnsCommonConfig::CheckMinMaxBoundary` (CacheGate 0x1a40), load form.
    /// Returns the checked program id and the two ids.
    pub fn check_min_max_boundary(load: &BnsCommonConfigLoad) -> Result<(u32, Id128, Id128), ConfigError> {
        // PDB: the C++ loop tests each option and logs each bad one before it fails.
        let value = load.np_program_id;
        let program_id = u32::try_from(value)
            .ok()
            .filter(|_| (NP_PROGRAM_ID_MIN..=NP_PROGRAM_ID_MAX).contains(&value))
            .ok_or_else(|| {
                tracing::error!(
                    name = NP_PROGRAM_ID,
                    value,
                    min = NP_PROGRAM_ID_MIN,
                    max = NP_PROGRAM_ID_MAX,
                    "[BnsCommonConfig::CheckMinMaxBoundary], value outranged"
                );
                ConfigError::OutOfRange {
                    name: NP_PROGRAM_ID,
                    value,
                    min: NP_PROGRAM_ID_MIN,
                    max: NP_PROGRAM_ID_MAX,
                }
            });
        let ids = Self::check_min_max_boundary_reload(&load.np_app_id_str, &load.np_client_app_id_str);
        let program_id = program_id?;
        let (app, client) = ids?;
        Ok((program_id, app, client))
    }

    /// PDB: `BnsCommonConfig::CheckMinMaxBoundary` (CacheGate 0x1a40), reload form.
    pub fn check_min_max_boundary_reload(
        np_app_id_str: &str,
        np_client_app_id_str: &str,
    ) -> Result<(Id128, Id128), ConfigError> {
        let app = check_guid(NP_APP_ID, np_app_id_str);
        let client = check_guid(NP_CLIENT_APP_ID, np_client_app_id_str);
        Ok((app?, client?))
    }

    /// True when a reload changes nothing.
    /// PDB: `BnsCommonConfig::CompareMatch` (CacheGate 0x1fc0).
    #[must_use]
    pub fn compare_match(&self, reload: &BnsCommonConfigReload) -> bool {
        self.np_app_id_str == reload.np_app_id_str && self.np_client_app_id_str == reload.np_client_app_id_str
    }

    /// Writes the config to the log.
    /// PDB: `BnsCommonConfig::Dump` (CacheGate 0x1880).
    pub fn dump(&self) {
        tracing::info!(
            module = BNS_COMMON_CONFIG_MODULE,
            file = BNS_COMMON_CONFIG_FILE,
            version = BNS_COMMON_CONFIG_VERSION,
            "[bns-common-config]"
        );
        tracing::info!(name = P_TYPE, value = %self.p_type, "[bns-common-config]");
        tracing::info!(
            name = NP_PROGRAM_ID,
            value = self.np_program_id,
            "[bns-common-config]"
        );
        tracing::info!(name = NP_GAME_CODE, value = %self.np_game_code, "[bns-common-config]");
        tracing::info!(name = NP_APP_ID, value = %self.np_app_id_str, "[bns-common-config]");
        tracing::info!(name = NP_CLIENT_APP_ID, value = %self.np_client_app_id_str, "[bns-common-config]");
    }
}

/// Reads the config for the first time.
///
/// PDB: `BnsCommonConfig::LoadBnsCommonConfig` (CacheGate 0x13e0). The steps are `Load`,
/// `CheckMinMaxBoundary` and `UpdateAllVariable`.
/// PDB: `BnsCommonConfig::UpdateAllVariable` (CacheGate 0x1c10): the struct literal at the end.
/// It copies each option and makes the id of each GUID option.
// BUG(fixed): 0x13e0: a second call leaks the old `Config` object. Fix: the
// caller owns the value and Rust drops the old one. Client sees: same.
// BUG(fixed): 0x1c10, 0x1e30: `wcscpy_s(text, 260, value)` stops the process
// for a text option of 260 or more characters. Fix: Rust keeps the full text.
// Client sees: same.
pub fn load_bns_common_config(text: &str) -> Result<BnsCommonConfig, ConfigError> {
    let load = BnsCommonConfigLoad::load(text)?;
    let (np_program_id, np_app_id, np_client_app_id) = BnsCommonConfig::check_min_max_boundary(&load)?;
    Ok(BnsCommonConfig {
        p_type: load.p_type,
        np_program_id,
        np_game_code: load.np_game_code,
        np_app_id,
        np_app_id_str: load.np_app_id_str,
        np_client_app_id,
        np_client_app_id_str: load.np_client_app_id_str,
    })
}

/// Reads the config again. Returns `Ok(true)` when a value changed.
///
/// PDB: `BnsCommonConfig::ReloadBnsCommonConfig` (CacheGate 0x1600).
/// PDB: `BnsCommonConfig::Copy` (CacheGate 0x1d50), `BnsCommonConfig::UpdateReloadedVariable` (CacheGate 0x1e30).
/// The C++ copies the old config into a new object and then writes the two
/// GUID options. The Rust code writes the two options in place: the caller
/// owns the value, so no reader keeps the old object.
///
/// | State | Result |
/// | --- | --- |
/// | `config` is `None` | Full load. `Ok(true)` when the load is good. |
/// | The two GUID options are the same | `Ok(false)`. |
/// | A GUID is not valid | `Err`. `config` keeps the old values. |
/// | A GUID changed | `Copy` (0x1d50) + `UpdateReloadedVariable` (0x1e30). `Ok(true)`. |
///
/// The other options change only at a restart.
// BUG(fixed): 0x1600: the reload object leaks on each path. Fix: Rust drops
// it. Client sees: same.
pub fn reload_bns_common_config(
    config: &mut Option<BnsCommonConfig>,
    text: &str,
) -> Result<bool, ConfigError> {
    let Some(current) = config.as_mut() else {
        *config = Some(load_bns_common_config(text)?);
        return Ok(true);
    };
    let reload = BnsCommonConfigReload::load(text)?;
    if current.compare_match(&reload) {
        return Ok(false);
    }
    let (app, client) =
        BnsCommonConfig::check_min_max_boundary_reload(&reload.np_app_id_str, &reload.np_client_app_id_str)?;
    current.np_app_id = app;
    current.np_app_id_str = reload.np_app_id_str;
    current.np_client_app_id = client;
    current.np_client_app_id_str = reload.np_client_app_id_str;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "<?xml version='1.0' encoding='utf-8'?>\n<config module='bns-common-config'>\n\
        \t<!-- [REQ] live / remaster -->\n\t<option name='p-type' value='live'/>\n\
        \t<option name='ranking-service-mode' value='8'/>\n\t<option name='np-program-id' value='302'/>\n\
        \t<option name='np-game-code' value='bns'/>\n\
        \t<option name='np-app-id' value='D5099619-B2F2-26EB-8DDA-DD084E83DB1B'/>\n\
        \t<option name='np-client-app-id' value='B0D42105-0CB6-BC9F-3CB2-BE28A0662340'/>\n</config>\n";

    fn with(options: &str) -> String {
        format!("<config module='bns-common-config'>{options}</config>")
    }

    #[test]
    fn load_bns_common_config_sample() {
        let cfg = load_bns_common_config(SAMPLE).unwrap();
        assert_eq!(cfg.p_type, "live");
        assert_eq!(cfg.np_program_id, 302);
        assert_eq!(cfg.np_game_code, "bns");
        assert_eq!(cfg.np_app_id.to_string(), "D5099619-B2F2-26EB-8DDA-DD084E83DB1B");
        assert_eq!(cfg.np_client_app_id.to_string(), cfg.np_client_app_id_str);
        cfg.dump();
    }

    #[test]
    fn load_bns_common_config_defaults() {
        let cfg = load_bns_common_config(&with("<option name='p-type' value='remaster'/>")).unwrap();
        assert_eq!(cfg.np_program_id, 303);
        assert_eq!(cfg.np_game_code, "bnsprog");
        assert_eq!(cfg.np_app_id_str, "AFACDF37-7714-474A-BEAD-B289447B5A2B");
        assert_eq!(cfg.np_client_app_id_str, "6E599F8E-415E-4A4C-9999-07E9BBFFD17A");
    }

    #[test]
    fn load_bns_common_config_required_absent() {
        assert_eq!(
            load_bns_common_config(&with("")),
            Err(ConfigError::BloodLib(bloodlib::BloodLibError::ConfigMissing {
                name: "p-type"
            }))
        );
    }

    #[test]
    fn check_min_max_boundary_value_outranged() {
        for bad in ["10001", "-1"] {
            let text = with(&format!(
                "<option name='p-type' value='live'/><option name='np-program-id' value='{bad}'/>"
            ));
            assert!(matches!(
                load_bns_common_config(&text),
                Err(ConfigError::OutOfRange {
                    name: "np-program-id",
                    ..
                })
            ));
        }
        for good in ["0", "10000"] {
            let text = with(&format!(
                "<option name='p-type' value='live'/><option name='np-program-id' value='{good}'/>"
            ));
            assert!(load_bns_common_config(&text).is_ok());
        }
    }

    #[test]
    fn check_min_max_boundary_tests_all_options() {
        // Program id and GUID both bad: the program id error comes back (first option).
        let text = with(
            "<option name='p-type' value='live'/><option name='np-program-id' value='10001'/>\
             <option name='np-client-app-id' value='bad'/>",
        );
        assert!(matches!(
            load_bns_common_config(&text),
            Err(ConfigError::OutOfRange { .. })
        ));
        let text = with("<option name='p-type' value='live'/><option name='np-client-app-id' value='bad'/>");
        assert_eq!(
            load_bns_common_config(&text),
            Err(ConfigError::Guid {
                name: "np-client-app-id"
            })
        );
    }

    #[test]
    fn check_min_max_boundary_guid_invalid() {
        let text = with("<option name='p-type' value='live'/><option name='np-app-id' value='1234'/>");
        assert_eq!(
            load_bns_common_config(&text),
            Err(ConfigError::Guid { name: "np-app-id" })
        );
    }

    #[test]
    fn reload_bns_common_config_first_call_loads() {
        let mut cfg = None;
        assert_eq!(reload_bns_common_config(&mut cfg, SAMPLE), Ok(true));
        assert!(cfg.is_some());
        let mut none = None;
        assert!(reload_bns_common_config(&mut none, "").is_err());
        assert!(none.is_none());
    }

    #[test]
    fn reload_bns_common_config_no_change() {
        let mut cfg = Some(load_bns_common_config(SAMPLE).unwrap());
        assert_eq!(reload_bns_common_config(&mut cfg, SAMPLE), Ok(false));
    }

    #[test]
    fn reload_bns_common_config_changes_only_the_guid_options() {
        let mut cfg = Some(load_bns_common_config(SAMPLE).unwrap());
        let text = with(
            "<option name='p-type' value='remaster'/><option name='np-program-id' value='1'/>\
             <option name='np-app-id' value='498FA190-012B-450D-B5A4-BF43302BA4F4'/>\
             <option name='np-client-app-id' value='B0D42105-0CB6-BC9F-3CB2-BE28A0662340'/>",
        );
        assert_eq!(reload_bns_common_config(&mut cfg, &text), Ok(true));
        let cfg = cfg.unwrap();
        assert_eq!(cfg.p_type, "live");
        assert_eq!(cfg.np_program_id, 302);
        assert_eq!(cfg.np_app_id_str, "498FA190-012B-450D-B5A4-BF43302BA4F4");
        assert_eq!(
            cfg.np_app_id,
            Id128::from_guid_string("498FA190-012B-450D-B5A4-BF43302BA4F4").unwrap()
        );
    }

    #[test]
    fn reload_bns_common_config_invalid_guid_keeps_old() {
        let old = load_bns_common_config(SAMPLE).unwrap();
        let mut cfg = Some(old.clone());
        let text = with("<option name='p-type' value='live'/><option name='np-app-id' value='bad'/>");
        assert_eq!(
            reload_bns_common_config(&mut cfg, &text),
            Err(ConfigError::Guid { name: "np-app-id" })
        );
        assert_eq!(cfg, Some(old));
    }
}
