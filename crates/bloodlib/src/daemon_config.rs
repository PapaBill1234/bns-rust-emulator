//! The configuration of a daemon: a table of option definitions and the values from an XML file.
//!
//! C++ source: `Server/BloodLib/include/DaemonConfig.h`, `source/DaemonConfig.cpp` (CacheGate PDB).
//!
//! ```text
//! <?xml version='1.0' encoding='utf-8'?>
//! <config module='cacheGate'>
//!     <!-- [REQ] full root path -->
//!     <option name='root-path' value='E:\Service\CacheGate'/>
//!     <option name='public-port' value='20800'/>
//! </config>
//! ```
//!
// LIFT: `DaemonConfig::Load` (CacheGate 0xc600) gives the table and the file name to the
// `XmlConfigReader` of `XmlReader_sv64.dll`. The DLL does all the work and the lift does not
// have its code. The rules of `load` here come from the definition tables, the comments in the
// configuration files (`[REQ]`, `[OPT]`) and `DaemonConfig::Dump`. Each rule that the lift
// cannot verify has a ❓.

use crate::error::BloodLibError;
use crate::xml_reader::XmlDoc;

/// The type of an option. PDB: the anonymous enum of `XmlCfgDef` (type 0x2433).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum CfgType {
    /// PDB: `CFG_NONE`. The type of a group row.
    None = 0,
    /// PDB: `CFG_INT`. 32-bit signed.
    Int = 1,
    /// PDB: `CFG_INT64`.
    Int64 = 2,
    /// PDB: `CFG_FLOAT`.
    Float = 3,
    /// PDB: `CFG_BOOL`. The file text is `yes` or `no`.
    Bool = 4,
    /// PDB: `CFG_IP`. An IPv4 address.
    Ip = 5,
    /// PDB: `CFG_STR`.
    Str = 6,
    /// PDB: `CFG_DIR`. A directory path.
    Dir = 7,
    /// PDB: `CFG_ANSI`. Text that C++ keeps in the ANSI code page.
    Ansi = 8,
    /// PDB: `CFG_GROUP`.
    Group = 9,
}

/// How necessary an option is. PDB: the anonymous enum of `XmlCfgDef` (type 0x2435).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum ReqOption {
    /// PDB: `CFG_OPTIONAL`.
    Optional = 0,
    /// PDB: `CFG_REQUIRED`. The file must have the option.
    Required = 1,
    /// PDB: `CFG_DERIVED`. // ❓ The lift has no table that uses it. `load` handles it as optional.
    Derived = 2,
    /// PDB: `CFG_DEV`. // ❓ The lift has no table that uses it. `load` handles it as optional.
    Dev = 3,
}

/// The default value of an option. PDB: `XmlCfgDef::defaultValue` (a `void const*` to an `int`,
/// or to text, as the type tells).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CfgDefault {
    /// For [`CfgType::Int`].
    Int(i32),
    /// For [`CfgType::Int64`].
    Int64(i64),
    /// For [`CfgType::Float`].
    Float(f32),
    /// For [`CfgType::Bool`].
    Bool(bool),
    /// For [`CfgType::Ip`], [`CfgType::Str`], [`CfgType::Dir`] and [`CfgType::Ansi`]: the text of the value.
    Text(&'static str),
}

/// One row of a definition table. PDB: `XmlCfgDef` (`offset`, `name`, `type`, `reqOption`,
/// `defaultValue`, `desc`).
///
/// The C++ `offset` is the position of the value in the configuration struct. Rust has no such
/// struct: [`Config`] gives the value for a name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XmlCfgDef {
    /// The option name. `None`: the row is a group title (only `desc` is used).
    pub name: Option<&'static str>,
    /// PDB: `type`.
    pub cfg_type: CfgType,
    /// PDB: `reqOption`.
    pub req_option: ReqOption,
    /// PDB: `defaultValue`.
    pub default_value: Option<CfgDefault>,
    /// The description, or the group title.
    pub desc: Option<&'static str>,
}

impl XmlCfgDef {
    /// Makes a group title row: `{-1, nullptr, 0, 0, nullptr, desc}` in C++.
    pub const fn group(desc: &'static str) -> Self {
        Self {
            name: None,
            cfg_type: CfgType::None,
            req_option: ReqOption::Optional,
            default_value: None,
            desc: Some(desc),
        }
    }

