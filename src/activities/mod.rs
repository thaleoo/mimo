//! Things MIMO can do besides looking at you, grouped in two halls:
//! screensavers (calm things MIMO also does on its own when idle) and games
//! (things you play together). Each activity is a small, independent mode:
//! it updates itself, may steer MIMO's gaze and mood, and draws onto the stage.

pub mod games;
pub mod screensavers;

pub use games::set_exact as set_exact_keys;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use crate::events::Pointer;
use crate::lang::tr;
use crate::mimo::Mimo;
use crate::mimo::personality::Personality;
use crate::ui::canvas::PixelCanvas;
use games::breakout::Breakout;
use games::catch::Catch;
use games::mole::Mole;
use games::pong::Pong;
use games::runner::Runner;
use games::shells::Shells;
use games::simon::Simon;
use screensavers::ambient::Ambient;
use screensavers::aquarium::Aquarium;
use screensavers::dvd::Dvd;
use screensavers::night::Night;
use screensavers::rain::Rain;
use screensavers::snake::Snake;
use screensavers::snow::Snow;
use screensavers::voyage::Voyage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hall {
    /// Calm, hands-off things. MIMO picks these itself when left alone.
    Screensavers,
    /// Things to play with MIMO.
    Games,
}

impl Hall {
    pub fn label(self) -> &'static str {
        match self {
            Hall::Screensavers => tr("screensavers", "salvapantallas"),
            Hall::Games => tr("games", "juegos"),
        }
    }

    pub fn kinds(self) -> &'static [Kind] {
        match self {
            Hall::Screensavers => &[
                Kind::Fireflies,
                Kind::Aquarium,
                Kind::Night,
                Kind::Rain,
                Kind::Snow,
                Kind::Voyage,
                Kind::Snake,
                Kind::Dvd,
            ],
            Hall::Games => &[
                Kind::Simon,
                Kind::Shells,
                Kind::Mole,
                Kind::Runner,
                Kind::Breakout,
                Kind::Catch,
                Kind::Pong,
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fireflies,
    Aquarium,
    Night,
    Rain,
    Snow,
    Voyage,
    Snake,
    Dvd,
    Simon,
    Shells,
    Mole,
    Runner,
    Breakout,
    Catch,
    Pong,
}

impl Kind {
    /// The screensaver MIMO puts on by itself. At night it prefers the sky.
    pub fn pick_screensaver(night: bool) -> Kind {
        let weights: [(Kind, f32); 8] = [
            (Kind::Fireflies, if night { 3.0 } else { 2.0 }),
            (Kind::Aquarium, 2.0),
            (Kind::Night, if night { 4.0 } else { 0.5 }),
            (Kind::Rain, 1.5),
            (Kind::Snow, 1.0),
            (Kind::Voyage, if night { 3.0 } else { 2.0 }),
            (Kind::Snake, if night { 1.0 } else { 2.0 }),
            (Kind::Dvd, if night { 0.5 } else { 1.5 }),
        ];
        let total: f32 = weights.iter().map(|(_, w)| w).sum();
        let mut r = fastrand::f32() * total;
        for (kind, w) in weights {
            if r < w {
                return kind;
            }
            r -= w;
        }
        Kind::Fireflies
    }

    pub fn hall(self) -> Hall {
        match self {
            Kind::Fireflies
            | Kind::Aquarium
            | Kind::Night
            | Kind::Rain
            | Kind::Snow
            | Kind::Voyage
            | Kind::Snake
            | Kind::Dvd => Hall::Screensavers,
            Kind::Simon
            | Kind::Shells
            | Kind::Mole
            | Kind::Runner
            | Kind::Breakout
            | Kind::Catch
            | Kind::Pong => Hall::Games,
        }
    }

    /// A sentence or two for the konsola's card: at most 60 letters, two
    /// lines of 30 (`abouts_and_labels_fit`).
    pub fn about(self) -> &'static str {
        match self {
            Kind::Simon => tr(
                "Watch where mimo looks, then repeat it.",
                "Mira adónde mira mimo y repítelo.",
            ),
            Kind::Shells => tr(
                "Follow the ball under the cups. Mimo may hint.",
                "Sigue la bola bajo los vasos. Mimo da pistas.",
            ),
            Kind::Mole => tr(
                "Whack the critters as they pop up. Never mimo.",
                "Golpea a los bichos que asoman. Nunca a mimo.",
            ),
            Kind::Runner => tr(
                "Mimo runs. Jump the cables, duck the bugs.",
                "Mimo corre. Salta cables, agáchate ante bichos.",
            ),
            Kind::Breakout => tr(
                "Its face is the paddle. Break every brick.",
                "Su cara es la paleta. Rompe los ladrillos.",
            ),
            Kind::Catch => tr(
                "Catch stars and hearts. Dodge the rocks.",
                "Atrapa estrellas y corazones. Esquiva rocas.",
            ),
            Kind::Pong => tr(
                "You against mimo, paddle to paddle.",
                "Tú contra mimo, paleta contra paleta.",
            ),
            _ => self.blurb(),
        }
    }

    /// The cartridge's label: up to three letters.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Simon => "EYE",
            Kind::Shells => "CUP",
            Kind::Mole => "BOP",
            Kind::Runner => "RUN",
            Kind::Breakout => "BRK",
            Kind::Catch => "STR",
            Kind::Pong => "PNG",
            _ => "?",
        }
    }

    /// A fixed name for files (the records), the same in every language.
    pub fn key(self) -> &'static str {
        match self {
            Kind::Fireflies => "fireflies",
            Kind::Aquarium => "aquarium",
            Kind::Night => "night",
            Kind::Rain => "rain",
            Kind::Snow => "snow",
            Kind::Voyage => "voyage",
            Kind::Snake => "snake",
            Kind::Dvd => "dvd",
            Kind::Simon => "simon",
            Kind::Shells => "shells",
            Kind::Mole => "mole",
            Kind::Runner => "runner",
            Kind::Breakout => "breakout",
            Kind::Catch => "catch",
            Kind::Pong => "pong",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Fireflies => tr("fireflies", "luciérnagas"),
            Kind::Aquarium => tr("aquarium", "pecera"),
            Kind::Night => tr("night sky", "cielo nocturno"),
            Kind::Rain => tr("rain", "lluvia"),
            Kind::Snow => tr("snow", "nieve"),
            Kind::Voyage => tr("voyage", "viaje"),
            Kind::Snake => tr("snake", "serpiente"),
            Kind::Dvd => "dvd",
            Kind::Simon => tr("follow the eyes", "sigue los ojos"),
            Kind::Shells => tr("shell game", "trile"),
            Kind::Mole => tr("whack-a-critter", "golpea al bicho"),
            Kind::Breakout => tr("breakout", "ladrillos"),
            Kind::Catch => tr("catch", "atrapar"),
            Kind::Runner => tr("runner", "corredor"),
            Kind::Pong => tr("eye pong", "pong de ojos"),
        }
    }

    /// A few words for its card: at most 21 letters in either language,
    /// to fit the narrowest card (`blurbs_fit_their_cards`).
    pub fn blurb(self) -> &'static str {
        match self {
            Kind::Fireflies => tr("drift and glow", "flotan y brillan"),
            Kind::Aquarium => tr("fish and bubbles", "peces y burbujas"),
            Kind::Night => tr("make a wish", "pide un deseo"),
            Kind::Rain => tr("mind the thunder", "ojo con el trueno"),
            Kind::Snow => tr("snow on its eyes", "nieve en los ojos"),
            Kind::Voyage => tr("planets and more", "planetas y más"),
            Kind::Snake => tr("mimo plays, or you", "juega mimo, o tú"),
            Kind::Dvd => tr("aim for a corner", "busca la esquina"),
            Kind::Simon => tr("repeat its looks", "repite sus miradas"),
            Kind::Shells => tr("find the ball", "encuentra la bola"),
            Kind::Mole => tr("but never mimo", "pero nunca a mimo"),
            Kind::Breakout => tr("its face, the paddle", "su cara es la paleta"),
            Kind::Catch => tr("stars yes, rocks no", "estrellas, no rocas"),
            Kind::Runner => tr("jump and duck", "salta y agáchate"),
            Kind::Pong => tr("you against mimo", "tú contra mimo"),
        }
    }
}

