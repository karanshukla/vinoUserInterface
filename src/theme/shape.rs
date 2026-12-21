//! The corner scale, Material 3 Expressive's: small parts are rounder for
//! their size than large ones, and a control changes corner when it is
//! pressed or selected.

pub const EXTRA_SMALL: f32 = 4.0;
pub const SMALL: f32 = 8.0;
pub const MEDIUM: f32 = 12.0;
pub const LARGE: f32 = 16.0;
pub const LARGE_INCREASED: f32 = 20.0;
pub const EXTRA_LARGE: f32 = 28.0;

/// The corner of a shape `height` tall with fully round ends.
pub fn full(height: f32) -> f32 {
    height / 2.0
}

/// A corner on its way from `from` to `to`: a spring's overshoot is kept, but
/// never below square or past round for something `height` tall (pinned by
/// `theme::shape::tests::a_corner_stays_between_square_and_round`).
pub fn morph(from: f32, to: f32, t: f32, height: f32) -> f32 {
    (from + (to - from) * t).clamp(0.0, full(height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_stays_between_square_and_round() {
        assert_eq!(morph(full(30.0), SMALL, 0.0, 30.0), 15.0);
        assert_eq!(morph(full(30.0), SMALL, 1.0, 30.0), SMALL);
        assert_eq!(morph(2.0, 15.0, 1.2, 30.0), 15.0);
        assert_eq!(morph(15.0, 0.0, 1.2, 30.0), 0.0);
    }
}
