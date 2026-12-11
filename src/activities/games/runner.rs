//! Runner: MIMO's eyes run along the ground. Jump over the loose cables,
//! duck under the bugs that fly at eye height. It speeds up as you go.
//!
//! Everything is measured in `u`, the half height of an eye, so the game
//! plays the same at any terminal size.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use super::{World, centered_text};
use crate::anim::{chance, random};
use crate::events::Pointer;
use crate::lang::tr;
use crate::mimo::{Expression, Mimo};
use crate::sound::{self, Sfx};
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{self, Face};
use crate::ui::palette::{DIM, EYE, FAINT, NIGHT, Rgb, TEXT};

const CABLE: Rgb = Rgb(156, 128, 214);
const BUG: Rgb = Rgb(232, 146, 112);
const WING: Rgb = Rgb(190, 200, 220);
/// Seconds in the air for a jump, and its height in `u`.
const AIRTIME: f32 = 1.0;
const JUMP_HEIGHT: f32 = 3.6;
/// How long a duck lasts after pressing down (terminals don't report
/// key releases, so a duck is a short timed squat).
const DUCK_TIME: f32 = 0.9;
/// How squashed the eyes are while ducking.
const DUCK_SCALE: f32 = 0.5;
/// Running speed in `u` per second: start, growth per second, top.
const SPEED_START: f32 = 8.0;
const SPEED_GROWTH: f32 = 0.22;
const SPEED_TOP: f32 = 22.0;
/// The largest cable, in `u`.
const CABLE_WIDTH: f32 = 1.0;
const CABLE_HEIGHT: f32 = 1.4;
/// Bugs only show up once you have run this far.
const BUGS_FROM: f32 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Ready,
    Running,
    Over(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Obstacle {
    /// A cable sticking out of the ground: `x` is its left edge, sizes in `u`.
    Cable { x: f32, width: f32, height: f32 },
    /// A bug flying at eye height; `y` is its center above the ground, in `u`.
    Bug { x: f32, y: f32, flap: f32 },
}

impl Obstacle {
    /// Its box in `u`, as (left, right, bottom, top) with heights measured
    /// up from the ground.
    fn bounds(&self) -> (f32, f32, f32, f32) {
        match *self {
            Obstacle::Cable { x, width, height } => (x, x + width, 0.0, height),
            Obstacle::Bug { x, y, .. } => (x, x + 1.4, y - 0.45, y + 0.45),
        }
    }

    fn x_mut(&mut self) -> &mut f32 {
        match self {
            Obstacle::Cable { x, .. } | Obstacle::Bug { x, .. } => x,
        }
    }
}

pub struct Runner {
    /// The score of a finished round, until the app takes it.
    result: Option<u32>,
    size: (f32, f32),
    phase: Phase,
    /// Height above the ground and vertical speed, in `u`.
    lift: f32,
    rise: f32,
    duck: f32,
    speed: f32,
    /// Distance run, which is the score.
    distance: f32,
    best: f32,
    obstacles: Vec<Obstacle>,
    /// Distance until the next obstacle appears, in `u`.
    next_in: f32,
    /// Pebbles on the ground scroll by to show the speed (x in `u`, depth).
    pebbles: Vec<(f32, f32)>,
    /// The next hundred to celebrate.
    milestone: f32,
}

impl Default for Runner {
    fn default() -> Self {
        Self {
            result: None,
            size: (0.0, 0.0),
            phase: Phase::Ready,
            lift: 0.0,
            rise: 0.0,
            duck: 0.0,
            speed: SPEED_START,
            distance: 0.0,
            best: 0.0,
            obstacles: Vec::new(),
            next_in: 12.0,
            pebbles: Vec::new(),
            milestone: 100.0,
        }
    }
}

impl Runner {
    /// The key the demo presses now: jump cables and duck bugs as they get
    /// close.
    pub fn demo_key(&self) -> Option<KeyCode> {
        match self.phase {
            Phase::Ready => return Some(KeyCode::Char(' ')),
            Phase::Over(t) if t > 0.6 => return Some(KeyCode::Char(' ')),
            Phase::Over(_) => return None,
            Phase::Running => {}
        }
        let body = self.body();
        let next = self
            .obstacles
            .iter()
            .filter(|o| o.bounds().1 > body.0)
            .min_by(|a, b| a.bounds().0.total_cmp(&b.bounds().0))?;
        let gap = next.bounds().0 - body.1;
        match *next {
            Obstacle::Cable { width, .. } => {
                let to_center = gap + (body.1 - body.0) / 2.0 + width / 2.0;
                (to_center < self.speed * AIRTIME / 2.0 && self.lift <= 0.0)
                    .then_some(KeyCode::Char(' '))
            }
            Obstacle::Bug { .. } => {
                (gap < self.speed * 0.3 && !self.ducking()).then_some(KeyCode::Down)
            }
        }
    }

    /// The score of a round that just ended, once.
    pub fn take_result(&mut self) -> Option<u32> {
        self.result.take()
    }

    /// The score so far of a round in play; `None` if none is.
    pub fn open_score(&self) -> Option<u32> {
        (self.phase == Phase::Running).then_some(self.distance as u32)
    }

    /// The size unit: an eye's half height, in pixels.
    fn unit(&self) -> f32 {
        Face::fit(self.size.0, self.size.1, 0.09).half.1.max(1.0)
    }

    /// The stage width in `u`.
    fn width_u(&self) -> f32 {
        self.size.0 / self.unit()
    }

    fn ground_px(&self) -> f32 {
        (self.size.1 * 0.82).floor()
    }

    fn gravity() -> f32 {
        8.0 * JUMP_HEIGHT / (AIRTIME * AIRTIME)
    }

    fn ducking(&self) -> bool {
        self.duck > 0.0 && self.lift <= 0.0
    }

    /// MIMO's face: where it stands, squashed while ducking.
    fn face(&self) -> Face {
        let u = self.unit();
        let mut face = Face::fit(self.size.0, self.size.1, 0.09);
        let (w, _) = face.extent();
        face.center.0 = (self.size.0 * 0.18).max(w / 2.0 + 1.0);
        if self.ducking() {
            face.half.1 *= DUCK_SCALE;
        }
        face.center.1 = self.ground_px() - face.half.1 - self.lift * u;
        face
    }

    /// MIMO's box in `u`: (left, right, bottom, top), a little forgiving.
    fn body(&self) -> (f32, f32, f32, f32) {
        let u = self.unit();
        let face = self.face();
        let half_w = (face.spacing / 2.0 + face.half.0 * 0.8) / u;
        let height = face.half.1 * 2.0 / u * 0.85;
        let cx = face.center.0 / u;
        (cx - half_w, cx + half_w, self.lift, self.lift + height)
    }

    fn restart(&mut self) {
        let best = self.best;
        *self = Runner {
            size: self.size,
            phase: Phase::Running,
            best,
            ..Runner::default()
        };
    }

    fn jump(&mut self) {
        match self.phase {
            Phase::Ready => self.phase = Phase::Running,
            Phase::Over(t) if t > 0.6 => self.restart(),
            Phase::Running if self.lift <= 0.0 => {
                sound::cue(Sfx::Jump);
                self.duck = 0.0;
                self.rise = 4.0 * JUMP_HEIGHT / AIRTIME;
            }
            _ => {}
        }
    }

    fn crouch(&mut self) {
        if self.phase != Phase::Running {
            return;
        }
        if self.lift > 0.0 {
            // In the air: drop down fast.
            self.rise = self.rise.min(-4.0 * JUMP_HEIGHT / AIRTIME);
        }
        self.duck = DUCK_TIME;
    }

    pub fn on_key(&mut self, key: KeyCode, _world: World) -> bool {
        match key {
            KeyCode::Char(' ') | KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('w') => {
                self.jump();
                true
            }
            KeyCode::Enter => {
                if self.phase != Phase::Running {
                    self.jump();
                }
                true
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('s') => {
                self.crouch();
                true
            }
            _ => false,
        }
    }

    pub fn on_mouse(&mut self, pointer: Pointer, _world: World) -> bool {
        match pointer {
            Pointer::Press => self.jump(),
            Pointer::ScrollDown => self.crouch(),
            _ => return false,
        }
        true
    }

    fn spawn(&mut self) {
        let x = self.width_u() + 1.0;
        let obstacle = if self.distance > BUGS_FROM && chance(0.3) {
            Obstacle::Bug {
                x,
                y: random(1.4, 1.9),
                flap: 0.0,
            }
        } else {
            Obstacle::Cable {
                x,
                width: random(0.5, CABLE_WIDTH),
                height: random(0.8, CABLE_HEIGHT),
            }
        };
        self.obstacles.push(obstacle);
        // Room to land and react before the next one, plus some variety.
        let body = self.body();
        let reaction = self.speed * random(1.1, 2.2);
        self.next_in = reaction + (body.1 - body.0) + 1.5;
    }

    pub fn update(&mut self, dt: f32, world: World) {
        if world.size != self.size {
            self.size = world.size;
            // Positions are in `u`, so only what is off-screen needs a fix.
            let width = self.width_u();
            self.obstacles.retain(|o| o.bounds().0 < width + 2.0);
        }
        if self.pebbles.is_empty() {
            let width = self.width_u();
            self.pebbles = (0..14)
                .map(|_| (random(0.0, width), random(0.0, 1.0)))
                .collect();
        }
        let mimo = world.mimo;
        match self.phase {
            Phase::Ready => {
                mimo.look(0.6, 0.0);
                return;
            }
            Phase::Over(t) => {
                self.phase = Phase::Over(t + dt);
                return;
            }
            Phase::Running => {}
        }
        world.personality.engaged();

        // Run.
        self.speed = (self.speed + SPEED_GROWTH * dt).min(SPEED_TOP);
        let step = self.speed * dt;
        self.distance += step;
        for obstacle in &mut self.obstacles {
            *obstacle.x_mut() -= step;
            if let Obstacle::Bug { flap, .. } = obstacle {
                *flap += dt;
            }
        }
        self.obstacles.retain(|o| o.bounds().1 > -2.0);
        let width = self.width_u();
        for pebble in &mut self.pebbles {
            pebble.0 -= step;
            if pebble.0 < 0.0 {
                *pebble = (pebble.0 + width, random(0.0, 1.0));
            }
        }
        self.next_in -= step;
        if self.next_in <= 0.0 {
            self.spawn();
        }

        // Jump and duck.
        if self.lift > 0.0 || self.rise > 0.0 {
            self.rise -= Self::gravity() * dt;
            self.lift += self.rise * dt;
            if self.lift <= 0.0 {
                self.lift = 0.0;
                self.rise = 0.0;
                mimo.squash(0.5);
            }
        }
        self.duck = (self.duck - dt).max(0.0);

        // Eyes on what's coming.
        let body = self.body();
        let ahead = self
            .obstacles
            .iter()
            .map(|o| o.bounds())
            .filter(|b| b.1 > body.0)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match ahead {
            Some(b) if b.0 - body.1 < self.speed * 0.8 => {
                let up = ((b.2 + b.3) / 2.0 - body.2 - 1.0).clamp(-1.0, 1.0);
                mimo.look(0.9, -up * 0.6);
            }
            _ => mimo.look(0.6, if self.lift > 0.0 { -0.3 } else { 0.0 }),
        }

        // A little cheer every hundred.
        if self.distance >= self.milestone {
            self.milestone += 100.0;
            sound::cue(Sfx::Point);
            world.personality.feel(Expression::Happy, 0.8);
        }

        // Crash.
        let hit = self.obstacles.iter().any(|o| {
            let b = o.bounds();
            b.0 < body.1 && b.1 > body.0 && b.2 < body.3 && b.3 > body.2
        });
        if hit {
            self.phase = Phase::Over(0.0);
            sound::cue(Sfx::Crash);
            self.best = self.best.max(self.distance);
            self.result = Some(self.distance as u32);
            mimo.squash(-0.8);
            world.personality.on_dizzy(mimo);
        }
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        let u = self.unit();
        let ground = self.ground_px();
        let (w, h) = (canvas.width(), canvas.height());

        // The ground line and the pebbles below it.
        for x in 0..w as i32 {
            canvas.set(x, ground as i32, FAINT);
        }
        let below = (h - ground - 1.0).max(0.0);
        for &(x, depth) in &self.pebbles {
            let y = ground + 1.0 + depth * below;
            canvas.set((x * u) as i32, y as i32, FAINT.mix(NIGHT, 0.4));
        }

        for obstacle in &self.obstacles {
            match *obstacle {
                Obstacle::Cable { x, width, height } => {
                    // A wavy cord with a plug on top.
                    let (left, top) = (x * u, ground - height * u);
                    let right = (x + width) * u;
                    for py in top.round() as i32..ground as i32 {
                        let wave = ((py as f32) * 0.9).sin() * 0.5;
                        let mid = (left + right) / 2.0 + wave;
                        canvas.set(mid as i32, py, CABLE);
                        canvas.set(mid as i32 + 1, py, CABLE.mix(NIGHT, 0.35));
                    }
                    for px in left.round() as i32..=right.round() as i32 {
                        canvas.set(px, top.round() as i32, CABLE);
                    }
                }
                Obstacle::Bug { x, y, flap } => {
                    let (cx, cy) = ((x + 0.7) * u, ground - y * u);
                    canvas.fill_circle(cx, cy, (u * 0.45).max(1.0), BUG);
                    let up = (flap * 18.0).sin() > 0.0;
                    let wing_y = if up { cy - u * 0.6 } else { cy - u * 0.2 };
                    canvas.set(cx as i32 - 1, wing_y as i32, WING);
                    canvas.set(cx as i32 + 1, wing_y as i32, WING);
                }
            }
        }

        let color = if matches!(self.phase, Phase::Over(_)) {
            EYE.mix(NIGHT, 0.35)
        } else {
            EYE
        };
        eyes::draw_face(canvas, &self.face(), mimo, color)
    }

    pub fn draw_text(&self, buf: &mut Buffer, stage: Rect) {
        let header = format!(
            "{:05}  ·  {} {:05}",
            self.distance as u32,
            tr("best", "récord"),
            self.best as u32
        );
        centered_text(buf, stage, stage.y, &header, TEXT.color());
        let message = match self.phase {
            Phase::Ready => tr(
                "space to run  ·  jump the cables, duck the bugs",
                "espacio para correr  ·  salta cables, esquiva bichos",
            ),
            Phase::Over(t) if t > 0.6 => tr(
                "ouch!  space to run again",
                "¡auch!  espacio para correr otra vez",
            ),
            _ => "",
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

    fn tick(r: &mut Runner, mimo: &mut Mimo, p: &mut Personality) {
        r.update(
            1.0 / 30.0,
            World {
                mimo,
                personality: p,
                size: SIZE,
            },
        );
    }

    /// Plays like an attentive person: jumps cables and ducks bugs when
    /// they get close, with a human-ish reaction delay.
    fn autopilot(r: &mut Runner) {
        let body = r.body();
        let Some(next) = r
            .obstacles
            .iter()
            .filter(|o| o.bounds().1 > body.0)
            .min_by(|a, b| a.bounds().0.total_cmp(&b.bounds().0))
            .copied()
        else {
            return;
        };
        let gap = next.bounds().0 - body.1;
        match next {
            Obstacle::Cable { width, .. } => {
                // Take off so the top of the jump is right over the cable.
                let to_center = gap + (body.1 - body.0) / 2.0 + width / 2.0;
                if to_center < r.speed * AIRTIME / 2.0 && r.lift <= 0.0 {
                    r.jump();
                }
            }
            Obstacle::Bug { .. } if gap < r.speed * 0.3 && !r.ducking() => r.crouch(),
            Obstacle::Bug { .. } => {}
        }
    }

    #[test]
    fn a_careful_player_can_keep_running() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        for seed in 0..10 {
            fastrand::seed(seed);
            let mut r = Runner::default();
            r.jump();
            let mut saw_bug = false;
            for _ in 0..(90 * 30) {
                autopilot(&mut r);
                tick(&mut r, &mut mimo, &mut p);
                saw_bug |= r
                    .obstacles
                    .iter()
                    .any(|o| matches!(o, Obstacle::Bug { .. }));
                assert_eq!(r.phase, Phase::Running, "seed {seed} at {}", r.distance);
            }
            assert!(saw_bug, "bugs show up");
            assert!(
                (r.speed - SPEED_TOP).abs() < 0.01,
                "and it reaches top speed"
            );
        }
    }

    #[test]
    fn the_worst_cable_leaves_time_to_react_at_the_slowest_speed() {
        let r = Runner {
            size: SIZE,
            ..Runner::default()
        };
        let body = r.body();
        // Time spent above the cable's height, and the time needed to pass it.
        let above = AIRTIME * (1.0 - CABLE_HEIGHT / JUMP_HEIGHT).sqrt();
        let needed = (body.1 - body.0 + CABLE_WIDTH) / SPEED_START;
        assert!(above - needed > 0.12, "margin {:.3}s", above - needed);
    }

    #[test]
    fn standing_still_crashes_and_you_can_run_again() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut r = Runner::default();
        r.jump();
        for _ in 0..(30 * 30) {
            tick(&mut r, &mut mimo, &mut p);
            if matches!(r.phase, Phase::Over(_)) {
                break;
            }
        }
        assert!(matches!(r.phase, Phase::Over(_)));
        let reached = r.distance;
        assert!(reached > 0.0 && r.best == reached);
        assert_eq!(p.words(), Some("whoa"));

        r.jump();
        assert!(
            r.distance > 0.0,
            "too soon after the crash, nothing happens"
        );
        for _ in 0..30 {
            tick(&mut r, &mut mimo, &mut p);
        }
        r.jump();
        assert_eq!(r.phase, Phase::Running);
        assert_eq!(r.distance, 0.0);
        assert_eq!(r.best, reached);
    }

    #[test]
    fn ducking_passes_under_a_bug_but_not_standing() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut r = Runner::default();
        tick(&mut r, &mut mimo, &mut p);
        let body = r.body();
        let bug = Obstacle::Bug {
            x: body.0,
            y: 1.6,
            flap: 0.0,
        };
        let (_, _, bottom, _) = bug.bounds();
        assert!(bottom < body.3, "standing, the bug is at eye height");
        r.phase = Phase::Running;
        r.crouch();
        assert!(bottom > r.body().3, "ducking, it flies over");
    }

    #[test]
    fn a_finished_round_reports_once() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut r = Runner::default();
        assert_eq!(r.open_score(), None);
        r.jump();
        for _ in 0..(30 * 30) {
            tick(&mut r, &mut mimo, &mut p);
            if matches!(r.phase, Phase::Over(_)) {
                break;
            }
            assert_eq!(r.open_score(), Some(r.distance as u32));
        }
        assert_eq!(r.take_result(), Some(r.distance as u32));
        assert_eq!(r.take_result(), None);
    }
}