/// What an activity can touch each frame.
pub struct World<'a> {
    pub mimo: &'a mut Mimo,
    pub personality: &'a mut Personality,
    /// Stage size in pixels.
    pub size: (f32, f32),
}

pub enum Activity {
    Fireflies(Ambient),
    Aquarium(Aquarium),
    Night(Night),
    Rain(Rain),
    Snow(Snow),
    Voyage(Voyage),
    Snake(Snake),
    Dvd(Dvd),
    Simon(Simon),
    Shells(Shells),
    Mole(Mole),
    Breakout(Breakout),
    Catch(Catch),
    Runner(Runner),
    Pong(Pong),
}

impl Activity {
    pub fn new(kind: Kind) -> Self {
        match kind {
            Kind::Fireflies => Activity::Fireflies(Ambient::default()),
            Kind::Aquarium => Activity::Aquarium(Aquarium::default()),
            Kind::Night => Activity::Night(Night::default()),
            Kind::Rain => Activity::Rain(Rain::default()),
            Kind::Snow => Activity::Snow(Snow::default()),
            Kind::Voyage => Activity::Voyage(Voyage::default()),
            Kind::Snake => Activity::Snake(Snake::default()),
            Kind::Dvd => Activity::Dvd(Dvd::default()),
            Kind::Simon => Activity::Simon(Simon::default()),
            Kind::Shells => Activity::Shells(Shells::default()),
            Kind::Mole => Activity::Mole(Mole::default()),
            Kind::Breakout => Activity::Breakout(Breakout::default()),
            Kind::Catch => Activity::Catch(Catch::default()),
            Kind::Runner => Activity::Runner(Runner::default()),
            Kind::Pong => Activity::Pong(Pong::default()),
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Activity::Fireflies(_) => Kind::Fireflies,
            Activity::Aquarium(_) => Kind::Aquarium,
            Activity::Night(_) => Kind::Night,
            Activity::Rain(_) => Kind::Rain,
            Activity::Snow(_) => Kind::Snow,
            Activity::Voyage(_) => Kind::Voyage,
            Activity::Snake(_) => Kind::Snake,
            Activity::Dvd(_) => Kind::Dvd,
            Activity::Simon(_) => Kind::Simon,
            Activity::Shells(_) => Kind::Shells,
            Activity::Mole(_) => Kind::Mole,
            Activity::Breakout(_) => Kind::Breakout,
            Activity::Catch(_) => Kind::Catch,
            Activity::Runner(_) => Kind::Runner,
            Activity::Pong(_) => Kind::Pong,
        }
    }

