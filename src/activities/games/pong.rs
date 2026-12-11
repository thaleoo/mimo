//! Eye Pong: MIMO's eyes become the paddles. You are the left eye, MIMO
//! plays the right one.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::Style;

use super::{World, rescale};
use crate::anim::{approach, chance, random, sign};
use crate::events::Pointer;
use crate::mimo::{Expression, LEFT, Mimo, RIGHT};
use crate::sound::{self, Sfx};
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{Eye, draw_eye};
use crate::ui::palette::{DIM, EYE, FAINT, GLINT, TEXT};

/// First to this many points wins.
const WINNING_SCORE: u32 = 5;
const BALL_RADIUS: f32 = 1.1;
/// Pause before each serve, in seconds.
const SERVE_DELAY: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Player,
    Mimo,
}

pub struct Pong {
    /// The score of a finished round, until the app takes it.
    result: Option<u32>,
    size: (f32, f32),
    /// Paddle centers (y) and where the player wants theirs to be.
    player_y: f32,
    player_target: f32,
    hold: super::hold::Hold,
    mimo_y: f32,
    ball: (f32, f32),
    velocity: (f32, f32),
    /// Score of the player and of MIMO.
    score: [u32; 2],
    serve_in: f32,
    /// Who receives the next serve.
    serve_to: Side,
    /// MIMO aims a bit off so it can miss.
    aim_error: f32,
    paused: bool,
    winner: Option<Side>,
}

impl Default for Pong {
    fn default() -> Self {
        Self {
            result: None,
            size: (0.0, 0.0),
            player_y: 0.0,
            player_target: 0.0,
            hold: super::hold::Hold::default(),
            mimo_y: 0.0,
            ball: (0.0, 0.0),
            velocity: (0.0, 0.0),
            score: [0, 0],
            serve_in: SERVE_DELAY,
            serve_to: if fastrand::bool() {
                Side::Player
            } else {
                Side::Mimo
            },
            aim_error: 0.0,
            paused: false,
            winner: None,
        }
    }
}

/// Paddle and field measurements for a stage size.
struct Geometry {
    half_w: f32,
    half_h: f32,
    player_x: f32,
    mimo_x: f32,
}

impl Pong {
    /// The key the demo presses now: the paddle follows the ball; after a
    /// match, another.
    pub fn demo_key(&self) -> Option<KeyCode> {
        if self.winner.is_some() {
            return Some(KeyCode::Enter);
        }
        let off = self.ball.1 - self.player_y;
        if off.abs() < 1.5 {
            None
        } else if off < 0.0 {
            Some(KeyCode::Up)
        } else {
            Some(KeyCode::Down)
        }
    }

    /// The score of a round that just ended, once.
    pub fn take_result(&mut self) -> Option<u32> {
        self.result.take()
    }

    /// The score so far of a round in play; `None` if none is.
    pub fn open_score(&self) -> Option<u32> {
        (self.winner.is_none() && self.score != [0, 0]).then_some(self.score[0])
    }

    fn geometry(&self) -> Geometry {
        let (w, h) = self.size;
        let half_h = (h * 0.13).clamp(2.5, 7.0);
        let half_w = (half_h * 0.36).clamp(1.0, 2.4);
        Geometry {
            half_w,
            half_h,
            player_x: 2.0 + half_w,
            mimo_x: w - 2.0 - half_w,
        }
    }

    #[cfg(test)]
    pub fn score(&self) -> [u32; 2] {
        self.score
    }

    #[cfg(test)]
    pub fn winner(&self) -> Option<Side> {
        self.winner
    }

    fn restart(&mut self) {
        let size = self.size;
        *self = Pong::default();
        self.size = size;
        self.center_everything();
    }

    fn center_everything(&mut self) {
        let (w, h) = self.size;
        self.player_y = h / 2.0;
        self.player_target = h / 2.0;
        self.mimo_y = h / 2.0;
        self.ball = (w / 2.0, h / 2.0);
        self.velocity = (0.0, 0.0);
    }

    fn resize(&mut self, size: (f32, f32)) {
        if self.size == (0.0, 0.0) {
            self.size = size;
            self.center_everything();
            return;
        }
        let (old_w, old_h) = self.size;
        self.size = size;
        self.player_y = rescale(self.player_y, old_h, size.1);
        self.player_target = rescale(self.player_target, old_h, size.1);
        self.mimo_y = rescale(self.mimo_y, old_h, size.1);
        self.ball = (
            rescale(self.ball.0, old_w, size.0),
            rescale(self.ball.1, old_h, size.1),
        );
        self.velocity = (
            rescale(self.velocity.0, old_w, size.0),
            rescale(self.velocity.1, old_h, size.1),
        );
    }

