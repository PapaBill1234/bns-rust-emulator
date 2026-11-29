//! `getAngle` and `randomValue2Amount100` (C++ `gamemath_h.cpp`), `tryProbability` and `tryProbability10000`
//! (C++ `gamemath_cpp.cpp`), and the 2 `GameObject` virtual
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

/// LIFT: the shared body of `tryProbability` and `tryProbability10000`. With the random value 2 config, a
/// draw of `limit` or more is drawn again, then the value is divided by `div`. Else the value is `rand() % range`.
fn try_probability_in<R: CrtRand + ?Sized>(
    rng: &mut R,
    use_random_value2: bool,
    probability: i32,
    limit: u32,
    div: u32,
    range: u32,
) -> bool {
    let value = if use_random_value2 {
        loop {
            let v = rng.rand();
            if v < limit {
                break v / div;
            }
        }
    } else {
        rng.rand() % range
    };
    i64::from(value) < i64::from(probability)
}

/// PDB: `tryProbability` (GameDaemon 0xd5840).
///
/// True with `probability` percent. `use_random_value2` is `GamedConfig::_userandomValue2`: then a draw of
/// 0x7FBC or more is drawn again and the value is `v / 0x147`. Else the value is `rand() % 100`.
pub fn try_probability<R: CrtRand + ?Sized>(rng: &mut R, use_random_value2: bool, probability: i32) -> bool {
    try_probability_in(rng, use_random_value2, probability, 0x7FBC, 0x147, 100)
}

/// PDB: `tryProbability10000` (GameDaemon 0xd58d0).
///
/// True with `probability` in 10000. With `use_random_value2`, a draw of 0x7530 or more is drawn again and the
/// value is `v / 3`. Else the value is `rand() % 10000`.
pub fn try_probability10000<R: CrtRand + ?Sized>(
    rng: &mut R,
    use_random_value2: bool,
    probability: i32,
) -> bool {
    try_probability_in(rng, use_random_value2, probability, 0x7530, 3, 10000)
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
    fn try_probability_branches() {
        // random value 2: 0x7FBC is drawn again; 0x147 * 50 / 0x147 = 50.
        let mut r = Seq(vec![0x7FBC, 0x147 * 50]);
        assert!(!try_probability(&mut r, true, 50));
        assert!(r.0.is_empty());
        let mut r = Seq(vec![0x147 * 50]);
        assert!(try_probability(&mut r, true, 51));
        let mut r = Seq(vec![349]);
        assert!(try_probability(&mut r, false, 50), "349 % 100 = 49");
        let mut r = Seq(vec![350]);
        assert!(!try_probability(&mut r, false, 50));
    }

    #[test]
    fn try_probability10000_branches() {
        let mut r = Seq(vec![0x7530, 2999]);
        assert!(try_probability10000(&mut r, true, 1000), "2999 / 3 = 999");
        assert!(r.0.is_empty());
        let mut r = Seq(vec![3000]);
        assert!(!try_probability10000(&mut r, true, 1000));
        let mut r = Seq(vec![19999]);
        assert!(try_probability10000(&mut r, false, 10000), "19999 % 10000 = 9999");
        let mut r = Seq(vec![10000]);
        assert!(!try_probability10000(&mut r, false, 0));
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