    pub fn update(&mut self, dt: f32, world: World) {
        match self {
            Activity::Fireflies(a) => a.update(dt, world),
            Activity::Aquarium(a) => a.update(dt, world),
            Activity::Night(a) => a.update(dt, world),
            Activity::Rain(a) => a.update(dt, world),
            Activity::Snow(a) => a.update(dt, world),
            Activity::Voyage(a) => a.update(dt, world),
            Activity::Snake(a) => a.update(dt, world),
            Activity::Dvd(a) => a.update(dt, world),
            Activity::Simon(a) => a.update(dt, world),
            Activity::Shells(a) => a.update(dt, world),
            Activity::Mole(a) => a.update(dt, world),
            Activity::Breakout(a) => a.update(dt, world),
            Activity::Catch(a) => a.update(dt, world),
            Activity::Runner(a) => a.update(dt, world),
            Activity::Pong(a) => a.update(dt, world),
        }
    }

    /// The key a game's demo would press now; `None` for screensavers.
    pub fn demo_key(&self) -> Option<KeyCode> {
        match self {
            Activity::Simon(a) => a.demo_key(),
            Activity::Shells(a) => a.demo_key(),
            Activity::Mole(a) => a.demo_key(),
            Activity::Breakout(a) => a.demo_key(),
            Activity::Catch(a) => a.demo_key(),
            Activity::Runner(a) => a.demo_key(),
            Activity::Pong(a) => a.demo_key(),
            _ => None,
        }
    }

