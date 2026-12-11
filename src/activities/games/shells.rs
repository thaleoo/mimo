//! Shell game: a ball goes under one of three cups, MIMO shuffles them, and
//! you guess. While you think, MIMO glances at a cup as a hint… but it is
//! mischievous sometimes, and its face gives it away when it lies.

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
use crate::ui::palette::{DIM, EYE, GLINT, NIGHT, Rgb, TEXT};

const CUPS: usize = 3;
const CUP: Rgb = Rgb(214, 150, 118);
const BALL: Rgb = Rgb(245, 224, 138);
/// Seconds the ball is shown before shuffling, and the result after a guess.
const REVEAL: f32 = 1.4;
const RESULT: f32 = 2.2;
/// When MIMO gives its hint, after you start guessing.
const HINT_AT: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Reveal(f32),
    /// Swapping the cups at slots `a` and `b`; `t` goes 0 → 1.
    Shuffle {
        swaps_left: u32,
        a: usize,
        b: usize,
        t: f32,
    },
    Guess(f32),
    Result {
        t: f32,
        picked: usize,
    },
}

pub struct Shells {
    /// The score of a finished round, until the app takes it.
    result: Option<u32>,
    size: (f32, f32),
    /// Slot the ball is under.
    ball: usize,
    phase: Phase,
    /// Slot you are pointing at.
    cursor: usize,
    /// MIMO's hint for this round: the slot it looks at, and whether it lies.
    hint: Option<(usize, bool)>,
    round: u32,
    streak: u32,
    best: u32,
}

impl Default for Shells {
    fn default() -> Self {
        Self {
            result: None,
            size: (0.0, 0.0),
            ball: fastrand::usize(..CUPS),
            phase: Phase::Reveal(REVEAL),
            cursor: 1,
            hint: None,
            round: 1,
            streak: 0,
            best: 0,
        }
    }
}

/// Cup and stage measurements, in pixels.
struct Geometry {
    slot_x: [f32; CUPS],
    base_y: f32,
    half_w: f32,
    height: f32,
}

impl Shells {
    /// The key the demo presses now: wander along the cups, then lift one.
    pub fn demo_key(&self) -> Option<KeyCode> {
        match self.phase {
            Phase::Guess(_) if fastrand::bool() => Some(KeyCode::Right),
            Phase::Guess(_) => Some(KeyCode::Enter),
            _ => None,
        }
    }

    /// The score of a round that just ended, once.
    pub fn take_result(&mut self) -> Option<u32> {
        self.result.take()
    }

    /// The score so far of a round in play; `None` if none is.
    pub fn open_score(&self) -> Option<u32> {
        (self.streak > 0).then_some(self.streak)
    }

    fn geometry(&self) -> Geometry {
        let (w, h) = self.size;
        let half_w = (w * 0.06).clamp(2.5, 8.0);
        let spread = (w * 0.2).max(half_w * 2.6);
        Geometry {
            slot_x: [w / 2.0 - spread, w / 2.0, w / 2.0 + spread],
            base_y: h * 0.86,
            half_w,
            height: (half_w * 1.3).min(h * 0.3),
        }
    }

    fn face(&self) -> Face {
        let (w, h) = self.size;
        let mut face = Face::fit(w, h * 0.5, 0.32);
        face.center.1 = h * 0.27;
        face
    }

    fn swaps(&self) -> u32 {
        (3 + self.round * 2).min(15)
    }

    fn swap_time(&self) -> f32 {
        (0.6 - 0.04 * self.round as f32).max(0.22)
    }

    fn next_swap(&self, swaps_left: u32) -> Phase {
        sound::cue(Sfx::Swish);
        let a = fastrand::usize(..CUPS);
        let b = (a + fastrand::usize(1..CUPS)) % CUPS;
        Phase::Shuffle {
            swaps_left,
            a,
            b,
            t: 0.0,
        }
    }

    pub fn on_key(&mut self, key: KeyCode, world: World) -> bool {
        match key {
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('a') => {
                self.cursor = (self.cursor + CUPS - 1) % CUPS;
                true
            }
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('d') => {
                self.cursor = (self.cursor + 1) % CUPS;
                true
            }
            KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Down | KeyCode::Char('j') => {
                self.pick(self.cursor, world);
                true
            }
            _ => false,
        }
    }

