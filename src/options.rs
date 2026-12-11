//! The settings room: a short list of switches and sliders.

use ratatui::crossterm::event::KeyCode;

use crate::lang::tr;
use crate::settings::{MAX_VOLUME, Settings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Sound,
    Volume,
    Voice,
    Clicks,
    Effects,
    Music,
    MusicVolume,
    Language,
}

impl Row {
    pub const ALL: [Row; 8] = [
        Row::Sound,
        Row::Volume,
        Row::Voice,
        Row::Clicks,
        Row::Effects,
        Row::Music,
        Row::MusicVolume,
        Row::Language,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Row::Sound => tr("sound", "sonido"),
            Row::Volume => tr("volume", "volumen"),
            Row::Voice => tr("mimo's voice", "voz de mimo"),
            Row::Clicks => tr("clicks", "clics"),
            Row::Effects => tr("game sounds", "sonidos de juego"),
            Row::Music => tr("lo-fi music", "música lo-fi"),
            Row::MusicVolume => tr("music volume", "volumen música"),
            Row::Language => tr("language", "idioma"),
        }
    }

    /// Rows that only matter while sound is on.
    pub fn needs_sound(self) -> bool {
        !matches!(self, Row::Sound | Row::Language)
    }

    /// Whether the row is a slider rather than a switch.
    pub fn is_slider(self) -> bool {
        matches!(self, Row::Volume | Row::MusicVolume)
    }
}

#[derive(Default)]
pub struct Options {
    pub selected: usize,
}

impl Options {
    pub fn row(&self) -> Row {
        Row::ALL[self.selected.min(Row::ALL.len() - 1)]
    }

    /// Handles a key; returns `true` if the settings changed.
    pub fn on_key(&mut self, key: KeyCode, settings: &mut Settings) -> bool {
        let count = Row::ALL.len();
        match key {
            KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => {
                self.selected = (self.selected + count - 1) % count;
                false
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => {
                self.selected = (self.selected + 1) % count;
                false
            }
            KeyCode::Left | KeyCode::Char('h') => self.adjust(settings, -1),
            KeyCode::Right | KeyCode::Char('l') => self.adjust(settings, 1),
            KeyCode::Enter | KeyCode::Char(' ') => self.adjust(settings, 0),
            _ => false,
        }
    }

    /// Changes the selected row: `step` moves a slider, 0 toggles a switch
    /// (and on a slider, wraps around from the top).
    pub fn adjust(&mut self, settings: &mut Settings, step: i8) -> bool {
        let before = settings.clone();
        let flip = |on: &mut bool| {
            *on = match step {
                0 => !*on,
                s => s > 0,
            }
        };
        match self.row() {
            Row::Sound => flip(&mut settings.sound),
            Row::Voice => flip(&mut settings.voice),
            Row::Clicks => flip(&mut settings.clicks),
            Row::Effects => flip(&mut settings.effects),
            Row::Music => flip(&mut settings.music),
            Row::Language => settings.lang = settings.lang.other(),
            Row::Volume => slide(&mut settings.volume, step),
            Row::MusicVolume => slide(&mut settings.music_volume, step),
        }
        *settings != before
    }

    /// Sets a slider from where on its bar you clicked (0..1).
    pub fn set_slider(row: Row, settings: &mut Settings, fraction: f32) -> bool {
        let value = (fraction.clamp(0.0, 1.0) * MAX_VOLUME as f32).round() as u8;
        let slot = match row {
            Row::Volume => &mut settings.volume,
            Row::MusicVolume => &mut settings.music_volume,
            _ => return false,
        };
        let changed = *slot != value;
        *slot = value;
        changed
    }
}

/// Moves a 0..=10 slider by `step`; 0 steps up and wraps around.
fn slide(value: &mut u8, step: i8) {
    *value = match step {
        0 => (*value + 1) % (MAX_VOLUME + 1),
        s => (*value as i8 + s).clamp(0, MAX_VOLUME as i8) as u8,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_move_toggle_and_slide() {
        let mut options = Options::default();
        let mut settings = Settings::default();
        assert!(options.on_key(KeyCode::Enter, &mut settings));
        assert!(!settings.sound);
        assert!(options.on_key(KeyCode::Right, &mut settings));
        assert!(settings.sound);
        assert!(!options.on_key(KeyCode::Right, &mut settings), "already on");

        options.on_key(KeyCode::Down, &mut settings);
        assert_eq!(options.row(), Row::Volume);
        let volume = settings.volume;
        options.on_key(KeyCode::Left, &mut settings);
        assert_eq!(settings.volume, volume - 1);
        for _ in 0..20 {
            options.on_key(KeyCode::Right, &mut settings);
        }
        assert_eq!(settings.volume, MAX_VOLUME);

        options.on_key(KeyCode::Up, &mut settings);
        options.on_key(KeyCode::Up, &mut settings);
        assert_eq!(options.row(), Row::Language, "wraps around");
        assert!(options.on_key(KeyCode::Enter, &mut settings));
        assert_eq!(settings.lang, crate::lang::Lang::Es);
    }

    #[test]
    fn clicking_the_bar_sets_the_volume() {
        let mut settings = Settings::default();
        assert!(Options::set_slider(Row::Volume, &mut settings, 0.0));
        assert_eq!(settings.volume, 0);
        Options::set_slider(Row::Volume, &mut settings, 1.4);
        assert_eq!(settings.volume, MAX_VOLUME);
        Options::set_slider(Row::MusicVolume, &mut settings, 0.3);
        assert_eq!(settings.music_volume, 3);
        assert!(!Options::set_slider(Row::Music, &mut settings, 0.3));
    }
}
