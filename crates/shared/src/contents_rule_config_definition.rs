//! `ContentsRuleConfigDefinition.cpp`: the contents rule config of LobbyGate and LobbyDaemon.
//!
//! The two exes have a class with the same name and different rows. The
//! code is the same, so one Rust type takes the table of the exe
//! ([`LOBBY_GATE`] or [`LOBBY_DAEMON`]).
//!
//! | Exe | File | Module | Rows |
//! | --- | --- | --- | --- |
//! | LobbyGate | `ContentsRule.lobbygate.config.xml` | `lobbygate-contents-rule-config` | 13 |
//! | LobbyDaemon | `ContentsRule.lobbyd.config.xml` | `lobbyd-contents-rule-config` | 7 |
//!
//! Each option of the two files is required (`CFG_REQUIRED`). The host reads
//! the file. The functions here take the text. The C++ keeps the result in
//! the global `ContentsRuleConfig::Config`; here the caller owns the value.
//!
//! The LobbyGate list packet (`MakeListPacket`) is in `core-lobbygate`.

use bloodlib::daemon_config::{self, CfgDefault, CfgType, ReqOption, XmlCfgDef};

use crate::error::ConfigError;

/// The client and server versions that `Dump` writes (the list packet sends the client version).
pub const CONTENTS_RULE_CLIENT_VERSION: (u32, u32) = (65, 0);
/// The server version that `Dump` writes.
pub const CONTENTS_RULE_SERVER_VERSION: (u32, u32) = (72, 0);

/// The type and the limits of one row. PDB: `XmlCfgDef::CFG_INT` and `XmlCfgDef::CFG_BOOL`.
// LIFT: the C++ functions have more cases (CFG_INT64, CFG_FLOAT, CFG_STR). No row of the two
// tables uses them, so the Rust type has only the two that the tables use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentsRuleKind {
    /// `CFG_INT` with `minValue` and `maxValue`.
    Int {
        /// PDB: `minValue`.
        min: i32,
        /// PDB: `maxValue`.
        max: i32,
    },
    /// `CFG_BOOL`. No limits.
    Bool,
}

/// One row of the table. PDB: `ContentsRuleXmlCfgDefLocal` (`name`, `type`, `minValue`,
/// `maxValue`, `reload`). The default value is in the load table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContentsRuleDef {
    /// PDB: `name`.
    pub name: &'static str,
    /// PDB: `type`, `minValue`, `maxValue`.
    pub kind: ContentsRuleKind,
    /// PDB: `reload`. True for the rows that a reload can change (LobbyDaemon only).
    pub reload: bool,
}

/// The tables of one exe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContentsRuleSpec {
    /// PDB: `CONTENTS_RULE_CONFIG_FILENAME`.
    pub file_name: &'static str,
    /// PDB: `CONTENTS_RULE_CONFIG_MODULENAME`.
    pub module_name: &'static str,
    /// PDB: `ContentsRuleConfigLoad::_Def`: the names, the defaults and the texts.
    pub load_def: &'static [XmlCfgDef],
    /// PDB: `ContentsRuleConfig::_Def`: the limits. Same names in the same sequence.
    pub def: &'static [ContentsRuleDef],
}

const fn int(name: &'static str, min: i32, max: i32, reload: bool) -> ContentsRuleDef {
    ContentsRuleDef {
        name,
        kind: ContentsRuleKind::Int { min, max },
        reload,
    }
}

const fn boolean(name: &'static str, reload: bool) -> ContentsRuleDef {
    ContentsRuleDef {
        name,
        kind: ContentsRuleKind::Bool,
        reload,
    }
}

const fn load_int(name: &'static str, default: i32, desc: &'static str) -> XmlCfgDef {
    XmlCfgDef::option(
        name,
        CfgType::Int,
        ReqOption::Required,
        Some(CfgDefault::Int(default)),
        desc,
    )
}