    /// The score of a game round that just ended, once.
    pub fn take_result(&mut self) -> Option<u32> {
        match self {
            Activity::Simon(a) => a.take_result(),
            Activity::Shells(a) => a.take_result(),
            Activity::Mole(a) => a.take_result(),
            Activity::Breakout(a) => a.take_result(),
            Activity::Catch(a) => a.take_result(),
            Activity::Runner(a) => a.take_result(),
            Activity::Pong(a) => a.take_result(),
            _ => None,
        }
    }

    /// The score so far of a game round in play.
    pub fn open_score(&self) -> Option<u32> {
        match self {
            Activity::Simon(a) => a.open_score(),
            Activity::Shells(a) => a.open_score(),
            Activity::Mole(a) => a.open_score(),
            Activity::Breakout(a) => a.open_score(),
            Activity::Catch(a) => a.open_score(),
            Activity::Runner(a) => a.open_score(),
            Activity::Pong(a) => a.open_score(),
            _ => None,
        }
    }

    /// A key came up (only on terminals that say so).
    pub fn on_release(&mut self, key: KeyCode) {
        match self {
            Activity::Breakout(a) => a.on_release(key),
            Activity::Catch(a) => a.on_release(key),
            Activity::Pong(a) => a.on_release(key),
            _ => {}
        }
    }

    /// Returns `true` if the activity used the key.
    pub fn on_key(&mut self, key: KeyCode, world: World) -> bool {
        match self {
            Activity::Fireflies(_)
            | Activity::Night(_)
            | Activity::Rain(_)
            | Activity::Snow(_)
            | Activity::Dvd(_) => false,
            Activity::Voyage(a) => {
                if key == KeyCode::Char(' ') {
                    a.next();
                }
                key == KeyCode::Char(' ')
            }
            Activity::Aquarium(a) => a.on_key(key),
            Activity::Snake(a) => a.on_key(key),
            Activity::Simon(a) => a.on_key(key, world),
            Activity::Shells(a) => a.on_key(key, world),
            Activity::Mole(a) => a.on_key(key, world),
            Activity::Breakout(a) => a.on_key(key, world),
            Activity::Catch(a) => a.on_key(key, world),
            Activity::Runner(a) => a.on_key(key, world),
            Activity::Pong(a) => a.on_key(key, world),
        }
    }

    /// A pointer event at `at` (stage pixels). Returns `true` if used.
    pub fn on_mouse(&mut self, pointer: Pointer, at: (f32, f32), world: World) -> bool {
        match self {
            Activity::Fireflies(_)
            | Activity::Night(_)
            | Activity::Rain(_)
            | Activity::Snow(_)
            | Activity::Voyage(_)
            | Activity::Snake(_)
            | Activity::Dvd(_) => false,
            Activity::Aquarium(a) => a.on_mouse(pointer, at),
            Activity::Simon(a) => a.on_mouse(pointer, at, world),
            Activity::Shells(a) => a.on_mouse(pointer, at, world),
            Activity::Mole(a) => a.on_mouse(pointer, at, world),
            Activity::Breakout(a) => a.on_mouse(pointer, at, world),
            Activity::Catch(a) => a.on_mouse(pointer, at, world),
            Activity::Runner(a) => a.on_mouse(pointer, world),
            Activity::Pong(a) => a.on_mouse(pointer, at),
        }
    }

