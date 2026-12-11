//! Holding a key down to keep moving, without the terminal's repeat delay.
//!
//! Terminals that speak the kitty keyboard protocol (kitty, foot, WezTerm,
//! Ghostty, recent Alacritty) report when a key comes up: then moving
//! lasts exactly as long as the key is down. Elsewhere only repeats arrive,
//! after a pause of about half a second: the move starts slow right away,
//! so there is no dead stop, and speeds up once repeats come.

use std::sync::atomic::{AtomicBool, Ordering};

static EXACT: AtomicBool = AtomicBool::new(false);

/// Tells whether releases are reported (set once at startup).
pub fn set_exact(exact: bool) {
    EXACT.store(exact, Ordering::Relaxed);
}

fn exact() -> bool {
    EXACT.load(Ordering::Relaxed)
}

/// Without releases, how long after a press to keep moving while waiting
/// for the first repeat, and after a repeat for the next.
const FIRST_WAIT: f32 = 0.55;
const REPEAT_WAIT: f32 = 0.12;
/// With releases, a safety net in case one gets lost (focus changes).
const EXACT_WAIT: f32 = 1.0;
/// Speed while waiting for the first repeat (share of full), so a tap
/// moves only a little.
const CREEP: f32 = 0.22;

#[derive(Clone, Copy, Debug, Default)]
pub struct Hold {
    /// -1, 0 or 1.
    dir: f32,
    quiet: f32,
    age: f32,
    repeating: bool,
}

impl Hold {
    pub fn press(&mut self, dir: f32) {
        if self.dir == dir {
            self.repeating = true;
        } else {
            self.dir = dir;
            self.age = 0.0;
            self.repeating = false;
        }
        self.quiet = 0.0;
    }

    pub fn release(&mut self, dir: f32) {
        if self.dir == dir {
            self.stop();
        }
    }

    pub fn stop(&mut self) {
        *self = Hold::default();
    }

    /// The signed share of full speed to move at now.
    pub fn update(&mut self, dt: f32) -> f32 {
        self.update_with(dt, exact())
    }

    fn update_with(&mut self, dt: f32, exact: bool) -> f32 {
        if self.dir == 0.0 {
            return 0.0;
        }
        self.quiet += dt;
        self.age += dt;
        let wait = match (exact, self.repeating) {
            (true, _) => EXACT_WAIT,
            (false, false) => FIRST_WAIT,
            (false, true) => REPEAT_WAIT,
        };
        if self.quiet > wait {
            self.stop();
            return 0.0;
        }
        let share = if exact {
            // A short ramp, for fine taps.
            (0.35 + self.age * 4.0).min(1.0)
        } else if self.repeating {
            1.0
        } else {
            CREEP
        };
        self.dir * share
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(hold: &mut Hold, seconds: f32, exact: bool) -> f32 {
        let mut moved = 0.0;
        for _ in 0..(seconds * 100.0) as usize {
            moved += hold.update_with(0.01, exact) * 0.01;
        }
        moved
    }

    #[test]
    fn with_releases_it_moves_until_the_key_comes_up() {
        let mut h = Hold::default();
        h.press(1.0);
        let moved = run(&mut h, 0.5, true);
        assert!(moved > 0.35, "no dead stop at the start: {moved}");
        h.release(1.0);
        assert_eq!(run(&mut h, 0.5, true), 0.0);
    }

    #[test]
    fn without_releases_a_tap_creeps_and_a_hold_runs() {
        let mut tap = Hold::default();
        tap.press(-1.0);
        let moved = run(&mut tap, 2.0, false);
        assert!(
            moved < 0.0 && moved > -0.15,
            "a tap moves a little: {moved}"
        );

        let mut held = Hold::default();
        held.press(1.0);
        let first = run(&mut held, 0.5, false);
        assert!(first > 0.0, "already moving before the first repeat");
        for _ in 0..10 {
            held.press(1.0);
            run(&mut held, 0.03, false);
        }
        assert!(
            held.update_with(0.01, false) == 1.0,
            "full speed while repeating"
        );
        run(&mut held, 0.5, false);
        assert_eq!(
            held.update_with(0.01, false),
            0.0,
            "stops soon after the repeats"
        );
    }

    #[test]
    fn turning_around_starts_over() {
        let mut h = Hold::default();
        h.press(1.0);
        h.press(1.0);
        h.press(-1.0);
        assert!(h.update_with(0.01, false) < 0.0);
        assert_eq!(h.update_with(0.01, false), -CREEP);
    }
}
