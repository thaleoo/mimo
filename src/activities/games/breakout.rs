//! Breakout: MIMO's face is the paddle. The ball bounces off the top of its
//! eyes (each hit makes that eye wince) and breaks the bricks above.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use super::slide::Slide;
use super::{World, centered_text};
use crate::events::Pointer;
use crate::lang::tr;
use crate::mimo::{Expression, LEFT, Mimo, RIGHT};
use crate::sound::{self, Sfx};
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{self, Face};
use crate::ui::palette::{DIM, EYE, GLINT, NIGHT, Rgb, TEXT};

const LIVES: u32 = 3;
const BALL_RADIUS: f32 = 1.0;
const BRICK_HEIGHT: f32 = 2.0;
/// The bricks start below the header row.
const BRICKS_TOP: f32 = 4.0;
/// Widest angle off vertical when the ball leaves the face, in radians.
const MAX_ANGLE: f32 = 1.05;
const ROW_COLORS: [Rgb; 7] = [
    Rgb(232, 120, 130),
    Rgb(236, 160, 110),
    Rgb(230, 204, 118),
    Rgb(140, 206, 140),
    Rgb(110, 190, 220),
    Rgb(150, 150, 230),
    Rgb(200, 140, 220),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// The ball rests on the face until you launch it.
    Aim,
    Play,
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Brick {
    x: f32,
    y: f32,
    width: f32,
    row: usize,
}

pub struct Breakout {
    /// The score of a finished round, until the app takes it.
    result: Option<u32>,
    size: (f32, f32),
    phase: Phase,
    face_x: Slide,
    ball: (f32, f32),
    velocity: (f32, f32),
    bricks: Vec<Brick>,
    level: u32,
    lives: u32,
    score: u32,
    best: u32,
}

impl Default for Breakout {
    fn default() -> Self {
        Self {
            result: None,
            size: (0.0, 0.0),
            phase: Phase::Aim,
            face_x: Slide::default(),
            ball: (0.0, 0.0),
            velocity: (0.0, 0.0),
            bricks: Vec::new(),
            level: 1,
            lives: LIVES,
            score: 0,
            best: 0,
        }
    }
}

impl Breakout {
    /// The key the demo presses now: launch, then keep the face under the
    /// ball.
    pub fn demo_key(&self) -> Option<KeyCode> {
        if self.phase != Phase::Play {
            return Some(KeyCode::Char(' '));
        }
        let off = self.ball.0 - self.face_x.x;
        if off.abs() < 2.0 {
            None
        } else if off < 0.0 {
            Some(KeyCode::Left)
        } else {
            Some(KeyCode::Right)
        }
    }

    /// The score of a round that just ended, once.
    pub fn take_result(&mut self) -> Option<u32> {
        self.result.take()
    }

    /// The score so far of a round in play; `None` if none is.
    pub fn open_score(&self) -> Option<u32> {
        (self.phase == Phase::Play || (self.phase == Phase::Aim && self.score > 0))
            .then_some(self.score)
    }

    fn face(&self) -> Face {
        let (w, h) = self.size;
        let mut face = Face::fit(w, h, 0.075);
        face.center = (self.face_x.x, h - face.half.1 - 1.5);
        face
    }

    /// Left and right edge of the bouncing surface, and its top.
    fn paddle(&self) -> (f32, f32, f32) {
        let face = self.face();
        let half = face.spacing / 2.0 + face.half.0;
        (
            face.center.0 - half,
            face.center.0 + half,
            face.center.1 - face.half.1,
        )
    }

    fn speed(&self) -> f32 {
        self.size.1.max(20.0) * 0.8 * (1.0 + 0.08 * (self.level - 1) as f32)
    }

    fn build_bricks(&mut self) {
        let w = self.size.0;
        let columns = (w / 9.0).clamp(4.0, 14.0) as usize;
        let width = (w - 2.0) / columns as f32;
        let rows = (3 + self.level as usize).min(ROW_COLORS.len());
        // Leave room between the bricks and the face.
        let room = (self.size.1 * 0.45 - BRICKS_TOP) / BRICK_HEIGHT;
        let rows = rows.min(room.max(1.0) as usize);
        self.bricks = (0..rows)
            .flat_map(|row| {
                (0..columns).map(move |col| Brick {
                    x: 1.0 + col as f32 * width,
                    y: BRICKS_TOP + row as f32 * BRICK_HEIGHT,
                    width,
                    row,
                })
            })
            .collect();
    }

    fn rest_ball(&mut self) {
        let (_, _, top) = self.paddle();
        self.ball = (self.face_x.x, top - BALL_RADIUS - 0.5);
        self.velocity = (0.0, 0.0);
        self.phase = Phase::Aim;
    }

    fn launch(&mut self) {
        let angle = crate::anim::random(-0.5, 0.5);
        let speed = self.speed();
        self.velocity = (speed * angle.sin(), -speed * angle.cos());
        self.phase = Phase::Play;
    }

    fn restart(&mut self) {
        let (size, best, x) = (self.size, self.best, self.face_x);
        *self = Breakout {
            size,
            best,
            face_x: x,
            ..Breakout::default()
        };
        self.build_bricks();
        self.rest_ball();
    }

    pub fn on_release(&mut self, key: KeyCode) {
        self.face_x.on_release(key);
    }

    pub fn on_key(&mut self, key: KeyCode, world: World) -> bool {
        if self.face_x.on_key(key) {
            return true;
        }
        match key {
            KeyCode::Char(' ') | KeyCode::Enter | KeyCode::Up => {
                self.press(world);
                true
            }
            _ => false,
        }
    }

    pub fn on_mouse(&mut self, pointer: Pointer, at: (f32, f32), world: World) -> bool {
        if pointer == Pointer::Press {
            self.press(world);
        }
        self.face_x.on_mouse(pointer, at)
    }

    fn press(&mut self, world: World) {
        match self.phase {
            Phase::Aim => {
                self.launch();
                world.personality.feel(Expression::Excited, 0.6);
            }
            Phase::Over => self.restart(),
            Phase::Play => {}
        }
    }

    pub fn update(&mut self, dt: f32, world: World) {
        if world.size != self.size {
            let old = self.size;
            self.size = world.size;
            if old == (0.0, 0.0) {
                self.face_x.place(self.size.0 / 2.0);
                self.build_bricks();
                self.rest_ball();
            } else {
                // Keep what is left of the wall, stretched to the new width.
                let ratio = self.size.0 / old.0.max(1.0);
                for brick in &mut self.bricks {
                    brick.x = 1.0 + (brick.x - 1.0) * ratio;
                    brick.width *= ratio;
                }
                self.face_x.place(self.face_x.x * ratio);
                self.ball.0 *= ratio;
                self.ball.1 = self.ball.1.min(self.size.1);
                if self.phase == Phase::Play {
                    let speed = self.speed();
                    let current = self.velocity.0.hypot(self.velocity.1).max(0.01);
                    self.velocity.0 *= speed / current;
                    self.velocity.1 *= speed / current;
                }
            }
        }
        let (w, h) = self.size;
        let half = self.face().extent().0 / 2.0;
        self.face_x.update(dt, half, w - half);
        world.personality.engaged();

        let face = self.face();
        let (gx, gy) = face.gaze_toward(self.ball);
        world.mimo.look(gx, gy.max(-1.0));

        match self.phase {
            Phase::Aim => {
                let (_, _, top) = self.paddle();
                self.ball = (self.face_x.x, top - BALL_RADIUS - 0.5);
                return;
            }
            Phase::Over => return,
            Phase::Play => {}
        }

        // Small steps so the ball never skips through a brick.
        let distance = self.velocity.0.hypot(self.velocity.1) * dt;
        let steps = (distance / 0.5).ceil().max(1.0) as usize;
        let step_dt = dt / steps as f32;
        for _ in 0..steps {
            self.step(step_dt, world.mimo);
            if self.phase != Phase::Play {
                break;
            }
        }

        if self.ball.1 > h + BALL_RADIUS {
            self.lives -= 1;
            world.mimo.squash(-0.6);
            sound::cue(if self.lives == 0 {
                Sfx::Lose
            } else {
                Sfx::Miss
            });
            if self.lives == 0 {
                self.phase = Phase::Over;
                self.best = self.best.max(self.score);
                self.result = Some(self.score);
                world.personality.feel(Expression::Sleepy, 1.6);
            } else {
                world.personality.feel(Expression::Confused, 1.2);
                self.rest_ball();
            }
        } else if self.bricks.is_empty() {
            self.level += 1;
            sound::cue(Sfx::Win);
            world.personality.feel(Expression::Excited, 1.6);
            self.build_bricks();
            self.rest_ball();
        }
    }

    fn step(&mut self, dt: f32, mimo: &mut Mimo) {
        let (w, _) = self.size;
        let previous = self.ball;
        self.ball.0 += self.velocity.0 * dt;
        self.ball.1 += self.velocity.1 * dt;

        // Walls and ceiling.
        if self.ball.0 < BALL_RADIUS {
            self.ball.0 = BALL_RADIUS;
            self.velocity.0 = self.velocity.0.abs();
        } else if self.ball.0 > w - BALL_RADIUS {
            self.ball.0 = w - BALL_RADIUS;
            self.velocity.0 = -self.velocity.0.abs();
        }
        if self.ball.1 < BALL_RADIUS + 2.0 {
            self.ball.1 = BALL_RADIUS + 2.0;
            self.velocity.1 = self.velocity.1.abs();
        }

        // Bricks: bounce on the side it came from.
        let (bx, by) = self.ball;
        if let Some(i) = self
            .bricks
            .iter()
            .position(|b| bx >= b.x && bx < b.x + b.width && by >= b.y && by < b.y + BRICK_HEIGHT)
        {
            let brick = self.bricks.remove(i);
            let came_from_side = previous.0 < brick.x || previous.0 >= brick.x + brick.width;
            if came_from_side {
                self.velocity.0 = -self.velocity.0;
            } else {
                self.velocity.1 = -self.velocity.1;
            }
            self.score += 10 * (ROW_COLORS.len() - brick.row) as u32;
            sound::cue(Sfx::Brick((ROW_COLORS.len() - 1 - brick.row) as u8));
        }

        // The face: only while coming down onto it.
        let (left, right, top) = self.paddle();
        let feet = self.ball.1 + BALL_RADIUS;
        if self.velocity.1 > 0.0
            && feet >= top
            && previous.1 + BALL_RADIUS <= top + 1.0
            && self.ball.0 >= left - BALL_RADIUS
            && self.ball.0 <= right + BALL_RADIUS
        {
            let center = (left + right) / 2.0;
            let offset = ((self.ball.0 - center) / ((right - left) / 2.0)).clamp(-1.0, 1.0);
            let angle = offset * MAX_ANGLE;
            let speed = self.speed();
            self.velocity = (speed * angle.sin(), -speed * angle.cos());
            self.ball.1 = top - BALL_RADIUS;
            mimo.wink(if offset < 0.0 { LEFT } else { RIGHT });
            mimo.squash(0.35);
            sound::cue(Sfx::Bounce);
        }
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        for brick in &self.bricks {
            let color = ROW_COLORS[brick.row % ROW_COLORS.len()];
            let (x0, x1) = (
                brick.x.round() as i32,
                (brick.x + brick.width).round() as i32 - 1,
            );
            for y in brick.y as i32..(brick.y + BRICK_HEIGHT) as i32 {
                for x in x0..x1 {
                    // The bottom row is a touch darker: a little depth.
                    let shade = if y == (brick.y + BRICK_HEIGHT) as i32 - 1 {
                        color.mix(NIGHT, 0.3)
                    } else {
                        color
                    };
                    canvas.set(x, y, shade);
                }
            }
        }
        if self.phase != Phase::Over {
            canvas.fill_circle(self.ball.0, self.ball.1, BALL_RADIUS, GLINT);
        }
        eyes::draw_face(canvas, &self.face(), mimo, EYE)
    }

    pub fn draw_text(&self, buf: &mut Buffer, stage: Rect) {
        let hearts: String = (0..LIVES)
            .map(|i| if i < self.lives { '●' } else { '○' })
            .collect();
        let header = format!(
            "{hearts}   {} {}  ·  {} {}  ·  {} {}",
            tr("level", "nivel"),
            self.level,
            tr("score", "puntos"),
            self.score,
            tr("best", "récord"),
            self.best.max(self.score)
        );
        centered_text(buf, stage, stage.y, &header, TEXT.color());
        let message = match self.phase {
            Phase::Aim if self.score == 0 && self.level == 1 => tr(
                "space to launch  ·  ←→ or the mouse to move",
                "espacio para lanzar  ·  ←→ o el mouse para mover",
            ),
            Phase::Aim => tr("space to launch", "espacio para lanzar"),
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

    fn tick(b: &mut Breakout, mimo: &mut Mimo, p: &mut Personality, seconds: f32) {
        for _ in 0..(seconds * 30.0).round() as usize {
            b.update(
                1.0 / 30.0,
                World {
                    mimo,
                    personality: p,
                    size: SIZE,
                },
            );
        }
    }

    fn started() -> (Breakout, Mimo, Personality) {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut b = Breakout::default();
        tick(&mut b, &mut mimo, &mut p, 0.1);
        (b, mimo, p)
    }

    #[test]
    fn the_ball_breaks_bricks_and_scores() {
        let (mut b, mut mimo, mut p) = started();
        let before = b.bricks.len();
        assert!(before > 0);
        b.launch();
        b.velocity = (0.0, -b.speed());
        tick(&mut b, &mut mimo, &mut p, 1.5);
        assert!(b.bricks.len() < before);
        assert!(b.score > 0);
    }

    #[test]
    fn the_face_bounces_the_ball_back_up() {
        let (mut b, mut mimo, mut p) = started();
        let (left, right, top) = b.paddle();
        b.phase = Phase::Play;
        b.ball = ((left + right) / 2.0 + 2.0, top - 6.0);
        b.velocity = (0.0, b.speed());
        tick(&mut b, &mut mimo, &mut p, 0.4);
        assert!(b.velocity.1 < 0.0, "going up again");
        assert!(b.velocity.0 > 0.0, "off to the side it hit");
        assert_eq!(b.lives, LIVES);
    }

    #[test]
    fn missing_costs_a_life_and_three_misses_end_the_game() {
        let (mut b, mut mimo, mut p) = started();
        for left in (0..LIVES).rev() {
            b.phase = Phase::Play;
            b.ball = (2.0, SIZE.1 - 2.0);
            b.velocity = (0.0, b.speed());
            tick(&mut b, &mut mimo, &mut p, 0.3);
            assert_eq!(b.lives, left);
        }
        assert_eq!(b.phase, Phase::Over);
        b.press(World {
            mimo: &mut mimo,
            personality: &mut p,
            size: SIZE,
        });
        assert_eq!((b.lives, b.phase), (LIVES, Phase::Aim));
    }

    #[test]
    fn clearing_the_bricks_goes_up_a_level() {
        let (mut b, mut mimo, mut p) = started();
        b.bricks.truncate(1);
        let brick = b.bricks[0];
        b.phase = Phase::Play;
        b.ball = (brick.x + brick.width / 2.0, brick.y + 6.0);
        b.velocity = (0.0, -b.speed());
        tick(&mut b, &mut mimo, &mut p, 0.5);
        assert_eq!(b.level, 2);
        assert!(!b.bricks.is_empty());
        assert_eq!(b.phase, Phase::Aim);
    }

    #[test]
    fn a_finished_round_reports_once() {
        let (mut b, mut mimo, mut p) = started();
        b.score = 3;
        for _ in 0..LIVES {
            b.phase = Phase::Play;
            assert_eq!(b.open_score(), Some(3));
            b.ball = (2.0, SIZE.1 - 2.0);
            b.velocity = (0.0, b.speed());
            tick(&mut b, &mut mimo, &mut p, 0.3);
        }
        assert_eq!(b.take_result(), Some(3));
        assert_eq!(b.take_result(), None);
        assert_eq!(b.open_score(), None);
    }
}
