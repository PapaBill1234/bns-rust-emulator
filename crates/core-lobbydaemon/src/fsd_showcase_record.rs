//! The showcase record of the FSD log. C++ file: `FsdShowcaseRecord.cpp`.

use bloodlib::fsd_decomposer::{Fsd, FsdDecomposer};

/// PDB: `FsdShowcaseRecord` (sizeof 0x1B8).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "caller of DecomposeShowcaseFsd not lifted")
)]
pub(crate) struct FsdShowcaseRecord {
    /// PDB: `race`.
    pub(crate) race: i8,
    /// PDB: `sex`.
    pub(crate) sex: i8,
    /// PDB: `job`.
    pub(crate) job: i8,
    /// PDB: `appearance`.
    pub(crate) appearance: [i8; 92],
    /// PDB: `name`.
    pub(crate) name: [u16; FsdShowcaseRecord::NAME_MAXLEN + 1],
    /// PDB: `title`.
    pub(crate) title: [u16; FsdShowcaseRecord::TITLE_MAXLEN + 1],
    /// PDB: `geo_zone`.
    pub(crate) geo_zone: i32,
    /// PDB: `x`.
    pub(crate) x: i16,
    /// PDB: `y`.
    pub(crate) y: i16,
    /// PDB: `z`.
    pub(crate) z: i16,
    /// PDB: `level`.
    pub(crate) level: i8,
    /// PDB: `exp`.
    pub(crate) exp: i32,
    /// PDB: `hp`.
    pub(crate) hp: i32,
    /// PDB: `fp`.
    pub(crate) fp: i16,
    /// PDB: `money`.
    pub(crate) money: i64,
    /// PDB: `equip_hand`.
    pub(crate) equip_hand: i32,
    /// PDB: `equip_hand_level`.
    pub(crate) equip_hand_level: i8,
    /// PDB: `equip_hand_alt`.
    pub(crate) equip_hand_alt: i32,
    /// PDB: `equip_body`.
    pub(crate) equip_body: i32,
    /// PDB: `equip_body_custom1` to `equip_body_custom8`.
    ///
    /// LIFT: one array for the 8 C++ fields. Index 0 is `equip_body_custom1`.
    pub(crate) equip_body_custom: [i8; 8],
    /// PDB: `equip_ear`.
    pub(crate) equip_ear: i32,
    /// PDB: `equip_eye`.
    pub(crate) equip_eye: i32,
    /// PDB: `equip_eye_custom1` to `equip_eye_custom3`.
    ///
    /// LIFT: one array for the 3 C++ fields. Index 0 is `equip_eye_custom1`.
    pub(crate) equip_eye_custom: [i8; 3],
    /// PDB: `equip_head`.
    pub(crate) equip_head: i32,
    /// PDB: `equip_head_custom1` to `equip_head_custom3`.
    ///
    /// LIFT: one array for the 3 C++ fields. Index 0 is `equip_head_custom1`.
    pub(crate) equip_head_custom: [i8; 3],
    /// PDB: `equip_body_attach`.
    pub(crate) equip_body_attach: i32,
    /// PDB: `equip_body_attach_custom1` to `equip_body_attach_custom3`.
    ///
    /// LIFT: one array for the 3 C++ fields. Index 0 is `equip_body_attach_custom1`.
    pub(crate) equip_body_attach_custom: [i8; 3],
    /// PDB: `equip_body_guild_id`.
    pub(crate) equip_body_guild_id: u64,
    /// PDB: `equip_hand_appearance_item`.
    pub(crate) equip_hand_appearance_item: i32,
    /// PDB: `equip_hand_appearance_item_level`.
    pub(crate) equip_hand_appearance_item_level: i8,
    /// PDB: `equip_pet_1`.
    pub(crate) equip_pet_1: i32,
    /// PDB: `equip_pet_2`.
    pub(crate) equip_pet_2: i32,
    /// PDB: `equip_pet_1_appearance_item`.
    pub(crate) equip_pet_1_appearance_item: i32,
    /// PDB: `equip_pet_2_appearance_item`.
    pub(crate) equip_pet_2_appearance_item: i32,
    /// PDB: `masteryLevel`.
    pub(crate) mastery_level: i8,
    /// PDB: `daily_challenge_quest_count`.
    pub(crate) daily_challenge_quest_count: i8,
    /// PDB: `weekly_challenge_quest_count`.
    pub(crate) weekly_challenge_quest_count: i8,
    /// PDB: `craft_union_1_type`.
    pub(crate) craft_union_1_type: i8,
    /// PDB: `craft_union_1_exp`.
    pub(crate) craft_union_1_exp: i16,
    /// PDB: `craft_union_2_type`.
    pub(crate) craft_union_2_type: i8,
    /// PDB: `craft_union_2_exp`.
    pub(crate) craft_union_2_exp: i16,
    /// PDB: `daily_challenge_reward_taken_count`.
    pub(crate) daily_challenge_reward_taken_count: i8,
    /// PDB: `weekly_challenge_reward_taken_count`.
    pub(crate) weekly_challenge_reward_taken_count: i8,
    /// PDB: `equip_badge_gear_score`.
    pub(crate) equip_badge_gear_score: i32,
    /// PDB: `equip_badge_appearance_item`.
    pub(crate) equip_badge_appearance_item: i32,
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "caller of DecomposeShowcaseFsd not lifted")
)]
impl FsdShowcaseRecord {
    /// PDB: `FsdShowcaseRecord::NAME_MAXLEN`.
    pub(crate) const NAME_MAXLEN: usize = 32;
    /// PDB: `FsdShowcaseRecord::TITLE_MAXLEN`.
    pub(crate) const TITLE_MAXLEN: usize = 64;