    /// Makes an option row.
    pub const fn option(
        name: &'static str,
        cfg_type: CfgType,
        req_option: ReqOption,
        default_value: Option<CfgDefault>,
        desc: &'static str,
    ) -> Self {
        Self {
            name: Some(name),
            cfg_type,
            req_option,
            default_value,
            desc: Some(desc),
        }
    }
}

/// The value of an option.
#[derive(Clone, Debug, PartialEq)]
pub enum CfgValue {
    /// [`CfgType::Int`].
    Int(i32),
    /// [`CfgType::Int64`].
    Int64(i64),
    /// [`CfgType::Float`].
    Float(f32),
    /// [`CfgType::Bool`].
    Bool(bool),
    /// [`CfgType::Ip`]: the address in the form of `in_addr.s_addr` on x86 (the first number of
    /// the text is the low byte). 0 is "no address".
    Ip(u32),
    /// [`CfgType::Str`], [`CfgType::Dir`] and [`CfgType::Ansi`].
    Text(String),
}

/// A loaded configuration: one value for each row of the definition table.
///
/// PDB: the result of `DaemonConfig::Load` (a struct such as `CacheGateConfig`).
#[derive(Clone, Debug, PartialEq)]
pub struct Config<'d> {
    defs: &'d [XmlCfgDef],
    /// One entry for each row. A group row has `None`.
    values: Vec<Option<CfgValue>>,
}

// LIFT: helper. `PathIsFileSpecW` of shlwapi: no `\\` and no `:` in the path. A host that is
// not Windows gives its separator, which is then also refused.
fn path_is_file_spec(path: &str, separator: char) -> bool {
    !path.contains(['\\', ':', separator])
}

/// Gives the path of a configuration file: `conf_dir` + `separator` + `file_name` if `file_name`
/// has no directory and `conf_dir` is not empty. If not, `file_name`.
///
/// PDB: the start of `DaemonConfig::Load` (CacheGate 0xc600). The C++ separator is `\`.
///
/// // BUG(fixed): 0xc600 uses the file name as a `swprintf_s` format string.
/// // Fix: the name is copied. Client sees: same.
pub fn config_file_path(conf_dir: &str, file_name: &str, separator: char) -> String {
    if path_is_file_spec(file_name, separator) && !conf_dir.is_empty() {
        format!("{conf_dir}{separator}{file_name}")
    } else {
        file_name.to_owned()
    }
}

// LIFT: helper. The DLL does this in C++. // ❓ The DLL can accept other forms (hex, spaces).
fn parse_value(cfg_type: CfgType, text: &str) -> Option<CfgValue> {
    let trimmed = text.trim();
    match cfg_type {
        CfgType::Int => trimmed.parse().ok().map(CfgValue::Int),
        CfgType::Int64 => trimmed.parse().ok().map(CfgValue::Int64),
        CfgType::Float => trimmed
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .map(CfgValue::Float),
        // ❓ The files and `Dump` use `yes` and `no`. The other spellings are a guess.
        CfgType::Bool => match trimmed.to_ascii_lowercase().as_str() {
            "yes" | "true" | "1" | "on" => Some(CfgValue::Bool(true)),
            "no" | "false" | "0" | "off" => Some(CfgValue::Bool(false)),
            _ => None,
        },
        CfgType::Ip => parse_ip(trimmed).map(CfgValue::Ip),
        CfgType::Str | CfgType::Dir | CfgType::Ansi => Some(CfgValue::Text(text.to_owned())),
        CfgType::None | CfgType::Group => None,
    }
}

// LIFT: helper. // ❓ The DLL can resolve host names. This function accepts only `a.b.c.d` and empty text.
fn parse_ip(text: &str) -> Option<u32> {
    if text.is_empty() {
        return Some(0);
    }
    let mut octets = [0u8; 4];
    let mut parts = text.split('.');
    for octet in &mut octets {
        let part = parts.next()?;
        if part.is_empty() || part.len() > 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *octet = part.parse().ok()?;
    }
    parts.next().is_none().then(|| u32::from_le_bytes(octets))
}

