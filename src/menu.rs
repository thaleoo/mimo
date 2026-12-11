//! A hall's menu: one card per activity, plus "mimo picks", which lets MIMO
//! choose at random (its eyes dart across the cards before settling).

use ratatui::crossterm::event::KeyCode;

use crate::activities::{Hall, Kind};
use crate::anim::random;
use crate::mimo::Expression;
use crate::mimo::personality::Personality;

/// How long MIMO takes to make up its mind, in seconds.
const CHOOSING: f32 = 1.6;
/// How long a cartridge takes to go in (the games hall).
pub const INSERTING: f32 = 0.45;

pub struct Menu {
    pub hall: Hall,
    /// Selected card; the last one is "mimo picks".
    pub selected: usize,
    /// Seconds left while MIMO is choosing, and until the next hop.
    choosing: Option<(f32, f32)>,
    /// A cartridge going in: the game and the seconds it has been going.
    inserting: Option<(Kind, f32)>,
}

impl Menu {
    pub fn new(hall: Hall) -> Self {
        Self {
            hall,
            selected: 0,
            choosing: None,
            inserting: None,
        }
    }

    /// Selects the card of an activity, if it is in this hall.
    pub fn select(&mut self, kind: Kind) {
        if let Some(i) = self.hall.kinds().iter().position(|&k| k == kind) {
            self.selected = i;
        }
    }

    /// Cards, in order: the hall's activities, then `None` for "mimo picks".
    pub fn cards(&self) -> Vec<Option<Kind>> {
        self.hall
            .kinds()
            .iter()
            .copied()
            .map(Some)
            .chain([None])
            .collect()
    }

    pub fn is_choosing(&self) -> bool {
        self.choosing.is_some() || self.inserting.is_some()
    }

    /// How far a cartridge has gone in, 0 → 1, while it goes.
    pub fn inserting(&self) -> Option<f32> {
        self.inserting.map(|(_, t)| (t / INSERTING).min(1.0))
    }

    /// The games hall puts the cartridge in first; elsewhere it starts now.
    fn start(&mut self, kind: Kind) -> Option<Kind> {
        if self.hall == Hall::Games {
            self.inserting = Some((kind, 0.0));
            None
        } else {
            Some(kind)
        }
    }

    /// Moves the selection, or starts what is selected. ←→ go card by
    /// card; ↑↓ go row by row in a grid `columns` wide.
    pub fn on_key(
        &mut self,
        key: KeyCode,
        columns: usize,
        personality: &mut Personality,
    ) -> Option<Kind> {
        if self.is_choosing() {
            return None;
        }
        let count = self.cards().len();
        let columns = columns.clamp(1, count);
        let rows = count.div_ceil(columns);
        let (row, column) = (self.selected / columns, self.selected % columns);
        match key {
            KeyCode::Left | KeyCode::Char('h') | KeyCode::BackTab => {
                self.selected = (self.selected + count - 1) % count;
                None
            }
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => {
                self.selected = (self.selected + 1) % count;
                None
            }
            KeyCode::Up | KeyCode::Char('k') => {
                // From the top row, round to the bottom (the same column, or
                // the last card if the bottom row is short).
                self.selected = if row > 0 {
                    self.selected - columns
                } else {
                    ((rows - 1) * columns + column).min(count - 1)
                };
                None
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.selected = if row + 1 < rows {
                    (self.selected + columns).min(count - 1)
                } else {
                    column
                };
                None
            }
            KeyCode::Enter | KeyCode::Char(' ') => self.choose(self.selected, personality),
            KeyCode::Char('m') => self.choose(count - 1, personality),
            _ => None,
        }
    }

    /// Picks a card: an activity starts right away, "mimo picks" starts the
    /// little choosing animation.
    pub fn choose(&mut self, card: usize, personality: &mut Personality) -> Option<Kind> {
        if self.is_choosing() {
            return None;
        }
        self.selected = card;
        match self.cards().get(card).copied().flatten() {
            Some(kind) => self.start(kind),
            None => {
                self.choosing = Some((CHOOSING, 0.0));
                personality.feel(Expression::Curious, CHOOSING);
                None
            }
        }
    }

