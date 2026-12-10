//! Reflexes: MIMO suddenly darts its eyes to one side; press that arrow
//! before it looks back. Sometimes it only flutters its lids to tempt you:
//! pressing then costs a life.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use super::simon::{Dir, draw_arrows};
use super::{World, centered_text};
use crate::anim::{chance, random};
use crate::events::Pointer;
use crate::mimo::{Expression, Mimo};
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{self, Face};
use crate::ui::palette::{DIM, EYE, TEXT};

const LIVES: u32 = 3;
const SIZE: f32 = 0.22;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Waiting for the next look; `fake` means a feint comes first.
    Wait {
        left: f32,
        fake: bool,
    },
    /// A feint is playing; pressing now is a mistake.
    Feint(f32),
    /// MIMO is looking at `dir`; `t` seconds have passed.
    Look {
        dir: Dir,
        t: f32,
    },
    /// Brief feedback after a hit or a miss.
    After {
        left: f32,
        hit: bool,
    },
    Over,
}

pub struct Reflex {
    phase: Phase,
    score: u32,
    lives: u32,
    best: u32,
    /// Fastest reaction this session, in seconds.
    fastest: Option<f32>,
    /// The arrow to light: the one shown, or the one pressed.
    lit: Option<Dir>,
}

impl Default for Reflex {
    fn default() -> Self {
        Self {
            phase: Phase::Wait {
                left: 2.0,
                fake: false,
            },
            score: 0,
            lives: LIVES,
            best: 0,
            fastest: None,
            lit: None,
        }
    }
}

impl Reflex {
    /// Time you have to answer: shrinks as the score grows.
    fn window(&self) -> f32 {
        (0.95 - 0.035 * self.score as f32).max(0.38)
    }

    fn wait() -> Phase {
        Phase::Wait {
            left: random(0.9, 3.2),
            fake: chance(0.2),
        }
    }

    fn restart(&mut self) {
        let (best, fastest) = (self.best, self.fastest);
        *self = Reflex::default();
        self.best = best;
        self.fastest = fastest;
    }

    pub fn on_key(&mut self, key: KeyCode, world: World) -> bool {
        if self.phase == Phase::Over {
            if matches!(key, KeyCode::Enter | KeyCode::Char(' ')) {
                self.restart();
                return true;
            }
            return false;
        }
        match Dir::from_key(key) {
            Some(dir) => {
                self.answer(dir, world);
                true
            }
            None => false,
        }
    }

    pub fn on_mouse(&mut self, pointer: Pointer, at: (f32, f32), world: World) -> bool {
        if pointer != Pointer::Press {
            return false;
        }
        if self.phase == Phase::Over {
            self.restart();
            return true;
        }
        let center = Face::fit(world.size.0, world.size.1, SIZE).center;
        let (dx, dy) = (at.0 - center.0, (at.1 - center.1) * 2.0);
        let dir = match (dx.abs() > dy.abs(), dx < 0.0, dy < 0.0) {
            (true, true, _) => Dir::Left,
            (true, false, _) => Dir::Right,
            (false, _, true) => Dir::Up,
            (false, _, false) => Dir::Down,
        };
        self.answer(dir, world);
        true
    }

    fn answer(&mut self, dir: Dir, world: World) {
        self.lit = Some(dir);
        match self.phase {
            Phase::Look { dir: shown, t } if shown == dir => {
                self.score += 1;
                self.best = self.best.max(self.score);
                self.fastest = Some(self.fastest.map_or(t, |f| f.min(t)));
                world.mimo.squash(0.4);
                if self.score.is_multiple_of(5) {
                    world.personality.feel(Expression::Excited, 1.0);
                }
                self.phase = Phase::After {
                    left: 0.5,
                    hit: true,
                };
            }
            // Wrong arrow, too early, or fooled by a feint.
            Phase::Look { .. } | Phase::Wait { .. } | Phase::Feint(_) => self.miss(world),
            Phase::After { .. } | Phase::Over => {}
        }
    }

    fn miss(&mut self, world: World) {
        self.lives = self.lives.saturating_sub(1);
        world.mimo.squash(-0.4);
        if self.lives == 0 {
            self.phase = Phase::Over;
            world.personality.feel(Expression::Happy, 1.6);
        } else {
            self.phase = Phase::After {
                left: 0.8,
                hit: false,
            };
            world.personality.feel(Expression::Mischievous, 0.9);
        }
    }

