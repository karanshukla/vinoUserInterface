//! Springs instead of timers: Material 3 Expressive's motion scheme. A spring
//! that is retargeted halfway keeps its speed, so a control pressed twice
//! quickly never jumps or restarts.

use egui::{Context, Id};

/// How a value travels to where it is going.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    /// 1 settles without overshoot; lower bounces further past the target.
    pub damping: f32,
    pub stiffness: f32,
}

impl Spring {
    /// Small parts that move or change shape: corners, handles, knobs.
    pub const FAST_SPATIAL: Spring = Spring::new(0.6, 800.0);
    /// Parts that travel: a selection sliding, a section opening.
    pub const SPATIAL: Spring = Spring::new(0.8, 380.0);
    /// Large surfaces: a toast or a dialog arriving.
    pub const SLOW_SPATIAL: Spring = Spring::new(0.8, 200.0);
    /// Colour and opacity on small parts, never past the target.
    pub const FAST_EFFECTS: Spring = Spring::new(1.0, 3800.0);
    /// Colour and opacity, never past the target.
    pub const EFFECTS: Spring = Spring::new(1.0, 1600.0);

    pub const fn new(damping: f32, stiffness: f32) -> Self {
        Spring { damping, stiffness }
    }

    /// Where a value `offset` from its target and moving at `velocity` is
    /// after `dt` seconds. Solved exactly, so a slow frame can't make it
    /// diverge (pinned by `theme::motion::tests::a_long_frame_lands_on_the_target`).
    fn step(self, offset: f32, velocity: f32, dt: f32) -> (f32, f32) {
        let omega = self.stiffness.max(1e-3).sqrt();
        let zeta = self.damping.clamp(0.05, 1.0);
        let decay = (-zeta * omega * dt).exp();
        if zeta >= 1.0 {
            let c = velocity + omega * offset;
            let next = (offset + c * dt) * decay;
            return (next, c * decay - omega * next);
        }
        let damped = omega * (1.0 - zeta * zeta).sqrt();
        let (sin, cos) = (damped * dt).sin_cos();
        let b = (velocity + zeta * omega * offset) / damped;
        let next = decay * (offset * cos + b * sin);
        let speed = decay * ((b * damped) * cos - offset * damped * sin) - zeta * omega * next;
        (next, speed)
    }
}

/// Closer to the target than this share of the distance travelled, and
/// slowing, a spring is done.
const SETTLED: f32 = 0.004;
/// A value not asked for in this many passes is new again: it starts where
/// it belongs instead of travelling there from wherever it was last seen.
const FORGOTTEN_AFTER: u64 = 2;

#[derive(Debug, Clone, Copy)]
struct Motion {
    value: f32,
    velocity: f32,
    target: f32,
    /// How far the current journey is, which says how close is close enough.
    span: f32,
    at: f64,
    pass: u64,
    moving: bool,
}

/// `target`, reached on `spring`. Appears at its target; at it immediately
/// when the desktop asks for less motion (pinned by
/// `theme::tests::motion_helpers_snap_immediately_when_still`).
pub fn spring(ctx: &Context, id: Id, target: f32, spring: Spring) -> f32 {
    spring_from(ctx, id, target, target, spring)
}

/// [`spring`] for something that enters: the first time it is asked for, or
/// after it has been off screen, it sets out from `start`.
pub fn spring_from(ctx: &Context, id: Id, start: f32, target: f32, spring: Spring) -> f32 {
    if super::still(ctx) {
        return target;
    }
    let (now, frame) = ctx.input(|i| (i.time, i.stable_dt));
    let pass = ctx.cumulative_pass_nr();
    let id = id.with("vino-spring");
    let last = ctx
        .data(|d| d.get_temp::<Motion>(id))
        .filter(|m| pass.saturating_sub(m.pass) <= FORGOTTEN_AFTER);
    let mut m = last.unwrap_or(Motion {
        value: start,
        velocity: 0.0,
        target: start,
        span: 0.0,
        at: now,
        pass,
        moving: false,
    });
    m.pass = pass;
    let dt = if m.moving { (now - m.at) as f32 } else { frame };
    if m.target != target {
        m.target = target;
        m.span = (target - m.value).abs();
        m.moving = true;
    }
    m.at = now;
    if m.moving && dt > 0.0 {
        let (offset, velocity) = spring.step(m.value - target, m.velocity, dt);
        let close = SETTLED * m.span.max(f32::EPSILON);
        let slow = close * spring.stiffness.max(1e-3).sqrt();
        if offset.abs() <= close && velocity.abs() <= slow {
            m.value = target;
            m.velocity = 0.0;
            m.moving = false;
        } else {
            m.value = target + offset;
            m.velocity = velocity;
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, m));
    if m.moving {
        ctx.request_repaint();
    }
    m.value
}

/// How hard [`press`] knocks a control that was clicked faster than a press
/// can be seen, in units a second.
const CLICK_KNOCK: f32 = 18.0;

