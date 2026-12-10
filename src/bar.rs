//! The command bar: `:` opens it at the bottom, `esc` closes it, and it
//! closes by itself when left empty for a few seconds.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Seconds an empty, untouched bar stays open.
pub const IDLE_CLOSE: f32 = 6.0;
const MAX_LENGTH: usize = 60;
const HISTORY: usize = 20;

/// What a key in the bar led to.
#[derive(Debug, PartialEq, Eq)]
pub enum BarKey {
    /// The text changed (or the cursor moved through history).
    Typed,
    /// Enter: run this.
    Run(String),
    Close,
    Nothing,
}

#[derive(Default)]
pub struct Bar {
    pub open: bool,
    pub text: String,
    /// Seconds since it opened (for the slide in) and since the last key.
    pub age: f32,
    pub idle: f32,
    /// Seconds since the last character was typed, for typing speed.
    pub since_char: f32,
    history: Vec<String>,
    /// Which history entry is shown while going back with ↑.
    recall: Option<usize>,
}

impl Bar {
    pub fn open(&mut self) {
        self.open = true;
        self.text.clear();
        self.age = 0.0;
        self.idle = 0.0;
        self.since_char = f32::INFINITY;
        self.recall = None;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.text.clear();
    }

    /// Returns true when the bar has been left empty long enough to close.
    pub fn update(&mut self, dt: f32) -> bool {
        if !self.open {
            return false;
        }
        self.age += dt;
        self.idle += dt;
        self.since_char += dt;
        self.text.is_empty() && self.idle >= IDLE_CLOSE
    }

    pub fn on_key(&mut self, key: KeyEvent) -> BarKey {
        self.idle = 0.0;
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => BarKey::Close,
            KeyCode::Enter => {
                let text = self.text.trim().to_string();
                if text.is_empty() {
                    return BarKey::Close;
                }
                self.history.retain(|h| *h != text);
                self.history.push(text.clone());
                if self.history.len() > HISTORY {
                    self.history.remove(0);
                }
                self.recall = None;
                self.text.clear();
                BarKey::Run(text)
            }
            // Backspace on an empty bar puts it away.
            KeyCode::Backspace if self.text.is_empty() => BarKey::Close,
            KeyCode::Backspace if ctrl => {
                self.delete_word();
                BarKey::Typed
            }
            KeyCode::Backspace => {
                self.text.pop();
                BarKey::Typed
            }
            KeyCode::Char('u') if ctrl => {
                self.text.clear();
                BarKey::Typed
            }
            KeyCode::Char('w') if ctrl => {
                self.delete_word();
                BarKey::Typed
            }
            KeyCode::Tab | KeyCode::Right => match crate::command::complete(&self.text) {
                Some(full) => {
                    self.text = full;
                    BarKey::Typed
                }
                None => BarKey::Nothing,
            },
            KeyCode::Up => self.recall_step(true),
            KeyCode::Down => self.recall_step(false),
            KeyCode::Char(c) if !ctrl => {
                // A leading `:` is already implied by the bar.
                if (c == ':' && self.text.is_empty()) || self.text.chars().count() >= MAX_LENGTH {
                    return BarKey::Nothing;
                }
                self.text.push(c);
                self.since_char = 0.0;
                BarKey::Typed
            }
            _ => BarKey::Nothing,
        }
    }

    fn delete_word(&mut self) {
        let trimmed = self.text.trim_end().len();
        self.text.truncate(trimmed);
        let cut = self.text.rfind(' ').map_or(0, |i| i + 1);
        self.text.truncate(cut);
    }

    fn recall_step(&mut self, back: bool) -> BarKey {
        if self.history.is_empty() {
            return BarKey::Nothing;
        }
        let last = self.history.len() - 1;
        self.recall = match (self.recall, back) {
            (None, true) => Some(last),
            (None, false) => return BarKey::Nothing,
            (Some(i), true) => Some(i.saturating_sub(1)),
            (Some(i), false) if i < last => Some(i + 1),
            (Some(_), false) => None,
        };
        self.text = self
            .recall
            .map(|i| self.history[i].clone())
            .unwrap_or_default();
        BarKey::Typed
    }

    /// The rest of the completion, shown faintly after the cursor.
    pub fn suggestion(&self) -> Option<String> {
        let full = crate::command::complete(&self.text)?;
        full.get(self.text.len()..).map(str::to_string)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn type_text(bar: &mut Bar, text: &str) {
        for c in text.chars() {
            bar.on_key(key(KeyCode::Char(c)));
        }
    }

    #[test]
    fn typing_running_and_history() {
        let mut bar = Bar::default();
        bar.open();
        type_text(&mut bar, ":gam");
        assert_eq!(bar.text, "gam", "the leading : is implied");
        assert_eq!(bar.suggestion().as_deref(), Some("es"));
        assert_eq!(bar.on_key(key(KeyCode::Tab)), BarKey::Typed);
        assert_eq!(bar.on_key(key(KeyCode::Enter)), BarKey::Run("games".into()));
        assert!(bar.text.is_empty());
        type_text(&mut bar, "pong");
        bar.on_key(key(KeyCode::Enter));
        bar.on_key(key(KeyCode::Up));
        assert_eq!(bar.text, "pong");
        bar.on_key(key(KeyCode::Up));
        assert_eq!(bar.text, "games");
        bar.on_key(key(KeyCode::Down));
        bar.on_key(key(KeyCode::Down));
        assert_eq!(bar.text, "", "back to a fresh line");
    }

    #[test]
    fn it_closes_by_itself_only_when_empty() {
        let mut bar = Bar::default();
        bar.open();
        assert!(!bar.update(IDLE_CLOSE - 1.0));
        assert!(bar.update(1.5));
        bar.open();
        type_text(&mut bar, "mu");
        assert!(!bar.update(IDLE_CLOSE * 3.0), "text keeps it open");
        // Backspace twice empties it, a third time closes it.
        bar.on_key(key(KeyCode::Backspace));
        bar.on_key(key(KeyCode::Backspace));
        assert_eq!(bar.on_key(key(KeyCode::Backspace)), BarKey::Close);
        assert_eq!(bar.on_key(key(KeyCode::Esc)), BarKey::Close);
    }

    #[test]
    fn deleting_words() {
        let mut bar = Bar::default();
        bar.open();
        type_text(&mut bar, "play bre");
        bar.on_key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL));
        assert_eq!(bar.text, "play ");
        bar.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        assert_eq!(bar.text, "");
    }
}
