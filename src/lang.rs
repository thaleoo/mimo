//! English or Spanish. Every visible text goes through [`tr`], which picks
//! one of the two by the language in use on this thread (the UI thread).

use std::cell::Cell;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    Es,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Es => "es",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        match code.trim().to_lowercase().as_str() {
            "en" | "english" => Some(Lang::En),
            "es" | "spanish" | "español" | "espanol" => Some(Lang::Es),
            _ => None,
        }
    }

    /// Its own name, as shown in the settings.
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Es => "Español",
        }
    }

    pub fn other(self) -> Lang {
        match self {
            Lang::En => Lang::Es,
            Lang::Es => Lang::En,
        }
    }

    /// The language the system asks for (`$LANG` and friends), if it is
    /// one MIMO speaks; English otherwise.
    pub fn from_env() -> Lang {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|key| std::env::var(key).ok())
            .find(|value| !value.is_empty())
            .filter(|value| value.to_lowercase().starts_with("es"))
            .map_or(Lang::En, |_| Lang::Es)
    }
}

thread_local! {
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::En) };
}

pub fn set(lang: Lang) {
    CURRENT.with(|c| c.set(lang));
}

pub fn current() -> Lang {
    CURRENT.with(Cell::get)
}

/// The English or the Spanish text, by the language in use.
pub fn tr(en: &'static str, es: &'static str) -> &'static str {
    match current() {
        Lang::En => en,
        Lang::Es => es,
    }
}

/// What MIMO says, in the language in use. Its sounds are keyed by the
/// English words, so those stay the same inside.
pub fn words(en: &'static str) -> &'static str {
    match en {
        "hey!" => tr(en, "¡ey!"),
        "stop it" => tr(en, "ya basta"),
        "hi!" => tr(en, "¡hola!"),
        "whoa" => tr(en, "uy"),
        "*wish*" => tr(en, "*deseo*"),
        "goodnight" => tr(en, "buenas noches"),
        "done!" => tr(en, "¡listo!"),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_by_the_language_in_use() {
        set(Lang::En);
        assert_eq!(tr("games", "juegos"), "games");
        set(Lang::Es);
        assert_eq!(tr("games", "juegos"), "juegos");
        assert_eq!(words("hi!"), "¡hola!");
        assert_eq!(words("hehe"), "hehe");
        set(Lang::En);
    }

    #[test]
    fn codes_round_trip() {
        for lang in [Lang::En, Lang::Es] {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
            assert_eq!(lang.other().other(), lang);
        }
        assert_eq!(Lang::from_code("Español"), Some(Lang::Es));
        assert_eq!(Lang::from_code("fr"), None);
    }
}