const fn load_bool(name: &'static str, default: bool, desc: &'static str) -> XmlCfgDef {
    XmlCfgDef::option(
        name,
        CfgType::Bool,
        ReqOption::Required,
        Some(CfgDefault::Bool(default)),
        desc,
    )
}

const DUMMY_DATA: &str = "dummy-data";
const USE_TIME_BASED_PLAY_SCHEDULE: &str = "use-time-based-play-schedule";
const ENABLE_PLAY_WARRIOR: &str = "enable-play-warrior";
const ENABLE_FISH_SYSTEM: &str = "enable-fish-system";
const ENABLE_ACCOUNT_CONTENTS: &str = "enable-account-contents";
const ACCOUNT_CONTENTS_REQUIRED_PC_LEVEL: &str = "account-contents-required-pc-level";
const ACCOUNT_CONTENTS_REQUIRED_PC_MASTERY_LEVEL: &str = "account-contents-required-pc-mastery-level";
const ACCOUNT_CONTENTS_REQUIRED_ACCOUNT_TOP_PC_LEVEL: &str = "account-contents-required-account-top-pc-level";
const ACCOUNT_CONTENTS_REQUIRED_ACCOUNT_TOP_PC_MASTERY_LEVEL: &str =
    "account-contents-required-account-top-pc-mastery-level";
const ACCOUNT_EXP_QUOTA_PER_DAY: &str = "account-exp-quota-per-day";
const ACCOUNT_EXP_QUOTA_RESET_TIME: &str = "account-exp-quota-reset-time";
const ACCOUNT_LEVEL_MAX: &str = "account-level-max";
const ENABLE_GUILD_JOIN_RENEWAL: &str = "enable-guild-join-renewal";
const USE_BOT_PRIORITY_QUEUE: &str = "use-bot-priority-queue";
const MIN_BOT_SCORE_TO_APPLY_BOT_PRIORITY_QUEUE: &str = "min-bot-score-to-apply-bot-priority-queue";

// LIFT: the descriptions are short English forms. The C++ text (part Korean) is in
// `Server/LobbyGate/ContentsRuleConfigDefinition.cpp` and `Server/LobbyDaemon/...`.
/// PDB: `ContentsRuleConfigLoad::_Def` (LobbyGate 0x140092850).
const LOBBY_GATE_LOAD_DEF: [XmlCfgDef; 13] = [
    load_int(DUMMY_DATA, 123, "dummy data (0 ~ 1234)"),
    load_bool(
        USE_TIME_BASED_PLAY_SCHEDULE,
        false,
        "[TimeBased] use the time based play schedule",
    ),
    load_bool(
        ENABLE_PLAY_WARRIOR,
        true,
        "[Character] the warrior class can play",
    ),
    load_bool(
        ENABLE_FISH_SYSTEM,
        false,
        "[REQ] [fishing] use fishing (default = n)",
    ),
    load_bool(
        ENABLE_ACCOUNT_CONTENTS,
        false,
        "[REQ] [account] use account contents (default = n)",
    ),
    load_int(
        ACCOUNT_CONTENTS_REQUIRED_PC_LEVEL,
        0,
        "[REQ] [account] minimum pc level (0 ~ 1000)",
    ),
    load_int(
        ACCOUNT_CONTENTS_REQUIRED_PC_MASTERY_LEVEL,
        0,
        "[REQ] [account] minimum pc mastery level (0 ~ 1000)",
    ),
    load_int(
        ACCOUNT_CONTENTS_REQUIRED_ACCOUNT_TOP_PC_LEVEL,
        0,
        "[REQ] [account] top pc level (0 ~ 1000)",
    ),
    load_int(
        ACCOUNT_CONTENTS_REQUIRED_ACCOUNT_TOP_PC_MASTERY_LEVEL,
        0,
        "[REQ] [account] top pc mastery level (0 ~ 1000)",
    ),
    load_int(
        ACCOUNT_EXP_QUOTA_PER_DAY,
        0,
        "[REQ] [account] exp quota per day (0 ~ 2147483647)",
    ),
    load_int(
        ACCOUNT_EXP_QUOTA_RESET_TIME,
        6,
        "[REQ] [account] exp quota reset hour (0 ~ 23)",
    ),
    load_int(
        ACCOUNT_LEVEL_MAX,
        50,
        "[REQ] [account] account level max (0 ~ 1000)",
    ),
    load_bool(
        ENABLE_GUILD_JOIN_RENEWAL,
        false,
        "[REQ] [guild] use the guild join renewal (default=n)",
    ),
];