    pub fn update(&mut self, dt: f32, world: World) {
        world.personality.engaged();
        self.phase = match self.phase {
            Phase::Wait { left, fake } => {
                world.mimo.look(0.0, 0.1);
                if left - dt > 0.0 {
                    Phase::Wait {
                        left: left - dt,
                        fake,
                    }
                } else if fake {
                    world.mimo.twitch(0.5);
                    world.mimo.squash(0.2);
                    Phase::Feint(0.5)
                } else {
                    self.lit = None;
                    world.mimo.squash(0.3);
                    Phase::Look {
                        dir: Dir::random(),
                        t: 0.0,
                    }
                }
            }
            Phase::Feint(left) if left - dt > 0.0 => Phase::Feint(left - dt),
            Phase::Feint(_) => Phase::Wait {
                left: random(0.5, 1.6),
                fake: false,
            },
            Phase::Look { dir, t } => {
                let (x, y) = dir.gaze();
                world.mimo.look(x, y);
                if t + dt >= self.window() {
                    // Too slow.
                    self.lit = Some(dir);
                    self.miss(world);
                    self.phase
                } else {
                    Phase::Look { dir, t: t + dt }
                }
            }
            Phase::After { left, .. } if left - dt <= 0.0 => {
                self.lit = None;
                Self::wait()
            }
            Phase::After { left, hit } => {
                world.mimo.look(0.0, 0.1);
                Phase::After {
                    left: left - dt,
                    hit,
                }
            }
            Phase::Over => Phase::Over,
        };
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        let face = Face::fit(canvas.width(), canvas.height(), SIZE);
        eyes::draw_face(canvas, &face, mimo, EYE)
    }

    pub fn draw_text(&self, buf: &mut Buffer, stage: Rect) {
        let hearts: String = (0..LIVES)
            .map(|i| if i < self.lives { '●' } else { '○' })
            .collect();
        let header = format!("{hearts}   score {}", self.score);
        centered_text(buf, stage, stage.y, &header, TEXT.color());

        let shown = match self.phase {
            Phase::Look { dir, .. } => Some(dir),
            _ => self.lit,
        };
        draw_arrows(buf, stage, SIZE, shown);

        let message = match self.phase {
            Phase::Over => {
                let fastest = self
                    .fastest
                    .map(|f| format!("  ·  fastest {:.2}s", f))
                    .unwrap_or_default();
                format!("best {}{fastest}  ·  enter to play again", self.best)
            }
            Phase::After { hit: false, .. } => "missed".to_string(),
            _ if self.score == 0 => {
                "press the arrow where mimo looks. don't fall for fakes".to_string()
            }
            _ => String::new(),
        };
        centered_text(
            buf,
            stage,
            stage.bottom().saturating_sub(1),
            &message,
            DIM.color(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::personality::Personality;

    fn tick(r: &mut Reflex, mimo: &mut Mimo, p: &mut Personality, seconds: f32) {
        for _ in 0..(seconds * 30.0).round() as usize {
            r.update(
                1.0 / 30.0,
                World {
                    mimo,
                    personality: p,
                    size: (80.0, 44.0),
                },
            );
        }
    }

    fn press(r: &mut Reflex, mimo: &mut Mimo, p: &mut Personality, dir: Dir) {
        r.answer(
            dir,
            World {
                mimo,
                personality: p,
                size: (80.0, 44.0),
            },
        );
    }

    #[test]
    fn answering_in_time_scores_and_records_the_reaction() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut r = Reflex {
            phase: Phase::Look {
                dir: Dir::Left,
                t: 0.0,
            },
            ..Reflex::default()
        };
        tick(&mut r, &mut mimo, &mut p, 0.2);
        press(&mut r, &mut mimo, &mut p, Dir::Left);
        assert_eq!(r.score, 1);
        assert!(r.fastest.is_some_and(|f| f > 0.1 && f < 0.3));
    }

    #[test]
    fn being_slow_wrong_or_fooled_costs_lives_until_game_over() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut r = Reflex {
            phase: Phase::Look {
                dir: Dir::Up,
                t: 0.0,
            },
            ..Reflex::default()
        };
        tick(&mut r, &mut mimo, &mut p, 1.5);
        assert_eq!(r.lives, 2, "too slow");

        r.phase = Phase::Look {
            dir: Dir::Up,
            t: 0.0,
        };
        press(&mut r, &mut mimo, &mut p, Dir::Down);
        assert_eq!(r.lives, 1, "wrong arrow");

        r.phase = Phase::Feint(0.4);
        press(&mut r, &mut mimo, &mut p, Dir::Right);
        assert_eq!(r.lives, 0, "fell for the feint");
        assert_eq!(r.phase, Phase::Over);

        let world = World {
            mimo: &mut mimo,
            personality: &mut p,
            size: (80.0, 44.0),
        };
        assert!(r.on_key(KeyCode::Enter, world));
        assert_eq!(r.lives, LIVES);
    }

    #[test]
    fn the_window_shrinks_but_stays_playable() {
        let mut r = Reflex::default();
        let start = r.window();
        r.score = 100;
        assert!(r.window() < start);
        assert!(r.window() >= 0.38);
    }
}
