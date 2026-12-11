//! A game playing itself, for the konsola's screen: its own MIMO, no
//! sound, and nothing it does counts in the records.

use crate::activities::{Activity, Kind, World};
use crate::mimo::Mimo;
use crate::mimo::personality::Personality;
use crate::sound;
use crate::ui::canvas::PixelCanvas;

/// How often the pilot presses a key.
const PRESS_EVERY: f32 = 0.12;
/// A breath after a round ends, before the next one.
const AFTER_ROUND: f32 = 1.5;
/// A round that never ends starts over after this long.
const LONGEST: f32 = 45.0;

pub struct Demo {
    kind: Kind,
    activity: Activity,
    mimo: Mimo,
    personality: Personality,
    press_in: f32,
    age: f32,
    /// Seconds left before starting over, once a round has ended.
    restart_in: Option<f32>,
    rounds: u32,
}

impl Demo {
    pub fn new(kind: Kind) -> Demo {
        Demo {
            kind,
            activity: Activity::new(kind),
            mimo: Mimo::default(),
            personality: Personality::default(),
            press_in: PRESS_EVERY,
            age: 0.0,
            restart_in: None,
            rounds: 0,
        }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Rounds finished so far.
    #[cfg(test)]
    pub fn rounds(&self) -> u32 {
        self.rounds
    }

    pub fn update(&mut self, dt: f32, size: (f32, f32)) {
        sound::set_muted(true);
        self.step(dt, size);
        sound::set_muted(false);
    }

    fn step(&mut self, dt: f32, size: (f32, f32)) {
        self.age += dt;
        let world = World {
            mimo: &mut self.mimo,
            personality: &mut self.personality,
            size,
        };
        self.activity.update(dt, world);
        self.personality.update(dt, &mut self.mimo);
        self.mimo.update(dt);
        if self.activity.take_result().is_some() && self.restart_in.is_none() {
            self.rounds += 1;
            self.restart_in = Some(AFTER_ROUND);
        }
        if let Some(left) = &mut self.restart_in {
            *left -= dt;
            if *left <= 0.0 {
                self.start_over();
            }
            return;
        }
        if self.age >= LONGEST {
            self.start_over();
            return;
        }
        self.press_in -= dt;
        if self.press_in <= 0.0 {
            self.press_in = PRESS_EVERY;
            if let Some(key) = self.activity.demo_key() {
                let world = World {
                    mimo: &mut self.mimo,
                    personality: &mut self.personality,
                    size,
                };
                self.activity.on_key(key, world);
            }
        }
    }

    fn start_over(&mut self) {
        self.activity = Activity::new(self.kind);
        self.age = 0.0;
        self.restart_in = None;
    }

    pub fn draw(&self, canvas: &mut PixelCanvas) {
        self.activity.draw(canvas, &self.mimo);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_the_sound() {
        let mut demo = Demo::new(Kind::Catch);
        for _ in 0..90 {
            demo.update(1.0 / 30.0, (80.0, 40.0));
            assert!(!crate::sound::muted());
        }
    }

    #[test]
    fn restarts_after_a_round() {
        fastrand::seed(3);
        let mut demo = Demo::new(Kind::Catch);
        for _ in 0..(30 * 90) {
            demo.update(1.0 / 30.0, (80.0, 40.0));
        }
        assert!(demo.rounds() >= 1, "never finished a round in 90 s");
    }

    #[test]
    fn adapts_to_a_new_size() {
        for &kind in crate::activities::Hall::Games.kinds() {
            let mut demo = Demo::new(kind);
            for i in 0..120 {
                let size = if i % 2 == 0 {
                    (80.0, 40.0)
                } else {
                    (30.0, 12.0)
                };
                demo.update(1.0 / 30.0, size);
                let mut canvas = PixelCanvas::new(size.0 as u16, (size.1 / 2.0) as u16);
                demo.draw(&mut canvas);
            }
            assert_eq!(demo.kind(), kind);
        }
    }
}