/// PDB: `ContentsRuleConfig::_Def` (LobbyGate 0x140092a60).
const LOBBY_GATE_DEF: [ContentsRuleDef; 13] = [
    int(DUMMY_DATA, 0, 1234, false),
    boolean(USE_TIME_BASED_PLAY_SCHEDULE, false),
    boolean(ENABLE_PLAY_WARRIOR, false),
    boolean(ENABLE_FISH_SYSTEM, false),
    boolean(ENABLE_ACCOUNT_CONTENTS, false),
    int(ACCOUNT_CONTENTS_REQUIRED_PC_LEVEL, 0, 1000, false),
    int(ACCOUNT_CONTENTS_REQUIRED_PC_MASTERY_LEVEL, 0, 1000, false),
    int(ACCOUNT_CONTENTS_REQUIRED_ACCOUNT_TOP_PC_LEVEL, 0, 1000, false),
    int(
        ACCOUNT_CONTENTS_REQUIRED_ACCOUNT_TOP_PC_MASTERY_LEVEL,
        0,
        1000,
        false,
    ),
    int(ACCOUNT_EXP_QUOTA_PER_DAY, 0, i32::MAX, false),
    int(ACCOUNT_EXP_QUOTA_RESET_TIME, 0, 23, false),
    int(ACCOUNT_LEVEL_MAX, 0, 1000, false),
    boolean(ENABLE_GUILD_JOIN_RENEWAL, false),
];

/// PDB: `ContentsRuleConfigLoad::_Def` (LobbyDaemon rva 0x205ab0).
const LOBBY_DAEMON_LOAD_DEF: [XmlCfgDef; 7] = [
    load_int(DUMMY_DATA, 123, "dummy data (0 ~ 1234)"),
    load_bool(
        USE_BOT_PRIORITY_QUEUE,
        false,
        "[LobbyDaemon] enable bot priority queue",
    ),
    load_int(
        MIN_BOT_SCORE_TO_APPLY_BOT_PRIORITY_QUEUE,
        i32::MAX,
        "[LobbyDaemon] apply bot priority queue if botscore is greather than or equal to this value (ignored if \
         use-bot-priority-queue is set no) (1 ~ 2147483647)",
    ),
    load_bool(
        USE_TIME_BASED_PLAY_SCHEDULE,
        false,
        "[TimeBased] use the time based play schedule",
    ),
    load_bool(
        ENABLE_PLAY_WARRIOR,
        true,
        "[Character] the warrior class can play",
    ),
    load_bool(
        ENABLE_ACCOUNT_CONTENTS,
        false,
        "[REQ] [account] use account contents (default = n)",
    ),
    load_bool(
        ENABLE_GUILD_JOIN_RENEWAL,
        false,
        "[REQ] [guild] use the guild join renewal (default=n)",
    ),
];

/// PDB: `ContentsRuleConfig::_Def` (LobbyDaemon rva 0x205c40).
const LOBBY_DAEMON_DEF: [ContentsRuleDef; 7] = [
    int(DUMMY_DATA, 0, 1234, false),
    boolean(USE_BOT_PRIORITY_QUEUE, true),
    int(MIN_BOT_SCORE_TO_APPLY_BOT_PRIORITY_QUEUE, 1, i32::MAX, true),
    boolean(USE_TIME_BASED_PLAY_SCHEDULE, false),
    boolean(ENABLE_PLAY_WARRIOR, false),
    boolean(ENABLE_ACCOUNT_CONTENTS, false),
    boolean(ENABLE_GUILD_JOIN_RENEWAL, false),
];

