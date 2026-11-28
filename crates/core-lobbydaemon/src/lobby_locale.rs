//! The locale rules for character names. C++ file: `LobbyLocale.cpp`.
//!
//! A name is a slice of UTF-16 units (`wchar_t` in the C++). A zero unit inside the slice is an end mark, as in
//! the C++.

/// PDB: `LobbyLocale::LanguageType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LanguageType(pub i32);

impl LanguageType {
    /// PDB: `LANGUAGE_default`.
    pub const LANGUAGE_DEFAULT: Self = Self(0);
    /// PDB: `LANGUAGE_korean`.
    pub const LANGUAGE_KOREAN: Self = Self(1);
    /// PDB: `LANGUAGE_english`.
    pub const LANGUAGE_ENGLISH: Self = Self(2);
    /// PDB: `LANGUAGE_japanese`.
    pub const LANGUAGE_JAPANESE: Self = Self(3);
    /// PDB: `LANGUAGE_chineses`.
    pub const LANGUAGE_CHINESES: Self = Self(4);
    /// PDB: `LANGUAGE_chineset`.
    pub const LANGUAGE_CHINESET: Self = Self(5);
    /// PDB: `LANGUAGE_russian`.
    pub const LANGUAGE_RUSSIAN: Self = Self(6);
    /// PDB: `LANGUAGE_french`.
    pub const LANGUAGE_FRENCH: Self = Self(7);
    /// PDB: `LANGUAGE_german`.
    pub const LANGUAGE_GERMAN: Self = Self(8);
    /// PDB: `LANGUAGE_thai`.
    pub const LANGUAGE_THAI: Self = Self(9);
    /// PDB: `LANGUAGE_vietnamese`.
    pub const LANGUAGE_VIETNAMESE: Self = Self(10);
    /// PDB: `LANGUAGE_bportuguese`.
    pub const LANGUAGE_BPORTUGUESE: Self = Self(11);
    /// PDB: `LANGUAGE_MAX`.
    pub const LANGUAGE_MAX: usize = 12;
}

/// PDB: `LobbyLocale::ThaiCharType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThaiCharType(pub u8);

impl ThaiCharType {
    /// PDB: `TYPE_NONE`.
    pub const TYPE_NONE: Self = Self(0);
    /// PDB: `TYPE_DIGIT`.
    pub const TYPE_DIGIT: Self = Self(1);
    /// PDB: `TYPE_PUNCT`.
    pub const TYPE_PUNCT: Self = Self(2);
    /// PDB: `TYPE_CONS`.
    pub const TYPE_CONS: Self = Self(3);
    /// PDB: `TYPE_LV`.
    pub const TYPE_LV: Self = Self(4);
    /// PDB: `TYPE_FV1`.
    pub const TYPE_FV1: Self = Self(5);
    /// PDB: `TYPE_FV2`.
    pub const TYPE_FV2: Self = Self(6);
    /// PDB: `TYPE_FV3`.
    pub const TYPE_FV3: Self = Self(7);
    /// PDB: `TYPE_FV4`.
    pub const TYPE_FV4: Self = Self(8);
    /// PDB: `TYPE_BV1`.
    pub const TYPE_BV1: Self = Self(9);
    /// PDB: `TYPE_BV2`.
    pub const TYPE_BV2: Self = Self(10);
    /// PDB: `TYPE_BD`.
    pub const TYPE_BD: Self = Self(11);
    /// PDB: `TYPE_AV1`.
    pub const TYPE_AV1: Self = Self(12);
    /// PDB: `TYPE_AV2`.
    pub const TYPE_AV2: Self = Self(13);
    /// PDB: `TYPE_AV3`.
    pub const TYPE_AV3: Self = Self(14);
    /// PDB: `TYPE_AD1`.
    pub const TYPE_AD1: Self = Self(15);
    /// PDB: `TYPE_AD2`.
    pub const TYPE_AD2: Self = Self(16);
    /// PDB: `TYPE_AD3`.
    pub const TYPE_AD3: Self = Self(17);
    /// PDB: `TYPE_TONE`.
    pub const TYPE_TONE: Self = Self(18);
    /// PDB: `TYPE_COUNT`.
    pub const COUNT: usize = 19;
}

/// PDB: `LobbyLocale::ThaiCharOp`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThaiCharOp {
    /// PDB: `CP` (compose: the character joins the cell).
    CP,
    /// PDB: `AC` (accept: the character starts a new cell).
    AC,
    /// PDB: `RJ` (reject).
    RJ,
}

use ThaiCharOp::{AC, CP, RJ};

/// PDB: `LobbyLocale::VietVowelType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VietVowelType(pub i32);

impl VietVowelType {
    /// PDB: `VIETVOWEL_TYPE_NONE`.
    pub const VIETVOWEL_TYPE_NONE: Self = Self(0);
    /// PDB: `VIETVOWEL_TYPE_CAPITAL_LETTER_A`.
    pub const VIETVOWEL_TYPE_CAPITAL_LETTER_A: Self = Self(1);
    /// PDB: `VIETVOWEL_TYPE_CAPITAL_LETTER_A_CIRCUMFLEX`.
    pub const VIETVOWEL_TYPE_CAPITAL_LETTER_A_CIRCUMFLEX: Self = Self(2);
    /// PDB: `VIETVOWEL_TYPE_CAPITAL_LETTER_A_BREVE`.
    pub const VIETVOWEL_TYPE_CAPITAL_LETTER_A_BREVE: Self = Self(3);
    /// PDB: `VIETVOWEL_TYPE_CAPITAL_LETTER_E`.
    pub const VIETVOWEL_TYPE_CAPITAL_LETTER_E: Self = Self(4);
    /// PDB: `VIETVOWEL_TYPE_CAPITAL_LETTER_E_CIRCUMFLEX`.
    pub const VIETVOWEL_TYPE_CAPITAL_LETTER_E_CIRCUMFLEX: Self = Self(5);
    /// PDB: `VIETVOWEL_TYPE_CAPITAL_LETTER_I`.
    pub const VIETVOWEL_TYPE_CAPITAL_LETTER_I: Self = Self(6);
    /// PDB: `VIETVOWEL_TYPE_CAPITAL_LETTER_O`.
    pub const VIETVOWEL_TYPE_CAPITAL_LETTER_O: Self = Self(7);
    /// PDB: `VIETVOWEL_TYPE_CAPITAL_LETTER_O_CIRCUMFLEX`.
    pub const VIETVOWEL_TYPE_CAPITAL_LETTER_O_CIRCUMFLEX: Self = Self(8);
    /// PDB: `VIETVOWEL_TYPE_CAPITAL_LETTER_O_HORN`.
    pub const VIETVOWEL_TYPE_CAPITAL_LETTER_O_HORN: Self = Self(9);
    /// PDB: `VIETVOWEL_TYPE_CAPITAL_LETTER_U`.
    pub const VIETVOWEL_TYPE_CAPITAL_LETTER_U: Self = Self(10);
    /// PDB: `VIETVOWEL_TYPE_CAPITAL_LETTER_U_HORN`.
    pub const VIETVOWEL_TYPE_CAPITAL_LETTER_U_HORN: Self = Self(11);
    /// PDB: `VIETVOWEL_TYPE_CAPITAL_LETTER_Y`.
    pub const VIETVOWEL_TYPE_CAPITAL_LETTER_Y: Self = Self(12);
    /// PDB: `VIETVOWEL_TYPE_SMALL_LETTER_A`.
    pub const VIETVOWEL_TYPE_SMALL_LETTER_A: Self = Self(13);
    /// PDB: `VIETVOWEL_TYPE_SMALL_LETTER_A_CIRCUMFLEX`.
    pub const VIETVOWEL_TYPE_SMALL_LETTER_A_CIRCUMFLEX: Self = Self(14);
    /// PDB: `VIETVOWEL_TYPE_SMALL_LETTER_A_BREVE`.
    pub const VIETVOWEL_TYPE_SMALL_LETTER_A_BREVE: Self = Self(15);
    /// PDB: `VIETVOWEL_TYPE_SMALL_LETTER_E`.
    pub const VIETVOWEL_TYPE_SMALL_LETTER_E: Self = Self(16);
    /// PDB: `VIETVOWEL_TYPE_SMALL_LETTER_E_CIRCUMFLEX`.
    pub const VIETVOWEL_TYPE_SMALL_LETTER_E_CIRCUMFLEX: Self = Self(17);
    /// PDB: `VIETVOWEL_TYPE_SMALL_LETTER_I`.
    pub const VIETVOWEL_TYPE_SMALL_LETTER_I: Self = Self(18);
    /// PDB: `VIETVOWEL_TYPE_SMALL_LETTER_O`.
    pub const VIETVOWEL_TYPE_SMALL_LETTER_O: Self = Self(19);
    /// PDB: `VIETVOWEL_TYPE_SMALL_LETTER_O_CIRCUMFLEX`.
    pub const VIETVOWEL_TYPE_SMALL_LETTER_O_CIRCUMFLEX: Self = Self(20);
    /// PDB: `VIETVOWEL_TYPE_SMALL_LETTER_O_HORN`.
    pub const VIETVOWEL_TYPE_SMALL_LETTER_O_HORN: Self = Self(21);
    /// PDB: `VIETVOWEL_TYPE_SMALL_LETTER_U`.
    pub const VIETVOWEL_TYPE_SMALL_LETTER_U: Self = Self(22);
    /// PDB: `VIETVOWEL_TYPE_SMALL_LETTER_U_HORN`.
    pub const VIETVOWEL_TYPE_SMALL_LETTER_U_HORN: Self = Self(23);
    /// PDB: `VIETVOWEL_TYPE_SMALL_LETTER_Y`.
    pub const VIETVOWEL_TYPE_SMALL_LETTER_Y: Self = Self(24);
}

