//! MIMO's body: the animated state of its eyes.
//!
//! `Mimo` knows *how* to move (springs, blinks, sleep, glow) but not *why*.
//! Decisions live in [`personality`] and in the activities.

mod expression;
pub mod personality;

pub use expression::{Expression, EyeShape};

use crate::anim::{Spring, approach};
use crate::ui::palette::{NIGHT, Rgb};

/// Shape springs: a little overshoot so changes of mood feel springy.
const SHAPE_STIFFNESS: f32 = 190.0;
const SHAPE_DAMPING: f32 = 14.0;
/// Gaze springs: quick, almost critically damped, like a saccade.
const GAZE_STIFFNESS: f32 = 520.0;
const GAZE_DAMPING: f32 = 38.0;

pub const LEFT: usize = 0;
pub const RIGHT: usize = 1;

pub struct Mimo {
    expression: Expression,
    shapes: [[Spring; 6]; 2],
    gaze: [Spring; 2],
    blinks: [Option<Blink>; 2],
    /// While set, ordinary blinks are suppressed (staring contests).
    holding_blinks: bool,
    /// Whether the eyes should be shut (asleep or nodding off).
    asleep: bool,
    /// 0 = eyes open … 1 = shut, eased so falling asleep is slow.
    sleep: f32,
    glow: Spring,
    /// Amplitude of the excited hop, eased in and out.
    hop: f32,
    clock: f32,
}

impl Default for Mimo {
    fn default() -> Self {
        let springs = |shape: EyeShape| shape.to_array().map(Spring::new);
        let [left, right] = Expression::Neutral.eyes();
        Self {
            expression: Expression::Neutral,
            shapes: [springs(left), springs(right)],
            gaze: [Spring::new(0.0), Spring::new(0.0)],
            blinks: [None, None],
            holding_blinks: false,
            asleep: false,
            sleep: 0.0,
            glow: Spring::new(1.0),
            hop: 0.0,
            clock: 0.0,
        }
    }
}

impl Mimo {
    pub fn expression(&self) -> Expression {
        self.expression
    }

    pub fn set_expression(&mut self, expression: Expression) {
        if expression == self.expression {
            return;
        }
        self.expression = expression;
        for (springs, shape) in self.shapes.iter_mut().zip(expression.eyes()) {
            for (spring, target) in springs.iter_mut().zip(shape.to_array()) {
                spring.target = target;
            }
        }
    }

    /// Looks towards `(x, y)`, each in `-1..=1` (right and down are positive).
    pub fn look(&mut self, x: f32, y: f32) {
        self.gaze[0].target = x.clamp(-1.0, 1.0);
        self.gaze[1].target = y.clamp(-1.0, 1.0);
    }

    pub fn gaze(&self) -> (f32, f32) {
        (self.gaze[0].value, self.gaze[1].value)
    }

    pub fn blink(&mut self) {
        if !self.holding_blinks {
            self.blinks = [Some(Blink::QUICK), Some(Blink::QUICK)];
        }
    }

    pub fn slow_blink(&mut self) {
        if !self.holding_blinks {
            self.blinks = [Some(Blink::SLOW), Some(Blink::SLOW)];
        }
    }

    pub fn wink(&mut self, side: usize) {
        self.blinks[side] = Some(Blink::WINK);
    }

    /// Keeps one eye shut for a while, like after being poked in it.
    pub fn squeeze(&mut self, side: usize, seconds: f32) {
        self.blinks[side] = Some(Blink::new(0.05, seconds, 0.25));
    }

    /// A tiny flutter of the lids that does not close the eyes.
    pub fn twitch(&mut self, depth: f32) {
        let flutter = Blink {
            depth: depth.clamp(0.0, 0.9),
            ..Blink::new(0.04, 0.02, 0.08)
        };
        self.blinks = [Some(flutter), Some(flutter)];
    }

    /// Suppresses ordinary blinks until released; a held blink lets go
    /// with a big one.
    pub fn hold_blinks(&mut self, hold: bool) {
        self.holding_blinks = hold;
    }

    pub fn set_asleep(&mut self, asleep: bool) {
        self.asleep = asleep;
    }

    /// How shut the eyes are from sleep, `0..=1`.
    pub fn sleepiness(&self) -> f32 {
        self.sleep
    }

    /// A springy squash: positive `amount` widens and flattens the eyes.
    pub fn squash(&mut self, amount: f32) {
        for springs in &mut self.shapes {
            springs[0].kick(amount * 6.0);
            springs[1].kick(-amount * 8.0);
        }
    }

    /// Seconds since MIMO was born; drives idle motion.
    pub fn clock(&self) -> f32 {
        self.clock
    }

    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        for spring in self.shapes.iter_mut().flatten() {
            spring.update(dt, SHAPE_STIFFNESS, SHAPE_DAMPING);
        }
        for spring in &mut self.gaze {
            spring.update(dt, GAZE_STIFFNESS, GAZE_DAMPING);
        }
        for blink in &mut self.blinks {
            if let Some(b) = blink {
                b.elapsed += dt;
                if b.finished() {
                    *blink = None;
                }
            }
        }