    /// Draws the activity; returns where sleepy "z"s and words should go.
    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        match self {
            Activity::Fireflies(a) => a.draw(canvas, mimo),
            Activity::Aquarium(a) => a.draw(canvas, mimo),
            Activity::Night(a) => a.draw(canvas, mimo),
            Activity::Rain(a) => a.draw(canvas, mimo),
            Activity::Snow(a) => a.draw(canvas, mimo),
            Activity::Voyage(a) => a.draw(canvas, mimo),
            Activity::Snake(a) => a.draw(canvas, mimo),
            Activity::Dvd(a) => a.draw(canvas, mimo),
            Activity::Simon(a) => a.draw(canvas, mimo),
            Activity::Shells(a) => a.draw(canvas, mimo),
            Activity::Mole(a) => a.draw(canvas, mimo),
            Activity::Breakout(a) => a.draw(canvas, mimo),
            Activity::Catch(a) => a.draw(canvas, mimo),
            Activity::Runner(a) => a.draw(canvas, mimo),
            Activity::Pong(a) => a.draw(canvas, mimo),
        }
    }

    /// Text drawn over the stage (scores, messages).
    pub fn draw_text(&self, buf: &mut Buffer, stage: Rect) {
        match self {
            Activity::Simon(a) => a.draw_text(buf, stage),
            Activity::Shells(a) => a.draw_text(buf, stage),
            Activity::Mole(a) => a.draw_text(buf, stage),
            Activity::Breakout(a) => a.draw_text(buf, stage),
            Activity::Catch(a) => a.draw_text(buf, stage),
            Activity::Runner(a) => a.draw_text(buf, stage),
            Activity::Pong(a) => a.draw_text(buf, stage),
            Activity::Snake(a) => a.draw_text(buf, stage),
            Activity::Fireflies(_)
            | Activity::Aquarium(_)
            | Activity::Night(_)
            | Activity::Rain(_)
            | Activity::Snow(_)
            | Activity::Voyage(_)
            | Activity::Dvd(_) => {}
        }
    }

    /// Short label for the header.
    pub fn status(&self) -> String {
        match self {
            Activity::Dvd(a) => match a.corners() {
                0 => "dvd".to_string(),
                1 => tr("dvd · 1 corner", "dvd · 1 esquina").to_string(),
                n => format!("dvd · {n} {}", tr("corners", "esquinas")),
            },
            Activity::Voyage(a) => a.status(),
            Activity::Snake(a) => a.status(),
            Activity::Mole(a) => a.status(),
            other => other.kind().name().to_string(),
        }
    }

    pub fn hints(&self) -> Vec<(&'static str, &'static str)> {
        match self {
            Activity::Fireflies(_)
            | Activity::Night(_)
            | Activity::Rain(_)
            | Activity::Snow(_)
            | Activity::Dvd(_) => vec![("←→", tr("next", "siguiente"))],
            Activity::Aquarium(_) => vec![
                (tr("space", "espacio"), tr("feed", "alimentar")),
                ("←→", tr("next", "siguiente")),
            ],
            Activity::Voyage(_) => vec![
                (tr("space", "espacio"), tr("fly on", "seguir")),
                ("←→", tr("next", "siguiente")),
            ],
            Activity::Snake(a) if a.yours() => vec![("←↑↓→", tr("steer", "manejar"))],
            Activity::Snake(_) => vec![("←↑↓→", tr("take over", "tomar el control"))],
            Activity::Simon(_) => vec![
                ("←→↑↓", tr("repeat", "repetir")),
                ("enter", tr("again", "otra vez")),
            ],
            Activity::Shells(_) => vec![
                ("←→", tr("choose", "elegir")),
                ("enter", tr("lift", "levantar")),
            ],
            Activity::Mole(_) => vec![
                ("←→↑↓", tr("aim", "apuntar")),
                (tr("space", "espacio"), tr("whack", "golpear")),
            ],
            Activity::Breakout(_) => vec![
                ("←→", tr("move", "mover")),
                (tr("space", "espacio"), tr("launch", "lanzar")),
            ],
            Activity::Catch(_) => vec![
                ("←→", tr("move", "mover")),
                (tr("space", "espacio"), tr("start", "empezar")),
            ],
            Activity::Runner(_) => vec![
                (tr("space", "espacio"), tr("jump", "saltar")),
                ("↓", tr("duck", "agacharse")),
            ],
            Activity::Pong(_) => vec![
                ("↑↓", tr("move", "mover")),
                ("r", tr("restart", "reiniciar")),
                ("p", tr("pause", "pausa")),
            ],
        }
    }
}