/// 0 at rest, 1 held down. A quick click or one from the keyboard still shows
/// as a short bounce.
pub(crate) fn press(ctx: &Context, response: &egui::Response) -> f32 {
    let held = response.is_pointer_button_down_on() && response.enabled();
    let id = response.id.with("press");
    if response.clicked() && !super::still(ctx) {
        ctx.data_mut(|d| {
            let motion = d.get_temp_mut_or_insert_with(id.with("vino-spring"), || Motion {
                value: 0.0,
                velocity: 0.0,
                target: 0.0,
                span: 1.0,
                at: 0.0,
                pass: 0,
                moving: false,
            });
            if motion.value < 0.5 && motion.pass > 0 {
                motion.velocity = motion.velocity.max(CLICK_KNOCK);
                motion.span = 1.0;
                motion.moving = true;
            }
        });
    }
    spring(ctx, id, f32::from(held), Spring::FAST_SPATIAL)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    /// The furthest past the target `spring` goes from 0 to 1, and where it
    /// is after a second.
    fn travel(spring: Spring) -> (f32, f32) {
        let (mut offset, mut velocity, mut past) = (-1.0, 0.0, 0.0_f32);
        for _ in 0..60 {
            (offset, velocity) = spring.step(offset, velocity, FRAME);
            past = past.max(offset);
        }
        (past, offset)
    }

    #[test]
    fn effects_never_pass_their_target_and_spatial_springs_do() {
        for effects in [Spring::EFFECTS, Spring::FAST_EFFECTS] {
            assert!(travel(effects).0 <= 0.0, "{effects:?} overshot");
        }
        for spatial in [Spring::FAST_SPATIAL, Spring::SPATIAL, Spring::SLOW_SPATIAL] {
            let (past, _) = travel(spatial);
            assert!(past > 0.001 && past < 0.12, "{spatial:?} passed by {past}");
        }
    }

    #[test]
    fn every_spring_settles_within_a_second() {
        for spring in [
            Spring::FAST_SPATIAL,
            Spring::SPATIAL,
            Spring::SLOW_SPATIAL,
            Spring::EFFECTS,
            Spring::FAST_EFFECTS,
        ] {
            assert!(travel(spring).1.abs() < SETTLED, "{spring:?}");
        }
    }

    #[test]
    fn a_long_frame_lands_on_the_target() {
        for spring in [Spring::FAST_SPATIAL, Spring::EFFECTS] {
            let (offset, velocity) = spring.step(-1.0, 0.0, 5.0);
            assert!(offset.abs() < 1e-3 && velocity.abs() < 1e-3, "{spring:?}");
        }
    }

    #[test]
    fn one_long_step_equals_many_short_ones() {
        for spring in [Spring::FAST_SPATIAL, Spring::EFFECTS] {
            let whole = spring.step(-1.0, 3.0, 0.1);
            let mut parts = (-1.0, 3.0);
            for _ in 0..100 {
                parts = spring.step(parts.0, parts.1, 0.001);
            }
            assert!((whole.0 - parts.0).abs() < 1e-3, "{whole:?} {parts:?}");
            assert!((whole.1 - parts.1).abs() < 0.05, "{whole:?} {parts:?}");
        }
    }

    fn frame(ctx: &Context, clock: &mut f64, draw: impl FnMut(&mut egui::Ui)) {
        *clock += f64::from(FRAME);
        let input = egui::RawInput {
            time: Some(*clock),
            ..Default::default()
        };
        ctx.run_ui(input, draw).textures_delta.clear();
    }

    /// Runs `frames` frames of `spring_from` at 60 a second.
    fn run(ctx: &Context, clock: &mut f64, frames: usize, start: f32, target: f32) -> Vec<f32> {
        let mut seen = Vec::new();
        for _ in 0..frames {
            frame(ctx, clock, |ui| {
                seen.push(spring_from(
                    ui.ctx(),
                    Id::unique("moving"),
                    start,
                    target,
                    Spring::SPATIAL,
                ));
            });
        }
        seen
    }

    #[test]
    fn a_value_appears_in_place_and_travels_when_its_target_moves() {
        let ctx = Context::default();
        let mut clock = 0.0;
        assert_eq!(run(&ctx, &mut clock, 2, 10.0, 10.0), [10.0, 10.0]);
        let moved = run(&ctx, &mut clock, 60, 20.0, 20.0);
        assert!(moved[0] > 10.0 && moved[0] < 15.0, "{moved:?}");
        assert_eq!(moved.last(), Some(&20.0));
    }

    #[test]
    fn something_that_enters_sets_out_from_its_start() {
        let ctx = Context::default();
        let mut clock = 0.0;
        let entering = run(&ctx, &mut clock, 60, 0.0, 1.0);
        assert!(entering[0] < 0.5, "{entering:?}");
        assert_eq!(entering.last(), Some(&1.0));
    }

    #[test]
    fn something_that_was_away_enters_again() {
        let ctx = Context::default();
        let mut clock = 0.0;
        run(&ctx, &mut clock, 60, 0.0, 1.0);
        for _ in 0..4 {
            frame(&ctx, &mut clock, |_| {});
        }
        assert!(run(&ctx, &mut clock, 1, 0.0, 1.0)[0] < 0.5);
    }
}