/// PDB: `LobbyLocale::VietToneMarkType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VietToneMarkType(pub i32);

impl VietToneMarkType {
    /// PDB: `VIETTONEMARK_TYPE_NONE`.
    pub const VIETTONEMARK_TYPE_NONE: Self = Self(0);
    /// PDB: `VIETTONEMARK_TYPE_GRAVEACCENT`.
    pub const VIETTONEMARK_TYPE_GRAVEACCENT: Self = Self(1);
    /// PDB: `VIETTONEMARK_TYPE_ACUTEACCENT`.
    pub const VIETTONEMARK_TYPE_ACUTEACCENT: Self = Self(2);
    /// PDB: `VIETTONEMARK_TYPE_HOOKABOVE`.
    pub const VIETTONEMARK_TYPE_HOOKABOVE: Self = Self(3);
    /// PDB: `VIETTONEMARK_TYPE_TILDE`.
    pub const VIETTONEMARK_TYPE_TILDE: Self = Self(4);
    /// PDB: `VIETTONEMARK_TYPE_DOTBELOW`.
    pub const VIETTONEMARK_TYPE_DOTBELOW: Self = Self(5);
}

/// PDB: `LobbyLocale::ThaiCell`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThaiCell {
    /// PDB: `base`.
    pub base: u16,
    /// PDB: `hilo`.
    pub hilo: u16,
    /// PDB: `top`.
    pub top: u16,
}

/// PDB: `LobbyLocale::VietCell`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VietCell {
    /// PDB: `base`.
    pub base: u16,
    /// PDB: `top`.
    pub top: u16,
}

/// PDB: `LobbyLocaleSet`. The locales of the daemon (`LobbyDaemon::_localeset`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LobbyLocaleSet {
    /// PDB: `locales` and `count`. A `None` is a null entry.
    pub locales: Vec<Option<LobbyLocale>>,
    /// PDB: `languages`. True for each language that has a locale.
    pub languages: [bool; LanguageType::LANGUAGE_MAX],
}

/// PDB: `LanguageTypeStr` (LobbyDaemon rva 0x201bb0). Index: `LanguageType`.
pub const LANGUAGE_TYPE_STR: [&str; LanguageType::LANGUAGE_MAX] = [
    "default",
    "korean",
    "english",
    "japanese",
    "chineses",
    "chineset",
    "russian",
    "french",
    "german",
    "thai",
    "vietnamese",
    "bportuguese",
];

/// Why the locale set step of `LobbyDaemon::initialize` failed.
///
/// LIFT: no PDB name. The C++ logs the reason and returns false.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LocaleSetError {
    /// "[lobby], initialize locale set fail; no support language exists" (LobbyDaemon 0x9b300).
    #[error("initialize locale set fail; no support language exists")]
    NoSupportLanguage,
    /// "[lobby], initialize locale set fail; invalid locale parameter" (LobbyDaemon 0x9b300).
    #[error("initialize locale set fail; invalid locale parameter, language:{0}")]
    InvalidLocaleParameter(String),
}

impl LobbyLocaleSet {
    /// Makes the locale set from the `support-languages` key.
    ///
    /// LIFT: no PDB name. The locale set step of `LobbyDaemon::initialize` (LobbyDaemon 0x9b300). The C++ splits
    /// a copy of `LobbyConfig::_supportLanguages` with `wcstok_s(.., L";", ..)` two times: first to count the
    /// tokens, then to make one locale for each token. `wcstok_s` skips empty tokens. A name that is not in
    /// [`LANGUAGE_TYPE_STR`] gives `LANGUAGE_default`. A name that comes two times gives two locales.
    ///
    /// # Errors
    ///
    /// No token, or `CreateLocale` gives null.
    pub fn initialize(support_languages: &str) -> Result<Self, LocaleSetError> {
        let tokens = || support_languages.split(';').filter(|t| !t.is_empty());
        if tokens().next().is_none() {
            tracing::error!("[lobby], initialize locale set fail; no support language exists");
            return Err(LocaleSetError::NoSupportLanguage);
        }
        let mut set = Self::default();
        for token in tokens() {
            let language = LobbyLocale::get_language_type(token);
            let Some(locale) = LobbyLocale::create_locale(language) else {
                // LIFT: `GetLanguageType` gives a value in range, so `CreateLocale` gives null only when the
                // allocation fails. Rust has no such fail. The branch stays for the C++ shape.
                tracing::error!(
                    language = token,
                    "[lobby], initialize locale set fail; invalid locale parameter"
                );
                return Err(LocaleSetError::InvalidLocaleParameter(token.to_owned()));
            };
            set.locales.push(Some(locale));
            if let Some(flag) = usize::try_from(language.0)
                .ok()
                .and_then(|i| set.languages.get_mut(i))
            {
                *flag = true;
            }
            tracing::info!(languages = token, "[lobby], create locale ok");
        }
        tracing::info!("[lobby], initialize locale set ok");
        Ok(set)
    }

    /// LIFT: a set test helper for the PDB array test `lcset.languages[x]`.
    #[must_use]
    pub fn has(&self, language: LanguageType) -> bool {
        usize::try_from(language.0)
            .ok()
            .and_then(|i| self.languages.get(i))
            .copied()
            .unwrap_or(false)
    }
}

/// PDB: `LobbyLocale`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbyLocale {
    /// PDB: `_language`.
    language: LanguageType,
}

