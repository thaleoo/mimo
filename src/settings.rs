//! Your preferences, kept in a small text file
//! (`~/.config/mimo/settings`, one `key = value` per line).

use std::path::PathBuf;

use crate::lang::Lang;
use crate::sound::Mix;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// The master switch.
    pub sound: bool,
    /// 0..=10.
    pub volume: u8,
    pub voice: bool,
    pub clicks: bool,
    pub effects: bool,
    pub music: bool,
    /// 0..=10.
    pub music_volume: u8,
    pub lang: Lang,
    /// Where to ask the weather for; empty means never ask.
    pub city: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sound: true,
            volume: 6,
            voice: true,
            clicks: true,
            effects: true,
            music: false,
            music_volume: 5,
            lang: Lang::En,
            city: String::new(),
        }
    }
}

pub const MAX_VOLUME: u8 = 10;

impl Settings {
    /// What the sound engine should do with these settings.
    pub fn mix(&self) -> Mix {
        if !self.sound {
            return Mix::SILENT;
        }
        // Volume feels more even on a curve than on a straight line.
        let level = self.volume as f32 / MAX_VOLUME as f32;
        let music_level = self.music_volume as f32 / MAX_VOLUME as f32;
        Mix {
            volume: level * level * 0.9,
            voice: self.voice,
            clicks: self.clicks,
            effects: self.effects,
            music: if self.music {
                (level * music_level).powi(2) * 1.6
            } else {
                0.0
            },
        }
    }

    fn path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
        Some(base.join("mimo").join("settings"))
    }

    /// Reads the settings file; anything missing or odd keeps its default.
    /// The language, until chosen, follows the system's.
    pub fn load() -> Settings {
        let text = Settings::path().and_then(|path| std::fs::read_to_string(path).ok());
        let mut settings = text.as_deref().map(Settings::parse).unwrap_or_default();
        let chosen = text.is_some_and(|t| t.lines().any(|l| l.trim_start().starts_with("lang")));
        if !chosen {
            settings.lang = Lang::from_env();
        }
        settings
    }

    /// Writes the settings file. Failing to save is not worth bothering
    /// anyone about: the settings still apply for this session.
    pub fn save(&self) {
        if let Some(path) = Settings::path() {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(path, self.to_text());
        }
    }

    fn parse(text: &str) -> Settings {
        let mut settings = Settings::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim(), value.trim());
            let flag = match value {
                "on" | "true" | "yes" => Some(true),
                "off" | "false" | "no" => Some(false),
                _ => None,
            };
            match (key, flag) {
                ("sound", Some(on)) => settings.sound = on,
                ("voice", Some(on)) => settings.voice = on,
                ("clicks", Some(on)) => settings.clicks = on,
                ("effects", Some(on)) => settings.effects = on,
                ("music", Some(on)) => settings.music = on,
                ("city", _) => settings.city = value.to_string(),
                ("lang", _) => {
                    if let Some(lang) = Lang::from_code(value) {
                        settings.lang = lang;
                    }
                }
                ("music_volume", _) => {
                    if let Ok(volume) = value.parse::<u8>() {
                        settings.music_volume = volume.min(MAX_VOLUME);
                    }
                }
                ("volume", _) => {
                    if let Ok(volume) = value.parse::<u8>() {
                        settings.volume = volume.min(MAX_VOLUME);
                    }
                }
                _ => {}
            }
        }
        settings
    }

    fn to_text(&self) -> String {
        let flag = |on: bool| if on { "on" } else { "off" };
        format!(
            "# mimo settings\nsound = {}\nvolume = {}\nvoice = {}\nclicks = {}\neffects = {}\nmusic = {}\nmusic_volume = {}\nlang = {}\ncity = {}\n",
            flag(self.sound),
            self.volume,
            flag(self.voice),
            flag(self.clicks),
            flag(self.effects),
            flag(self.music),
            self.music_volume,
            self.lang.code(),
            self.city,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_round_trip() {
        let settings = Settings {
            sound: true,
            volume: 3,
            voice: false,
            clicks: true,
            effects: false,
            music: true,
            music_volume: 8,
            lang: Lang::Es,
            city: "Medellín".into(),
        };
        assert_eq!(Settings::parse(&settings.to_text()), settings);
    }

    #[test]
    fn odd_or_missing_values_keep_the_defaults() {
        let parsed = Settings::parse("volume = 99\nvoice = maybe\nnonsense\n# a comment");
        assert_eq!(parsed.volume, MAX_VOLUME);
        assert_eq!(parsed.voice, Settings::default().voice);
        assert_eq!(Settings::parse(""), Settings::default());
    }

    #[test]
    fn sound_off_is_silent_and_volume_rises_with_the_setting() {
        let off = Settings {
            sound: false,
            ..Settings::default()
        };
        assert_eq!(off.mix(), Mix::SILENT);
        let quiet = Settings {
            volume: 2,
            ..Settings::default()
        };
        let loud = Settings {
            volume: 9,
            ..Settings::default()
        };
        assert!(quiet.mix().volume < loud.mix().volume);
        assert!(loud.mix().volume <= 1.0);
    }
}
