//! A hall's menu: one card per activity, plus "mimo picks", which lets MIMO
//! choose at random (its eyes dart across the cards before settling).

use ratatui::crossterm::event::KeyCode;

use crate::activities::{Hall, Kind};
use crate::anim::random;
use crate::mimo::Expression;
use crate::mimo::personality::Personality;

/// How long MIMO takes to make up its mind, in seconds.
const CHOOSING: f32 = 1.6;

pub struct Menu {
    pub hall: Hall,
    /// Selected card; the last one is "mimo picks".
    pub selected: usize,
    /// Seconds left while MIMO is choosing, and until the next hop.
    choosing: Option<(f32, f32)>,
}

impl Menu {
    pub fn new(hall: Hall) -> Self {
        Self {
            hall,
            selected: 0,
            choosing: None,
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
        self.choosing.is_some()
    }

    /// Moves the selection, or starts what is selected.
    pub fn on_key(&mut self, key: KeyCode, personality: &mut Personality) -> Option<Kind> {
        if self.is_choosing() {
            return None;
        }
        let count = self.cards().len();
        match key {
            KeyCode::Left
            | KeyCode::Up
            | KeyCode::Char('h')
            | KeyCode::Char('k')
            | KeyCode::BackTab => {
                self.selected = (self.selected + count - 1) % count;
                None
            }
            KeyCode::Right
            | KeyCode::Down
            | KeyCode::Char('l')
            | KeyCode::Char('j')
            | KeyCode::Tab => {
                self.selected = (self.selected + 1) % count;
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
            Some(kind) => Some(kind),
            None => {
                self.choosing = Some((CHOOSING, 0.0));
                personality.feel(Expression::Curious, CHOOSING);
                None
            }
        }
    }

    /// Advances MIMO's choosing; returns its pick when it settles.
    pub fn update(&mut self, dt: f32, personality: &mut Personality) -> Option<Kind> {
        let (left, hop_in) = self.choosing.as_mut()?;
        *left -= dt;
        *hop_in -= dt;
        let kinds = self.hall.kinds();
        if *left <= 0.0 {
            self.choosing = None;
            personality.feel(Expression::Excited, 1.0);
            let kind = kinds.get(self.selected).copied().unwrap_or(kinds[0]);
            return Some(kind);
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
        let mut menu = Menu::new(Hall::Games);
        let count = menu.cards().len();
        menu.on_key(KeyCode::Left, &mut p);
        assert_eq!(menu.selected, count - 1);
        menu.on_key(KeyCode::Right, &mut p);
        assert_eq!(menu.selected, 0);
        let first = Hall::Games.kinds()[0];
        assert_eq!(menu.on_key(KeyCode::Enter, &mut p), Some(first));
    }

    #[test]
    fn mimo_picks_one_of_the_hall_after_a_moment() {
        let mut p = Personality::default();
        let mut menu = Menu::new(Hall::Screensavers);
        assert_eq!(menu.on_key(KeyCode::Char('m'), &mut p), None);
        assert!(menu.is_choosing());
        assert_eq!(menu.on_key(KeyCode::Enter, &mut p), None, "busy choosing");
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
}
