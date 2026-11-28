//! `getAngle` and `randomValue2Amount100` (C++ `gamemath_h.cpp`), and the 2 `GameObject` virtual
//! defaults that only log (C++ `gameobject.cpp`).

/// PDB `vector16`: a position in 16 bit units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Vector16 {
    /// PDB `x`.
    pub x: i16,
    /// PDB `y`.
    pub y: i16,
    /// PDB `z`.
    pub z: i16,
}

/// The seam for the CRT `rand()`: a value in `0..=0x7FFF`.
// ❓ the CRT state is per thread in the C++. The shard gives one generator.
pub trait CrtRand {
    /// PDB `rand` (CRT).
    fn rand(&mut self) -> u32;
}

/// PDB: `getAngle` (GameDaemon 0x27280).
///
/// The angle in degrees (0..360) from `from` to `to`. The C++ uses 3.14 for pi.
pub fn get_angle(from: Vector16, to: Vector16) -> i16 {
    // LIFT: inline vector16 subtraction (PDB vector16::operator-). The short result wraps.
    let dx = to.x.wrapping_sub(from.x);
    let dy = to.y.wrapping_sub(from.y);
    // PARITY: the C++ uses 3.14, not the exact pi.
    #[allow(clippy::approx_constant)]
    let degrees = f64::from(dy).atan2(f64::from(dx)) * 180.0 / 3.14;
    // PARITY: the C++ cast to short truncates toward 0. The value is in -181..=181.
    #[allow(clippy::cast_possible_truncation)]
    let angle = degrees as i16;
    if angle < 0 { angle + 360 } else { angle }
}

/// PDB: `randomValue2Amount100` (GameDaemon 0x1808e0).
///
/// A uniform value in `0..100`. It draws again while `rand()` is 32700 or more.
pub fn random_value2_amount100<R: CrtRand + ?Sized>(rng: &mut R) -> i32 {
    loop {
        let value = rng.rand();
        if value < 32700 {
            // The value is below 100, thus the conversion does not fail.
            return i32::try_from(value / 327).unwrap_or(0);
        }
    }
}

/// PDB: `GameObject::Think` (GameDaemon 0x36c580).
///
/// The base class default: a subclass that thinks overrides it.
pub fn game_object_think() -> bool {
    tracing::error!("== CRASH == [object], Think; called ... wrong");
    false
}

/// PDB: `GameObject::OnTimer` (GameDaemon 0x36c5c0).
///
/// The base class default: a subclass with a timer overrides it.
pub fn game_object_on_timer(id: u64, timer_subtype: u16) {
    tracing::error!(
        "== CRASH == [object], OnTimer; called ... wrong, id:{:#x}, subtype:{}",
        id,
        timer_subtype
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Seq(Vec<u32>);

    impl CrtRand for Seq {
        fn rand(&mut self) -> u32 {
            self.0.remove(0)
        }
    }

    fn v(x: i16, y: i16) -> Vector16 {
        Vector16 { x, y, z: 0 }
    }

    #[test]
    fn angle_positive_quadrants() {
        assert_eq!(get_angle(v(0, 0), v(10, 0)), 0);
        assert_eq!(get_angle(v(0, 0), v(0, 10)), 90);
        // 180 / 3.14 * pi is 180.09; the cast truncates to 180.
        assert_eq!(get_angle(v(0, 0), v(-10, 0)), 180);
    }

    #[test]
    fn angle_negative_adds_360() {
        assert_eq!(get_angle(v(0, 0), v(0, -10)), 270);
    }

    #[test]
    fn angle_difference_wraps_as_short() {
        // 32767 - (-1) wraps to -32768 in a short.
        assert_eq!(get_angle(v(-1, 0), v(32767, 0)), 180);
    }

    #[test]
    fn random_amount_divides_by_327() {
        assert_eq!(random_value2_amount100(&mut Seq(vec![0])), 0);
        assert_eq!(random_value2_amount100(&mut Seq(vec![32699])), 99);
    }

    #[test]
    fn random_amount_draws_again_at_32700() {
        assert_eq!(random_value2_amount100(&mut Seq(vec![32700, 0x7FFF, 654])), 2);
    }

    #[test]
    fn object_defaults_refuse() {
        assert!(!game_object_think());
        game_object_on_timer(1, 2);
    }
}
