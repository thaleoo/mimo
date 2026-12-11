//! Follow the eyes: MIMO looks around in a sequence; you repeat it with the
//! arrows. Each round adds one more look.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use super::{World, centered_text};
use crate::events::Pointer;
use crate::lang::tr;
use crate::mimo::{Expression, Mimo};
use crate::sound::{self, Sfx};
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{self, Face};
use crate::ui::palette::{DIM, EYE, FAINT, TEXT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    pub(super) const ALL: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

    pub(super) fn gaze(self) -> (f32, f32) {
        match self {
            Dir::Up => (0.0, -0.95),
            Dir::Down => (0.0, 0.95),
            Dir::Left => (-0.95, 0.0),
            Dir::Right => (0.95, 0.0),
        }
    }

    fn arrow(self) -> &'static str {
        match self {
            Dir::Up => "▲",
            Dir::Down => "▼",
            Dir::Left => "◀",
            Dir::Right => "▶",
        }
    }

    pub(super) fn from_key(key: KeyCode) -> Option<Dir> {
        match key {
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('w') => Some(Dir::Up),
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('s') => Some(Dir::Down),
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('a') => Some(Dir::Left),
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('d') => Some(Dir::Right),
            _ => None,
        }
    }

    fn tone(self) -> Sfx {
        Sfx::Tone(Dir::ALL.iter().position(|&d| d == self).unwrap_or(0) as u8)
    }

    pub(super) fn random() -> Dir {
        Self::ALL[fastrand::usize(..4)]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// A moment to read the instructions.
    Intro(f32),
    /// MIMO shows step `step`; `t` is the time spent on it.
    Show { step: usize, t: f32 },
    /// Waiting for you to repeat step `step`.
    Listen { step: usize },
    /// Round cleared; a breath before the next one.
    Cleared(f32),
    /// You missed. Shows the score until you start again.
    Over,
}

pub struct Simon {
    /// The score of a finished round, until the app takes it.
    result: Option<u32>,
    size: (f32, f32),
    sequence: Vec<Dir>,
    phase: Phase,
    /// The arrow just pressed (or shown), lit for a moment.
    flash: Option<(Dir, f32)>,
    best: usize,
}

impl Default for Simon {
    fn default() -> Self {
        Self {
            result: None,
            size: (0.0, 0.0),
            sequence: vec![Dir::random()],
            phase: Phase::Intro(2.2),
            flash: None,
            best: 0,
        }
    }
}

impl Simon {
    /// The key the demo presses now: the right answer, or play again.
    pub fn demo_key(&self) -> Option<KeyCode> {
        match self.phase {
            Phase::Listen { step } => Some(match self.sequence[step] {
                Dir::Up => KeyCode::Up,
                Dir::Down => KeyCode::Down,
                Dir::Left => KeyCode::Left,
                Dir::Right => KeyCode::Right,
            }),
            Phase::Over => Some(KeyCode::Enter),
            _ => None,
        }
    }

    /// The score of a round that just ended, once.
    pub fn take_result(&mut self) -> Option<u32> {
        self.result.take()
    }

    /// The score so far of a round in play; `None` if none is.
    pub fn open_score(&self) -> Option<u32> {
        // Only once you have answered something: watching mimo show the
        // first sequence is not a play yet.
        let answered = match self.phase {
            Phase::Show { .. } => self.sequence.len() > 1,
            Phase::Listen { step } => step > 0 || self.sequence.len() > 1,
            Phase::Cleared(_) => true,
            _ => false,
        };
        answered.then(|| self.sequence.len().saturating_sub(1) as u32)
    }

    fn face(&self) -> Face {
        Face::fit(self.size.0, self.size.1, 0.2)
    }

    /// Seconds each look lasts: a little quicker as the sequence grows.
    fn look_time(&self) -> f32 {
        (0.62 - 0.025 * self.sequence.len() as f32).max(0.32)
    }

    fn restart(&mut self) {
        let best = self.best;
        let size = self.size;
        *self = Simon::default();
        self.best = best;
        self.size = size;
        self.phase = Phase::Intro(0.8);
    }

    pub fn on_key(&mut self, key: KeyCode, world: World) -> bool {
        if let Some(dir) = Dir::from_key(key) {
            self.answer(dir, world);
            return true;
        }
        if matches!(key, KeyCode::Enter | KeyCode::Char('r')) && self.phase == Phase::Over {
            self.restart();
            return true;
        }
        false
    }

    /// Clicking on a side of the stage answers with that direction.
    pub fn on_mouse(&mut self, pointer: Pointer, at: (f32, f32), world: World) -> bool {
        if pointer != Pointer::Press {
            return false;
        }
        if self.phase == Phase::Over {
            self.restart();
            return true;
        }
        let center = self.face().center;
        let (dx, dy) = (at.0 - center.0, (at.1 - center.1) * 2.0);
        let dir = if dx.abs() > dy.abs() {
            if dx < 0.0 { Dir::Left } else { Dir::Right }
        } else if dy < 0.0 {
            Dir::Up
        } else {
            Dir::Down
        };
        self.answer(dir, world);
        true
    }

