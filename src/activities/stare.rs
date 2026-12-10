//! Staring contest: don't press anything. MIMO tries not to blink; its lids
//! start to flutter as its eyes dry out. Whoever blinks first loses (you
//! "blink" by pressing a key or clicking).

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use super::{World, centered_text};
use crate::anim::{chance, random};
use crate::events::Pointer;
use crate::mimo::{Expression, Mimo};
use crate::sound::{self, Sfx};
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{self, Face};
use crate::ui::palette::{DIM, EYE, TEXT};

const COUNTDOWN: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Ready,
    Countdown(f32),
    Staring,
    /// The contest is over; `true` if MIMO blinked first.
    Done {
        mimo_blinked: bool,
    },
}

pub struct Stare {
    phase: Phase,
    elapsed: f32,
    /// When MIMO will give in, unknown to the player.
    mimo_lasts: f32,
    twitch_in: f32,
    best: f32,
}

impl Default for Stare {
    fn default() -> Self {
        Self {
            phase: Phase::Ready,
            elapsed: 0.0,
            mimo_lasts: 0.0,
            twitch_in: 0.0,
            best: 0.0,
        }
    }
}

impl Stare {
    fn start(&mut self, world: World) {
        self.phase = Phase::Countdown(COUNTDOWN);
        self.elapsed = 0.0;
        // Usually a decent effort; sometimes MIMO is really good at this.
        self.mimo_lasts = random(6.0, 22.0) + if chance(0.3) { random(10.0, 30.0) } else { 0.0 };
        self.twitch_in = random(3.0, 6.0);
        world.personality.feel(Expression::Mischievous, 1.2);
    }

    /// You blinked (or pressed something).
    fn you_blink(&mut self, world: World) {
        match self.phase {
            Phase::Staring => {
                self.phase = Phase::Done {
                    mimo_blinked: false,
                };
                sound::cue(Sfx::Lose);
                world.mimo.hold_blinks(false);
                world.mimo.blink();
                world.mimo.squash(0.6);
                world.personality.feel(Expression::Excited, 2.2);
            }
            // Too eager: back to the start line.
            Phase::Countdown(_) => {
                self.phase = Phase::Ready;
                world.personality.feel(Expression::Confused, 1.0);
            }
            Phase::Ready | Phase::Done { .. } => self.start(world),
        }
    }

    pub fn on_key(&mut self, _key: KeyCode, world: World) -> bool {
        self.you_blink(world);
        true
    }

    pub fn on_mouse(&mut self, pointer: Pointer, world: World) -> bool {
        if pointer == Pointer::Press {
            self.you_blink(world);
            return true;
        }
        false
    }

    pub fn update(&mut self, dt: f32, world: World) {
        world.personality.engaged();
        match self.phase {
            Phase::Ready | Phase::Done { .. } => world.mimo.hold_blinks(false),
            Phase::Countdown(left) => {
                world.mimo.look(0.0, 0.1);
                // A beep for each second of the countdown, then go.
                if left.ceil() != (left - dt).ceil() && left - dt > 0.0 {
                    sound::cue(Sfx::Beep);
                }
                if left - dt <= 0.0 {
                    sound::cue(Sfx::Go);
                    self.phase = Phase::Staring;
                    world.mimo.hold_blinks(true);
                    // Eyes wide open for the whole contest.
                    world.personality.feel(Expression::Surprised, 600.0);
                } else {
                    self.phase = Phase::Countdown(left - dt);
                }
            }
            Phase::Staring => {
                world.mimo.hold_blinks(true);
                world.mimo.look(0.0, 0.1);
                self.elapsed += dt;
                let tension = (self.elapsed / self.mimo_lasts).min(1.0);

                // Drying eyes: the lids flutter, more and more often.
                self.twitch_in -= dt;
                if self.twitch_in <= 0.0 {
                    world.mimo.twitch(0.12 + 0.4 * tension);
                    world.mimo.squash(0.1 * tension);
                    self.twitch_in = random(2.5, 6.0) * (1.0 - 0.75 * tension);
                }

                if self.elapsed >= self.mimo_lasts {
                    self.phase = Phase::Done { mimo_blinked: true };
                    sound::cue(Sfx::Win);
                    self.best = self.best.max(self.elapsed);
                    world.mimo.hold_blinks(false);
                    world.mimo.slow_blink();
                    world.personality.feel(Expression::Confused, 2.2);
                }
            }
        }
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        let face = Face::fit(canvas.width(), canvas.height(), 0.24);
        eyes::draw_face(canvas, &face, mimo, EYE)
    }