/// LIFT: the table has no PDB name (LobbyDaemon 0x161450). Index: character - U+0E00.
const THAI_CHAR_TYPES: [ThaiCharType; 0x60] = [
    ThaiCharType::TYPE_NONE,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_FV3,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_FV3,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_CONS,
    ThaiCharType::TYPE_PUNCT,
    ThaiCharType::TYPE_FV1,
    ThaiCharType::TYPE_AV2,
    ThaiCharType::TYPE_FV1,
    ThaiCharType::TYPE_FV4,
    ThaiCharType::TYPE_AV1,
    ThaiCharType::TYPE_AV3,
    ThaiCharType::TYPE_AV2,
    ThaiCharType::TYPE_AV3,
    ThaiCharType::TYPE_BV1,
    ThaiCharType::TYPE_BV2,
    ThaiCharType::TYPE_BD,
    ThaiCharType::TYPE_NONE,
    ThaiCharType::TYPE_NONE,
    ThaiCharType::TYPE_NONE,
    ThaiCharType::TYPE_NONE,
    ThaiCharType::TYPE_PUNCT,
    ThaiCharType::TYPE_LV,
    ThaiCharType::TYPE_LV,
    ThaiCharType::TYPE_LV,
    ThaiCharType::TYPE_LV,
    ThaiCharType::TYPE_LV,
    ThaiCharType::TYPE_FV2,
    ThaiCharType::TYPE_PUNCT,
    ThaiCharType::TYPE_AD2,
    ThaiCharType::TYPE_TONE,
    ThaiCharType::TYPE_TONE,
    ThaiCharType::TYPE_TONE,
    ThaiCharType::TYPE_TONE,
    ThaiCharType::TYPE_AD1,
    ThaiCharType::TYPE_AV2,
    ThaiCharType::TYPE_AV3,
    ThaiCharType::TYPE_PUNCT,
    ThaiCharType::TYPE_DIGIT,
    ThaiCharType::TYPE_DIGIT,
    ThaiCharType::TYPE_DIGIT,
    ThaiCharType::TYPE_DIGIT,
    ThaiCharType::TYPE_DIGIT,
    ThaiCharType::TYPE_DIGIT,
    ThaiCharType::TYPE_DIGIT,
    ThaiCharType::TYPE_DIGIT,
    ThaiCharType::TYPE_DIGIT,
    ThaiCharType::TYPE_DIGIT,
    ThaiCharType::TYPE_PUNCT,
    ThaiCharType::TYPE_PUNCT,
    ThaiCharType::TYPE_NONE,
    ThaiCharType::TYPE_NONE,
    ThaiCharType::TYPE_NONE,
    ThaiCharType::TYPE_NONE,
];
/// LIFT: the table has no PDB name (LobbyDaemon 0x1615d0).
const THAI_CHAR_LEVELS: [i32; ThaiCharType::COUNT] =
    [0, 0, 0, 0, 0, 0, 0, 0, 1, -1, -1, -1, 1, 1, 1, 2, 3, 1, 2];