        // Falling asleep is slow; waking up is quick.
        let (target, rate) = if self.asleep { (1.0, 2.2) } else { (0.0, 14.0) };
        self.sleep = approach(self.sleep, target, rate, dt);

        let excited = self.expression == Expression::Excited && !self.asleep;
        self.hop = approach(self.hop, if excited { 1.0 } else { 0.0 }, 6.0, dt);

        self.glow.target = if self.asleep {
            // Slow breathing while asleep.
            0.45 + 0.12 * (self.clock * 1.4).sin()
        } else if self.expression == Expression::Sleepy {
            0.8
        } else {
            1.0
        };
        self.glow.update(dt, 40.0, 12.0);
    }

    /// The current shape of one eye, including the excited hop.
    pub fn shape(&self, side: usize) -> EyeShape {
        let mut shape = EyeShape::from_array(self.shapes[side].map(|s| s.value));
        let hop = (self.clock * 9.0).sin().abs();
        shape.offset_y -= self.hop * 0.22 * hop;
        shape
    }

    /// How closed one eye is, `0..=1`, from blinking or sleep.
    pub fn closure(&self, side: usize) -> f32 {
        let blink = self.blinks[side].map_or(0.0, |b| b.closure());
        blink.max(self.sleep)
    }

    /// `base` dimmed by MIMO's current glow (dimmer when sleepy or asleep).
    pub fn tint(&self, base: Rgb) -> Rgb {
        base.mix(NIGHT, (1.0 - self.glow.value).clamp(0.0, 0.8))
    }
}

/// One blink: close, hold, open (seconds).
#[derive(Clone, Copy, Debug)]
struct Blink {
    close: f32,
    hold: f32,
    open: f32,
    /// How far the lids travel: 1 closes the eye.
    depth: f32,
    elapsed: f32,
}

impl Blink {
    const QUICK: Blink = Blink::new(0.06, 0.04, 0.11);
    const SLOW: Blink = Blink::new(0.22, 0.25, 0.35);
    const WINK: Blink = Blink::new(0.08, 0.32, 0.16);

    const fn new(close: f32, hold: f32, open: f32) -> Self {
        Self {
            close,
            hold,
            open,
            depth: 1.0,
            elapsed: 0.0,
        }
    }

    fn closure(&self) -> f32 {
        let t = self.elapsed;
        let amount = if t < self.close {
            t / self.close
        } else if t < self.close + self.hold {
            1.0
        } else {
            (1.0 - (t - self.close - self.hold) / self.open).max(0.0)
        };
        amount * self.depth
    }

    fn finished(&self) -> bool {
        self.elapsed >= self.close + self.hold + self.open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(mimo: &mut Mimo, seconds: f32) {
        let steps = (seconds * 30.0) as usize;
        for _ in 0..steps {
            mimo.update(1.0 / 30.0);
        }
    }

    #[test]
    fn a_blink_closes_and_reopens_the_eyes() {
        let mut mimo = Mimo::default();
        mimo.blink();
        mimo.update(0.08);
        assert!(mimo.closure(LEFT) > 0.9);
        run(&mut mimo, 0.5);
        assert_eq!(mimo.closure(LEFT), 0.0);
    }

    #[test]
    fn held_blinks_are_skipped_but_twitches_stay_shallow() {
        let mut mimo = Mimo::default();
        mimo.hold_blinks(true);
        mimo.blink();
        mimo.update(0.08);
        assert_eq!(mimo.closure(LEFT), 0.0);
        mimo.twitch(0.3);
        mimo.update(0.05);
        let c = mimo.closure(LEFT);
        assert!(c > 0.1 && c <= 0.3, "{c}");
    }

    #[test]
    fn a_wink_only_closes_one_eye() {
        let mut mimo = Mimo::default();
        mimo.wink(RIGHT);
        mimo.update(0.1);
        assert!(mimo.closure(RIGHT) > 0.9);
        assert_eq!(mimo.closure(LEFT), 0.0);
    }

    #[test]
    fn expressions_animate_instead_of_snapping() {
        let mut mimo = Mimo::default();
        mimo.set_expression(Expression::Surprised);
        let target = Expression::Surprised.eyes()[0].height;
        mimo.update(1.0 / 30.0);
        let early = mimo.shape(LEFT).height;
        assert!(early > 1.0 && early < target, "mid-transition: {early}");
        run(&mut mimo, 2.0);
        assert!((mimo.shape(LEFT).height - target).abs() < 0.01);
    }

    #[test]
    fn falling_asleep_shuts_the_eyes_slowly_and_waking_is_fast() {
        let mut mimo = Mimo::default();
        mimo.set_asleep(true);
        run(&mut mimo, 0.3);
        assert!(mimo.closure(LEFT) < 0.7);
        run(&mut mimo, 3.0);
        assert!(mimo.closure(LEFT) > 0.95);
        mimo.set_asleep(false);
        run(&mut mimo, 0.3);
        assert!(mimo.closure(LEFT) < 0.05);
    }
}