    pub fn draw_text(&self, buf: &mut Buffer, stage: Rect) {
        let bottom = stage.bottom().saturating_sub(1);
        match self.phase {
            Phase::Ready => {
                centered_text(buf, stage, stage.y, "staring contest", TEXT.color());
                centered_text(
                    buf,
                    stage,
                    bottom,
                    "space to start, then don't press anything",
                    DIM.color(),
                );
            }
            Phase::Countdown(left) => {
                let n = left.ceil().max(1.0) as u32;
                centered_text(buf, stage, stage.y, &format!("{n}…"), TEXT.color());
            }
            Phase::Staring => {
                centered_text(
                    buf,
                    stage,
                    stage.y,
                    &format!("{:.1}s", self.elapsed),
                    TEXT.color(),
                );
            }
            Phase::Done { mimo_blinked } => {
                let headline = if mimo_blinked {
                    format!("mimo blinked at {:.1}s. you win!", self.elapsed)
                } else {
                    format!("you blinked at {:.1}s", self.elapsed)
                };
                centered_text(buf, stage, stage.y, &headline, TEXT.color());
                let footer = if self.best > 0.0 {
                    format!("best win {:.1}s  ·  space to go again", self.best)
                } else {
                    "space to go again".to_string()
                };
                centered_text(buf, stage, bottom, &footer, DIM.color());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::personality::Personality;

    fn world<'a>(mimo: &'a mut Mimo, p: &'a mut Personality) -> World<'a> {
        World {
            mimo,
            personality: p,
            size: (80.0, 40.0),
        }
    }

    fn tick(stare: &mut Stare, mimo: &mut Mimo, p: &mut Personality, seconds: f32) {
        for _ in 0..(seconds * 30.0) as usize {
            stare.update(1.0 / 30.0, world(mimo, p));
            p.update(1.0 / 30.0, mimo);
            mimo.update(1.0 / 30.0);
        }
    }

    #[test]
    fn mimo_never_fully_blinks_while_staring_then_gives_in() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut stare = Stare::default();
        stare.on_key(KeyCode::Char(' '), world(&mut mimo, &mut p));
        stare.mimo_lasts = 10.0;
        tick(&mut stare, &mut mimo, &mut p, COUNTDOWN + 0.2);
        assert_eq!(stare.phase, Phase::Staring);

        let mut deepest: f32 = 0.0;
        for _ in 0..(9 * 30) {
            tick(&mut stare, &mut mimo, &mut p, 1.0 / 30.0);
            deepest = deepest.max(mimo.closure(crate::mimo::LEFT));
        }
        assert!(deepest < 0.6, "lids only flutter: {deepest}");

        tick(&mut stare, &mut mimo, &mut p, 1.5);
        assert_eq!(stare.phase, Phase::Done { mimo_blinked: true });
        assert!(stare.best >= 10.0);
    }

    #[test]
    fn pressing_a_key_while_staring_loses() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut stare = Stare::default();
        stare.on_key(KeyCode::Char(' '), world(&mut mimo, &mut p));
        stare.mimo_lasts = 60.0;
        tick(&mut stare, &mut mimo, &mut p, COUNTDOWN + 2.0);
        stare.on_key(KeyCode::Char('x'), world(&mut mimo, &mut p));
        assert_eq!(
            stare.phase,
            Phase::Done {
                mimo_blinked: false
            }
        );
        assert_eq!(stare.best, 0.0, "only wins count as best");
    }

    #[test]
    fn jumping_the_gun_resets_the_countdown() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut stare = Stare::default();
        stare.on_key(KeyCode::Char(' '), world(&mut mimo, &mut p));
        tick(&mut stare, &mut mimo, &mut p, 1.0);
        stare.on_key(KeyCode::Char(' '), world(&mut mimo, &mut p));
        assert_eq!(stare.phase, Phase::Ready);
    }
}