/// Rescales a coordinate when the stage changes size.
fn rescale(value: f32, old: f32, new: f32) -> f32 {
    if old > 0.0 { value * new / old } else { value }
}

/// Writes `text` centered on a stage row, clipped to the stage.
fn centered_text(buf: &mut Buffer, stage: Rect, y: u16, text: &str, color: ratatui::style::Color) {
    if y < stage.y || y >= stage.bottom() {
        return;
    }
    let width = (text.chars().count() as u16).min(stage.width);
    let x = stage.x + (stage.width - width) / 2;
    buf.set_stringn(
        x,
        y,
        text,
        width as usize,
        ratatui::style::Style::new().fg(color),
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn blurbs_fit_their_cards() {
        use crate::lang::{self, Lang};
        for lang in [Lang::En, Lang::Es] {
            lang::set(lang);
            for hall in [Hall::Screensavers, Hall::Games] {
                for kind in hall.kinds() {
                    let (name, blurb) = (kind.name(), kind.blurb());
                    assert!(name.chars().count() <= 21, "{name}");
                    assert!(blurb.chars().count() <= 21, "{blurb}");
                }
            }
        }
        lang::set(Lang::En);
    }

    use super::*;

    #[test]
    fn every_kind_belongs_to_exactly_its_hall() {
        for hall in [Hall::Screensavers, Hall::Games] {
            for &kind in hall.kinds() {
                assert_eq!(kind.hall(), hall);
                assert_eq!(Activity::new(kind).kind(), kind);
            }
        }
        let total = Hall::Screensavers.kinds().len() + Hall::Games.kinds().len();
        assert_eq!(total, 15, "a kind is missing from its hall");
    }

    #[test]
    fn every_game_plays_itself() {
        use crate::mimo::personality::Personality;
        for &kind in Hall::Games.kinds() {
            fastrand::seed(7);
            let (mut mimo, mut p) = (Mimo::default(), Personality::default());
            let mut activity = Activity::new(kind);
            let (dt, mut clock, mut played) = (1.0 / 30.0, 0.0, false);
            for _ in 0..(30 * 20) {
                let world = World {
                    mimo: &mut mimo,
                    personality: &mut p,
                    size: (80.0, 40.0),
                };
                activity.update(dt, world);
                clock += dt;
                if clock >= 0.12 {
                    clock = 0.0;
                    if let Some(key) = activity.demo_key() {
                        let world = World {
                            mimo: &mut mimo,
                            personality: &mut p,
                            size: (80.0, 40.0),
                        };
                        activity.on_key(key, world);
                    }
                }
                played |= activity.take_result().is_some() || activity.open_score().is_some();
            }
            assert!(played, "{kind:?} never got going on its own");
        }
    }

    #[test]
    fn screensavers_have_no_pilot() {
        assert_eq!(Activity::new(Kind::Aquarium).demo_key(), None);
    }

    #[test]
    fn abouts_and_labels_fit() {
        use crate::lang::{self, Lang};
        for lang in [Lang::En, Lang::Es] {
            lang::set(lang);
            for kind in Hall::Games.kinds() {
                assert!(kind.about().chars().count() <= 60, "{}", kind.about());
                assert!(kind.label().chars().count() <= 3, "{}", kind.label());
            }
        }
        lang::set(Lang::En);
    }
}