/// LIFT: the table has no PDB name (LobbyDaemon 0x161b80).
const THAI_CHAR_OPS: [[ThaiCharOp; ThaiCharType::COUNT]; ThaiCharType::COUNT] = [
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, CP, CP, CP, CP, CP, CP, CP, CP, CP, CP, CP,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, CP, RJ, RJ, RJ, CP, CP, CP, CP, CP, CP, CP,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, CP, RJ, RJ, CP,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, CP,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, CP, RJ, RJ, CP,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, CP,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, CP,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, CP, RJ, RJ, RJ, CP, RJ, RJ, RJ, RJ, RJ, RJ,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ, RJ,
    ],
    [
        AC, AC, AC, AC, AC, AC, AC, AC, CP, RJ, RJ, RJ, CP, CP, CP, RJ, RJ, RJ, RJ,
    ],
];
/// LIFT: one bit for each character from U+4E00. A set bit marks an accepted kanji. The original reads
/// bytes from the table at LobbyDaemon 0x161bd0 (first 0x5200 bytes). The lift uses a bit table.
const JAPANESE_KANJI: [u64; 0x5200 / 64] = [
    0x9b462442_43f36f8b,
    0x400a0004_e3e0e82c,
    0x04497977_db365f65,
    0x08c56038_c3f0ecd7,
    0x35518000_3403e602,
    0x98698200_7eabe0c8,
    0x8060e803_2942a948,
    0x4568c03a_ad93441c,
    0x02403f7a_8656aa60,
    0x21741020_14618388,
    0x40bc3000_07022021,
    0x0a2060a8_4462a624,
    0x9c840402_85740217,
    0x11e27f24_14157bfb,
    0x20ff1f75_02efb665,
    0x676326c3_38403a70,
    0x0fc946b0_20924dd9,
    0xa03f8638_4850bc98,
    0x52323e09_88162388,
    0xc72c00dd_e3a422aa,
    0x8f0a840b_26e1a166,
    0x89bbc241_559e27eb,
    0x08496361_85400014,
    0x05cfff3e_8ad07f0c,
    0x7b407a41_a803ff1a,
    0x38eb0500_80024745,
    0x710c9934_0005d851,
    0x24046366_01000397,
    0x430ac000_005180d0,
    0x58000008_30c89071,
    0x00415f80_f7000e99,
    0x62800018_941000b0,
    0x01568200_09d00240,
    0x05101d10_08015004,
    0x10504025_001084c1,
    0xa60d4009_4d8a410f,
    0x098121c0_914cab19,
    0x80000652_0003c485,
    0x0009041d_00080b04,
    0x16900009_905c4849,
    0x24338412_22200c65,
    0x42250a04_47960c03,
    0x4f084900_90880028,
    0x3e87d830_d3aa14a2,
    0x41867ea4_1f618604,
    0x211857a5_05b3c390,
    0x4a041128_2a48241e,
    0x88400d60_161b0a40,
    0x10608221_9502020a,
    0x80001444_04000243,
    0x70000000_0c040000,
    0x0c00024a_00c11a06,
    0x40451404_00401a00,
    0x052b0a78_bdb30029,
    0x8379407c_bfa0bba9,
    0xc5694bf6_e81d12fc,
    0xff022115_044aeff6,
    0x0242d033_402bed63,
    0x59ca1b02_00131000,
    0x2c41a703_020000a0,
    0x00000204_8ff24880,
    0x00489200_10055800,
    0x34805004_20011894,
    0x68be49ea_684c3200,
    0x21c9a820_2e42184c,
    0xff7c001e_80b050b9,
    0x01e028c1_14e0849a,
    0xdddb130f_ac49870e,
    0x51a2a2e0_89fbbe1a,
    0x928b3e46_32ca5502,
    0x32186703_438f1dbf,
    0xa9230811_33c03028,
    0x04028fe3_3a65c000,
    0x00a1bf3d_86252c4e,
    0x317c06c9_8cd43a1a,
    0x0edb018b_950a00e0,
    0xf0101182_8c20e34b,
    0x40fbc9ac_a7287d94,
    0x44445a90_06534484,
    0xf5d40048_00013fc8,
    0x891dc442_ec577701,
    0xd2424109_49286b83,
    0x3a221800_59fe061d,
    0xc0eaf003_3b9fb7e4,
    0xe4008980_82021386,
    0x0cc44b80_10a1b200,
    0x48341faf_8944d309,
    0x0450420a_0c458259,
    0x44503140_10c8a040,
    0x05408280_01004004,
    0x1a056a30_442c0108,
    0x645690cf_051420a6,
    0xcbf09c18_31000021,
    0x01b5104c_63e2a120,
    0x3281b8b2_9a83538c,
    0x0c0233e7_0a84987a,
    0x9070a1a1_9018d4cc,
    0x0451c3d4_e0048a1e,
    0x53104844_21c2439a,
    0xf3bd0241_36400292,
    0xa5d27dc0_e8f0ab09,
    0xd0afa43f_d24bc242,
    0x03d88247_34a11aa0,
    0xc83ad294_651bc452,
    0x33140e06_40c8001c,
    0xc0d00088_b21b614f,
    0x166ba1c5_a898a02a,
    0x0604c08b_85b42e50,
    0xa251056e_1e04f933,
    0x73b8ec07_76380400,
    0xc8164081_18324406,
    0xaa042980_63097c8a,
    0x27604e0e_ca9c1c24,
    0x81040046_83000990,
    0x0908540d_10816011,
    0x0c000500_cc0a000e,
    0x6784008b_a0440430,
    0x8b18865e_8a195288,
    0x9cbe8c10_41602e59,
    0x00089800_891c6861,
    0x41900018_089a8100,
    0x640d0505_e4a14007,
    0xff0a4806_0e4d310e,
    0x000b852e_2aa81632,
    0x696c0e20_ca841800,
    0x03905658_16000032,
    0x11248000_1a285120,
    0x0eaa5d52_432618e1,
    0x4500fa7b_ae280fa0,
    0xc044c880_89406408,
    0x24c48424_b1419005,
    0xc1949000_603a1a34,
    0xc106180d_003a8246,
    0x1511e050_99100022,
    0x020a041a_00824057,
    0x444ad813_8930004f,
    0x400510c0_ed228a02,
    0x31018808_01021000,
    0x0708f000_02044600,
    0x22020000_a2008900,
    0x10400042_16100200,
    0x200052f4_02605200,
    0x42021100_82308510,
    0x9a2070e1_80b54308,
    0xfc653500_08012040,
    0x62140286_ab0419c1,
    0x02449085_00440087,
    0x33803207_0a85405c,
    0xc0d0ce20_b8c00400,
    0x0d250508_0080c030,
    0x080c0200_00400a90,
    0x41026421_40006505,
    0x847c0024_00000268,
    0x40498619_de200002,
    0x20010084_40000808,
    0x01c742cd_10108400,
    0x1d8f1968_d52a7038,
    0x81d92ef5_3e12be50,
    0x732e0828_2412cec4,
    0xd41d020c_4b3424ac,
    0x08110097_80002a02,
    0x7d451786_114411c4,
    0x87914000_064949d9,
    0x491444ba_d8c4254c,
    0x15800271_c8001b92,
    0xc200096a_0c000081,
    0xba493021_40024800,
    0x1008e2ac_1c802080,
    0x841400e1_00341004,
    0x10149800_20000020,
    0x54208688_04aa70c2,
    0x20109180_04130c62,
    0x54001c40_02064082,
    0x84802125_e4e90383,
    0xe60944c0_2000e433,
    0x080112da_81260a03,
    0xf8864001_97906901,
    0xa6510a0e_0081e24d,
    0x8441c600_81ec011a,
    0x8741a46f_b62cadb8,
    0x02681161_4b028d54,
    0x043350a0_2057bb60,
    0x01122402_b7b4a8c0,
    0x00c82271_20009ad3,
    0xe1800c8a_809e2081,
    0x40281031_8151b009,
    0x620e69b6_89a52a0e,
    0x4d548085_d1444425,
    0x862dd807_1fb12c75,
    0x226e414e_4841d87c,
    0xed37f80c_9e088200,
    0x08149313_75268c80,
    0x6ea6484e_c8040e32,
    0xba0126c0_66702c4a,
    0x00000000_185dd30c,
    0x00000000_00000000,
    0x05400000_00000000,
    0x03a54f81_81337020,
    0x2344c318_641055ec,
    0x1a090a43_00341462,
    0xa8480102_13a5187b,
    0xe2dd8106_c5440440,
    0x0416b626_2d481af0,
    0x31128032_6e405058,
    0x420a8208_0c0007e4,
    0x87134860_803b4840,
    0xe5290319_3428850d,
    0x5c1825a9_870a2345,
    0x03e85e00_d9c577a6,
    0x41c6cd54_a7000081,
    0x2b0ab860_a2042800,
    0x0e1a08ea_da9e0020,
    0x03768908_11c0427c,
    0x18a80000_01058621,
    0x20220d05_c44846a0,
    0x28978a01_91485422,
    0x31221605_00087898,
    0x06a2fa4e_08804240,
    0x9b042002_92110814,
    0x90105000_06432e52,
    0x20203042_85ba0041,
    0x40802708_05a04f0b,
    0x0600df50_1a930591,
    0x4e800630_3021a202,
    0x8001a004_04c80cc4,
    0x0a020880_d4316000,
    0x00418e18_00281c00,
    0x4b00f210_ca106ad0,
    0x88900220_1506274d,
    0x81504549_82a85a00,
    0x2c088804_80002004,
    0x4ac48001_000508d1,
    0x0a42008e_0062e020,
    0xe0a5090e_6a8c3055,
    0x80b34814_42c42906,
    0x731c0102_b330803e,
    0x09400c20_600d1494,
    0xc094a451_c040301a,
    0xa40c96c2_05c88dca,
    0x011000c8_34040001,
    0x1c5a2428_a9c9550d,
    0x100f7a4d_48370142,
    0x9205317b_452a32b4,
    0x458a68d7_5c44b894,
    0x42081943_2ed15097,
    0x20979840_9d40d202,
    0x00000000_064d5409,
    0x00000000_00000000,
    0x84800000_00000000,
    0x17001c06_04215542,
    0xb9ddff87_61107624,
    0x3c00245d_5c0a659f,
    0x00000000_0059adb0,
    0x009b28d0_00000000,
    0x44080108_02000422,
    0x90288d0a_ac409804,
    0x00310400_e0018700,
    0x10540019_82211794,
    0x40039c02_021a2cb2,
    0x7900080c_88043d60,
    0xcb088640_ba3c1628,
    0x0000001e_90807274,
    0x9c87e188_d8000000,
    0x2791ae64_04124034,
    0x5366408f_e6fbe86b,
    0xb5e4e32b_537feea6,
    0x01228548_0002869f,
    0x20a02116_08004402,
    0x00052000_02040004,
    0x01ac162c_01547e00,
    0x05308c14_10852a84,
    0x906000ca_b943fbc3,
    0x80901200_40326000,
    0x40020054_4c810b30,
    0x02802000_1d6a0029,
    0x150c2610_00048000,
    0x0c24d94d_07018040,
    0x50205001_18502810,
    0x02017080_04d01000,
    0x00000132_21c30108,
    0x05600802_07190088,
    0xf0a10405_4c0e0012,
    0x00000000_00000002,
    0x00000000_00000000,
    0x00000000_00000000,
    0x00800000_00000000,
    0x5a0421bd_035a8e8d,
    0x00000026_11703488,
    0x8804c502_10000000,
    0x25ed147c_f801b815,
    0x1bd70589_1bb0ed60,
    0x0ac50d0c_1a627af3,
    0x63050490_524ae5d1,
    0x16122b57_52440354,
    0x00182949_1101a872,
    0x886c6000_10080948,
    0x39903012_058f916e,
    0x001b8880_4930f840,
    0x00428500_00000000,
    0x7014ea04_98000058,
    0x60005113_611d1628,
    0x00000000_00a71a24,
    0x10187120_03c00000,
    0x89066004_a9270172,
    0x40810900_020cc022,
    0x00000e34_8ca0202d,
    0x11012100_00000000,
    0x0892ec4c_c11a8011,
    0x1806c7ac_85000040,
    0x00108000_0512e03e,
    0x02106d01_80ce4008,
    0x0027011e_08568641,
    0x4e05e032_083d3750,
    0x01400081_048401c0,
    0x00000000_00000000,
    0x00591aa0_00000000,
    0xc8001d48_882443c8,
    0x04049013_72030152,
    0x0d148a10_04008280,
    0x2704a040_02088056,
    0x00000000_4c000000,
    0xa3200000_00000000,
    0xdf002660_a0ae1902,
    0x3ad08121_7b15f010,
    0x48001003_00284180,
    0x00c414cf_8014cc00,
    0x00000001_30202000,
    0x00000000_00000000,
];
/// LIFT: the table has no PDB name.
const FRENCH_CHARS: [bool; 192] = [
    true, true, true, false, false, false, true, true, true, true, true, true, true, true, true, true, false,
    true, true, true, true, false, false, false, false, true, true, true, true, true, false, false, true,
    true, true, false, false, false, true, true, true, true, true, true, true, true, true, true, false, true,
    true, true, true, false, false, false, false, true, true, true, true, true, false, true, false, false,
    false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
    false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
    false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
    false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
    false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
    false, false, false, false, false, true, true, false, false, false, false, false, false, false, false,
    false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
    false, false, false, false, false, false, false, false, false, false, false, false, false, true, false,
    false, false, false, false, false, false,
];
/// LIFT: the table has no PDB name.
const GERMAN_CHARS: [bool; 64] = [
    false, false, false, false, true, false, false, false, false, false, false, false, false, false, false,
    false, false, false, false, false, false, false, true, false, false, false, false, false, true, false,
    false, true, false, false, false, false, true, false, false, false, false, false, false, false, false,
    false, false, false, false, false, false, false, false, false, true, false, false, false, false, false,
    true, false, false, false,
];
/// LIFT: the table has no PDB name.
const BRAZILIAN_PORTUGUESE_CHARS: [bool; 96] = [
    false, false, false, false, false, false, false, false, false, false, true, false, false, false, false,
    false, false, false, false, false, false, false, false, false, false, false, true, false, false, false,
    false, false, true, true, true, true, true, false, false, true, true, true, true, true, true, true, true,
    true, false, true, true, true, true, true, true, false, false, true, true, true, true, false, false,
    false, true, true, true, true, true, false, false, true, true, true, true, true, true, true, true, true,
    false, true, true, true, true, true, true, false, false, true, true, true, true, false, false, false,
];