    /// Advances MIMO's choosing; returns its pick when it settles.
    pub fn update(&mut self, dt: f32, personality: &mut Personality) -> Option<Kind> {
        if let Some((kind, t)) = &mut self.inserting {
            *t += dt;
            if *t >= INSERTING {
                let kind = *kind;
                self.inserting = None;
                return Some(kind);
            }
            return None;
        }
        let (left, hop_in) = self.choosing.as_mut()?;
        *left -= dt;
        *hop_in -= dt;
        let kinds = self.hall.kinds();
        if *left <= 0.0 {
            self.choosing = None;
            personality.feel(Expression::Excited, 1.0);
            let kind = kinds.get(self.selected).copied().unwrap_or(kinds[0]);
            return self.start(kind);
        }
        if *hop_in <= 0.0 {
            // Hops slow down as it makes up its mind.
            let progress = 1.0 - *left / CHOOSING;
            *hop_in = 0.07 + progress * progress * 0.3 + random(0.0, 0.03);
            let current = self.selected;
            let mut next = fastrand::usize(..kinds.len());
            if kinds.len() > 1 && next == current {
                next = (next + 1) % kinds.len();
            }
            self.selected = next;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_wrap_around_and_enter_starts_the_selected_activity() {
        let mut p = Personality::default();
        let mut menu = Menu::new(Hall::Screensavers);
        let count = menu.cards().len();
        menu.on_key(KeyCode::Left, 3, &mut p);
        assert_eq!(menu.selected, count - 1);
        menu.on_key(KeyCode::Right, 3, &mut p);
        assert_eq!(menu.selected, 0);
        let first = Hall::Screensavers.kinds()[0];
        assert_eq!(menu.on_key(KeyCode::Enter, 3, &mut p), Some(first));
    }

    #[test]
    fn up_and_down_go_row_by_row() {
        let mut p = Personality::default();
        // 8 cards, 3 a row: 0 1 2 / 3 4 5 / 6 7.
        let mut menu = Menu::new(Hall::Games);
        assert_eq!(menu.cards().len(), 8);
        menu.selected = 1;
        menu.on_key(KeyCode::Down, 3, &mut p);
        assert_eq!(menu.selected, 4);
        menu.on_key(KeyCode::Down, 3, &mut p);
        assert_eq!(menu.selected, 7);
        menu.on_key(KeyCode::Down, 3, &mut p);
        assert_eq!(menu.selected, 1, "round to the top");
        menu.selected = 2;
        menu.on_key(KeyCode::Up, 3, &mut p);
        assert_eq!(menu.selected, 7, "short bottom row: its last card");
        menu.selected = 5;
        menu.on_key(KeyCode::Down, 3, &mut p);
        assert_eq!(menu.selected, 7);
        menu.on_key(KeyCode::Up, 3, &mut p);
        assert_eq!(menu.selected, 4);
        // One column: up and down are just previous and next.
        menu.on_key(KeyCode::Down, 1, &mut p);
        assert_eq!(menu.selected, 5);
    }

    #[test]
    fn mimo_picks_one_of_the_hall_after_a_moment() {
        let mut p = Personality::default();
        let mut menu = Menu::new(Hall::Screensavers);
        assert_eq!(menu.on_key(KeyCode::Char('m'), 3, &mut p), None);
        assert!(menu.is_choosing());
        assert_eq!(
            menu.on_key(KeyCode::Enter, 3, &mut p),
            None,
            "busy choosing"
        );
        let mut pick = None;
        for _ in 0..(3 * 30) {
            if let Some(kind) = menu.update(1.0 / 30.0, &mut p) {
                pick = Some(kind);
                break;
            }
        }
        let kind = pick.expect("mimo picked something");
        assert_eq!(kind.hall(), Hall::Screensavers);
    }

    #[test]
    fn in_the_games_hall_enter_inserts_and_then_plays() {
        let mut p = Personality::default();
        let mut menu = Menu::new(Hall::Games);
        let count = menu.cards().len();
        assert_eq!(menu.on_key(KeyCode::Enter, count, &mut p), None);
        assert!(menu.inserting().is_some());
        assert_eq!(menu.on_key(KeyCode::Right, count, &mut p), None);
        assert_eq!(menu.selected, 0, "keys wait while it goes in");
        assert_eq!(menu.update(0.5, &mut p), Some(Hall::Games.kinds()[0]));
        assert!(menu.inserting().is_none());
    }

    #[test]
    fn screensavers_still_start_at_once() {
        let mut p = Personality::default();
        let mut menu = Menu::new(Hall::Screensavers);
        let first = Hall::Screensavers.kinds()[0];
        assert_eq!(menu.on_key(KeyCode::Enter, 3, &mut p), Some(first));
    }
}