/// The LobbyGate tables.
pub const LOBBY_GATE: ContentsRuleSpec = ContentsRuleSpec {
    file_name: "ContentsRule.lobbygate.config.xml",
    module_name: "lobbygate-contents-rule-config",
    load_def: &LOBBY_GATE_LOAD_DEF,
    def: &LOBBY_GATE_DEF,
};

/// The LobbyDaemon tables.
pub const LOBBY_DAEMON: ContentsRuleSpec = ContentsRuleSpec {
    file_name: "ContentsRule.lobbyd.config.xml",
    module_name: "lobbyd-contents-rule-config",
    load_def: &LOBBY_DAEMON_LOAD_DEF,
    def: &LOBBY_DAEMON_DEF,
};

impl ContentsRuleSpec {
    /// Gives a file text with each row at its C++ default (`load_def`). Each row is required, so a file needs
    /// each row.
    ///
    /// LIFT: no PDB name. Tests and the load simulator use it.
    #[must_use]
    pub fn default_text(&self) -> String {
        let mut text = format!("<config module='{}'>", self.module_name);
        for def in self.load_def {
            let value = match def.default_value {
                Some(CfgDefault::Int(v)) => v.to_string(),
                Some(CfgDefault::Bool(true)) => "yes".to_owned(),
                _ => "no".to_owned(),
            };
            text.push_str(&format!(
                "<option name='{}' value='{value}'/>",
                def.name.unwrap_or_default()
            ));
        }
        text.push_str("</config>");
        text
    }
}

/// The value of one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentsRuleValue {
    /// A `CFG_INT` row.
    Int(i32),
    /// A `CFG_BOOL` row.
    Bool(bool),
}

/// The config in the form that the daemon uses. PDB: `ContentsRuleConfig`. The values are in
/// the sequence of `ContentsRuleConfig::_Def`.
#[derive(Clone, Debug, PartialEq)]
pub struct ContentsRuleConfig {
    spec: ContentsRuleSpec,
    values: Vec<ContentsRuleValue>,
}

impl ContentsRuleConfig {
    /// Reads the config for the first time.
    ///
    /// PDB: `ContentsRuleConfig::LoadContentsRuleConfig` (LobbyGate 0x82c0, LobbyDaemon 0x297d0).
    /// The steps are `ContentsRuleConfigLoad::Load` (LobbyGate 0x8220, LobbyDaemon 0x29690),
    /// `CheckMinMaxBoundary` and `UpdateAllVariable`. The LobbyGate form then makes the list packet
    /// (`core-lobbygate`).
    ///
    /// | Step fails | C++ log text |
    /// | --- | --- |
    /// | Load | `config file load failed` |
    /// | CheckMinMaxBoundary | `boundary check failed` |
    ///
    /// PARITY: the C++ gives false at once if `Config` is set (a second
    /// call). Here the caller owns the value and keeps the old one if it
    /// does not call again.
    pub fn load_contents_rule_config(spec: ContentsRuleSpec, text: &str) -> Result<Self, ConfigError> {
        let loaded = daemon_config::load(spec.load_def, text, spec.module_name).inspect_err(|_| {
            tracing::error!("[ContentsRuleConfig::LoadContentsRuleConfig], config file load failed");
        })?;
        Self::check_min_max_boundary(spec, &loaded).inspect_err(|_| {
            tracing::error!("[ContentsRuleConfig::LoadContentsRuleConfig], boundary check failed");
        })?;
        Ok(Self::update_all_variable(spec, &loaded))
    }