    /// Keeps a paddle center inside the field.
    fn clamp_paddle(&self, y: f32) -> f32 {
        let half_h = self.geometry().half_h;
        y.clamp(
            half_h.min(self.size.1 / 2.0),
            (self.size.1 - half_h).max(self.size.1 / 2.0),
        )
    }

    pub fn on_release(&mut self, key: KeyCode) {
        match key {
            KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('k') => self.hold.release(-1.0),
            KeyCode::Down | KeyCode::Char('s') | KeyCode::Char('j') => self.hold.release(1.0),
            _ => {}
        }
    }

    pub fn on_key(&mut self, key: KeyCode, world: World) -> bool {
        match key {
            KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('k') => self.hold.press(-1.0),
            KeyCode::Down | KeyCode::Char('s') | KeyCode::Char('j') => self.hold.press(1.0),
            KeyCode::Char('r') | KeyCode::Enter => {
                self.restart();
                world.personality.feel(Expression::Excited, 1.0);
            }
            KeyCode::Char('p') if self.winner.is_none() => self.paused = !self.paused,
            _ => return false,
        }
        true
    }

    /// Your paddle follows the pointer.
    pub fn on_mouse(&mut self, pointer: Pointer, at: (f32, f32)) -> bool {
        match pointer {
            Pointer::Move | Pointer::Drag | Pointer::Press => {
                self.hold.stop();
                self.player_target = self.clamp_paddle(at.1);
                true
            }
            _ => false,
        }
    }

    pub fn update(&mut self, dt: f32, world: World) {
        if world.size != self.size {
            self.resize(world.size);
        }
        if self.winner.is_none() && !self.paused {
            // Mid-game, MIMO is far too busy to get bored.
            world.personality.engaged();
        }
        let (w, h) = self.size;
        // MIMO's eyes follow the ball, which moves the glints on the paddles.
        world
            .mimo
            .look((self.ball.0 / w - 0.5) * 2.0, (self.ball.1 / h - 0.5) * 2.0);

        // Held keys cross the field in about two thirds of a second.
        let share = self.hold.update(dt);
        if share != 0.0 {
            let speed = self.size.1 * 1.5;
            self.player_y = self.clamp_paddle(self.player_y + share * speed * dt);
            self.player_target = self.player_y;
        }
        self.player_y = approach(self.player_y, self.player_target, 16.0, dt);
        if self.paused || self.winner.is_some() {
            return;
        }
        self.move_mimo(dt, world.mimo);

        if self.velocity == (0.0, 0.0) {
            self.serve_in -= dt;
            if self.serve_in <= 0.0 {
                self.serve();
            }
            return;
        }

        let geo = self.geometry();
        let previous_x = self.ball.0;
        self.ball.0 += self.velocity.0 * dt;
        self.ball.1 += self.velocity.1 * dt;

        // Top and bottom walls.
        if self.ball.1 < BALL_RADIUS {
            self.ball.1 = BALL_RADIUS;
            self.velocity.1 = self.velocity.1.abs();
        } else if self.ball.1 > h - BALL_RADIUS {
            self.ball.1 = h - BALL_RADIUS;
            self.velocity.1 = -self.velocity.1.abs();
        }

        // Paddles: check whether the ball crossed the paddle's face this step.
        let player_face = geo.player_x + geo.half_w + BALL_RADIUS;
        let mimo_face = geo.mimo_x - geo.half_w - BALL_RADIUS;
        let reach = geo.half_h + BALL_RADIUS;
        if self.velocity.0 < 0.0
            && previous_x >= player_face
            && self.ball.0 <= player_face
            && (self.ball.1 - self.player_y).abs() <= reach
        {
            self.bounce(Side::Player, player_face);
            sound::cue(Sfx::Bounce);
            world.mimo.squash(0.3);
            // MIMO picks how well it will aim at the return.
            self.aim_error = random(-1.0, 1.0) * geo.half_h * 1.25;
        } else if self.velocity.0 > 0.0
            && previous_x <= mimo_face
            && self.ball.0 >= mimo_face
            && (self.ball.1 - self.mimo_y).abs() <= reach
        {
            self.bounce(Side::Mimo, mimo_face);
            sound::cue(Sfx::Bounce);
            if chance(0.25) {
                world.personality.feel(Expression::Mischievous, 0.7);
            }
        }

        // Points.
        if self.ball.0 < -BALL_RADIUS * 2.0 {
            self.point(Side::Mimo, world);
        } else if self.ball.0 > w + BALL_RADIUS * 2.0 {
            self.point(Side::Player, world);
        }
    }