/// Gives the text of an address in the form of `in_addr.s_addr`.
///
/// PDB: `Network::GetAddressStringW` (LobbyGate 0x20b20), which calls `inet_ntoa`.
pub fn address_string(address: u32) -> String {
    let [a, b, c, d] = address.to_le_bytes();
    format!("{a}.{b}.{c}.{d}")
}

// LIFT: helper. The value of an option that is not in the file and has no default. The C++
// `AllocConfig` memory holds the struct. // ❓ The lift did not verify that the DLL clears it.
fn zero_value(cfg_type: CfgType) -> Option<CfgValue> {
    match cfg_type {
        CfgType::Int => Some(CfgValue::Int(0)),
        CfgType::Int64 => Some(CfgValue::Int64(0)),
        CfgType::Float => Some(CfgValue::Float(0.0)),
        CfgType::Bool => Some(CfgValue::Bool(false)),
        CfgType::Ip => Some(CfgValue::Ip(0)),
        CfgType::Str | CfgType::Dir | CfgType::Ansi => Some(CfgValue::Text(String::new())),
        CfgType::None | CfgType::Group => None,
    }
}

fn default_value(def: &XmlCfgDef) -> Option<CfgValue> {
    match (def.cfg_type, def.default_value) {
        (CfgType::Int, Some(CfgDefault::Int(v))) => Some(CfgValue::Int(v)),
        (CfgType::Int64, Some(CfgDefault::Int64(v))) => Some(CfgValue::Int64(v)),
        (CfgType::Int64, Some(CfgDefault::Int(v))) => Some(CfgValue::Int64(i64::from(v))),
        (CfgType::Float, Some(CfgDefault::Float(v))) => Some(CfgValue::Float(v)),
        (CfgType::Bool, Some(CfgDefault::Bool(v))) => Some(CfgValue::Bool(v)),
        (cfg_type, Some(CfgDefault::Text(text))) => {
            parse_value(cfg_type, text).or_else(|| zero_value(cfg_type))
        }
        (cfg_type, _) => zero_value(cfg_type),
    }
}

/// Reads the text of a configuration file into a [`Config`].
///
/// PDB: `DaemonConfig::Load` (CacheGate 0xc600) with `XmlConfigReader::Initialize` and
/// `XmlConfigReader::Read` of the DLL. `config_name` is the `module` attribute that the
/// root element must have (for example `Daemon::ShortName`).
///
/// | Rule | Source |
/// | --- | --- |
/// | The root element is `config`, `module` = `config_name` (case ignored) | the files; ❓ the case rule |
/// | Each child `option` has `name` and `value` | the files |
/// | An option that the table does not have is ignored | ❓ |
/// | An option two times: the last one is used | ❓ |
/// | A required option that is not in the file is an error | `[REQ]` in the files |
/// | An option that is not in the file gets its default, or zero / empty text | the tables; ❓ zero |
///
/// The host must log the error and stop the start, as C++ does
/// (`[config], cannot load config, file: %s, error: %s`).
pub fn load<'d>(defs: &'d [XmlCfgDef], text: &str, config_name: &str) -> Result<Config<'d>, BloodLibError> {
    let doc = XmlDoc::read(text)?;
    let wrong_module = || BloodLibError::ConfigModule {
        expected: config_name.to_owned(),
    };
    let root = doc.root().ok_or_else(wrong_module)?;
    let module_ok = root
        .attribute("module")
        .is_some_and(|m| m.eq_ignore_ascii_case(config_name));
    if root.name() != "config" || !module_ok {
        return Err(wrong_module());
    }

    let mut values: Vec<Option<CfgValue>> = vec![None; defs.len()];
    for option in root.child_elements().filter(|e| e.name() == "option") {
        let (Some(name), Some(value)) = (option.attribute("name"), option.attribute("value")) else {
            return Err(BloodLibError::Xml {
                line: option.line_number(),
                message: "an option has no name or no value",
            });
        };
        let Some((def, def_name, slot)) = defs
            .iter()
            .zip(values.iter_mut())
            .find_map(|(def, slot)| def.name.filter(|n| *n == name).map(|n| (def, n, slot)))
        else {
            continue;
        };
        let parsed = parse_value(def.cfg_type, value).ok_or(BloodLibError::ConfigValue {
            name: def_name,
            line: option.line_number(),
        })?;
        *slot = Some(parsed);
    }

    for (def, slot) in defs.iter().zip(values.iter_mut()) {
        let Some(name) = def.name else {
            continue;
        };
        if slot.is_none() {
            if def.req_option == ReqOption::Required {
                return Err(BloodLibError::ConfigMissing { name });
            }
            *slot = default_value(def);
        }
    }
    Ok(Config { defs, values })
}