    /// Checks the limits of each `CFG_INT` row.
    ///
    /// PDB: `ContentsRuleConfig::CheckMinMaxBoundary` (LobbyGate 0x8ef0, LobbyDaemon 0x29e30).
    /// The loop logs each bad row and then fails. The error is the first bad row.
    pub fn check_min_max_boundary(
        spec: ContentsRuleSpec,
        loaded: &daemon_config::Config<'_>,
    ) -> Result<(), ConfigError> {
        let mut first = None;
        for def in spec.def {
            let ContentsRuleKind::Int { min, max } = def.kind else {
                continue;
            };
            let value = loaded.int(def.name).unwrap_or_default();
            if value < min || value > max {
                tracing::error!(
                    name = def.name,
                    value,
                    min,
                    max,
                    "[ContentsRuleConfig::CheckMinMaxBoundary], value outranged"
                );
                first.get_or_insert(ConfigError::OutOfRange {
                    name: def.name,
                    value: i64::from(value),
                    min: i64::from(min),
                    max: i64::from(max),
                });
            }
        }
        first.map_or(Ok(()), Err)
    }

    /// Copies each row of the loaded file into the config.
    ///
    /// PDB: `ContentsRuleConfig::UpdateAllVariable` (LobbyGate 0x9060, LobbyDaemon 0x29fa0).
    // LIFT: the CFG_STR case (ConvPacketElement 0x8ce0, wcscpy_s) has no row in the two tables.
    pub fn update_all_variable(spec: ContentsRuleSpec, loaded: &daemon_config::Config<'_>) -> Self {
        let values = spec
            .def
            .iter()
            .map(|def| match def.kind {
                ContentsRuleKind::Int { .. } => {
                    ContentsRuleValue::Int(loaded.int(def.name).unwrap_or_default())
                }
                ContentsRuleKind::Bool => ContentsRuleValue::Bool(loaded.bool(def.name).unwrap_or_default()),
            })
            .collect();
        Self { spec, values }
    }

    /// The tables of the exe.
    pub fn spec(&self) -> ContentsRuleSpec {
        self.spec
    }

    /// The values in the sequence of `ContentsRuleConfig::_Def`.
    pub fn values(&self) -> &[ContentsRuleValue] {
        &self.values
    }

    fn value(&self, name: &str) -> Option<ContentsRuleValue> {
        self.spec
            .def
            .iter()
            .zip(&self.values)
            .find_map(|(def, value)| (def.name == name).then_some(*value))
    }

    /// The value of a `CFG_INT` row. PDB: the inline getters (`GetDummyData`, ...).
    pub fn int(&self, name: &str) -> Option<i32> {
        match self.value(name)? {
            ContentsRuleValue::Int(v) => Some(v),
            ContentsRuleValue::Bool(_) => None,
        }
    }

    /// The value of a `CFG_BOOL` row. PDB: the inline getters (`GetEnablePlayWarrior`, ...).
    pub fn bool(&self, name: &str) -> Option<bool> {
        match self.value(name)? {
            ContentsRuleValue::Bool(v) => Some(v),
            ContentsRuleValue::Int(_) => None,
        }
    }

