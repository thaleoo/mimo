//! Whack-a-mole, with a catch: MIMO watches from above, but now and then it
//! hides in a hole itself, just to see what you do. Hit the critters, not
//! MIMO. A round lasts 45 seconds.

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
use crate::ui::palette::{DIM, EYE, NIGHT, Rgb, TEXT};

const ROUND: f32 = 45.0;
const COLS: usize = 3;
const ROWS: usize = 2;
const HOLES: usize = COLS * ROWS;

const GROUND: Rgb = Rgb(38, 44, 40);
const HOLE: Rgb = Rgb(12, 13, 16);
const RIM: Rgb = Rgb(70, 78, 66);
const CRITTER: Rgb = Rgb(150, 112, 170);
const GOLD: Rgb = Rgb(240, 200, 110);
const HAMMER: Rgb = Rgb(236, 112, 140);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Who {
    Critter,
    /// Worth more, and quicker.
    Golden,
    /// MIMO itself. Don't.
    Mimo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pop {
    /// Coming up, 0..1.
    Rising(f32),
    /// Up, with seconds left before it ducks.
    Up(f32),
    /// Just got whacked: squashed, then gone.
    Hit(f32),
    /// Going back down, 1..0.
    Sinking(f32),
}

#[derive(Clone, Copy, Debug)]
struct Popper {
    hole: usize,
    who: Who,
    pop: Pop,
}

impl Popper {
    /// How far out of the hole, 0..1.
    fn height(&self) -> f32 {
        match self.pop {
            Pop::Rising(t) => t,
            Pop::Up(_) => 1.0,
            Pop::Hit(t) => (1.0 - t / 0.3).max(0.0) * 0.6,
            Pop::Sinking(t) => t,
        }
    }

    fn whackable(&self) -> bool {
        matches!(self.pop, Pop::Rising(_) | Pop::Up(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Ready,
    Play,
    Over,
}

pub struct Mole {
    /// The score of a finished round, until the app takes it.
    result: Option<u32>,
    size: (f32, f32),
    phase: Phase,
    left: f32,
    poppers: Vec<Popper>,
    spawn_in: f32,
    cursor: usize,
    /// The hammer comes down for a moment after a whack.
    swing: f32,
    score: u32,
    best: u32,
    /// How many times you hit MIMO this round.
    bonks: u32,
}

impl Default for Mole {
    fn default() -> Self {
        Self {
            result: None,
            size: (0.0, 0.0),
            phase: Phase::Ready,
            left: ROUND,
            poppers: Vec::new(),
            spawn_in: 0.6,
            cursor: 4,
            swing: 0.0,
            score: 0,
            best: 0,
            bonks: 0,
        }
    }
}

/// A hole: its center (on the ground line) and half width.
struct Hole {
    x: f32,
    y: f32,
    half: f32,
}

impl Mole {
    /// The key the demo presses now: towards a critter that is up (never
    /// MIMO), and whack it on arrival.
    pub fn demo_key(&self) -> Option<KeyCode> {
        if self.phase != Phase::Play {
            return Some(KeyCode::Char(' '));
        }
        let target = self
            .poppers
            .iter()
            .find(|p| p.who != Who::Mimo && p.whackable())?
            .hole;
        let (col, row) = (self.cursor % COLS, self.cursor / COLS);
        let (tcol, trow) = (target % COLS, target / COLS);
        Some(if tcol < col {
            KeyCode::Left
        } else if tcol > col {
            KeyCode::Right
        } else if trow < row {
            KeyCode::Up
        } else if trow > row {
            KeyCode::Down
        } else {
            KeyCode::Char(' ')
        })
    }

    /// The score of a round that just ended, once.
    pub fn take_result(&mut self) -> Option<u32> {
        self.result.take()
    }

    /// The score so far of a round in play; `None` if none is.
    pub fn open_score(&self) -> Option<u32> {
        (self.phase == Phase::Play).then_some(self.score)
    }

    fn hole(&self, i: usize) -> Hole {
        let (w, h) = self.size;
        let col = (i % COLS) as f32;
        let row = (i / COLS) as f32;
        let half = (w * 0.085).clamp(3.0, 11.0);
        Hole {
            x: w * (0.22 + 0.28 * col),
            y: h * (0.56 + 0.3 * row),
            half,
        }
    }

    /// MIMO watching from above (when it isn't hiding in a hole).
    fn face(&self) -> Face {
        let (w, h) = self.size;
        let mut face = Face::fit(w, h, 0.08);
        face.center = (w / 2.0, h * 0.2);
        face
    }

    /// MIMO's face peeking out of a hole.
    fn hole_face(&self, hole: &Hole, height: f32) -> Face {
        let mut face = Face::fit(self.size.0, self.size.1, 0.05);
        let scale = (hole.half * 0.8) / (face.spacing / 2.0 + face.half.0).max(0.1);
        if scale < 1.0 {
            face.half = (face.half.0 * scale, face.half.1 * scale);
            face.spacing *= scale;
            face.reach = (face.reach.0 * scale, face.reach.1 * scale);
        }
        let rise = (face.half.1 * 2.0 + 1.0) * height;
        face.center = (hole.x, hole.y - rise + face.half.1);
        face
    }

    fn hiding(&self) -> Option<&Popper> {
        self.poppers.iter().find(|p| p.who == Who::Mimo)
    }

    fn start(&mut self) {
        let (size, best, cursor) = (self.size, self.best, self.cursor);
        *self = Mole {
            size,
            best,
            cursor,
            phase: Phase::Play,
            ..Mole::default()
        };
        sound::cue(Sfx::Go);
    }

    fn spawn(&mut self) {
        let busy: Vec<usize> = self.poppers.iter().map(|p| p.hole).collect();
        let free: Vec<usize> = (0..HOLES).filter(|h| !busy.contains(h)).collect();
        // It gets busier as the round goes on.
        let pace = 1.0 - self.left / ROUND;
        let most = if pace > 0.5 { 3 } else { 2 };
        if free.is_empty() || self.poppers.len() >= most {
            self.spawn_in = 0.2;
            return;
        }
        let hole = free[fastrand::usize(..free.len())];
        let who = if self.hiding().is_none() && chance(0.14) {
            Who::Mimo
        } else if chance(0.1) {
            Who::Golden
        } else {
            Who::Critter
        };
        self.poppers.push(Popper {
            hole,
            who,
            pop: Pop::Rising(0.0),
        });
        self.spawn_in = random(0.45, 0.9) * (1.0 - pace * 0.45);
    }

    fn stay(&self, who: Who) -> f32 {
        let pace = 1.0 - self.left / ROUND;
        let base = random(0.7, 1.25) * (1.0 - pace * 0.4);
        match who {
            Who::Golden => base * 0.6,
            Who::Mimo => base * 1.3,
            Who::Critter => base,
        }
    }

    fn whack(&mut self, hole: usize, world: &mut World) {
        if self.phase != Phase::Play {
            self.start();
            return;
        }
        self.cursor = hole;
        self.swing = 0.18;
        let Some(popper) = self
            .poppers
            .iter_mut()
            .find(|p| p.hole == hole && p.whackable())
        else {
            sound::cue(Sfx::Swish);
            return;
        };
        popper.pop = Pop::Hit(0.0);
        match popper.who {
            Who::Critter => {
                sound::cue(Sfx::Point);
                self.score += 1;
                // MIMO flinches a little at every whack.
                world.mimo.twitch(0.35);
            }
            Who::Golden => {
                sound::cue(Sfx::Star);
                self.score += 3;
                world.personality.feel(Expression::Excited, 0.8);
            }
            Who::Mimo => {
                sound::cue(Sfx::Rock);
                self.score = self.score.saturating_sub(3);
                self.bonks += 1;
                world.mimo.squash(-0.8);
                world.personality.speak("hey!", 1.4);
                world.personality.feel(Expression::Confused, 1.6);
            }
        }
    }

    fn hole_at(&self, at: (f32, f32)) -> Option<usize> {
        (0..HOLES).find(|&i| {
            let hole = self.hole(i);
            (at.0 - hole.x).abs() <= hole.half + 1.0
                && at.1 <= hole.y + hole.half * 0.4 + 1.0
                && at.1 >= hole.y - hole.half * 1.6 - 2.0
        })
    }

    pub fn on_key(&mut self, key: KeyCode, mut world: World) -> bool {
        let (col, row) = (self.cursor % COLS, self.cursor / COLS);
        let moved = match key {
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('a') => {
                Some((col + COLS - 1) % COLS + row * COLS)
            }
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('d') => {
                Some((col + 1) % COLS + row * COLS)
            }
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('w') => {
                Some(col + (row + ROWS - 1) % ROWS * COLS)
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('s') => {
                Some(col + (row + 1) % ROWS * COLS)
            }
            _ => None,
        };
        if let Some(cursor) = moved {
            self.cursor = cursor;
            return true;
        }
        match key {
            KeyCode::Char(' ') | KeyCode::Enter => {
                self.whack(self.cursor, &mut world);
                true
            }
            _ => false,
        }
    }

    pub fn on_mouse(&mut self, pointer: Pointer, at: (f32, f32), mut world: World) -> bool {
        let Some(hole) = self.hole_at(at) else {
            return false;
        };
        match pointer {
            Pointer::Move | Pointer::Drag => {
                self.cursor = hole;
                true
            }
            Pointer::Press => {
                self.whack(hole, &mut world);
                true
            }
            _ => false,
        }
    }

    pub fn update(&mut self, dt: f32, world: World) {
        self.size = world.size;
        self.swing = (self.swing - dt).max(0.0);

        // MIMO watches whatever is up, or the hammer.
        if self.hiding().is_none() {
            let face = self.face();
            let target = self
                .poppers
                .iter()
                .filter(|p| p.whackable())
                .map(|p| p.hole)
                .next()
                .unwrap_or(self.cursor);
            let hole = self.hole(target);
            let (gx, gy) = face.gaze_toward((hole.x, hole.y - hole.half));
            world.mimo.look(gx, gy);
        } else {
            // Peeking out, it keeps an eye on the hammer.
            let hole = self.hole(self.cursor);
            world.mimo.look(((hole.x / self.size.0) - 0.5) * 2.0, -0.3);
        }

        if self.phase != Phase::Play {
            self.poppers.clear();
            return;
        }
        world.personality.engaged();
        let before = self.left;
        self.left -= dt;
        // The last five seconds tick away out loud.
        if self.left > 0.0 && self.left < 5.0 && before.ceil() != self.left.ceil() {
            sound::cue(Sfx::Beep);
        }
        if self.left <= 0.0 {
            self.left = 0.0;
            self.phase = Phase::Over;
            self.best = self.best.max(self.score);
            self.result = Some(self.score);
            let won = self.score >= 20 && self.bonks == 0;
            sound::cue(if won { Sfx::Win } else { Sfx::Lose });
            world.personality.feel(
                if won {
                    Expression::Happy
                } else {
                    Expression::Mischievous
                },
                1.6,
            );
            return;
        }
        self.spawn_in -= dt;
        if self.spawn_in <= 0.0 {
            self.spawn();
        }

        let mut escaped_mimo = false;
        for i in 0..self.poppers.len() {
            let who = self.poppers[i].who;
            let next = match self.poppers[i].pop {
                Pop::Rising(t) if t + dt / 0.14 >= 1.0 => Some(Pop::Up(self.stay(who))),
                Pop::Rising(t) => Some(Pop::Rising(t + dt / 0.14)),
                Pop::Up(t) if t - dt <= 0.0 => Some(Pop::Sinking(1.0)),
                Pop::Up(t) => Some(Pop::Up(t - dt)),
                Pop::Hit(t) if t + dt >= 0.3 => None,
                Pop::Hit(t) => Some(Pop::Hit(t + dt)),
                Pop::Sinking(t) if t - dt / 0.14 <= 0.0 => {
                    escaped_mimo |= who == Who::Mimo;
                    None
                }
                Pop::Sinking(t) => Some(Pop::Sinking(t - dt / 0.14)),
            };
            match next {
                Some(pop) => self.poppers[i].pop = pop,
                None => self.poppers[i].hole = usize::MAX,
            }
        }
        self.poppers.retain(|p| p.hole != usize::MAX);
        if escaped_mimo {
            // You let it be: it's pleased with itself.
            world.personality.speak("hehe", 1.0);
            world.personality.feel(Expression::Mischievous, 1.0);
        }
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        let (w, h) = self.size;
        // The ground: from just above the first row of holes down.
        let ground_top = (self.hole(0).y - self.hole(0).half * 1.4) as i32;
        for y in ground_top.max(0)..h as i32 {
            let t = (y - ground_top) as f32 / (h - ground_top as f32).max(1.0);
            for x in 0..w as i32 {
                canvas.set(x, y, GROUND.mix(NIGHT, 0.5 - t * 0.5));
            }
        }

        let mut anchor = None;
        for i in 0..HOLES {
            let hole = self.hole(i);
            let ry = hole.half * 0.35;
            // The dark back half of the hole, then whoever is in it, then
            // the front lip so they look like they come out of the ground.
            ellipse(canvas, hole.x, hole.y, hole.half, ry, HOLE, Half::Back);
            if let Some(p) = self.poppers.iter().find(|p| p.hole == i) {
                let height = p.height();
                match p.who {
                    Who::Mimo => {
                        let face = self.hole_face(&hole, height);
                        let mut clipped = PixelCanvas::new(w as u16, (h / 2.0) as u16);
                        let a = eyes::draw_face(&mut clipped, &face, mimo, EYE);
                        copy_above(&clipped, canvas, hole.y);
                        anchor = Some(a);
                    }
                    who => critter(canvas, &hole, height, who, matches!(p.pop, Pop::Hit(_))),
                }
            }
            ellipse(canvas, hole.x, hole.y, hole.half, ry, HOLE, Half::Front);
            let rim = if i == self.cursor && self.phase == Phase::Play {
                HAMMER
            } else {
                RIM
            };
            ellipse_outline(canvas, hole.x, hole.y, hole.half + 1.0, ry + 1.0, rim);
        }

        // The hammer over the selected hole.
        if self.phase == Phase::Play {
            let hole = self.hole(self.cursor);
            // Raised just above its hole, and down on it while swinging.
            let lift = if self.swing > 0.0 { 0.0 } else { 3.0 };
            let y = hole.y - hole.half * 0.35 - 1.0 - lift;
            for dx in -2..=2 {
                for dy in -1..=0 {
                    canvas.set(
                        (hole.x + dx as f32 * 1.0) as i32,
                        (y + dy as f32) as i32,
                        HAMMER,
                    );
                }
            }
            for dy in 1..4 {
                canvas.set(
                    (hole.x + 3.0) as i32,
                    (y - dy as f32 + 1.0) as i32,
                    DIM_HANDLE,
                );
            }
        }

        match anchor {
            Some(a) => a,
            None => eyes::draw_face(canvas, &self.face(), mimo, EYE),
        }
    }

    pub fn draw_text(&self, buf: &mut Buffer, stage: Rect) {
        let header = format!(
            "{} {}  ·  {} {:>2}  ·  {} {}",
            tr("score", "puntos"),
            self.score,
            tr("time", "tiempo"),
            self.left.ceil() as u32,
            tr("best", "récord"),
            self.best.max(self.score)
        );
        centered_text(buf, stage, stage.y, &header, TEXT.color());
        let message = match self.phase {
            Phase::Ready => tr(
                "whack the critters, not mimo  ·  arrows + space, or click",
                "golpea a los bichos, no a mimo  ·  flechas + espacio, o clic",
            ),
            Phase::Over if self.bonks > 0 => tr(
                "time!  you bonked mimo  ·  space to play again",
                "¡tiempo!  le pegaste a mimo  ·  espacio para jugar otra vez",
            ),
            Phase::Over => tr(
                "time!  space to play again",
                "¡tiempo!  espacio para jugar otra vez",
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

    pub fn status(&self) -> String {
        format!("{} · {}", tr("whack", "topo"), self.score)
    }
}

const DIM_HANDLE: Rgb = Rgb(150, 120, 96);

#[derive(Clone, Copy, PartialEq)]
enum Half {
    Back,
    Front,
}

fn ellipse(canvas: &mut PixelCanvas, cx: f32, cy: f32, rx: f32, ry: f32, color: Rgb, half: Half) {
    let (x0, x1) = ((cx - rx).floor() as i32, (cx + rx).ceil() as i32);
    let (y0, y1) = ((cy - ry).floor() as i32, (cy + ry).ceil() as i32);
    for y in y0..=y1 {
        let back = (y as f32 + 0.5) < cy;
        if back != (half == Half::Back) {
            continue;
        }
        for x in x0..=x1 {
            let dx = (x as f32 + 0.5 - cx) / rx;
            let dy = (y as f32 + 0.5 - cy) / ry.max(0.5);
            if dx * dx + dy * dy <= 1.0 {
                canvas.set(x, y, color);
            }
        }
    }
}

fn ellipse_outline(canvas: &mut PixelCanvas, cx: f32, cy: f32, rx: f32, ry: f32, color: Rgb) {
    let steps = (rx * 8.0) as usize + 8;
    for i in 0..steps {
        let a = i as f32 / steps as f32 * std::f32::consts::TAU;
        // Only the front of the rim: the back sits behind whoever pops up.
        if a.sin() < -0.2 {
            continue;
        }
        canvas.set(
            (cx + a.cos() * rx).round() as i32,
            (cy + a.sin() * ry).round() as i32,
            color,
        );
    }
}

/// A round little critter with grumpy eyes, `height` of the way out.
fn critter(canvas: &mut PixelCanvas, hole: &Hole, height: f32, who: Who, hit: bool) {
    if height <= 0.0 {
        return;
    }
    let color = if who == Who::Golden { GOLD } else { CRITTER };
    let r = hole.half * 0.72;
    let squash = if hit { 0.6 } else { 1.0 };
    let top = hole.y - (r * 2.0 * squash) * height;
    let cy = top + r * squash;
    for y in top.floor() as i32..=hole.y as i32 {
        for x in (hole.x - r).floor() as i32..=(hole.x + r).ceil() as i32 {
            let dx = (x as f32 + 0.5 - hole.x) / r;
            let dy = (y as f32 + 0.5 - cy) / (r * squash);
            // A dome on top, straight sides below.
            let inside = if (y as f32) < cy {
                dx * dx + dy * dy <= 1.0
            } else {
                dx.abs() <= 1.0
            };
            if inside {
                let shade = 0.25 * dx.max(0.0);
                canvas.set(x, y, color.mix(NIGHT, shade));
            }
        }
    }
    // Eyes: two dots, crosses when whacked.
    let ey = (cy + r * 0.05).round() as i32;
    for side in [-1.0f32, 1.0] {
        let ex = (hole.x + side * r * 0.4).round() as i32;
        if ey as f32 >= hole.y {
            continue;
        }
        if hit {
            canvas.set(ex - 1, ey - 1, NIGHT);
            canvas.set(ex + 1, ey + 1, NIGHT);
            canvas.set(ex, ey, NIGHT);
        } else {
            canvas.set(ex, ey, NIGHT);
            canvas.set(ex, ey - 1, NIGHT);
        }
    }
}

/// Copies what was drawn above the ground line `limit` onto the canvas.
fn copy_above(from: &PixelCanvas, to: &mut PixelCanvas, limit: f32) {
    for y in 0..(limit.ceil() as i32).min(from.height() as i32) {
        for x in 0..from.width() as i32 {
            if let Some(color) = from.get(x, y) {
                to.set(x, y, color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::personality::Personality;

    const SIZE: (f32, f32) = (80.0, 44.0);

    fn tick(m: &mut Mole, mimo: &mut Mimo, p: &mut Personality, seconds: f32) {
        for _ in 0..(seconds * 30.0).round() as usize {
            m.update(
                1.0 / 30.0,
                World {
                    mimo,
                    personality: p,
                    size: SIZE,
                },
            );
        }
    }

    fn up(m: &mut Mole, hole: usize, who: Who) {
        m.poppers.clear();
        m.poppers.push(Popper {
            hole,
            who,
            pop: Pop::Up(5.0),
        });
        m.spawn_in = 100.0;
    }

    fn whack(m: &mut Mole, mimo: &mut Mimo, p: &mut Personality, hole: usize) {
        let mut world = World {
            mimo,
            personality: p,
            size: SIZE,
        };
        m.whack(hole, &mut world);
    }

    #[test]
    fn critters_score_and_mimo_costs() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut m = Mole::default();
        tick(&mut m, &mut mimo, &mut p, 0.1);
        m.start();
        up(&mut m, 2, Who::Critter);
        whack(&mut m, &mut mimo, &mut p, 2);
        assert_eq!(m.score, 1);
        up(&mut m, 0, Who::Golden);
        whack(&mut m, &mut mimo, &mut p, 0);
        assert_eq!(m.score, 4);
        // An empty hole: nothing happens.
        whack(&mut m, &mut mimo, &mut p, 5);
        assert_eq!(m.score, 4);
        up(&mut m, 3, Who::Mimo);
        whack(&mut m, &mut mimo, &mut p, 3);
        assert_eq!((m.score, m.bonks), (1, 1));
        assert_eq!(p.words(), Some("hey!"));
    }

    #[test]
    fn a_round_ends_after_its_time_and_space_starts_again() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut m = Mole::default();
        tick(&mut m, &mut mimo, &mut p, 0.1);
        m.start();
        m.score = 7;
        tick(&mut m, &mut mimo, &mut p, ROUND + 0.5);
        assert_eq!(m.phase, Phase::Over);
        assert_eq!(m.best, 7);
        let world = World {
            mimo: &mut mimo,
            personality: &mut p,
            size: SIZE,
        };
        assert!(m.on_key(KeyCode::Char(' '), world));
        assert_eq!((m.phase, m.score, m.best), (Phase::Play, 0, 7));
    }

    #[test]
    fn things_pop_up_and_go_down_on_their_own() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut m = Mole::default();
        tick(&mut m, &mut mimo, &mut p, 0.1);
        m.start();
        let mut most = 0;
        let mut mimos = 0;
        for _ in 0..(30 * 30) {
            tick(&mut m, &mut mimo, &mut p, 1.0 / 30.0);
            most = most.max(m.poppers.len());
            mimos = mimos.max(m.poppers.iter().filter(|p| p.who == Who::Mimo).count());
            let mut holes: Vec<usize> = m.poppers.iter().map(|p| p.hole).collect();
            holes.dedup();
            assert_eq!(holes.len(), m.poppers.len(), "one per hole");
        }
        assert!((1..=3).contains(&most), "{most}");
        assert!(mimos <= 1, "only one mimo");
    }

    #[test]
    fn arrows_move_the_hammer_around_the_holes_and_clicks_find_them() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut m = Mole::default();
        tick(&mut m, &mut mimo, &mut p, 0.1);
        assert_eq!(m.cursor, 4);
        for (key, expect) in [
            (KeyCode::Left, 3),
            (KeyCode::Left, 5),
            (KeyCode::Up, 2),
            (KeyCode::Right, 0),
        ] {
            let world = World {
                mimo: &mut mimo,
                personality: &mut p,
                size: SIZE,
            };
            m.on_key(key, world);
            assert_eq!(m.cursor, expect);
        }
        for i in 0..HOLES {
            let hole = m.hole(i);
            assert_eq!(m.hole_at((hole.x, hole.y - 1.0)), Some(i));
        }
        assert_eq!(m.hole_at((1.0, 1.0)), None);
    }

    #[test]
    fn it_draws_at_any_size() {
        let mimo = Mimo::default();
        for size in [(20.0, 10.0), (80.0, 44.0), (200.0, 110.0)] {
            let m = Mole {
                size,
                phase: Phase::Play,
                poppers: vec![
                    Popper {
                        hole: 0,
                        who: Who::Mimo,
                        pop: Pop::Up(1.0),
                    },
                    Popper {
                        hole: 1,
                        who: Who::Critter,
                        pop: Pop::Hit(0.1),
                    },
                    Popper {
                        hole: 5,
                        who: Who::Golden,
                        pop: Pop::Rising(0.5),
                    },
                ],
                ..Mole::default()
            };
            let mut canvas = PixelCanvas::new(size.0 as u16, (size.1 / 2.0) as u16);
            m.draw(&mut canvas, &mimo);
        }
    }

    #[test]
    fn a_finished_round_reports_once() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut m = Mole::default();
        tick(&mut m, &mut mimo, &mut p, 0.1);
        assert_eq!(m.open_score(), None);
        m.start();
        m.score = 7;
        assert_eq!(m.open_score(), Some(7));
        m.left = 0.01;
        tick(&mut m, &mut mimo, &mut p, 0.1);
        assert_eq!(m.take_result(), Some(7));
        assert_eq!(m.take_result(), None);
        assert_eq!(m.open_score(), None);
    }
}