impl<'d> Config<'d> {
    /// The definition table.
    pub fn defs(&self) -> &'d [XmlCfgDef] {
        self.defs
    }

    /// The value of the option `name`. `None` if the table has no such option.
    pub fn get(&self, name: &str) -> Option<&CfgValue> {
        let index = self.defs.iter().position(|def| def.name == Some(name))?;
        self.values.get(index)?.as_ref()
    }

    /// The value of an [`CfgType::Int`] option. `None` if the option has a different type.
    pub fn int(&self, name: &str) -> Option<i32> {
        match self.get(name)? {
            CfgValue::Int(v) => Some(*v),
            _ => None,
        }
    }

    /// The value of an [`CfgType::Int64`] option.
    pub fn int64(&self, name: &str) -> Option<i64> {
        match self.get(name)? {
            CfgValue::Int64(v) => Some(*v),
            _ => None,
        }
    }

    /// The value of a [`CfgType::Float`] option.
    pub fn float(&self, name: &str) -> Option<f32> {
        match self.get(name)? {
            CfgValue::Float(v) => Some(*v),
            _ => None,
        }
    }

    /// The value of a [`CfgType::Bool`] option.
    pub fn bool(&self, name: &str) -> Option<bool> {
        match self.get(name)? {
            CfgValue::Bool(v) => Some(*v),
            _ => None,
        }
    }

    /// The value of an [`CfgType::Ip`] option, in the form of `in_addr.s_addr`.
    pub fn ip(&self, name: &str) -> Option<u32> {
        match self.get(name)? {
            CfgValue::Ip(v) => Some(*v),
            _ => None,
        }
    }

    /// The value of a [`CfgType::Str`], [`CfgType::Dir`] or [`CfgType::Ansi`] option.
    pub fn text(&self, name: &str) -> Option<&str> {
        match self.get(name)? {
            CfgValue::Text(v) => Some(v),
            _ => None,
        }
    }

    /// Gives the log lines of the configuration: one for each group title and each option.
    /// `name` is the title of the configuration (for example `cachegate config`).
    ///
    /// PDB: `DaemonConfig::Dump` (CacheGate 0xca10). The C++ function writes
    /// each line with `Log::Write(LT_DEBUG, ...)`. The host does that.
    pub fn dump(&self, name: &str) -> Vec<String> {
        let mut lines = Vec::with_capacity(self.defs.len());
        for (def, value) in self.defs.iter().zip(&self.values) {
            let Some(option) = def.name else {
                if let Some(desc) = def.desc {
                    lines.push(format!("[{name}], ==== {desc} ===="));
                }
                continue;
            };
            let text = match value {
                Some(CfgValue::Int(v)) => v.to_string(),
                Some(CfgValue::Int64(v)) => v.to_string(),
                // PARITY: "%f" prints 6 decimals.
                Some(CfgValue::Float(v)) => format!("{v:.6}"),
                Some(CfgValue::Bool(v)) => if *v { "yes" } else { "no" }.to_owned(),
                Some(CfgValue::Ip(0)) => "N/A".to_owned(),
                Some(CfgValue::Ip(v)) => address_string(*v),
                Some(CfgValue::Text(v)) if v.is_empty() => "N/A".to_owned(),
                Some(CfgValue::Text(v)) => v.clone(),
                // PARITY: `Dump` writes no line for the other types.
                None => continue,
            };
            lines.push(format!("[{name}], {option} : {text}"));
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// The table of `CacheGateConfig::_Def` (CacheGate 0x596c0), plus one row of each other type.
    const DEFS: &[XmlCfgDef] = &[
        XmlCfgDef::group("path"),
        XmlCfgDef::option(
            "root-path",
            CfgType::Dir,
            ReqOption::Required,
            None,
            "full root path",
        ),
        XmlCfgDef::option(
            "log-path",
            CfgType::Dir,
            ReqOption::Required,
            None,
            "full log path",
        ),
        XmlCfgDef::group("system configuration"),
        XmlCfgDef::option(
            "worker-thread",
            CfgType::Int,
            ReqOption::Optional,
            None,
            "0 is system recommend",
        ),
        XmlCfgDef::option(
            "dump-type",
            CfgType::Int,
            ReqOption::Optional,
            Some(CfgDefault::Int(1)),
            "0: no dump",
        ),
        XmlCfgDef::option(
            "public-port",
            CfgType::Int,
            ReqOption::Optional,
            Some(CfgDefault::Int(20800)),
            "port",
        ),
        XmlCfgDef::group("test rows"),
        XmlCfgDef::option("np-enabled", CfgType::Bool, ReqOption::Optional, None, "bool"),
        XmlCfgDef::option("bind-ip", CfgType::Ip, ReqOption::Optional, None, "ip"),
        XmlCfgDef::option(
            "np-ip",
            CfgType::Ip,
            ReqOption::Optional,
            Some(CfgDefault::Text("10.1.2.3")),
            "ip",
        ),
        XmlCfgDef::option(
            "big",
            CfgType::Int64,
            ReqOption::Optional,
            Some(CfgDefault::Int64(-5)),
            "int64",
        ),
        XmlCfgDef::option(
            "rate",
            CfgType::Float,
            ReqOption::Optional,
            Some(CfgDefault::Float(1.5)),
            "float",
        ),
        XmlCfgDef::option(
            "p-type",
            CfgType::Str,
            ReqOption::Optional,
            Some(CfgDefault::Text("live")),
            "str",
        ),
        XmlCfgDef::option("code", CfgType::Ansi, ReqOption::Optional, None, "ansi"),
    ];

    const FILE: &str = "<?xml version='1.0' encoding='utf-8'?>
<config module='cacheGate'>

	<!-- ==== path ==== -->
	<!-- [REQ] full root path -->
	<option name='root-path' value='E:\\Service\\CacheGate'/>
	<!-- [REQ] full log path -->
	<option name='log-path' value='E:\\log\\CacheGate\\'/>
	<option name='worker-thread' value='0'/>
	<option name='dump-type' value='2'/>
	<option name='np-enabled' value='yes'/>
	<option name='bind-ip' value='127.0.0.1'/>
	<option name='not-in-the-table' value='x'/>
</config>
";

    #[test]
    fn load_file_and_defaults() {
        let config = load(DEFS, FILE, "cachegate").unwrap();
        assert_eq!(config.text("root-path"), Some("E:\\Service\\CacheGate"));
        assert_eq!(config.int("worker-thread"), Some(0));
        assert_eq!(config.int("dump-type"), Some(2));
        assert_eq!(config.int("public-port"), Some(20800));
        assert_eq!(config.bool("np-enabled"), Some(true));
        assert_eq!(config.ip("bind-ip"), Some(0x0100_007F));
        assert_eq!(config.ip("np-ip"), Some(u32::from_le_bytes([10, 1, 2, 3])));
        assert_eq!(config.int64("big"), Some(-5));
        assert_eq!(config.float("rate"), Some(1.5));
        assert_eq!(config.text("p-type"), Some("live"));
        assert_eq!(config.text("code"), Some(""));
        // A wrong type or an unknown name gives None.
        assert_eq!(config.int("root-path"), None);
        assert_eq!(config.text("dump-type"), None);
        assert_eq!(config.get("not-in-the-table"), None);
        assert_eq!(config.defs().len(), DEFS.len());
    }

    #[test]
    fn dump_formats() {
        let config = load(DEFS, FILE, "cacheGate").unwrap();
        assert_eq!(
            config.dump("cachegate config"),
            [
                "[cachegate config], ==== path ====",
                "[cachegate config], root-path : E:\\Service\\CacheGate",
                "[cachegate config], log-path : E:\\log\\CacheGate\\",
                "[cachegate config], ==== system configuration ====",
                "[cachegate config], worker-thread : 0",
                "[cachegate config], dump-type : 2",
                "[cachegate config], public-port : 20800",
                "[cachegate config], ==== test rows ====",
                "[cachegate config], np-enabled : yes",
                "[cachegate config], bind-ip : 127.0.0.1",
                "[cachegate config], np-ip : 10.1.2.3",
                "[cachegate config], big : -5",
                "[cachegate config], rate : 1.500000",
                "[cachegate config], p-type : live",
                "[cachegate config], code : N/A",
            ]
        );
        let file = FILE.replace("127.0.0.1", "").replace("yes", "no");
        let lines = load(DEFS, &file, "cacheGate").unwrap().dump("c");
        assert!(lines.contains(&"[c], bind-ip : N/A".to_owned()));
        assert!(lines.contains(&"[c], np-enabled : no".to_owned()));
    }

    #[test]
    fn load_errors() {
        let missing = FILE.replace("log-path", "log-path-2");
        assert_eq!(
            load(DEFS, &missing, "cacheGate"),
            Err(BloodLibError::ConfigMissing { name: "log-path" })
        );
        assert_eq!(
            load(DEFS, FILE, "lobbyGate"),
            Err(BloodLibError::ConfigModule {
                expected: "lobbyGate".into()
            })
        );
        assert!(matches!(
            load(DEFS, "<other module='cacheGate'/>", "cacheGate"),
            Err(BloodLibError::ConfigModule { .. })
        ));
        assert!(matches!(
            load(DEFS, "<config/>", "cacheGate"),
            Err(BloodLibError::ConfigModule { .. })
        ));
        assert!(matches!(
            load(DEFS, "<config", "cacheGate"),
            Err(BloodLibError::Xml { line: 1, .. })
        ));
        for (from, to, name) in [
            ("value='2'", "value='two'", "dump-type"),
            ("value='2'", "value='4294967296'", "dump-type"),
            ("value='yes'", "value='maybe'", "np-enabled"),
            ("127.0.0.1", "127.0.0.256", "bind-ip"),
            ("127.0.0.1", "127.0.0", "bind-ip"),
            ("127.0.0.1", "127.0.0.1.1", "bind-ip"),
            ("127.0.0.1", "localhost", "bind-ip"),
        ] {
            let file = FILE.replace(from, to);
            assert!(
                matches!(load(DEFS, &file, "cacheGate"), Err(BloodLibError::ConfigValue { name: n, .. }) if n == name),
                "{to}"
            );
        }
        let no_value = FILE.replace("value='0'", "");
        assert_eq!(
            load(DEFS, &no_value, "cacheGate"),
            Err(BloodLibError::Xml {
                line: 9,
                message: "an option has no name or no value"
            })
        );
    }

    #[test]
    fn config_file_path_rules() {
        assert_eq!(
            config_file_path("E:\\cfg", "a.config.xml", '\\'),
            "E:\\cfg\\a.config.xml"
        );
        assert_eq!(config_file_path("", "a.config.xml", '\\'), "a.config.xml");
        assert_eq!(config_file_path("E:\\cfg", "sub\\a.xml", '\\'), "sub\\a.xml");
        assert_eq!(config_file_path("E:\\cfg", "D:a.xml", '\\'), "D:a.xml");
        assert_eq!(config_file_path("/etc/bns", "a.xml", '/'), "/etc/bns/a.xml");
        assert_eq!(config_file_path("/etc/bns", "/x/a.xml", '/'), "/x/a.xml");
        // A '%' in the name is not a format.
        assert_eq!(config_file_path("c", "%s%n.xml", '/'), "c/%s%n.xml");
    }

    #[test]
    fn address_string_order() {
        assert_eq!(address_string(0x0100_007F), "127.0.0.1");
    }

    proptest! {
        #[test]
        fn load_never_panics_on_random_values(name in "[a-z-]{0,12}", value in "[ -~]{0,20}") {
            let value = value.replace(['<', '&', '\''], "");
            let file = format!("<config module='m'><option name='{name}' value='{value}'/><option name='dump-type' value='{value}'/><option name='bind-ip' value='{value}'/><option name='rate' value='{value}'/></config>");
            if let Ok(config) = load(DEFS, &file, "m") {
                config.dump("m");
            }
        }
    }
}
