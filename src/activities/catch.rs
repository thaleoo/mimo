//! Catch: things fall from the sky and MIMO catches them with its eyes.
//! Stars are a point, hearts are five, rocks hurt. Its face says what it
//! just caught.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use super::slide::Slide;
use super::{World, centered_text};
use crate::anim::{chance, random};
use crate::events::Pointer;
use crate::lang::tr;
use crate::mimo::{Expression, LEFT, Mimo, RIGHT};
use crate::sound::{self, Sfx};
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{self, Face};
use crate::ui::palette::{DIM, EYE, NIGHT, Rgb, TEXT};

const LIVES: u32 = 3;
const STAR: Rgb = Rgb(245, 222, 130);
const HEART: Rgb = Rgb(236, 112, 140);
const ROCK: Rgb = Rgb(132, 128, 136);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Thing {
    Star,
    Heart,
    Rock,
}

#[derive(Clone, Copy, Debug)]
struct Falling {
    thing: Thing,
    pos: (f32, f32),
    speed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Ready,
    Play,
    Over,
}

pub struct Catch {
    size: (f32, f32),
    phase: Phase,
    face_x: Slide,
    falling: Vec<Falling>,
    spawn_in: f32,
    /// Seconds played: things fall faster and more often as it grows.
    time: f32,
    lives: u32,
    score: u32,
    best: u32,
}

impl Default for Catch {
    fn default() -> Self {
        Self {
            size: (0.0, 0.0),
            phase: Phase::Ready,
            face_x: Slide::default(),
            falling: Vec::new(),
            spawn_in: 0.5,
            time: 0.0,
            lives: LIVES,
            score: 0,
            best: 0,
        }
    }
}

impl Catch {
    fn face(&self) -> Face {
        let (w, h) = self.size;
        let mut face = Face::fit(w, h, 0.09);
        face.center = (self.face_x.x, h - face.half.1 - 1.5);
        face
    }

    /// The catching zone: left, right and top edge.
    fn basket(&self) -> (f32, f32, f32) {
        let face = self.face();
        let half = face.spacing / 2.0 + face.half.0 * 1.1;
        (
            face.center.0 - half,
            face.center.0 + half,
            face.center.1 - face.half.1,
        )
    }

    fn spawn(&mut self) {
        let rocks = (0.2 + self.time * 0.004).min(0.4);
        let thing = if chance(0.07) {
            Thing::Heart
        } else if chance(rocks) {
            Thing::Rock
        } else {
            Thing::Star
        };
        let base = self.size.1 * 0.3 * (1.0 + self.time * 0.012).min(2.2);
        self.falling.push(Falling {
            thing,
            pos: (random(2.0, self.size.0 - 2.0), 1.0),
            speed: base * random(0.85, 1.2),
        });
        self.spawn_in = random(0.5, 1.1) / (1.0 + self.time * 0.015).min(2.5);
    }

    fn start(&mut self) {
        let (size, best, x) = (self.size, self.best, self.face_x);
        *self = Catch {
            size,
            best,
            face_x: x,
            phase: Phase::Play,
            ..Catch::default()
        };
    }

    pub fn on_key(&mut self, key: KeyCode, _world: World) -> bool {
        if self.face_x.on_key(key, self.size.0 * 0.06) {
            if self.phase == Phase::Ready {
                self.phase = Phase::Play;
            }
            return true;
        }
        match key {
            KeyCode::Char(' ') | KeyCode::Enter if self.phase != Phase::Play => {
                self.start();
                true
            }
            _ => false,
        }
    }

    pub fn on_mouse(&mut self, pointer: Pointer, at: (f32, f32), _world: World) -> bool {
        if pointer == Pointer::Press && self.phase != Phase::Play {
            self.start();
        }
        self.face_x.on_mouse(pointer, at)
    }

    fn caught(&mut self, thing: Thing, x: f32, world: &mut World) {
        let side = if x < self.face_x.x { LEFT } else { RIGHT };
        match thing {
            Thing::Star => {
                sound::cue(Sfx::Star);
                self.score += 1;
                world.mimo.squash(0.3);
                if self.score.is_multiple_of(10) {
                    world.personality.feel(Expression::Happy, 1.0);
                }
            }
            Thing::Heart => {
                sound::cue(Sfx::Heart);
                self.score += 5;
                world.mimo.squash(0.6);
                world.personality.feel(Expression::Excited, 1.2);
            }
            Thing::Rock => {
                self.lives = self.lives.saturating_sub(1);
                sound::cue(if self.lives == 0 {
                    Sfx::Lose
                } else {
                    Sfx::Rock
                });
                world.mimo.squash(-0.7);
                world.mimo.squeeze(side, 0.6);
                if self.lives == 0 {
                    self.phase = Phase::Over;
                    self.best = self.best.max(self.score);
                    world.personality.feel(Expression::Sleepy, 1.6);
                } else {
                    world.personality.feel(Expression::Confused, 1.0);
                }
            }
        }
    }