    /// LIFT: no PDB name. A record with all values 0. The C++ caller gives the record.
    pub(crate) const fn new() -> Self {
        Self {
            race: 0,
            sex: 0,
            job: 0,
            appearance: [0; 92],
            name: [0; Self::NAME_MAXLEN + 1],
            title: [0; Self::TITLE_MAXLEN + 1],
            geo_zone: 0,
            x: 0,
            y: 0,
            z: 0,
            level: 0,
            exp: 0,
            hp: 0,
            fp: 0,
            money: 0,
            equip_hand: 0,
            equip_hand_level: 0,
            equip_hand_alt: 0,
            equip_body: 0,
            equip_body_custom: [0; 8],
            equip_ear: 0,
            equip_eye: 0,
            equip_eye_custom: [0; 3],
            equip_head: 0,
            equip_head_custom: [0; 3],
            equip_body_attach: 0,
            equip_body_attach_custom: [0; 3],
            equip_body_guild_id: 0,
            equip_hand_appearance_item: 0,
            equip_hand_appearance_item_level: 0,
            equip_pet_1: 0,
            equip_pet_2: 0,
            equip_pet_1_appearance_item: 0,
            equip_pet_2_appearance_item: 0,
            mastery_level: 0,
            daily_challenge_quest_count: 0,
            weekly_challenge_quest_count: 0,
            craft_union_1_type: 0,
            craft_union_1_exp: 0,
            craft_union_2_type: 0,
            craft_union_2_exp: 0,
            daily_challenge_reward_taken_count: 0,
            weekly_challenge_reward_taken_count: 0,
            equip_badge_gear_score: 0,
            equip_badge_appearance_item: 0,
        }
    }
}

impl Default for FsdShowcaseRecord {
    fn default() -> Self {
        Self::new()
    }
}

// LIFT: helper. Writes a value that a `Get*` call read. `None` (a read fail) gives false, as `ok == false` in
// 0x2e0b0.
fn put<T>(field: &mut T, value: Option<T>) -> bool {
    let Some(v) = value else {
        return false;
    };
    *field = v;
    true
}