    fn move_mimo(&mut self, dt: f32, mimo: &Mimo) {
        let (w, h) = self.size;
        // MIMO only chases the ball once it is coming its way, and not at all
        // while its eyes are shut.
        let coming = self.velocity.0 > 0.0 && self.ball.0 > w * 0.3;
        let target = if coming {
            self.ball.1 + self.aim_error
        } else {
            h / 2.0
        };
        let max_speed = h * 0.85 * (1.0 - mimo.sleepiness());
        let delta =
            (self.clamp_paddle(target) - self.mimo_y).clamp(-max_speed * dt, max_speed * dt);
        self.mimo_y += delta;
    }

    fn serve(&mut self) {
        let (w, h) = self.size;
        self.ball = (w / 2.0, h / 2.0);
        let angle = random(0.15, 0.5) * sign();
        let dir = if self.serve_to == Side::Player {
            -1.0
        } else {
            1.0
        };
        let speed = w / 2.4;
        self.velocity = (dir * angle.cos() * speed, angle.sin() * speed);
        self.aim_error = random(-0.5, 0.5) * self.geometry().half_h;
    }

    /// Sends the ball back; the farther from the paddle's center, the
    /// steeper the angle, and every hit is a little faster.
    fn bounce(&mut self, by: Side, face_x: f32) {
        let (paddle_y, dir) = match by {
            Side::Player => (self.player_y, 1.0),
            Side::Mimo => (self.mimo_y, -1.0),
        };
        let reach = self.geometry().half_h + BALL_RADIUS;
        let offset = ((self.ball.1 - paddle_y) / reach).clamp(-1.0, 1.0);
        let angle = offset * 0.9;
        let speed = (self.velocity.0.hypot(self.velocity.1) * 1.06).min(self.size.0 * 1.3);
        self.velocity = (dir * angle.cos() * speed, angle.sin() * speed);
        self.ball.0 = face_x;
    }

    fn point(&mut self, scorer: Side, world: World) {
        let index = if scorer == Side::Player { 0 } else { 1 };
        self.score[index] += 1;
        self.velocity = (0.0, 0.0);
        self.ball = (self.size.0 / 2.0, self.size.1 / 2.0);
        self.serve_in = SERVE_DELAY;
        // The one who lost the point receives the serve.
        self.serve_to = if scorer == Side::Player {
            Side::Mimo
        } else {
            Side::Player
        };

        let won = self.score[index] >= WINNING_SCORE;
        if won {
            self.winner = Some(scorer);
            self.result = Some(self.score[0]);
        }
        sound::cue(match (scorer, won) {
            (Side::Player, true) => Sfx::Win,
            (Side::Mimo, true) => Sfx::Lose,
            (Side::Player, false) => Sfx::Point,
            (Side::Mimo, false) => Sfx::Miss,
        });
        let feeling = match (scorer, won) {
            (Side::Mimo, true) => (Expression::Excited, 3.0),
            (Side::Mimo, false) if chance(0.5) => (Expression::Mischievous, 1.2),
            (Side::Mimo, false) => (Expression::Happy, 1.2),
            (Side::Player, true) => (Expression::Confused, 2.5),
            (Side::Player, false) if chance(0.5) => (Expression::Surprised, 0.9),
            (Side::Player, false) => (Expression::Confused, 1.0),
        };
        world.personality.feel(feeling.0, feeling.1);
        world
            .mimo
            .squash(if scorer == Side::Mimo { 0.6 } else { -0.6 });
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        let geo = self.geometry();
        let (w, h) = (canvas.width(), canvas.height());

        // A dotted net down the middle.
        let net_x = (w / 2.0).floor() as i32;
        for y in (0..h as i32).filter(|y| y % 4 < 2) {
            canvas.set(net_x, y, FAINT);
        }

        let color = mimo.tint(EYE);
        let gaze = mimo.gaze();
        for (side, x, y, inner) in [
            (LEFT, geo.player_x, self.player_y, 1.0),
            (RIGHT, geo.mimo_x, self.mimo_y, -1.0),
        ] {
            draw_eye(
                canvas,
                &Eye {
                    center: (x, y),
                    half: (geo.half_w, geo.half_h),
                    shape: mimo.shape(side),
                    closure: mimo.closure(side),
                    inner,
                    color,
                    glint: Some(gaze),
                },
            );
        }

        if self.winner.is_none() {
            canvas.fill_circle(self.ball.0, self.ball.1, BALL_RADIUS, GLINT);
        }
        (geo.mimo_x + geo.half_w, self.mimo_y - geo.half_h)
    }