/// LIFT: the C++ test `(unsigned short)(c - lo) <= span`. The subtraction wraps, as in the C++.
const fn in_span(c: u16, lo: u16, span: u16) -> bool {
    c.wrapping_sub(lo) <= span
}

/// LIFT: the inlined test of a Hangul syllable (U+AC00..=U+D7AF).
const fn is_hangul(c: u16) -> bool {
    in_span(c, 0xac00, 0x2baf)
}

/// LIFT: the inlined test of an ASCII letter.
const fn is_ascii_letter(c: u16) -> bool {
    (c >= b'a' as u16 && c <= b'z' as u16) || in_span(c, b'A' as u16, 25)
}

/// LIFT: the inlined test of a Thai character (U+0E01..=U+0E3A and U+0E3F..=U+0E5B).
const fn is_thai(c: u16) -> bool {
    in_span(c, 0x0e01, 0x39) || in_span(c, 0x0e3f, 0x1c)
}

/// LIFT: the inlined test of hiragana and katakana.
const fn is_kana(c: u16) -> bool {
    (c >= 0x3041 && c <= 0x3093) || in_span(c, 0x30a1, 0x55)
}

/// LIFT: the inlined test of a digit (`c < L'0' || c > L'9'` is false).
const fn is_digit(c: u16) -> bool {
    c >= b'0' as u16 && c <= b'9' as u16
}

/// LIFT: inline. `IsJapaneseKanji` has no PDB name; LobbyDaemon 0x57ab0 inlines it.
fn is_japanese_kanji(c: u16) -> bool {
    let index = usize::from(c.wrapping_sub(0x4e00));
    index <= 0x51fe
        && JAPANESE_KANJI
            .get(index / 64)
            .is_some_and(|w| w & (1 << (index % 64)) != 0)
}

/// LIFT: a test of a table entry. The index can be out of the table; then the result is false.
fn table_has(table: &[bool], c: u16, lo: u16) -> bool {
    c >= lo && table.get(usize::from(c - lo)).copied().unwrap_or(false)
}

/// LIFT: `iswupper` of the Windows CRT.
// ❓ The MSVC CRT uses its own Unicode case table. Rust uses the Unicode case data. The two can differ for rare
// characters.
fn iswupper(c: u16) -> bool {
    char::from_u32(u32::from(c)).is_some_and(char::is_uppercase)
}

/// LIFT: `iswlower` of the Windows CRT. See [`iswupper`].
fn iswlower(c: u16) -> bool {
    char::from_u32(u32::from(c)).is_some_and(char::is_lowercase)
}

impl LobbyLocale {
    /// PDB: `LobbyLocale::GetLanguageType`.
    ///
    /// LIFT: inline. `LobbyDaemon::initialize` (LobbyDaemon 0x9b300) has the `wcscmp` loop over
    /// `LanguageTypeStr`. The test is case-sensitive. A name that is not in the table gives `LANGUAGE_default`.
    #[must_use]
    pub fn get_language_type(str: &str) -> LanguageType {
        LANGUAGE_TYPE_STR
            .iter()
            .position(|name| *name == str)
            .and_then(|i| i32::try_from(i).ok())
            .map_or(LanguageType::LANGUAGE_DEFAULT, LanguageType)
    }

    /// PDB: `LobbyLocale::CreateLocale`.
    ///
    /// LIFT: inline. `LobbyDaemon::initialize` (LobbyDaemon 0x9b300) has the range check. The result is `None`
    /// for a language out of range.
    #[must_use]
    pub fn create_locale(language: LanguageType) -> Option<Self> {
        if usize::try_from(language.0).is_ok_and(|l| l < LanguageType::LANGUAGE_MAX) {
            Some(Self { language })
        } else {
            tracing::error!(
                language = language.0,
                "[locale], create locale fail; unknown language type"
            );
            None
        }
    }

    /// The language of the locale.
    #[must_use]
    pub const fn language(&self) -> LanguageType {
        self.language
    }

    /// PDB: `LobbyLocale::IsAllowedChar` (LobbyDaemon 0x57ab0).
    #[must_use]
    pub fn is_allowed_char(
        &self,
        c: u16,
        enable_numeric_for_name: bool,
        forbidden_characters_for_name: Option<&[u16]>,
    ) -> bool {
        if is_ascii_letter(c) || (enable_numeric_for_name && in_span(c, b'0' as u16, 9)) {
            return true;
        }
        if let Some(forbidden) = forbidden_characters_for_name {
            // The C++ uses `wcslen`: the list ends at the first zero.
            if forbidden.iter().take_while(|&&f| f != 0).any(|&f| f == c) {
                return false;
            }
        }
        match self.language {
            LanguageType::LANGUAGE_DEFAULT | LanguageType::LANGUAGE_KOREAN => is_hangul(c),
            LanguageType::LANGUAGE_JAPANESE => is_kana(c) || is_japanese_kanji(c),
            LanguageType::LANGUAGE_CHINESES | LanguageType::LANGUAGE_CHINESET => in_span(c, 0x4e00, 0x51ff),
            LanguageType::LANGUAGE_RUSSIAN => in_span(c, 0x0400, 0xff),
            LanguageType::LANGUAGE_FRENCH => table_has(&FRENCH_CHARS, c, 0xc0),
            LanguageType::LANGUAGE_GERMAN => table_has(&GERMAN_CHARS, c, 0xc0),
            LanguageType::LANGUAGE_THAI => is_thai(c),
            LanguageType::LANGUAGE_VIETNAMESE => is_vietnamese(c),
            LanguageType::LANGUAGE_BPORTUGUESE => table_has(&BRAZILIAN_PORTUGUESE_CHARS, c, 0xa0),
            _ => false,
        }
    }

    /// PDB: `LobbyLocale::GetLanguageTypeOfChar` (LobbyDaemon 0x57d20).
    #[must_use]
    pub fn get_language_type_of_char(c: u16) -> LanguageType {
        if is_hangul(c) {
            return LanguageType::LANGUAGE_KOREAN;
        }
        if is_ascii_letter(c) {
            return LanguageType::LANGUAGE_ENGLISH;
        }
        if is_vietnamese(c) {
            return LanguageType::LANGUAGE_VIETNAMESE;
        }
        if is_kana(c) {
            return LanguageType::LANGUAGE_JAPANESE;
        }
        if in_span(c, 0x4e00, 0x51ff) {
            return LanguageType::LANGUAGE_CHINESES;
        }
        if in_span(c, 0x0400, 0xff) {
            return LanguageType::LANGUAGE_RUSSIAN;
        }
        if table_has(&FRENCH_CHARS, c, 0xc0) {
            return LanguageType::LANGUAGE_FRENCH;
        }
        if table_has(&GERMAN_CHARS, c, 0xc0) {
            return LanguageType::LANGUAGE_GERMAN;
        }
        if is_thai(c) {
            return LanguageType::LANGUAGE_THAI;
        }
        if table_has(&BRAZILIAN_PORTUGUESE_CHARS, c, 0xa0) {
            return LanguageType::LANGUAGE_BPORTUGUESE;
        }
        LanguageType::LANGUAGE_DEFAULT
    }

    /// PDB: `LobbyLocale::IsMonolingualString` (LobbyDaemon 0x57eb0). `str` is the C++ `str` and `strLen`.
    #[must_use]
    pub fn is_monolingual_string(str: &[u16], lcset: &LobbyLocaleSet) -> bool {
        let mut rest = str.iter().copied();
        // Skip the digits and spaces at the start.
        let first = loop {
            match rest.next() {
                None | Some(0) => return false,
                Some(c) if is_digit(c) || c == u16::from(b' ') => {}
                Some(c) => break c,
            }
        };
        let language = Self::get_language_type_of_char(first);
        if language == LanguageType::LANGUAGE_DEFAULT {
            return false;
        }
        let vietnamese = lcset.has(LanguageType::LANGUAGE_VIETNAMESE);
        let viet_or_english =
            |l: LanguageType| l == LanguageType::LANGUAGE_VIETNAMESE || l == LanguageType::LANGUAGE_ENGLISH;
        for c in rest {
            if c == 0 {
                return false;
            }
            if is_digit(c) || c == u16::from(b' ') {
                continue;
            }
            let next = Self::get_language_type_of_char(c);
            if !vietnamese {
                if next != language {
                    return false;
                }
            } else if !viet_or_english(language) || !viet_or_english(next) {
                return false;
            }
        }
        true
    }

