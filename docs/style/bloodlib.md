# Style: crate `bloodlib`

Read `STYLE.md` first. This file gives the choices of this crate and the patterns to copy.

C++ source: `src/Server/BloodLib` (StringUtil, XmlReader, DaemonConfig, SystemInformation), `src/External/BannedWordFilter`, `src/library/FsdReader`.

## 1. Choices

| Choice | Why |
| --- | --- |
| `#![forbid(unsafe_code)]`. | No function here needs it. |
| All functions are pure: text or bytes in, value out. No file, no socket, no clock, no global. | A core can call them. A test needs no file. The host reads the file and gives the bytes. |
| No global instance. The C++ singletons (`BannedWordFilterLoader::_instance`, `SysInfo` statics) are values that the caller owns. | Thread-per-core: a global needs a lock. |
| One error enum: `BloodLibError`. Functions with a C++ `bool` result give `bool` or `Option`. | STYLE: errors as values. A `bool` stays where the caller has only the C++ rule "true or false". |
| The XML reader is new code. | The C++ servers load `XmlReader_sv64.dll`. The lift has only its interfaces. |
| The configuration is a table of values (`Config::int("name")`), not a struct with offsets. | `XmlCfgDef::offset` needs `unsafe`. The table rows keep the PDB names and order. |
| Each C++ read past a buffer end is a `BUG(fixed)` with a bound check. | No panic and no wrong read on bad data. |

## 2. Modules

| Module | C++ | Use |
| --- | --- | --- |
| `string_util` | `String::GetId128FromGuidString`, `String::UnicodeToMultibyte` | GUID text to `Id128`; UTF-16 key to bytes |
| `xml_reader` | `XmlDoc`, `XmlElement` (DLL interfaces) | `XmlDoc::read(text)?.root()` |
| `daemon_config` | `XmlCfgDef`, `DaemonConfig::Load`, `DaemonConfig::Dump` | `load(DEFS, text, module)?` |
| `system_information` | `SysInfo` | host name cut, unique address list |
| `banned_word_filter_loader` | `BannedWordFilterLoader`, `FilterRec` | filter file text to records |
| `const_filter_name` | `StrNormalize`, `ConstFilterName` | replace banned words with `*` |
| `banned_word_filter_lib` | `BannedWordFilterLib` | `filter_name(&name) -> bool` |
| `fsd_decomposer` | `Fsd`, `FsdDecomposer` | read the fields of an FSD record |

## 3. Patterns to copy

### 3.1 A configuration table

Port each C++ `_Def` table row by row. Keep the order: `dump` prints in table order.

```rust
/// PDB: `CacheGateConfig::_Def` (CacheGate 0x596c0).
pub const DEF: &[XmlCfgDef] = &[
    XmlCfgDef::group("path"),
    XmlCfgDef::option("root-path", CfgType::Dir, ReqOption::Required, None, "full root path"),
    XmlCfgDef::option("dump-type", CfgType::Int, ReqOption::Optional, Some(CfgDefault::Int(1)), "0: no dump, 1: minimal dump(default), 2: full dump"),
];

// Host: read the file, then
let config = bloodlib::daemon_config::load(DEF, &text, "cacheGate")?;
let port = config.int("public-port").unwrap_or(20800);
for line in config.dump("cachegate config") { tracing::debug!("{line}"); }
```

`load` is the place for the rules of the DLL. Each rule that the lift cannot verify has a `// ❓`. Change the rule there, not in a caller.

### 3.2 A C++ function that reads a file

Divide it: the host does the IO, this crate does the parse.

```rust
// C++: LoadNameFilter(CreateFileBuffer(path))
let bytes = std::fs::read(path).ok();                         // host
let ok = lib.load_name_filter_buffer(bytes.as_deref());       // bloodlib; None gives false, as C++
```

### 3.3 A C++ `sscanf` or `strtok`

Write a small reader with the same rules. Do not use `split_whitespace` + `parse`: the accepted set is different.

```rust
// "%u %hu %hu %s": a number ends at the first character that is not a digit.
let (Some(ch), Some(offset), Some(count)) = (scan.unsigned(), scan.unsigned(), scan.unsigned()) else { return };
```

### 3.4 A C++ `switch` with fall through

Write each test as a named `bool`. Give the order of the C++ cases in a `// PARITY:` comment.

```rust
// PARITY: C++ `switch` with no `break`: 4 -> 3 -> 1 -> 2.
let word_end = mode != level::WHOLE_WORD || next == 0 || next == SPACE;
let word_start = !matches!(mode, level::WHOLE_WORD | level::START_OF_WORD) || s.start_of_word;
```

### 3.5 Pointers become positions

A C++ struct with pointers into a buffer (`State::start`, `FsdPointer::_data`) becomes a struct with `usize` positions and a borrowed slice. Read with `get`, `first_chunk` or `split_at_checked`.

```rust
fn read_i16(data: &[u8], at: usize) -> Option<i16> {
    data.get(at..)?.first_chunk::<2>().map(|b| i16::from_le_bytes(*b))
}
```

### 3.6 A C++ cast that cuts a value

Keep it, with a reason.

```rust
#[allow(clippy::cast_possible_truncation)] // Reason: PARITY, the C++ code cuts the value with a cast.
pub fn get_word(&mut self) -> Option<i16> { self.get_int().map(|v| v as i16) }
```

### 3.7 Tests

| Kind | Pattern |
| --- | --- |
| Table | One `assert_eq!` for each limit of each range (`str_normalize_ranges`). |
| File sample | A `const FILE: &str` with the form of a real configuration file. No real address, no key. |
| Bad data | A list of bad inputs and the expected error (`read_bad_text`). |
| No panic | `proptest!` with random bytes for each parse function. Name: `<function>_never_panics_on_random_input`. |

## 4. Allocation

| Function | Allocates | When it runs |
| --- | --- | --- |
| `FsdDecomposer` (all) | no | each record |
| `const_filter_name` | no, if the caller keeps `normalized` | each name check |
| `BannedWordFilterLib::filter_name` | 2 small buffers | each name check (a small number in a session) |
| `XmlDoc::read`, `daemon_config::load`, `load_name_filter` | yes | start of the daemon |