    pub fn on_mouse(&mut self, pointer: Pointer, at: (f32, f32), world: World) -> bool {
        let geo = self.geometry();
        let slot = (0..CUPS).min_by(|&i, &j| {
            (geo.slot_x[i] - at.0)
                .abs()
                .total_cmp(&(geo.slot_x[j] - at.0).abs())
        });
        let Some(slot) = slot else {
            return false;
        };
        match pointer {
            Pointer::Move => self.cursor = slot,
            Pointer::Press => self.pick(slot, world),
            _ => return false,
        }
        true
    }

    fn pick(&mut self, slot: usize, world: World) {
        if !matches!(self.phase, Phase::Guess(_)) {
            return;
        }
        self.cursor = slot;
        self.phase = Phase::Result {
            t: 0.0,
            picked: slot,
        };
        let won = slot == self.ball;
        sound::cue(if won { Sfx::Point } else { Sfx::Miss });
        let lied = self.hint.is_some_and(|(_, lie)| lie);
        if won {
            self.streak += 1;
            self.best = self.best.max(self.streak);
            world.mimo.squash(0.5);
            let feeling = if lied {
                Expression::Confused
            } else {
                Expression::Happy
            };
            world.personality.feel(feeling, 1.6);
        } else {
            self.result = Some(self.streak);
            self.streak = 0;
            world.personality.feel(Expression::Mischievous, 1.6);
        }
    }

    pub fn update(&mut self, dt: f32, world: World) {
        self.size = world.size;
        world.personality.engaged();
        let geo = self.geometry();
        let face = self.face();
        let look_at = |x: f32, mimo: &mut Mimo| {
            let (gx, gy) = face.gaze_toward((x, geo.base_y));
            mimo.look(gx, gy);
        };

        self.phase = match self.phase {
            Phase::Reveal(left) => {
                look_at(geo.slot_x[self.ball], world.mimo);
                if left - dt <= 0.0 {
                    self.next_swap(self.swaps())
                } else {
                    Phase::Reveal(left - dt)
                }
            }
            Phase::Shuffle {
                swaps_left,
                a,
                b,
                t,
            } => {
                // MIMO's eyes dart along with whichever cup it fancies.
                let t = t + dt / self.swap_time();
                let watched = if swaps_left % 2 == 0 { a } else { b };
                let other = if watched == a { b } else { a };
                let x =
                    geo.slot_x[watched] + (geo.slot_x[other] - geo.slot_x[watched]) * t.min(1.0);
                look_at(x, world.mimo);
                if t < 1.0 {
                    Phase::Shuffle {
                        swaps_left,
                        a,
                        b,
                        t,
                    }
                } else {
                    if self.ball == a {
                        self.ball = b;
                    } else if self.ball == b {
                        self.ball = a;
                    }
                    if swaps_left > 1 {
                        self.next_swap(swaps_left - 1)
                    } else {
                        self.hint = None;
                        Phase::Guess(0.0)
                    }
                }
            }
            Phase::Guess(t) => {
                let t = t + dt;
                if t >= HINT_AT && self.hint.is_none() {
                    // Sometimes MIMO fibs, more often as rounds go by.
                    let lie = chance(0.3 + (self.round as f32 * 0.03).min(0.2));
                    let slot = if lie {
                        (self.ball + fastrand::usize(1..CUPS)) % CUPS
                    } else {
                        self.ball
                    };
                    self.hint = Some((slot, lie));
                    let feeling = if lie {
                        Expression::Mischievous
                    } else {
                        Expression::Curious
                    };
                    world.personality.feel(feeling, random(1.6, 2.4));
                }
                match self.hint {
                    Some((slot, _)) if t < HINT_AT + 2.2 => look_at(geo.slot_x[slot], world.mimo),
                    _ => look_at(geo.slot_x[self.cursor], world.mimo),
                }
                Phase::Guess(t)
            }
            Phase::Result { t, picked } => {
                look_at(geo.slot_x[self.ball], world.mimo);
                if t + dt < RESULT {
                    Phase::Result { t: t + dt, picked }
                } else {
                    self.round = if self.streak > 0 { self.round + 1 } else { 1 };
                    self.hint = None;
                    Phase::Reveal(REVEAL)
                }
            }
        };
    }