    /// Writes the config to the log and gives the lines.
    ///
    /// PDB: `ContentsRuleConfig::Dump` (LobbyGate 0x8600, LobbyDaemon 0x29c30).
    /// `reload_count` is `ContentsRuleConfig::ConfigReloadCount`.
    pub fn dump(&self, reload_count: i32) -> Vec<String> {
        let module = self.spec.module_name;
        let (cmaj, cmin) = CONTENTS_RULE_CLIENT_VERSION;
        let (smaj, smin) = CONTENTS_RULE_SERVER_VERSION;
        let mut lines = vec![
            format!("[{module}], client-version : {cmaj}-{cmin}, server-version : {smaj}-{smin}"),
            format!("[{module}], reload-count : {reload_count}"),
        ];
        for (def, value) in self.spec.def.iter().zip(&self.values) {
            let text = match value {
                ContentsRuleValue::Int(v) => v.to_string(),
                ContentsRuleValue::Bool(true) => "yes".to_owned(),
                ContentsRuleValue::Bool(false) => "no".to_owned(),
            };
            lines.push(format!("[{module}], {} : {text}", def.name));
        }
        for line in &lines {
            tracing::info!("{line}");
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(spec: ContentsRuleSpec, options: &[(&str, &str)]) -> String {
        let mut text = format!("<config module='{}'>", spec.module_name);
        for def in spec.def {
            let value = options
                .iter()
                .find(|(n, _)| *n == def.name)
                .map(|(_, v)| *v)
                .unwrap_or(match def.kind {
                    ContentsRuleKind::Int { min, .. } => {
                        if min == 1 {
                            "1"
                        } else {
                            "0"
                        }
                    }
                    ContentsRuleKind::Bool => "no",
                });
            text.push_str(&format!("<option name='{}' value='{value}'/>", def.name));
        }
        text.push_str("</config>");
        text
    }

    #[test]
    fn tables_have_the_same_names() {
        for spec in [LOBBY_GATE, LOBBY_DAEMON] {
            assert_eq!(spec.def.len(), spec.load_def.len());
            for (def, load) in spec.def.iter().zip(spec.load_def) {
                assert_eq!(Some(def.name), load.name);
                assert_eq!(load.req_option, ReqOption::Required);
            }
        }
    }

    #[test]
    fn load_contents_rule_config_lobby_gate() {
        let text = file(
            LOBBY_GATE,
            &[
                (DUMMY_DATA, "1234"),
                (ENABLE_PLAY_WARRIOR, "yes"),
                (ACCOUNT_EXP_QUOTA_PER_DAY, "2147483647"),
                (ACCOUNT_EXP_QUOTA_RESET_TIME, "23"),
                (ACCOUNT_LEVEL_MAX, "50"),
            ],
        );
        let cfg = ContentsRuleConfig::load_contents_rule_config(LOBBY_GATE, &text).unwrap();
        assert_eq!(cfg.values().len(), 13);
        assert_eq!(cfg.int(DUMMY_DATA), Some(1234));
        assert_eq!(cfg.bool(ENABLE_PLAY_WARRIOR), Some(true));
        assert_eq!(cfg.bool(ENABLE_FISH_SYSTEM), Some(false));
        assert_eq!(cfg.int(ACCOUNT_EXP_QUOTA_PER_DAY), Some(i32::MAX));
        assert_eq!(cfg.int(ACCOUNT_LEVEL_MAX), Some(50));
        assert_eq!(cfg.int(ENABLE_PLAY_WARRIOR), None);
        assert_eq!(cfg.bool(DUMMY_DATA), None);
        assert_eq!(cfg.int("other"), None);
    }

    #[test]
    fn load_contents_rule_config_lobby_daemon() {
        let text = file(
            LOBBY_DAEMON,
            &[
                (USE_BOT_PRIORITY_QUEUE, "yes"),
                (MIN_BOT_SCORE_TO_APPLY_BOT_PRIORITY_QUEUE, "2147483647"),
            ],
        );
        let cfg = ContentsRuleConfig::load_contents_rule_config(LOBBY_DAEMON, &text).unwrap();
        assert_eq!(cfg.values().len(), 7);
        assert_eq!(cfg.bool(USE_BOT_PRIORITY_QUEUE), Some(true));
        assert_eq!(cfg.int(MIN_BOT_SCORE_TO_APPLY_BOT_PRIORITY_QUEUE), Some(i32::MAX));
        assert_eq!(cfg.spec(), LOBBY_DAEMON);
    }

    #[test]
    fn default_text_gives_the_cpp_defaults() {
        let cfg = ContentsRuleConfig::load_contents_rule_config(LOBBY_DAEMON, &LOBBY_DAEMON.default_text())
            .unwrap();
        assert_eq!(cfg.int(DUMMY_DATA), Some(123));
        assert_eq!(cfg.bool(ENABLE_PLAY_WARRIOR), Some(true));
        assert_eq!(cfg.int(MIN_BOT_SCORE_TO_APPLY_BOT_PRIORITY_QUEUE), Some(i32::MAX));
        let cfg =
            ContentsRuleConfig::load_contents_rule_config(LOBBY_GATE, &LOBBY_GATE.default_text()).unwrap();
        assert_eq!(cfg.int(ACCOUNT_EXP_QUOTA_RESET_TIME), Some(6));
        assert_eq!(cfg.int(ACCOUNT_LEVEL_MAX), Some(50));
    }

    #[test]
    fn load_contents_rule_config_required_absent() {
        // Each option is CFG_REQUIRED: the default does not apply.
        let text = format!("<config module='{}'></config>", LOBBY_GATE.module_name);
        assert_eq!(
            ContentsRuleConfig::load_contents_rule_config(LOBBY_GATE, &text),
            Err(ConfigError::BloodLib(bloodlib::BloodLibError::ConfigMissing {
                name: DUMMY_DATA
            }))
        );
    }

    #[test]
    fn load_contents_rule_config_wrong_module() {
        let text = file(LOBBY_DAEMON, &[]);
        assert!(matches!(
            ContentsRuleConfig::load_contents_rule_config(LOBBY_GATE, &text),
            Err(ConfigError::BloodLib(_))
        ));
    }

    #[test]
    fn check_min_max_boundary_limits() {
        for (spec, name, bad, good) in [
            (LOBBY_GATE, DUMMY_DATA, "1235", "0"),
            (LOBBY_GATE, DUMMY_DATA, "-1", "1234"),
            (LOBBY_GATE, ACCOUNT_EXP_QUOTA_RESET_TIME, "24", "23"),
            (LOBBY_GATE, ACCOUNT_LEVEL_MAX, "1001", "1000"),
            (LOBBY_GATE, ACCOUNT_EXP_QUOTA_PER_DAY, "-1", "0"),
            (LOBBY_GATE, ACCOUNT_CONTENTS_REQUIRED_PC_LEVEL, "1001", "1000"),
            (LOBBY_DAEMON, MIN_BOT_SCORE_TO_APPLY_BOT_PRIORITY_QUEUE, "0", "1"),
        ] {
            let text = file(spec, &[(name, bad)]);
            assert!(
                matches!(
                    ContentsRuleConfig::load_contents_rule_config(spec, &text),
                    Err(ConfigError::OutOfRange { name: n, .. }) if n == name
                ),
                "{name} {bad}"
            );
            let text = file(spec, &[(name, good)]);
            assert!(
                ContentsRuleConfig::load_contents_rule_config(spec, &text).is_ok(),
                "{name} {good}"
            );
        }
    }

    #[test]
    fn check_min_max_boundary_tests_each_row() {
        // Two bad rows: the error names the first one.
        let text = file(LOBBY_GATE, &[(ACCOUNT_LEVEL_MAX, "1001"), (DUMMY_DATA, "9999")]);
        assert_eq!(
            ContentsRuleConfig::load_contents_rule_config(LOBBY_GATE, &text),
            Err(ConfigError::OutOfRange {
                name: DUMMY_DATA,
                value: 9999,
                min: 0,
                max: 1234
            })
        );
    }

    #[test]
    fn dump_lines() {
        let text = file(LOBBY_DAEMON, &[(DUMMY_DATA, "7"), (ENABLE_PLAY_WARRIOR, "yes")]);
        let cfg = ContentsRuleConfig::load_contents_rule_config(LOBBY_DAEMON, &text).unwrap();
        let lines = cfg.dump(3);
        assert_eq!(
            lines[0],
            "[lobbyd-contents-rule-config], client-version : 65-0, server-version : 72-0"
        );
        assert_eq!(lines[1], "[lobbyd-contents-rule-config], reload-count : 3");
        assert_eq!(lines[2], "[lobbyd-contents-rule-config], dummy-data : 7");
        assert_eq!(
            lines[3],
            "[lobbyd-contents-rule-config], use-bot-priority-queue : no"
        );
        assert_eq!(
            lines[6],
            "[lobbyd-contents-rule-config], enable-play-warrior : yes"
        );
        assert_eq!(lines.len(), 9);
    }
}