    /// PDB: `LobbyLocale::IsSentenceCase` (LobbyDaemon 0x57fc0). `str` is the C++ `str` and `strLen`.
    #[must_use]
    pub fn is_sentence_case(str: &[u16]) -> bool {
        let Some((&first, rest)) = str.split_first() else {
            return false;
        };
        if is_hangul(first) || is_thai(first) {
            return true;
        }
        if !iswupper(first) {
            return false;
        }
        let mut upper = false;
        for &c in rest {
            if c == 0 {
                return false;
            }
            if c == u16::from(b' ') {
                upper = true;
            } else if !is_digit(c) && !Self::is_wupper_not_applied(c) {
                let valid = if upper {
                    upper = false;
                    iswupper(c)
                } else {
                    iswlower(c)
                };
                if !valid {
                    return false;
                }
            }
        }
        true
    }

    /// PDB: `LobbyLocale::IsWupperNotApplied` (LobbyDaemon 0x580e0).
    #[must_use]
    pub const fn is_wupper_not_applied(c: u16) -> bool {
        is_hangul(c) || is_thai(c)
    }

    /// PDB: `LobbyLocale::GetThaiCharType`.
    ///
    /// LIFT: inline at LobbyDaemon 0x58120. BUG(fixed): 0x58159 has a wrong range check. The lift reads the table
    /// only inside its bounds.
    #[must_use]
    pub fn get_thai_char_type(c: u16) -> ThaiCharType {
        THAI_CHAR_TYPES
            .get(usize::from(c.wrapping_sub(0x0e00)))
            .copied()
            .unwrap_or(ThaiCharType::TYPE_NONE)
    }

    /// PDB: `LobbyLocale::GetNextThaiCell` (LobbyDaemon 0x58120). Gives the count of units in the first cell.
    pub fn get_next_thai_cell(str: &[u16], mut cell: Option<&mut ThaiCell>) -> usize {
        let Some(&first) = str.first() else {
            return 0;
        };
        if let Some(cell) = cell.as_deref_mut() {
            *cell = ThaiCell::default();
        }
        let mut count = 0;
        let mut ty = Self::get_thai_char_type(first);
        loop {
            if let Some(cell) = cell.as_deref_mut() {
                let ch = str[count];
                match THAI_CHAR_LEVELS[usize::from(ty.0)] {
                    0 => cell.base = ch,
                    -1 | 1 => cell.hilo = ch,
                    2 => cell.top = ch,
                    3 => {
                        if cell.hilo != 0 {
                            cell.top = ch;
                        } else {
                            cell.hilo = ch;
                        }
                    }
                    _ => {}
                }
            }
            count += 1;
            let Some(&next) = str.get(count) else {
                break;
            };
            let previous = ty;
            ty = Self::get_thai_char_type(next);
            if THAI_CHAR_OPS[usize::from(previous.0)][usize::from(ty.0)] != CP {
                break;
            }
        }
        count
    }

    /// PDB: `LobbyLocale::GetVietVowelType` (LobbyDaemon 0x58260).
    #[must_use]
    pub const fn get_viet_vowel_type(ch: u16) -> VietVowelType {
        match ch {
            0x41 => VietVowelType::VIETVOWEL_TYPE_CAPITAL_LETTER_A,
            0x45 => VietVowelType::VIETVOWEL_TYPE_CAPITAL_LETTER_E,
            0x49 => VietVowelType::VIETVOWEL_TYPE_CAPITAL_LETTER_I,
            0x4f => VietVowelType::VIETVOWEL_TYPE_CAPITAL_LETTER_O,
            0x55 => VietVowelType::VIETVOWEL_TYPE_CAPITAL_LETTER_U,
            0x59 => VietVowelType::VIETVOWEL_TYPE_CAPITAL_LETTER_Y,
            0x61 => VietVowelType::VIETVOWEL_TYPE_SMALL_LETTER_A,
            0x65 => VietVowelType::VIETVOWEL_TYPE_SMALL_LETTER_E,
            0x69 => VietVowelType::VIETVOWEL_TYPE_SMALL_LETTER_I,
            0x6f => VietVowelType::VIETVOWEL_TYPE_SMALL_LETTER_O,
            0x75 => VietVowelType::VIETVOWEL_TYPE_SMALL_LETTER_U,
            0x79 => VietVowelType::VIETVOWEL_TYPE_SMALL_LETTER_Y,
            0x00c2 => VietVowelType::VIETVOWEL_TYPE_CAPITAL_LETTER_A_CIRCUMFLEX,
            0x00ca => VietVowelType::VIETVOWEL_TYPE_CAPITAL_LETTER_E_CIRCUMFLEX,
            0x00d4 => VietVowelType::VIETVOWEL_TYPE_CAPITAL_LETTER_O_CIRCUMFLEX,
            0x00e2 => VietVowelType::VIETVOWEL_TYPE_SMALL_LETTER_A_CIRCUMFLEX,
            0x00ea => VietVowelType::VIETVOWEL_TYPE_SMALL_LETTER_E_CIRCUMFLEX,
            0x00f4 => VietVowelType::VIETVOWEL_TYPE_SMALL_LETTER_O_CIRCUMFLEX,
            0x0102 => VietVowelType::VIETVOWEL_TYPE_CAPITAL_LETTER_A_BREVE,
            0x0103 => VietVowelType::VIETVOWEL_TYPE_SMALL_LETTER_A_BREVE,
            0x01a0 => VietVowelType::VIETVOWEL_TYPE_CAPITAL_LETTER_O_HORN,
            0x01a1 => VietVowelType::VIETVOWEL_TYPE_SMALL_LETTER_O_HORN,
            0x01af => VietVowelType::VIETVOWEL_TYPE_CAPITAL_LETTER_U_HORN,
            0x01b0 => VietVowelType::VIETVOWEL_TYPE_SMALL_LETTER_U_HORN,
            _ => VietVowelType::VIETVOWEL_TYPE_NONE,
        }
    }

    /// PDB: `LobbyLocale::GetVietToneMarkType` (LobbyDaemon 0x58460).
    #[must_use]
    pub const fn get_viet_tone_mark_type(ch: u16) -> VietToneMarkType {
        match ch {
            0x0300 => VietToneMarkType::VIETTONEMARK_TYPE_GRAVEACCENT,
            0x0301 => VietToneMarkType::VIETTONEMARK_TYPE_ACUTEACCENT,
            0x0303 => VietToneMarkType::VIETTONEMARK_TYPE_TILDE,
            0x0309 => VietToneMarkType::VIETTONEMARK_TYPE_HOOKABOVE,
            0x0323 => VietToneMarkType::VIETTONEMARK_TYPE_DOTBELOW,
            _ => VietToneMarkType::VIETTONEMARK_TYPE_NONE,
        }
    }

    /// PDB: `LobbyLocale::GetNextVietCell`.
    ///
    /// LIFT: the PDB gives no RVA. LobbyDaemon 0x58562 inlines it.
    pub fn get_next_viet_cell(str: &[u16], cell: &mut VietCell) -> usize {
        let Some(&first) = str.first() else {
            return 0;
        };
        cell.base = first;
        match str.get(1) {
            Some(&second)
                if Self::get_viet_vowel_type(first) != VietVowelType::VIETVOWEL_TYPE_NONE
                    && Self::get_viet_tone_mark_type(second) != VietToneMarkType::VIETTONEMARK_TYPE_NONE =>
            {
                cell.top = second;
                2
            }
            _ => 1,
        }
    }