    /// Where each slot's cup is drawn, and how high it is lifted.
    fn cups(&self, geo: &Geometry) -> [(f32, f32, f32); CUPS] {
        let mut cups = [(0.0, geo.base_y, 0.0); CUPS];
        for (slot, cup) in cups.iter_mut().enumerate() {
            cup.0 = geo.slot_x[slot];
        }
        let lift_height = geo.height * 1.2;
        match self.phase {
            Phase::Reveal(left) => {
                let t = 1.0 - left / REVEAL;
                cups[self.ball].2 = (t * std::f32::consts::PI).sin().max(0.0) * lift_height;
            }
            Phase::Shuffle { a, b, t, .. } => {
                let t = t.min(1.0);
                let ease = t * t * (3.0 - 2.0 * t);
                let arc = (t * std::f32::consts::PI).sin() * geo.height * 0.6;
                let (xa, xb) = (geo.slot_x[a], geo.slot_x[b]);
                cups[a].0 = xa + (xb - xa) * ease;
                cups[a].1 = geo.base_y - arc;
                cups[b].0 = xb + (xa - xb) * ease;
                cups[b].1 = geo.base_y + arc * 0.4;
            }
            Phase::Result { t, picked } => {
                let up = (t / 0.3).min(1.0) * lift_height;
                cups[picked].2 = up;
                if t > 0.7 {
                    cups[self.ball].2 = ((t - 0.7) / 0.3).min(1.0) * lift_height;
                }
            }
            Phase::Guess(_) => {}
        }
        cups
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        let geo = self.geometry();
        let cups = self.cups(&geo);

        // The ball sits under its cup; it only shows when that cup is lifted.
        let ball_x = cups[self.ball].0;
        canvas.fill_circle(ball_x, geo.base_y - 1.2, 1.3, BALL);

        let guessing = matches!(self.phase, Phase::Guess(_));
        for (slot, &(x, y, lift)) in cups.iter().enumerate() {
            let color = if guessing && slot == self.cursor {
                CUP
            } else {
                CUP.mix(NIGHT, 0.3)
            };
            draw_cup(canvas, x, y - lift, geo.half_w, geo.height, color);
        }

        eyes::draw_face(canvas, &self.face(), mimo, EYE)
    }