    fn answer(&mut self, dir: Dir, world: World) {
        let Phase::Listen { step } = self.phase else {
            return;
        };
        self.flash = Some((dir, 0.3));
        world.mimo.look(dir.gaze().0 * 0.6, dir.gaze().1 * 0.6);
        if self.sequence[step] != dir {
            sound::cue(Sfx::Lose);
            self.best = self.best.max(self.sequence.len() - 1);
            self.result = Some((self.sequence.len() - 1) as u32);
            self.phase = Phase::Over;
            world.mimo.squash(-0.5);
            world.personality.feel(Expression::Confused, 1.8);
            return;
        }
        sound::cue(dir.tone());
        if step + 1 == self.sequence.len() {
            self.best = self.best.max(self.sequence.len());
            self.phase = Phase::Cleared(0.9);
            world.mimo.squash(0.5);
            let feeling = if self.sequence.len() >= 6 {
                Expression::Excited
            } else {
                Expression::Happy
            };
            world.personality.feel(feeling, 0.9);
        } else {
            self.phase = Phase::Listen { step: step + 1 };
        }
    }

    pub fn update(&mut self, dt: f32, world: World) {
        self.size = world.size;
        world.personality.engaged();
        if let Some((_, left)) = &mut self.flash {
            *left -= dt;
            if *left <= 0.0 {
                self.flash = None;
            }
        }

        // MIMO must not blink while showing the sequence: that would be cheating.
        let showing = matches!(self.phase, Phase::Show { .. });
        world.mimo.hold_blinks(showing);

        let look = self.look_time();
        let gap = look * 0.35;
        self.phase = match self.phase {
            Phase::Intro(left) if left - dt <= 0.0 => Phase::Show { step: 0, t: 0.0 },
            Phase::Intro(left) => Phase::Intro(left - dt),
            Phase::Show { step, t } => {
                if t == 0.0 {
                    sound::cue(self.sequence[step].tone());
                }
                let t = t + dt;
                if t < look {
                    let (x, y) = self.sequence[step].gaze();
                    world.mimo.look(x, y);
                } else {
                    world.mimo.look(0.0, 0.0);
                }
                if t < look + gap {
                    Phase::Show { step, t }
                } else if step + 1 < self.sequence.len() {
                    Phase::Show {
                        step: step + 1,
                        t: 0.0,
                    }
                } else {
                    Phase::Listen { step: 0 }
                }
            }
            Phase::Listen { step } => {
                if self.flash.is_none() {
                    // Looking at you, waiting.
                    world.mimo.look(0.0, 0.15);
                }
                Phase::Listen { step }
            }
            Phase::Cleared(left) if left - dt <= 0.0 => {
                self.sequence.push(Dir::random());
                Phase::Show { step: 0, t: 0.0 }
            }
            Phase::Cleared(left) => Phase::Cleared(left - dt),
            Phase::Over => Phase::Over,
        };
    }

    /// The direction being shown right now, if any.
    fn shown(&self) -> Option<Dir> {
        match self.phase {
            Phase::Show { step, t } if t < self.look_time() => Some(self.sequence[step]),
            _ => self.flash.map(|(dir, _)| dir),
        }
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        let face = Face::fit(canvas.width(), canvas.height(), 0.2);
        eyes::draw_face(canvas, &face, mimo, EYE)
    }

    pub fn draw_text(&self, buf: &mut Buffer, stage: Rect) {
        let round = self.sequence.len();
        let header = match self.phase {
            Phase::Over => format!(
                "{} {round}  ·  {} {}",
                tr("round", "ronda"),
                tr("best", "récord"),
                self.best
            ),
            _ => format!("{} {round}", tr("round", "ronda")),
        };
        centered_text(buf, stage, stage.y, &header, TEXT.color());

        draw_arrows(buf, stage, 0.2, self.shown());

        let message = match self.phase {
            Phase::Intro(_) => Some(tr(
                "watch mimo's eyes, then repeat with the arrows",
                "mira los ojos de mimo y repite con las flechas",
            )),
            Phase::Listen { .. } => Some(tr("your turn", "tu turno")),
            Phase::Over => Some(tr(
                "missed!  enter to play again",
                "¡fallaste!  enter para jugar otra vez",
            )),
            _ => None,
        };
        if let Some(message) = message {
            centered_text(
                buf,
                stage,
                stage.bottom().saturating_sub(1),
                message,
                DIM.color(),
            );
        }
    }
}