    /// PDB: `LobbyLocale::GetStringLengthWithCellCombination` (LobbyDaemon 0x584a0). Gives the count of cells.
    /// A Thai cell with SARA AM (U+0E33) counts 2.
    #[must_use]
    pub fn get_string_length_with_cell_combination(str: &[u16]) -> i32 {
        let mut length = 0;
        let mut i = 0;
        while i < str.len() {
            let mut width = 1;
            let c = str[i];
            let count = if (0x0e01..=0x0e3a).contains(&c) || (0x0e3f..=0x0e5b).contains(&c) {
                let mut cell = ThaiCell::default();
                let count = Self::get_next_thai_cell(&str[i..], Some(&mut cell));
                if cell.hilo == 0x0e33 {
                    width = 2;
                }
                count
            } else if is_vietnamese(c) {
                let mut cell = VietCell::default();
                Self::get_next_viet_cell(&str[i..], &mut cell)
            } else {
                1
            };
            if count == 0 {
                return length;
            }
            length += width;
            i += count;
        }
        length
    }
}

/// PDB: `IsVietnamese` (LobbyDaemon 0x585d0).
#[must_use]
pub const fn is_vietnamese(ch: u16) -> bool {
    matches!(
        ch,
        0x41..=0x5a
            | 0x61..=0x7a
            | 0x00c0..=0x00c3
            | 0x00c8..=0x00ca
            | 0x00cc
            | 0x00cd
            | 0x00d2..=0x00d5
            | 0x00d9
            | 0x00da
            | 0x00dd
            | 0x00e0..=0x00e3
            | 0x00e8..=0x00ea
            | 0x00ec
            | 0x00ed
            | 0x00f2..=0x00f5
            | 0x00f9
            | 0x00fa
            | 0x00fd
            | 0x0102
            | 0x0103
            | 0x0110
            | 0x0111
            | 0x0128
            | 0x0129
            | 0x0168
            | 0x0169
            | 0x01a0
            | 0x01a1
            | 0x01af
            | 0x01b0
            | 0x0300
            | 0x0301
            | 0x0303
            | 0x0309
            | 0x0323
            // BUG: LobbyDaemon 0x585d0 has 0xaea7, not 0x1ea7. The set keeps the original values.
            | 0xaea7
            | 0x1ea0..=0x1ea6
            | 0x1ea8..=0x1ef9
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn locale(l: LanguageType) -> LobbyLocale {
        LobbyLocale::create_locale(l).unwrap()
    }

    fn set(langs: &[LanguageType]) -> LobbyLocaleSet {
        let mut s = LobbyLocaleSet::default();
        for &l in langs {
            s.locales.push(LobbyLocale::create_locale(l));
            s.languages[usize::try_from(l.0).unwrap()] = true;
        }
        s
    }

    #[test]
    fn get_language_type_each_name() {
        for (i, name) in LANGUAGE_TYPE_STR.iter().enumerate() {
            assert_eq!(
                LobbyLocale::get_language_type(name),
                LanguageType(i32::try_from(i).unwrap())
            );
        }
        // `wcscmp` is case-sensitive. An unknown name gives `LANGUAGE_default`.
        assert_eq!(
            LobbyLocale::get_language_type("Korean"),
            LanguageType::LANGUAGE_DEFAULT
        );
        assert_eq!(
            LobbyLocale::get_language_type("klingon"),
            LanguageType::LANGUAGE_DEFAULT
        );
        assert_eq!(LobbyLocale::get_language_type(""), LanguageType::LANGUAGE_DEFAULT);
    }

    #[test]
    fn initialize_makes_one_locale_for_each_token() {
        use LanguageType as L;
        let got = LobbyLocaleSet::initialize(";korean;;thai;klingon;korean;").unwrap();
        let want = [
            L::LANGUAGE_KOREAN,
            L::LANGUAGE_THAI,
            L::LANGUAGE_DEFAULT,
            L::LANGUAGE_KOREAN,
        ];
        assert_eq!(got.locales, want.map(LobbyLocale::create_locale).to_vec());
        let mut languages = [false; LanguageType::LANGUAGE_MAX];
        for l in want {
            languages[usize::try_from(l.0).unwrap()] = true;
        }
        assert_eq!(got.languages, languages);
        assert_eq!(
            LobbyLocaleSet::initialize("default").unwrap(),
            set(&[L::LANGUAGE_DEFAULT])
        );
    }

    #[test]
    fn initialize_with_no_token_fails() {
        for text in ["", ";", ";;;"] {
            assert_eq!(
                LobbyLocaleSet::initialize(text),
                Err(LocaleSetError::NoSupportLanguage)
            );
        }
    }

    #[test]
    fn create_locale_out_of_range_gives_none() {
        assert_eq!(LobbyLocale::create_locale(LanguageType(12)), None);
        assert_eq!(LobbyLocale::create_locale(LanguageType(-1)), None);
        assert_eq!(
            locale(LanguageType::LANGUAGE_THAI).language(),
            LanguageType::LANGUAGE_THAI
        );
    }

    #[test]
    fn is_allowed_char_ascii_and_digit() {
        let l = locale(LanguageType::LANGUAGE_RUSSIAN);
        assert!(l.is_allowed_char(u16::from(b'a'), false, None));
        assert!(l.is_allowed_char(u16::from(b'Z'), false, Some(&w("Z"))));
        assert!(!l.is_allowed_char(u16::from(b'5'), false, None));
        assert!(l.is_allowed_char(u16::from(b'5'), true, None));
    }

    #[test]
    fn is_allowed_char_forbidden_list_stops_at_zero() {
        let l = locale(LanguageType::LANGUAGE_KOREAN);
        assert!(!l.is_allowed_char(0xac00, false, Some(&[0xac00])));
        assert!(l.is_allowed_char(0xac00, false, Some(&[0, 0xac00])));
    }

    #[test]
    fn is_allowed_char_each_language() {
        let cases: [(LanguageType, u16, u16); 12] = [
            (LanguageType::LANGUAGE_DEFAULT, 0xd7af, 0xd7b0),
            (LanguageType::LANGUAGE_KOREAN, 0xac00, 0xabff),
            (LanguageType::LANGUAGE_ENGLISH, u16::from(b'q'), 0xac00),
            (LanguageType::LANGUAGE_JAPANESE, 0x3041, 0x3094),
            (LanguageType::LANGUAGE_CHINESES, 0x9fff, 0xa000),
            (LanguageType::LANGUAGE_CHINESET, 0x4e00, 0x4dff),
            (LanguageType::LANGUAGE_RUSSIAN, 0x04ff, 0x0500),
            (LanguageType::LANGUAGE_FRENCH, 0xc0, 0xc3),
            (LanguageType::LANGUAGE_GERMAN, 0xc4, 0xc0),
            (LanguageType::LANGUAGE_THAI, 0x0e5b, 0x0e3b),
            (LanguageType::LANGUAGE_VIETNAMESE, 0x1ea0, 0x1ea7),
            (LanguageType::LANGUAGE_BPORTUGUESE, 0xaa, 0xa0),
        ];
        for (lang, yes, no) in cases {
            let l = locale(lang);
            assert!(l.is_allowed_char(yes, false, None), "{lang:?} {yes:#x}");
            assert!(!l.is_allowed_char(no, false, None), "{lang:?} {no:#x}");
        }
    }

    #[test]
    fn is_allowed_char_japanese_kana_and_kanji() {
        let l = locale(LanguageType::LANGUAGE_JAPANESE);
        assert!(l.is_allowed_char(0x30f6, false, None));
        assert!(!l.is_allowed_char(0x30f7, false, None));
        // U+4E00 has bit 0 of the first word set.
        assert!(l.is_allowed_char(0x4e00, false, None));
        // U+4E02 has bit 2 of the first word clear.
        assert!(!l.is_allowed_char(0x4e02, false, None));
        // The kanji test stops at U+4E00 + 0x51FE.
        assert!(!l.is_allowed_char(0x4e00 + 0x51ff, false, None));
    }

    #[test]
    fn get_language_type_of_char_each_result() {
        let cases = [
            (0xac00, LanguageType::LANGUAGE_KOREAN),
            (u16::from(b'a'), LanguageType::LANGUAGE_ENGLISH),
            (0x1ea0, LanguageType::LANGUAGE_VIETNAMESE),
            (0x30a1, LanguageType::LANGUAGE_JAPANESE),
            (0x4e00, LanguageType::LANGUAGE_CHINESES),
            (0x0410, LanguageType::LANGUAGE_RUSSIAN),
            (0xc6, LanguageType::LANGUAGE_FRENCH),
            (0xc4, LanguageType::LANGUAGE_GERMAN),
            (0x0e01, LanguageType::LANGUAGE_THAI),
            (0xaa, LanguageType::LANGUAGE_BPORTUGUESE),
            (u16::from(b'1'), LanguageType::LANGUAGE_DEFAULT),
        ];
        for (c, lang) in cases {
            assert_eq!(LobbyLocale::get_language_type_of_char(c), lang, "{c:#x}");
        }
    }

    #[test]
    fn is_monolingual_string_branches() {
        let ko = set(&[LanguageType::LANGUAGE_KOREAN]);
        // Empty, or only digits and spaces.
        assert!(!LobbyLocale::is_monolingual_string(&[], &ko));
        assert!(!LobbyLocale::is_monolingual_string(&w("12 3"), &ko));
        // A zero in the lead part.
        assert!(!LobbyLocale::is_monolingual_string(&[u16::from(b'1'), 0], &ko));
        // The first letter has no language.
        assert!(!LobbyLocale::is_monolingual_string(&w("1_a"), &ko));
        // A zero after the first letter.
        assert!(!LobbyLocale::is_monolingual_string(&[u16::from(b'a'), 0], &ko));
        assert!(LobbyLocale::is_monolingual_string(&w("1 ab 2c"), &ko));
        assert!(!LobbyLocale::is_monolingual_string(
            &[u16::from(b'a'), 0xac00],
            &ko
        ));
    }

    #[test]
    fn is_monolingual_string_vietnamese_mixes_english() {
        let vi = set(&[LanguageType::LANGUAGE_VIETNAMESE]);
        assert!(LobbyLocale::is_monolingual_string(
            &[0x1ea0, u16::from(b'b')],
            &vi
        ));
        assert!(!LobbyLocale::is_monolingual_string(&[0xac00, 0xac01], &vi));
        assert!(!LobbyLocale::is_monolingual_string(&[0x1ea0, 0xac00], &vi));
    }

    #[test]
    fn is_sentence_case_branches() {
        assert!(!LobbyLocale::is_sentence_case(&[]));
        assert!(LobbyLocale::is_sentence_case(&[0xac00, u16::from(b'A')]));
        assert!(LobbyLocale::is_sentence_case(&[0x0e01]));
        assert!(!LobbyLocale::is_sentence_case(&w("abc")));
        assert!(LobbyLocale::is_sentence_case(&w("Abc De1")));
        assert!(!LobbyLocale::is_sentence_case(&w("AbC")));
        assert!(!LobbyLocale::is_sentence_case(&w("Ab de")));
        assert!(!LobbyLocale::is_sentence_case(&[u16::from(b'A'), 0]));
        assert!(LobbyLocale::is_sentence_case(&[u16::from(b'A'), 0xac00]));
    }

    #[test]
    fn is_wupper_not_applied_hangul_and_thai() {
        assert!(LobbyLocale::is_wupper_not_applied(0xac00));
        assert!(LobbyLocale::is_wupper_not_applied(0x0e3f));
        assert!(!LobbyLocale::is_wupper_not_applied(u16::from(b'a')));
    }

    #[test]
    fn get_thai_char_type_out_of_table_is_none() {
        assert_eq!(LobbyLocale::get_thai_char_type(0x0e01), ThaiCharType::TYPE_CONS);
        assert_eq!(LobbyLocale::get_thai_char_type(0x0e60), ThaiCharType::TYPE_NONE);
        assert_eq!(LobbyLocale::get_thai_char_type(0x0dff), ThaiCharType::TYPE_NONE);
    }

    #[test]
    fn get_next_thai_cell_composes_levels() {
        assert_eq!(LobbyLocale::get_next_thai_cell(&[], None), 0);
        // KO KAI + SARA AM: SARA AM goes to `hilo`.
        let mut cell = ThaiCell::default();
        assert_eq!(
            LobbyLocale::get_next_thai_cell(&[0x0e01, 0x0e33, 0x0e01], Some(&mut cell)),
            2
        );
        assert_eq!(
            cell,
            ThaiCell {
                base: 0x0e01,
                hilo: 0x0e33,
                top: 0
            }
        );
        // KO KAI + MAI EK (tone, level 2) goes to `top`.
        assert_eq!(
            LobbyLocale::get_next_thai_cell(&[0x0e01, 0x0e48], Some(&mut cell)),
            2
        );
        assert_eq!(
            cell,
            ThaiCell {
                base: 0x0e01,
                hilo: 0,
                top: 0x0e48
            }
        );
        // Two consonants are two cells.
        assert_eq!(LobbyLocale::get_next_thai_cell(&[0x0e01, 0x0e02], None), 1);
    }

    #[test]
    fn get_next_thai_cell_level_three_fills_hilo_then_top() {
        // KO KAI + SARA I (AV1, level 1) + THANTHAKHAT (AD2, level 3).
        let mut cell = ThaiCell::default();
        LobbyLocale::get_next_thai_cell(&[0x0e01, 0x0e34, 0x0e4c], Some(&mut cell));
        assert_eq!(
            cell,
            ThaiCell {
                base: 0x0e01,
                hilo: 0x0e34,
                top: 0x0e4c
            }
        );
    }

    #[test]
    fn get_viet_types() {
        assert_eq!(
            LobbyLocale::get_viet_vowel_type(0x01b0),
            VietVowelType::VIETVOWEL_TYPE_SMALL_LETTER_U_HORN
        );
        assert_eq!(
            LobbyLocale::get_viet_vowel_type(u16::from(b'b')),
            VietVowelType::VIETVOWEL_TYPE_NONE
        );
        assert_eq!(
            LobbyLocale::get_viet_tone_mark_type(0x0309),
            VietToneMarkType::VIETTONEMARK_TYPE_HOOKABOVE
        );
        assert_eq!(
            LobbyLocale::get_viet_tone_mark_type(0x0302),
            VietToneMarkType::VIETTONEMARK_TYPE_NONE
        );
    }

    #[test]
    fn get_next_viet_cell_joins_vowel_and_tone() {
        let mut cell = VietCell::default();
        assert_eq!(LobbyLocale::get_next_viet_cell(&[], &mut cell), 0);
        assert_eq!(
            LobbyLocale::get_next_viet_cell(&[u16::from(b'a'), 0x0301], &mut cell),
            2
        );
        assert_eq!(
            cell,
            VietCell {
                base: u16::from(b'a'),
                top: 0x0301
            }
        );
        assert_eq!(
            LobbyLocale::get_next_viet_cell(&[u16::from(b'b'), 0x0301], &mut cell),
            1
        );
        assert_eq!(LobbyLocale::get_next_viet_cell(&[u16::from(b'a')], &mut cell), 1);
    }

    #[test]
    fn get_string_length_with_cell_combination_counts_cells() {
        assert_eq!(LobbyLocale::get_string_length_with_cell_combination(&[]), 0);
        // SARA AM counts 2.
        assert_eq!(
            LobbyLocale::get_string_length_with_cell_combination(&[0x0e01, 0x0e33]),
            2
        );
        assert_eq!(
            LobbyLocale::get_string_length_with_cell_combination(&[0x0e01, 0x0e48]),
            1
        );
        assert_eq!(
            LobbyLocale::get_string_length_with_cell_combination(&[u16::from(b'a'), 0x0301, 0xac00]),
            2
        );
    }

    #[test]
    fn is_vietnamese_keeps_the_original_set() {
        assert!(is_vietnamese(u16::from(b'Q')));
        assert!(is_vietnamese(0x0111));
        assert!(!is_vietnamese(0x00c4));
        assert!(!is_vietnamese(0x1ea7));
        assert!(is_vietnamese(0xaea7));
        assert!(is_vietnamese(0x1ef9));
        assert!(!is_vietnamese(0x1efa));
    }
}