    pub fn draw_text(&self, buf: &mut Buffer, stage: Rect) {
        let header = format!(
            "{} {}  ·  {} {}  ·  {} {}",
            tr("round", "ronda"),
            self.round,
            tr("streak", "racha"),
            self.streak,
            tr("best", "récord"),
            self.best
        );
        centered_text(buf, stage, stage.y, &header, TEXT.color());

        let geo = self.geometry();
        if matches!(self.phase, Phase::Guess(_)) {
            // A small marker under the cup you are pointing at.
            let x = stage.x as i32 + geo.slot_x[self.cursor] as i32;
            let y = stage.y as i32 + (geo.base_y / 2.0) as i32 + 1;
            if x >= stage.x as i32 && x < stage.right() as i32 && y < stage.bottom() as i32 {
                buf.set_string(
                    x as u16,
                    y as u16,
                    "▲",
                    ratatui::style::Style::new().fg(GLINT.color()),
                );
            }
        }
        let message = match self.phase {
            Phase::Reveal(_) => tr("watch the ball", "mira la bola"),
            Phase::Shuffle { .. } => "",
            Phase::Guess(_) => tr(
                "where is it?  ←→ and enter  ·  does mimo look honest?",
                "¿dónde está?  ←→ y enter  ·  ¿mimo parece honesto?",
            ),
            Phase::Result { picked, .. } if picked == self.ball => {
                tr("found it!", "¡la encontraste!")
            }
            Phase::Result { .. } => tr("nope", "nop"),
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

/// A cup: wider at the bottom, with a rounded top, standing on `base`.
fn draw_cup(canvas: &mut PixelCanvas, cx: f32, base: f32, half_w: f32, height: f32, color: Rgb) {
    let top = base - height;
    for py in top.floor() as i32..base.ceil() as i32 {
        let y = py as f32 + 0.5;
        if y < top || y > base {
            continue;
        }
        let up = (base - y) / height;
        let mut half = half_w * (1.0 - 0.3 * up);
        // Round off the top corners.
        if up > 0.8 {
            half *= (1.0 - ((up - 0.8) / 0.2).powi(2)).max(0.0).sqrt();
        }
        for px in (cx - half).floor() as i32..=(cx + half).ceil() as i32 {
            if (px as f32 + 0.5 - cx).abs() <= half {
                canvas.set(px, py, color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::personality::Personality;

    const SIZE: (f32, f32) = (80.0, 44.0);

    fn tick(shells: &mut Shells, mimo: &mut Mimo, p: &mut Personality, seconds: f32) {
        for _ in 0..(seconds * 30.0) as usize {
            let world = World {
                mimo,
                personality: p,
                size: SIZE,
            };
            shells.update(1.0 / 30.0, world);
        }
    }

    fn until_guess(shells: &mut Shells, mimo: &mut Mimo, p: &mut Personality) {
        for _ in 0..(30 * 30) {
            if matches!(shells.phase, Phase::Guess(_)) {
                return;
            }
            tick(shells, mimo, p, 1.0 / 30.0);
        }
        panic!("never got to guess");
    }

    #[test]
    fn the_ball_follows_its_cup_through_the_shuffle() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        for seed in 0..10 {
            fastrand::seed(seed);
            let mut shells = Shells::default();
            // Follow the ball by hand, swap by swap.
            let mut expected = shells.ball;
            for _ in 0..(30 * 30) {
                if let Phase::Shuffle { a, b, t, .. } = shells.phase
                    && t + (1.0 / 30.0) / shells.swap_time() >= 1.0
                {
                    if expected == a {
                        expected = b;
                    } else if expected == b {
                        expected = a;
                    }
                }
                tick(&mut shells, &mut mimo, &mut p, 1.0 / 30.0);
                if matches!(shells.phase, Phase::Guess(_)) {
                    break;
                }
            }
            assert_eq!(shells.ball, expected);
        }
    }

    #[test]
    fn guessing_right_builds_a_streak_and_wrong_resets_it() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut shells = Shells::default();
        until_guess(&mut shells, &mut mimo, &mut p);
        let right = shells.ball;
        shells.pick(
            right,
            World {
                mimo: &mut mimo,
                personality: &mut p,
                size: SIZE,
            },
        );
        assert_eq!(shells.streak, 1);
        tick(&mut shells, &mut mimo, &mut p, RESULT + 0.1);
        assert_eq!(shells.round, 2);

        until_guess(&mut shells, &mut mimo, &mut p);
        let wrong = (shells.ball + 1) % CUPS;
        shells.pick(
            wrong,
            World {
                mimo: &mut mimo,
                personality: &mut p,
                size: SIZE,
            },
        );
        assert_eq!(shells.streak, 0);
        assert_eq!(shells.best, 1);
        tick(&mut shells, &mut mimo, &mut p, RESULT + 0.1);
        assert_eq!(shells.round, 1);
    }

    #[test]
    fn a_lying_hint_comes_with_a_mischievous_face() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        for seed in 0..20 {
            fastrand::seed(seed);
            let mut shells = Shells::default();
            until_guess(&mut shells, &mut mimo, &mut p);
            for _ in 0..(HINT_AT * 30.0) as usize + 2 {
                tick(&mut shells, &mut mimo, &mut p, 1.0 / 30.0);
                p.update(1.0 / 30.0, &mut mimo);
            }
            let (slot, lie) = shells.hint.expect("a hint by now");
            assert_eq!(lie, slot != shells.ball);
            let face = if lie {
                Expression::Mischievous
            } else {
                Expression::Curious
            };
            assert_eq!(mimo.expression(), face);
        }
    }

    #[test]
    fn picking_only_works_while_guessing() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut shells = Shells::default();
        shells.pick(
            0,
            World {
                mimo: &mut mimo,
                personality: &mut p,
                size: SIZE,
            },
        );
        assert!(matches!(shells.phase, Phase::Reveal(_)));
    }

    #[test]
    fn a_finished_round_reports_once() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut shells = Shells::default();
        until_guess(&mut shells, &mut mimo, &mut p);
        shells.streak = 2;
        assert_eq!(shells.open_score(), Some(2));
        let wrong = (shells.ball + 1) % 3;
        let world = World {
            mimo: &mut mimo,
            personality: &mut p,
            size: SIZE,
        };
        shells.pick(wrong, world);
        assert_eq!(shells.take_result(), Some(2));
        assert_eq!(shells.take_result(), None);
    }
}
