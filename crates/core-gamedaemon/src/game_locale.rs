//! `GameLocale.cpp` and the timer event ids: the Vietnamese tone marks and the `towupper` exceptions.

/// PDB: `GameLocale::VietToneMarkType`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum VietToneMarkType {
    /// PDB: `VIETTONEMARK_TYPE_NONE`.
    #[default]
    None = 0,
    /// PDB: `VIETTONEMARK_TYPE_GRAVEACCENT`.
    GraveAccent = 1,
    /// PDB: `VIETTONEMARK_TYPE_ACUTEACCENT`.
    AcuteAccent = 2,
    /// PDB: `VIETTONEMARK_TYPE_HOOKABOVE`.
    HookAbove = 3,
    /// PDB: `VIETTONEMARK_TYPE_TILDE`.
    Tilde = 4,
    /// PDB: `VIETTONEMARK_TYPE_DOTBELOW`.
    DotBelow = 5,
}

/// PDB: `GameLocale::GetVietToneMarkType` (GameDaemon 0xd5450). The combining mark of a UTF-16 unit.
pub fn get_viet_tone_mark_type(ch: u16) -> VietToneMarkType {
    match ch {
        0x300 => VietToneMarkType::GraveAccent,
        0x301 => VietToneMarkType::AcuteAccent,
        0x303 => VietToneMarkType::Tilde,
        0x309 => VietToneMarkType::HookAbove,
        0x323 => VietToneMarkType::DotBelow,
        _ => VietToneMarkType::None,
    }
}

/// PDB: `GameLocale::IsWupperNotApplied` (GameDaemon 0xd50d0).
///
/// True for Hangul syllables (U+AC00..=U+D7AF) and two Thai ranges (U+0E01..=U+0E3A, U+0E3F..=U+0E5B).
pub fn is_wupper_not_applied(c: u16) -> bool {
    c.wrapping_add(21_504) <= 0x2BAF || c.wrapping_sub(3585) <= 0x39 || c.wrapping_sub(3647) <= 0x1C
}

/// PDB: `GamedCooldownTimer::EventId` (GameDaemon 0x342ae0).
pub const fn gamed_cooldown_timer_event_id() -> u32 {
    129
}

/// PDB: `GamedReloadInvalidRestoreTimer::EventId` (GameDaemon 0x33afc0).
pub const fn gamed_reload_invalid_restore_timer_event_id() -> u32 {
    130
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viet_tone_marks() {
        let got: Vec<VietToneMarkType> = [0x300, 0x301, 0x303, 0x309, 0x323, 0x302, 0x41]
            .into_iter()
            .map(get_viet_tone_mark_type)
            .collect();
        assert_eq!(
            got,
            [
                VietToneMarkType::GraveAccent,
                VietToneMarkType::AcuteAccent,
                VietToneMarkType::Tilde,
                VietToneMarkType::HookAbove,
                VietToneMarkType::DotBelow,
                VietToneMarkType::None,
                VietToneMarkType::None,
            ]
        );
    }

    #[test]
    fn wupper_ranges() {
        for c in [0xAC00, 0xD7AF, 0x0E01, 0x0E3A, 0x0E3F, 0x0E5B] {
            assert!(is_wupper_not_applied(c), "{c:#x}");
        }
        for c in [0xABFF, 0xD7B0, 0x0E00, 0x0E3B, 0x0E3E, 0x0E5C, 0x41] {
            assert!(!is_wupper_not_applied(c), "{c:#x}");
        }
    }

    #[test]
    fn timer_event_ids() {
        assert_eq!(gamed_cooldown_timer_event_id(), 129);
        assert_eq!(gamed_reload_invalid_restore_timer_event_id(), 130);
    }
}