/// PDB: `DecomposeShowcaseFsd` (LobbyDaemon 0x2e0b0).
///
/// Reads the fields of the FSD record `fsd` into `out`. Each symbol (0x00 to 0x39) names one field of `out`.
/// Returns false if the record is not valid, a symbol is unknown, or a value cannot be read. The fields that
/// the function read before the fail keep their new values.
///
/// LIFT: the C++ gets the size as a `short`. A slice longer than `i16::MAX` gives false (`Fsd::new`).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "caller of DecomposeShowcaseFsd not lifted")
)]
pub(crate) fn decompose_showcase_fsd(fsd: &[u8], out: &mut FsdShowcaseRecord) -> bool {
    let Some(mut d) = Fsd::new(fsd).and_then(FsdDecomposer::initialize) else {
        return false;
    };
    // LIFT: `d._ptr.GetRepeat()` (0x2e0b0). The bloodlib `FsdDecomposer` keeps `FsdPointer::_repeat` private.
    // This value follows it: `decompose` takes 1 from it for each item, and a new field sets it to `repeat()`.
    let mut ptr_repeat: i32 = 0;
    loop {
        if ptr_repeat > 0 {
            ptr_repeat -= 1;
        }
        if !d.decompose() {
            return true;
        }
        if ptr_repeat <= 0 {
            ptr_repeat = d.repeat();
        }
        let ok = match d.symbol() {
            0x00 => put(&mut out.race, d.get_byte()),
            0x01 => put(&mut out.sex, d.get_byte()),
            0x02 => put(&mut out.job, d.get_byte()),
            0x03 => {
                let index = usize::try_from(d.repeat().wrapping_sub(ptr_repeat)).ok();
                match index.and_then(|i| out.appearance.get_mut(i)) {
                    Some(slot) => put(slot, d.get_byte()),
                    // BUG: 0x2e0b0: an index out of range reads no value, but the data position does not move.
                    // With more than 92 appearance items, the next items and fields read the wrong bytes. The
                    // record gives wrong values or the function returns false. The Rust code keeps this.
                    None => true,
                }
            }
            0x04 => d.get_string(&mut out.name).is_ok(),
            0x05 => d.get_string(&mut out.title).is_ok(),
            0x06 => put(&mut out.geo_zone, d.get_dword()),
            0x07 => put(&mut out.x, d.get_word()),
            0x08 => put(&mut out.y, d.get_word()),
            0x09 => put(&mut out.z, d.get_word()),
            0x0A => put(&mut out.level, d.get_byte()),
            0x0B => put(&mut out.exp, d.get_dword()),
            0x0C => put(&mut out.hp, d.get_dword()),
            0x0D => put(&mut out.fp, d.get_word()),
            0x0E => put(&mut out.money, d.get_qword()),
            0x0F => put(&mut out.equip_hand, d.get_dword()),
            0x10 => put(&mut out.equip_hand_alt, d.get_dword()),
            0x11 => put(&mut out.equip_body, d.get_dword()),
            0x12 => put(&mut out.equip_ear, d.get_dword()),
            0x13 => put(&mut out.equip_eye, d.get_dword()),
            0x14 => put(&mut out.equip_head, d.get_dword()),
            0x15 => put(&mut out.equip_body_attach, d.get_dword()),
            // PARITY: the C++ reads an `__int64` into the `unsigned __int64` field.
            0x16 => put(
                &mut out.equip_body_guild_id,
                d.get_qword().map(|v| u64::from_le_bytes(v.to_le_bytes())),
            ),
            0x17 => put(&mut out.equip_hand_level, d.get_byte()),
            0x18 => put(&mut out.equip_hand_appearance_item, d.get_dword()),
            0x19 => put(&mut out.equip_hand_appearance_item_level, d.get_byte()),
            0x1A => put(&mut out.equip_pet_1, d.get_dword()),
            0x1B => put(&mut out.equip_pet_2, d.get_dword()),
            0x1C => put(&mut out.equip_pet_1_appearance_item, d.get_dword()),
            0x1D => put(&mut out.equip_pet_2_appearance_item, d.get_dword()),
            s @ 0x1E..=0x25 => match out
                .equip_body_custom
                .get_mut(usize::from(s.unsigned_abs() - 0x1E))
            {
                Some(slot) => put(slot, d.get_byte()),
                None => false,
            },
            s @ 0x26..=0x28 => match out.equip_eye_custom.get_mut(usize::from(s.unsigned_abs() - 0x26)) {
                Some(slot) => put(slot, d.get_byte()),
                None => false,
            },
            s @ 0x29..=0x2B => match out
                .equip_head_custom
                .get_mut(usize::from(s.unsigned_abs() - 0x29))
            {
                Some(slot) => put(slot, d.get_byte()),
                None => false,
            },
            s @ 0x2C..=0x2E => match out
                .equip_body_attach_custom
                .get_mut(usize::from(s.unsigned_abs() - 0x2C))
            {
                Some(slot) => put(slot, d.get_byte()),
                None => false,
            },
            0x2F => put(&mut out.mastery_level, d.get_byte()),
            0x30 => put(&mut out.daily_challenge_quest_count, d.get_byte()),
            0x31 => put(&mut out.weekly_challenge_quest_count, d.get_byte()),
            0x32 => put(&mut out.craft_union_1_type, d.get_byte()),
            0x33 => put(&mut out.craft_union_1_exp, d.get_word()),
            0x34 => put(&mut out.craft_union_2_type, d.get_byte()),
            0x35 => put(&mut out.craft_union_2_exp, d.get_word()),
            0x36 => put(&mut out.daily_challenge_reward_taken_count, d.get_byte()),
            0x37 => put(&mut out.weekly_challenge_reward_taken_count, d.get_byte()),
            0x38 => put(&mut out.equip_badge_gear_score, d.get_dword()),
            0x39 => put(&mut out.equip_badge_appearance_item, d.get_dword()),
            _ => return false,
        };
        if !ok {
            return false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes an FSD record: 2 bytes that the reader skips, the format size, the format, the data. The reader
    /// needs at least 1 data byte after the format.
    fn record(format: &[u8], data: &[u8]) -> Vec<u8> {
        let mut out = vec![0xAA, 0xBB];
        out.extend_from_slice(&i16::try_from(format.len()).unwrap().to_le_bytes());
        out.extend_from_slice(format);
        out.extend_from_slice(data);
        out
    }

    /// One field: the format byte and the data (symbol, then value).
    fn field(symbol: i16, format: u8, value: &[u8]) -> (u8, Vec<u8>) {
        let mut data = symbol.to_le_bytes().to_vec();
        data.extend_from_slice(value);
        (format, data)
    }

    fn build(fields: &[(u8, Vec<u8>)]) -> Vec<u8> {
        let format: Vec<u8> = fields.iter().map(|f| f.0).collect();
        let mut data: Vec<u8> = fields.iter().flat_map(|f| f.1.clone()).collect();
        // The reader rejects a record with no data, so an empty field list gets one pad byte.
        data.push(0);
        record(&format, &data)
    }

    fn text(s: &str) -> Vec<u8> {
        s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn decompose_showcase_fsd_reads_each_symbol() {
        let mut fields = vec![
            field(0x00, b'c', &[1]),
            field(0x01, b'c', &[2]),
            field(0x02, b'c', &[3]),
            field(0x04, b'S', &text("Name")),
            field(0x05, b'S', &text("Title")),
            field(0x06, b'd', &0x0601_i32.to_le_bytes()),
            field(0x07, b'w', &0x0701_i16.to_le_bytes()),
            field(0x08, b'w', &0x0801_i16.to_le_bytes()),
            field(0x09, b'w', &0x0901_i16.to_le_bytes()),
            field(0x0A, b'c', &[0x0A]),
            field(0x0B, b'd', &0x0B01_i32.to_le_bytes()),
            field(0x0C, b'd', &0x0C01_i32.to_le_bytes()),
            field(0x0D, b'w', &0x0D01_i16.to_le_bytes()),
            field(0x0E, b'q', &0x0E01_i64.to_le_bytes()),
            field(0x0F, b'd', &0x0F01_i32.to_le_bytes()),
            field(0x10, b'd', &0x1001_i32.to_le_bytes()),
            field(0x11, b'd', &0x1101_i32.to_le_bytes()),
            field(0x12, b'd', &0x1201_i32.to_le_bytes()),
            field(0x13, b'd', &0x1301_i32.to_le_bytes()),
            field(0x14, b'd', &0x1401_i32.to_le_bytes()),
            field(0x15, b'd', &0x1501_i32.to_le_bytes()),
            field(0x16, b'q', &(-2_i64).to_le_bytes()),
            field(0x17, b'c', &[0x17]),
            field(0x18, b'd', &0x1801_i32.to_le_bytes()),
            field(0x19, b'c', &[0x19]),
            field(0x1A, b'd', &0x1A01_i32.to_le_bytes()),
            field(0x1B, b'd', &0x1B01_i32.to_le_bytes()),
            field(0x1C, b'd', &0x1C01_i32.to_le_bytes()),
            field(0x1D, b'd', &0x1D01_i32.to_le_bytes()),
        ];
        for s in 0x1E..=0x2E_i16 {
            fields.push(field(s, b'c', &[u8::try_from(s).unwrap()]));
        }
        fields.extend([
            field(0x2F, b'c', &[0x2F]),
            field(0x30, b'c', &[0x30]),
            field(0x31, b'c', &[0x31]),
            field(0x32, b'c', &[0x32]),
            field(0x33, b'w', &0x3301_i16.to_le_bytes()),
            field(0x34, b'c', &[0x34]),
            field(0x35, b'w', &0x3501_i16.to_le_bytes()),
            field(0x36, b'c', &[0x36]),
            field(0x37, b'c', &[0x37]),
            field(0x38, b'd', &0x3801_i32.to_le_bytes()),
            field(0x39, b'd', &0x3901_i32.to_le_bytes()),
        ]);
        let mut out = FsdShowcaseRecord::new();
        assert!(decompose_showcase_fsd(&build(&fields), &mut out));

        let mut expected = FsdShowcaseRecord {
            race: 1,
            sex: 2,
            job: 3,
            geo_zone: 0x0601,
            x: 0x0701,
            y: 0x0801,
            z: 0x0901,
            level: 0x0A,
            exp: 0x0B01,
            hp: 0x0C01,
            fp: 0x0D01,
            money: 0x0E01,
            equip_hand: 0x0F01,
            equip_hand_level: 0x17,
            equip_hand_alt: 0x1001,
            equip_body: 0x1101,
            equip_body_custom: [0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25],
            equip_ear: 0x1201,
            equip_eye: 0x1301,
            equip_eye_custom: [0x26, 0x27, 0x28],
            equip_head: 0x1401,
            equip_head_custom: [0x29, 0x2A, 0x2B],
            equip_body_attach: 0x1501,
            equip_body_attach_custom: [0x2C, 0x2D, 0x2E],
            equip_body_guild_id: u64::MAX - 1,
            equip_hand_appearance_item: 0x1801,
            equip_hand_appearance_item_level: 0x19,
            equip_pet_1: 0x1A01,
            equip_pet_2: 0x1B01,
            equip_pet_1_appearance_item: 0x1C01,
            equip_pet_2_appearance_item: 0x1D01,
            mastery_level: 0x2F,
            daily_challenge_quest_count: 0x30,
            weekly_challenge_quest_count: 0x31,
            craft_union_1_type: 0x32,
            craft_union_1_exp: 0x3301,
            craft_union_2_type: 0x34,
            craft_union_2_exp: 0x3501,
            daily_challenge_reward_taken_count: 0x36,
            weekly_challenge_reward_taken_count: 0x37,
            equip_badge_gear_score: 0x3801,
            equip_badge_appearance_item: 0x3901,
            ..FsdShowcaseRecord::new()
        };
        for (d, s) in expected.name.iter_mut().zip("Name".encode_utf16()) {
            *d = s;
        }
        for (d, s) in expected.title.iter_mut().zip("Title".encode_utf16()) {
            *d = s;
        }
        assert_eq!(out, expected);
    }

    #[test]
    fn decompose_showcase_fsd_empty_record_is_ok() {
        let mut out = FsdShowcaseRecord::new();
        assert!(decompose_showcase_fsd(&build(&[]), &mut out));
        assert_eq!(out, FsdShowcaseRecord::new());
    }

    #[test]
    fn decompose_showcase_fsd_initialize_fail() {
        let mut out = FsdShowcaseRecord::new();
        assert!(!decompose_showcase_fsd(&[], &mut out));
        // The format size is more than the record.
        assert!(!decompose_showcase_fsd(&[0, 0, 9, 0, b'c', 0, 0, 1], &mut out));
        // The record is longer than a `short`.
        assert!(!decompose_showcase_fsd(&vec![0; 0x8000], &mut out));
    }

    #[test]
    fn decompose_showcase_fsd_unknown_symbol_fails() {
        let mut out = FsdShowcaseRecord::new();
        let fsd = build(&[
            field(0x00, b'c', &[9]),
            field(0x3A, b'c', &[1]),
            field(0x01, b'c', &[2]),
        ]);
        assert!(!decompose_showcase_fsd(&fsd, &mut out));
        // The fields before the fail keep their values.
        assert_eq!(out.race, 9);
        assert_eq!(out.sex, 0);
        let fsd = build(&[field(-1, b'c', &[1])]);
        assert!(!decompose_showcase_fsd(&fsd, &mut out));
    }

    #[test]
    fn decompose_showcase_fsd_read_fail() {
        let mut out = FsdShowcaseRecord::new();
        // A float format has no integer form.
        let fsd = build(&[field(0x06, b'f', &[0, 0, 0x80, 0x3F])]);
        assert!(!decompose_showcase_fsd(&fsd, &mut out));
        // The value is cut off: the pad byte is the only data after the symbol.
        let fsd = record(b"d", &[0x0B, 0, 1]);
        assert!(!decompose_showcase_fsd(&fsd, &mut out));
        // A word field with a byte format reads the byte (the value is widened).
        let fsd = build(&[field(0x07, b'c', &[0xFF])]);
        assert!(decompose_showcase_fsd(&fsd, &mut out));
        assert_eq!(out.x, -1);
    }

    #[test]
    fn decompose_showcase_fsd_string_fail() {
        let mut out = FsdShowcaseRecord::new();
        // The name has 33 characters and the zero: one too many.
        let long = "A".repeat(FsdShowcaseRecord::NAME_MAXLEN + 1);
        let fsd = build(&[field(0x04, b'S', &text(&long))]);
        assert!(!decompose_showcase_fsd(&fsd, &mut out));
        // 32 characters and the zero fit.
        let fits = "B".repeat(FsdShowcaseRecord::NAME_MAXLEN);
        let fsd = build(&[field(0x04, b'S', &text(&fits))]);
        assert!(decompose_showcase_fsd(&fsd, &mut out));
        assert_eq!(out.name[31], u16::from(b'B'));
        assert_eq!(out.name[32], 0);
        // A title with no zero.
        let fsd = record(b"S", &[0x05, 0, 0x41, 0, 0x42]);
        assert!(!decompose_showcase_fsd(&fsd, &mut out));
    }

    #[test]
    fn decompose_showcase_fsd_appearance_repeat() {
        // 'N' + 'c': symbol 3, count 3, then 3 bytes. Then the race.
        let mut out = FsdShowcaseRecord::new();
        let fsd = record(b"Ncc", &[3, 0, 3, 0, 10, 20, 30, 0, 0, 7, 0]);
        assert!(decompose_showcase_fsd(&fsd, &mut out));
        assert_eq!(out.appearance[..4], [10, 20, 30, 0]);
        assert_eq!(out.race, 7);
    }

    #[test]
    fn decompose_showcase_fsd_appearance_two_repeats_restart_at_0() {
        let mut out = FsdShowcaseRecord::new();
        let fsd = record(b"NcNc", &[3, 0, 2, 0, 1, 2, 3, 0, 1, 0, 9, 0]);
        assert!(decompose_showcase_fsd(&fsd, &mut out));
        assert_eq!(out.appearance[..3], [9, 2, 0]);
    }

    #[test]
    fn decompose_showcase_fsd_appearance_single_field_is_index_0() {
        let mut out = FsdShowcaseRecord::new();
        let fsd = build(&[field(0x03, b'c', &[5])]);
        assert!(decompose_showcase_fsd(&fsd, &mut out));
        assert_eq!(out.appearance[0], 5);
    }

    #[test]
    fn decompose_showcase_fsd_appearance_index_out_of_range_keeps_position() {
        // 93 items: the 93rd item reads no value. The data position does not move, so the race field reads
        // the byte of item 93 as its symbol low byte (BUG kept).
        let mut data = vec![3, 0, 93, 0];
        data.extend(1..=93_u8);
        data.extend([0, 0, 7, 0]);
        let mut out = FsdShowcaseRecord::new();
        let fsd = record(b"Ncc", &data);
        // Symbol 0x005D (93) is unknown: the function returns false.
        assert!(!decompose_showcase_fsd(&fsd, &mut out));
        let expected: Vec<i8> = (1..=92_i8).collect();
        assert_eq!(out.appearance[..], expected[..]);
    }
}