    pub fn update(&mut self, dt: f32, mut world: World) {
        if world.size != self.size {
            if self.size == (0.0, 0.0) {
                self.face_x.place(world.size.0 / 2.0);
            }
            self.size = world.size;
        }
        let (w, h) = self.size;
        let half = self.face().extent().0 / 2.0;
        self.face_x.update(dt, half, w - half);

        // Eyes on the closest good thing, or on a rock about to land.
        let face = self.face();
        if let Some(next) = self
            .falling
            .iter()
            .max_by(|a, b| a.pos.1.total_cmp(&b.pos.1))
        {
            let (gx, gy) = face.gaze_toward(next.pos);
            world.mimo.look(gx, gy);
        } else {
            world.mimo.look(0.0, -0.5);
        }

        if self.phase != Phase::Play {
            return;
        }
        world.personality.engaged();
        self.time += dt;
        self.spawn_in -= dt;
        if self.spawn_in <= 0.0 {
            self.spawn();
        }

        let (left, right, top) = self.basket();
        let mut caught = Vec::new();
        self.falling.retain_mut(|f| {
            let before = f.pos.1;
            f.pos.1 += f.speed * dt;
            let crossed = before < top && f.pos.1 >= top;
            if crossed && f.pos.0 >= left && f.pos.0 <= right {
                caught.push((f.thing, f.pos.0));
                return false;
            }
            f.pos.1 < h + 2.0
        });
        for (thing, x) in caught {
            if self.phase == Phase::Play {
                self.caught(thing, x, &mut world);
            }
        }
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        for f in &self.falling {
            let (x, y) = (f.pos.0.round() as i32, f.pos.1.round() as i32);
            match f.thing {
                Thing::Star => {
                    canvas.set(x, y, STAR);
                    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                        canvas.set(x + dx, y + dy, STAR.mix(NIGHT, 0.35));
                    }
                }
                Thing::Heart => {
                    for (dx, dy) in [(-1, -1), (1, -1), (-1, 0), (0, 0), (1, 0), (0, 1)] {
                        canvas.set(x + dx, y + dy, HEART);
                    }
                    canvas.set(x - 2, y - 1, HEART.mix(NIGHT, 0.4));
                    canvas.set(x + 2, y - 1, HEART.mix(NIGHT, 0.4));
                }
                Thing::Rock => {
                    for (dx, dy) in [(-1, 0), (0, 0), (1, 0), (0, -1), (-1, 1), (0, 1), (1, 1)] {
                        canvas.set(x + dx, y + dy, ROCK);
                    }
                    canvas.set(x - 1, y - 1, ROCK.mix(NIGHT, 0.5));
                }
            }
        }
        eyes::draw_face(canvas, &self.face(), mimo, EYE)
    }

    pub fn draw_text(&self, buf: &mut Buffer, stage: Rect) {
        let hearts: String = (0..LIVES)
            .map(|i| if i < self.lives { '●' } else { '○' })
            .collect();
        let header = format!(
            "{hearts}   {} {}  ·  {} {}",
            tr("score", "puntos"),
            self.score,
            tr("best", "récord"),
            self.best.max(self.score)
        );
        centered_text(buf, stage, stage.y, &header, TEXT.color());
        let message = match self.phase {
            Phase::Ready => tr(
                "catch the stars, dodge the rocks  ·  ←→ or the mouse",
                "atrapa estrellas, esquiva rocas  ·  ←→ o el mouse",
            ),
            Phase::Over => tr(
                "game over  ·  space to play again",
                "fin del juego  ·  espacio para jugar otra vez",
            ),
            Phase::Play => "",
        };
        centered_text(
            buf,
            stage,
            stage.bottom().saturating_sub(1),
            message,
            DIM.color(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::personality::Personality;

    const SIZE: (f32, f32) = (80.0, 44.0);

    fn tick(c: &mut Catch, mimo: &mut Mimo, p: &mut Personality, seconds: f32) {
        for _ in 0..(seconds * 30.0).round() as usize {
            c.update(
                1.0 / 30.0,
                World {
                    mimo,
                    personality: p,
                    size: SIZE,
                },
            );
        }
    }

    fn drop_on_mimo(c: &mut Catch, thing: Thing) {
        let (left, right, top) = c.basket();
        c.falling.clear();
        c.falling.push(Falling {
            thing,
            pos: ((left + right) / 2.0, top - 3.0),
            speed: 20.0,
        });
        // Nothing else falls meanwhile.
        c.spawn_in = 100.0;
    }

    #[test]
    fn stars_and_hearts_score_rocks_hurt() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut c = Catch::default();
        tick(&mut c, &mut mimo, &mut p, 0.1);
        c.start();
        drop_on_mimo(&mut c, Thing::Star);
        tick(&mut c, &mut mimo, &mut p, 0.5);
        assert_eq!(c.score, 1);
        drop_on_mimo(&mut c, Thing::Heart);
        tick(&mut c, &mut mimo, &mut p, 0.5);
        assert_eq!(c.score, 6);
        drop_on_mimo(&mut c, Thing::Rock);
        tick(&mut c, &mut mimo, &mut p, 0.5);
        assert_eq!(c.lives, LIVES - 1);
    }

    #[test]
    fn three_rocks_end_the_game_and_space_starts_again() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut c = Catch::default();
        tick(&mut c, &mut mimo, &mut p, 0.1);
        c.start();
        c.score = 4;
        for _ in 0..LIVES {
            drop_on_mimo(&mut c, Thing::Rock);
            tick(&mut c, &mut mimo, &mut p, 0.5);
        }
        assert_eq!(c.phase, Phase::Over);
        assert_eq!(c.best, 4);
        let world = World {
            mimo: &mut mimo,
            personality: &mut p,
            size: SIZE,
        };
        assert!(c.on_key(KeyCode::Char(' '), world));
        assert_eq!(
            (c.phase, c.lives, c.score, c.best),
            (Phase::Play, LIVES, 0, 4)
        );
    }

    #[test]
    fn things_that_miss_fall_away() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut c = Catch::default();
        tick(&mut c, &mut mimo, &mut p, 0.1);
        c.start();
        c.spawn_in = 100.0;
        c.falling.push(Falling {
            thing: Thing::Rock,
            pos: (1.0, 2.0),
            speed: 40.0,
        });
        tick(&mut c, &mut mimo, &mut p, 2.0);
        assert!(c.falling.is_empty());
        assert_eq!(c.lives, LIVES);
    }
}