    pub fn draw_text(&self, buf: &mut Buffer, stage: Rect) {
        let center = |buf: &mut Buffer, y: u16, text: &str, color| {
            let width = (text.chars().count() as u16).min(stage.width);
            let x = stage.x + (stage.width - width) / 2;
            buf.set_stringn(x, y, text, width as usize, Style::new().fg(color));
        };
        let [you, mimo] = self.score;
        center(
            buf,
            stage.y,
            &format!("you {you}   {mimo} mimo"),
            TEXT.color(),
        );

        let message = match (self.winner, self.paused) {
            (Some(Side::Player), _) => Some("you win!  r to play again"),
            (Some(Side::Mimo), _) => Some("mimo wins  r to play again"),
            (None, true) => Some("paused"),
            (None, false) => None,
        };
        if let Some(message) = message {
            center(buf, stage.y + stage.height / 2, message, DIM.color());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::personality::Personality;

    fn play(pong: &mut Pong, seconds: f32, mimo: &mut Mimo, personality: &mut Personality) {
        for _ in 0..(seconds * 30.0) as usize {
            let world = World {
                mimo,
                personality,
                size: (80.0, 40.0),
            };
            pong.update(1.0 / 30.0, world);
        }
    }

    #[test]
    fn the_ball_bounces_off_a_paddle_in_its_way() {
        let (mut mimo, mut personality) = (Mimo::default(), Personality::default());
        let mut pong = Pong::default();
        pong.resize((80.0, 40.0));
        pong.ball = (12.0, 20.0);
        pong.player_y = 20.0;
        pong.player_target = 20.0;
        pong.velocity = (-40.0, 0.0);
        play(&mut pong, 0.5, &mut mimo, &mut personality);
        assert!(pong.velocity.0 > 0.0, "ball returned");
        assert_eq!(pong.score(), [0, 0]);
    }

    #[test]
    fn a_missed_ball_is_a_point_for_the_other_side() {
        let (mut mimo, mut personality) = (Mimo::default(), Personality::default());
        let mut pong = Pong::default();
        pong.resize((80.0, 40.0));
        pong.ball = (10.0, 4.0);
        pong.player_y = 34.0;
        pong.player_target = 34.0;
        pong.velocity = (-60.0, 0.0);
        play(&mut pong, 1.0, &mut mimo, &mut personality);
        assert_eq!(pong.score(), [0, 1]);
    }

    #[test]
    fn games_end_and_can_restart() {
        let (mut mimo, mut personality) = (Mimo::default(), Personality::default());
        let mut pong = Pong::default();
        pong.resize((80.0, 40.0));
        pong.score = [WINNING_SCORE - 1, 0];
        pong.ball = (70.0, 2.0);
        pong.mimo_y = 36.0;
        pong.velocity = (80.0, 0.0);
        play(&mut pong, 1.0, &mut mimo, &mut personality);
        assert_eq!(pong.winner(), Some(Side::Player));

        let world = World {
            mimo: &mut mimo,
            personality: &mut personality,
            size: (80.0, 40.0),
        };
        assert!(pong.on_key(KeyCode::Char('r'), world));
        assert_eq!(pong.score(), [0, 0]);
        assert_eq!(pong.winner(), None);
    }

    #[test]
    fn a_long_rally_keeps_the_ball_on_the_field() {
        let (mut mimo, mut personality) = (Mimo::default(), Personality::default());
        let mut pong = Pong::default();
        for _ in 0..(120 * 30) {
            // The player paddle tracks the ball perfectly.
            pong.player_target = pong.ball.1;
            let world = World {
                mimo: &mut mimo,
                personality: &mut personality,
                size: (80.0, 40.0),
            };
            pong.update(1.0 / 30.0, world);
            assert!(pong.ball.1 >= 0.0 && pong.ball.1 <= 40.0);
            assert!(pong.ball.0.is_finite());
        }
        let [you, mimo_score] = pong.score();
        assert!(you + mimo_score > 0, "somebody scored in two minutes");
    }

    #[test]
    fn a_finished_round_reports_once() {
        let (mut mimo, mut p) = (
            Mimo::default(),
            crate::mimo::personality::Personality::default(),
        );
        let mut pong = Pong::default();
        assert_eq!(pong.open_score(), None);
        for i in 0..WINNING_SCORE {
            assert_eq!(pong.take_result(), None);
            let world = World {
                mimo: &mut mimo,
                personality: &mut p,
                size: (80.0, 40.0),
            };
            pong.point(Side::Player, world);
            if i + 1 < WINNING_SCORE {
                assert_eq!(pong.open_score(), Some(i + 1));
            }
        }
        assert_eq!(pong.take_result(), Some(WINNING_SCORE));
        assert_eq!(pong.take_result(), None);
    }
}