/// Arrows around a face of `size` centered on the stage; `lit` glows.
pub(super) fn draw_arrows(buf: &mut Buffer, stage: Rect, size: f32, lit: Option<Dir>) {
    let face = Face::fit(stage.width as f32, stage.height as f32 * 2.0, size);
    let (w, h) = face.extent();
    let cx = stage.x as f32 + face.center.0;
    let cy = stage.y as f32 + face.center.1 / 2.0;
    for dir in Dir::ALL {
        let (x, y) = match dir {
            Dir::Up => (cx, cy - h / 4.0 - 1.0),
            Dir::Down => (cx, cy + h / 4.0 + 1.0),
            Dir::Left => (cx - w / 2.0 - 2.0, cy),
            Dir::Right => (cx + w / 2.0 + 1.0, cy),
        };
        // Keep clear of the text rows at the top and bottom of the stage.
        let lowest = stage.bottom() as f32 - 2.0;
        let y = y.min(lowest).max(stage.y as f32 + 1.0);
        let (x, y) = (x.round() as i32, y.round() as i32);
        let inside = x >= stage.x as i32
            && y > stage.y as i32
            && x < stage.right() as i32
            && y < stage.bottom() as i32;
        if inside {
            let style = if lit == Some(dir) {
                Style::new().fg(EYE.color()).add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(FAINT.color())
            };
            buf.set_string(x as u16, y as u16, dir.arrow(), style);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::personality::Personality;

    fn tick(simon: &mut Simon, mimo: &mut Mimo, p: &mut Personality, seconds: f32) {
        for _ in 0..(seconds * 30.0) as usize {
            let world = World {
                mimo,
                personality: p,
                size: (80.0, 40.0),
            };
            simon.update(1.0 / 30.0, world);
            mimo.update(1.0 / 30.0);
        }
    }

    fn press(simon: &mut Simon, mimo: &mut Mimo, p: &mut Personality, dir: Dir) {
        let key = match dir {
            Dir::Up => KeyCode::Up,
            Dir::Down => KeyCode::Down,
            Dir::Left => KeyCode::Left,
            Dir::Right => KeyCode::Right,
        };
        let world = World {
            mimo,
            personality: p,
            size: (80.0, 40.0),
        };
        assert!(simon.on_key(key, world));
    }

    #[test]
    fn mimo_looks_where_the_sequence_says() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut simon = Simon {
            sequence: vec![Dir::Left],
            ..Simon::default()
        };
        tick(&mut simon, &mut mimo, &mut p, 2.5);
        assert!(mimo.gaze().0 < -0.5, "looking left: {:?}", mimo.gaze());
    }

    #[test]
    fn repeating_the_sequence_grows_it_and_a_mistake_ends_the_game() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut simon = Simon {
            sequence: vec![Dir::Up],
            ..Simon::default()
        };
        tick(&mut simon, &mut mimo, &mut p, 4.0);
        assert_eq!(simon.phase, Phase::Listen { step: 0 });

        press(&mut simon, &mut mimo, &mut p, Dir::Up);
        tick(&mut simon, &mut mimo, &mut p, 1.0);
        assert_eq!(simon.sequence.len(), 2);

        tick(&mut simon, &mut mimo, &mut p, 3.0);
        let wrong = if simon.sequence[0] == Dir::Down {
            Dir::Up
        } else {
            Dir::Down
        };
        press(&mut simon, &mut mimo, &mut p, wrong);
        assert_eq!(simon.phase, Phase::Over);
        assert_eq!(simon.best, 1);

        let world = World {
            mimo: &mut mimo,
            personality: &mut p,
            size: (80.0, 40.0),
        };
        assert!(simon.on_key(KeyCode::Enter, world));
        assert_eq!(simon.sequence.len(), 1);
        assert_eq!(simon.best, 1, "best score survives a restart");
    }

    #[test]
    fn keys_do_nothing_while_mimo_is_showing() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut simon = Simon::default();
        tick(&mut simon, &mut mimo, &mut p, 2.4);
        assert!(matches!(simon.phase, Phase::Show { .. }));
        press(&mut simon, &mut mimo, &mut p, Dir::Up);
        assert!(matches!(simon.phase, Phase::Show { .. }));
    }

    #[test]
    fn a_finished_round_reports_once() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut simon = Simon {
            sequence: vec![Dir::Up, Dir::Left],
            phase: Phase::Listen { step: 0 },
            ..Simon::default()
        };
        assert_eq!(simon.open_score(), Some(1));
        press(&mut simon, &mut mimo, &mut p, Dir::Down);
        assert_eq!(simon.take_result(), Some(1));
        assert_eq!(simon.take_result(), None);
        assert_eq!(simon.open_score(), None);
    }

    #[test]
    fn watching_the_first_sequence_is_not_a_play() {
        let simon = Simon {
            sequence: vec![Dir::Up],
            phase: Phase::Listen { step: 0 },
            ..Simon::default()
        };
        assert_eq!(simon.open_score(), None);
        let simon = Simon {
            sequence: vec![Dir::Up],
            phase: Phase::Show { step: 0, t: 0.0 },
            ..Simon::default()
        };
        assert_eq!(simon.open_score(), None);
    }
}
