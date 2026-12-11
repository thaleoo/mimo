//! What can be typed in the command bar: parsing, completion and help.
//! Pure logic; `App` carries the commands out.

use crate::activities::{Hall, Kind};
use crate::lang::{Lang, current, tr};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Home,
    Open(Hall),
    Settings,
    Play(Kind),
    /// Something at random, from one hall or either.
    Random(Option<Hall>),
    /// Music on, off, or toggled.
    Music(Option<bool>),
    NextSong,
    Volume(u8),
    /// Sound on or off.
    Sound(bool),
    Sleep,
    Wake,
    Pet,
    Hello,
    Love,
    /// Put on something new, or take it all off.
    Dress,
    Undress,
    /// Start (or switch) a focus block, with an optional label.
    Focus(Option<String>),
    Pause,
    /// The day's goal, in seconds; `None` clears it.
    Goal(Option<u32>),
    Today,
    Week,
    /// Yes or no, to MIMO's question after a long silence.
    Answer(bool),
    /// Something pulled you out of focus.
    Interrupt,
    /// Ends the focus session (focus or pause).
    End,
    /// How your energy is, 1 to 5; `None` asks.
    Energy(Option<u8>),
    /// The info room, on one of its tabs.
    Info(Option<crate::info::Tab>),
    /// Where to ask the weather for; `None` stops asking.
    City(Option<String>),
    /// MIMO says this out loud.
    Say(String),
    Help,
    Quit,
}

/// The words the bar knows, in English and Spanish, in the order they
/// are offered when completing.
const WORDS: &[(&str, &str)] = &[
    ("help", "ayuda"),
    ("home", "inicio"),
    ("games", "juegos"),
    ("screensavers", "salvapantallas"),
    ("settings", "ajustes"),
    ("play", "jugar"),
    ("random", "azar"),
    ("music", "música"),
    ("next", "siguiente"),
    ("volume", "volumen"),
    ("mute", "silencio"),
    ("unmute", "sonido"),
    ("sleep", "dormir"),
    ("wake", "despierta"),
    ("pet", "acariciar"),
    ("hello", "hola"),
    ("love", "amor"),
    ("dress", "vestir"),
    ("undress", "desvestir"),
    ("focus", "enfoque"),
    ("pause", "pausa"),
    ("goal", "meta"),
    ("today", "hoy"),
    ("week", "semana"),
    ("info", "info"),
    ("computer", "equipo"),
    ("weather", "clima"),
    ("city", "ciudad"),
    ("network", "red"),
    ("repo", "repo"),
    ("say", "di"),
    ("away", "fuera"),
    ("end", "terminar"),
    ("energy", "energía"),
    ("breathe", "respira"),
    ("quit", "salir"),
];

/// Spanish (and a few other) words, read as their English command.
fn canonical(word: &str) -> &str {
    match word {
        "ayuda" => "help",
        "inicio" | "casa" => "home",
        "juegos" | "juego" => "games",
        "salvapantallas" => "screensavers",
        "ajustes" | "configuración" | "configuracion" => "settings",
        "jugar" => "play",
        "azar" | "sorpresa" => "random",
        "música" | "musica" => "music",
        "siguiente" | "saltar" => "next",
        "volumen" => "volume",
        "silencio" | "calla" => "mute",
        "sonido" => "sound",
        "dormir" | "duerme" | "siesta" => "sleep",
        "despierta" | "despertar" => "wake",
        "acariciar" | "mimar" => "pet",
        "hola" => "hello",
        "amor" => "love",
        "vestir" | "ropa" | "disfraz" => "dress",
        "desvestir" => "undress",
        "enfoque" | "foco" | "sigue" | "seguir" => "focus",
        "pausa" | "pausar" => "pause",
        "meta" | "objetivo" => "goal",
        "hoy" => "today",
        "semana" => "week",
        "equipo" | "sistema" | "pc" => "computer",
        "clima" | "tiempo" => "weather",
        "ciudad" => "city",
        "fuera" | "interrupción" | "interrupcion" => "away",
        "terminar" | "fin" => "end",
        "energía" | "energia" => "energy",
        "repositorio" | "git" => "repo",
        "di" | "dice" | "decir" | "habla" | "eco" => "say",
        "red" | "internet" | "ping" | "velocidad" => "network",
        "respira" | "respirar" | "respiración" => "breathe",
        "salir" | "chao" | "adiós" | "adios" => "quit",
        "sí" | "si" | "encender" => "on",
        "apagar" | "no" => "off",
        other => other,
    }
}

/// Names for each activity: English first, then Spanish and nicknames.
const KINDS: &[(Kind, &[&str])] = &[
    (
        Kind::Fireflies,
        &["fireflies", "luciérnagas", "luciernagas"],
    ),
    (
        Kind::Aquarium,
        &["aquarium", "fish", "pecera", "peces", "acuario"],
    ),
    (
        Kind::Night,
        &["night", "sky", "stars", "noche", "cielo", "estrellas"],
    ),
    (Kind::Rain, &["rain", "lluvia"]),
    (Kind::Snow, &["snow", "nieve"]),
    (
        Kind::Voyage,
        &[
            "voyage", "space", "universe", "viaje", "espacio", "universo",
        ],
    ),
    (Kind::Snake, &["snake", "serpiente", "culebra", "culebrita"]),
    (Kind::Dvd, &["dvd"]),
    (Kind::Simon, &["simon", "follow", "ojos"]),
    (Kind::Shells, &["shells", "shell", "trile", "vasos"]),
    (
        Kind::Mole,
        &["mole", "whack", "critter", "topo", "bicho", "bichos"],
    ),
    (Kind::Runner, &["runner", "run", "corredor", "correr"]),
    (Kind::Breakout, &["breakout", "bricks", "ladrillos"]),
    (Kind::Catch, &["catch", "atrapar"]),
    (Kind::Pong, &["pong"]),
];

/// The one-line help, in the language in use.
pub fn help() -> &'static str {
    tr(
        "home · games · screensavers · settings · play <name> · random · \
music · next · volume <0-10> · mute · focus [label] · pause · away · end · energy 1-5 · goal 4h · today · week · \
info · repo · weather · network · breathe · city <name> · say <text> · sleep · pet · dress · quit",
        "inicio · juegos · salvapantallas · ajustes · jugar <nombre> · azar · \
música · siguiente · volumen <0-10> · silencio · enfoque [etiqueta] · pausa · fuera · terminar · energía 1-5 · meta 4h · \
hoy · semana · info · repo · clima · red · respira · ciudad <nombre> · di <texto> · dormir · acariciar · vestir · salir",
    )
}

fn kind_named(word: &str) -> Option<Kind> {
    KINDS
        .iter()
        .find(|(_, names)| names.contains(&word))
        .map(|&(kind, _)| kind)
}

fn hall_named(word: &str) -> Option<Hall> {
    match word {
        "games" | "game" => Some(Hall::Games),
        "screensavers" | "screensaver" | "ss" => Some(Hall::Screensavers),
        _ => None,
    }
}

fn on_off(word: Option<&str>) -> Result<Option<bool>, ()> {
    match word {
        None => Ok(None),
        Some("on") => Ok(Some(true)),
        Some("off") => Ok(Some(false)),
        Some(_) => Err(()),
    }
}

/// Reads a command: words are lower-cased, extra spaces and a leading `:`
/// are ignored. `None` if it means nothing to MIMO.
pub fn parse(text: &str) -> Option<Command> {
    let text = text.trim().trim_start_matches(':').to_lowercase();
    let words: Vec<&str> = text.split_whitespace().map(canonical).collect();
    // The words as typed (lower-cased), for free text like a city.
    let raw: Vec<&str> = text.split_whitespace().skip(1).collect();
    let (&first, rest) = words.split_first()?;
    let arg = rest.first().copied();
    let alone = rest.is_empty();
    let command = match first {
        "help" | "?" if alone => Command::Help,
        "home" if alone => Command::Home,
        "settings" | "options" | "config" if alone => Command::Settings,
        "play" => match arg {
            Some(name) if rest.len() == 1 => {
                if let Some(hall) = hall_named(name) {
                    Command::Random(Some(hall))
                } else {
                    Command::Play(kind_named(name)?)
                }
            }
            None => Command::Random(Some(Hall::Games)),
            _ => return None,
        },
        "random" | "surprise" | "pick" => match arg {
            None => Command::Random(None),
            Some(name) if rest.len() == 1 => Command::Random(Some(hall_named(name)?)),
            _ => return None,
        },
        "music" | "lofi" | "lo-fi" if rest.len() <= 1 => Command::Music(on_off(arg).ok()?),
        "next" | "skip" if alone => Command::NextSong,
        "volume" | "vol" if rest.len() == 1 => {
            let level: u8 = arg?.parse().ok()?;
            Command::Volume(level.min(10))
        }
        "mute" | "quiet" | "shh" if alone => Command::Sound(false),
        "unmute" if alone => Command::Sound(true),
        "sound" if rest.len() == 1 => Command::Sound(on_off(arg).ok()??),
        "sleep" | "nap" | "goodnight" if alone => Command::Sleep,
        "wake" | "wakeup" if alone => Command::Wake,
        "pet" if alone => Command::Pet,
        "hello" | "hi" | "hey" | "hola" if alone => Command::Hello,
        "love" | "<3" if alone => Command::Love,
        "dress" | "outfit" | "clothes" if alone => Command::Dress,
        "undress" if alone => Command::Undress,
        "focus" | "work" => Command::Focus((!alone).then(|| rest.join(" "))),
        "pause" | "break" | "stop" | "rest" if alone => Command::Pause,
        "away" | "interrupt" | "interrupted" if alone => Command::Interrupt,
        "end" | "finish" if alone => Command::End,
        "energy" => match rest {
            [] => Command::Energy(None),
            [n] => match n.parse::<u8>() {
                Ok(level @ 1..=5) => Command::Energy(Some(level)),
                _ => return None,
            },
            _ => return None,
        },
        "goal" if rest.len() == 1 => match arg? {
            "off" | "none" => Command::Goal(None),
            time => Command::Goal(Some(crate::focus::parse_duration(time)?)),
        },
        "today" if alone => Command::Today,
        "info" if alone => Command::Info(None),
        "computer" | "system" | "health" if alone => Command::Info(Some(crate::info::Tab::Health)),
        "weather" | "forecast" if alone => Command::Info(Some(crate::info::Tab::Weather)),
        "network" | "speed" | "latency" if alone => Command::Info(Some(crate::info::Tab::Network)),
        "say" | "echo" | "speak" if !alone => Command::Say(raw.join(" ")),
        "repo" | "repository" if alone => Command::Info(Some(crate::info::Tab::Repo)),
        "breathe" | "breath" if alone => Command::Info(Some(crate::info::Tab::Breathe)),
        "city" if !alone => match rest {
            ["off"] | ["none"] => Command::City(None),
            _ => Command::City(Some(raw.join(" "))),
        },
        "week" if alone => Command::Week,
        "on" | "yes" if alone => Command::Answer(true),
        "off" if alone => Command::Answer(false),
        "quit" | "exit" | "bye" if alone => Command::Quit,
        word if alone => {
            if let Some(hall) = hall_named(word) {
                Command::Open(hall)
            } else {
                Command::Play(kind_named(word)?)
            }
        }
        _ => return None,
    };
    Some(command)
}

/// The whole text, completed, if what was typed so far starts exactly one
/// way to go on (the first word, or an activity name after `play`).
pub fn complete(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    // Letters that change length when lower-cased can't be completed safely.
    if lower.trim().is_empty() || lower.len() != text.len() {
        return None;
    }
    let (head, last) = match lower.rsplit_once(' ') {
        Some((head, last)) => (Some(head.trim()), last),
        None => (None, lower.as_str()),
    };
    if last.is_empty() {
        return None;
    }
    let (mine, other): (Vec<&str>, Vec<&str>) = match current() {
        Lang::En => WORDS.iter().map(|w| (w.0, w.1)).unzip(),
        Lang::Es => WORDS.iter().map(|w| (w.1, w.0)).unzip(),
    };
    let kinds = KINDS.iter().flat_map(|(_, names)| names.iter().copied());
    let halls = match current() {
        Lang::En => ["games", "screensavers"],
        Lang::Es => ["juegos", "salvapantallas"],
    };
    let switches = match current() {
        Lang::En => ["on", "off"],
        Lang::Es => ["sí", "no"],
    };
    let names: Vec<&str> = match head.map(canonical) {
        None => mine.into_iter().chain(other).chain(kinds).collect(),
        Some("play") => kinds.chain(halls).collect(),
        Some("random") => halls.to_vec(),
        Some("music") | Some("sound") => switches.to_vec(),
        Some(_) => return None,
    };
    let found = names.into_iter().find(|name| name.starts_with(last))?;
    if found == last {
        return None;
    }
    let keep = &text[..text.len() - last.len()];
    Some(format!("{keep}{found}"))
}

/// Whether the text so far could still become something MIMO knows.
pub fn promising(text: &str) -> bool {
    let text = text.trim();
    text.is_empty() || parse(text).is_some() || complete(text).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_words_and_arguments() {
        assert_eq!(parse("home"), Some(Command::Home));
        assert_eq!(parse("  :Games "), Some(Command::Open(Hall::Games)));
        assert_eq!(parse("pong"), Some(Command::Play(Kind::Pong)));
        assert_eq!(parse("play fish"), Some(Command::Play(Kind::Aquarium)));
        assert_eq!(parse("play"), Some(Command::Random(Some(Hall::Games))));
        assert_eq!(
            parse("play ss"),
            Some(Command::Random(Some(Hall::Screensavers)))
        );
        assert_eq!(parse("random"), Some(Command::Random(None)));
        assert_eq!(parse("music"), Some(Command::Music(None)));
        assert_eq!(parse("music off"), Some(Command::Music(Some(false))));
        assert_eq!(parse("volume 7"), Some(Command::Volume(7)));
        assert_eq!(parse("vol 40"), Some(Command::Volume(10)));
        assert_eq!(parse("mute"), Some(Command::Sound(false)));
        assert_eq!(parse("sound on"), Some(Command::Sound(true)));
        assert_eq!(parse("hola"), Some(Command::Hello));
        assert_eq!(parse("jugar pecera"), Some(Command::Play(Kind::Aquarium)));
        assert_eq!(parse("música no"), Some(Command::Music(Some(false))));
        assert_eq!(parse("Volumen 4"), Some(Command::Volume(4)));
        assert_eq!(
            parse("azar juegos"),
            Some(Command::Random(Some(Hall::Games)))
        );
        assert_eq!(
            parse("salvapantallas"),
            Some(Command::Open(Hall::Screensavers))
        );
        assert_eq!(parse("sigue"), Some(Command::Focus(None)));
        assert_eq!(
            parse("focus deep work"),
            Some(Command::Focus(Some("deep work".into())))
        );
        assert_eq!(parse("meta 1h30"), Some(Command::Goal(Some(90 * 60))));
        assert_eq!(parse("goal off"), Some(Command::Goal(None)));
        assert_eq!(parse("pausa"), Some(Command::Pause));
        assert_eq!(parse("fuera"), Some(Command::Interrupt));
        assert_eq!(
            parse("echo hello world"),
            Some(Command::Say("hello world".into()))
        );
        assert_eq!(parse("di hola"), Some(Command::Say("hola".into())));
        assert_eq!(
            parse("git"),
            Some(Command::Info(Some(crate::info::Tab::Repo)))
        );
        assert_eq!(parse("terminar"), Some(Command::End));
        assert_eq!(parse("energía 4"), Some(Command::Energy(Some(4))));
        assert_eq!(parse("energy 9"), None);
        assert_eq!(parse("sí"), Some(Command::Answer(true)));
        assert_eq!(parse("no"), Some(Command::Answer(false)));
        assert_eq!(
            parse("ciudad San José"),
            Some(Command::City(Some("san josé".into())))
        );
        assert_eq!(parse("ciudad no"), Some(Command::City(None)));
        assert_eq!(
            parse("clima"),
            Some(Command::Info(Some(crate::info::Tab::Weather)))
        );
        assert_eq!(
            parse("respira"),
            Some(Command::Info(Some(crate::info::Tab::Breathe)))
        );
        assert_eq!(
            parse("internet"),
            Some(Command::Info(Some(crate::info::Tab::Network)))
        );
    }

    #[test]
    fn nonsense_is_not_a_command() {
        for text in [
            "",
            "   ",
            "pizza",
            "play pizza",
            "volume",
            "volume loud",
            "home now",
            "music maybe",
            "sound",
        ] {
            assert_eq!(parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn completion_finishes_one_word() {
        assert_eq!(complete("gam").as_deref(), Some("games"));
        assert_eq!(complete("play bre").as_deref(), Some("play breakout"));
        assert_eq!(complete("music o").as_deref(), Some("music on"));
        assert_eq!(complete("vo").as_deref(), Some("volume"));
        assert_eq!(complete("Gam").as_deref(), Some("games"));
        assert_eq!(complete("İ"), None, "no slicing through odd letters");
        assert_eq!(complete("games"), None, "already complete");
        crate::lang::set(Lang::Es);
        assert_eq!(complete("aj").as_deref(), Some("ajustes"));
        assert_eq!(complete("música s").as_deref(), Some("música sí"));
        assert_eq!(complete("jugar pec").as_deref(), Some("jugar pecera"));
        crate::lang::set(Lang::En);
        assert_eq!(complete("zzz"), None);
        assert_eq!(complete(""), None);
        assert_eq!(complete("volume "), None);
    }

    #[test]
    fn every_offered_word_parses() {
        for &(en, es) in WORDS {
            for word in [en, es] {
                let text = match canonical(word) {
                    "volume" => format!("{word} 5"),
                    "sound" => format!("{word} sí"),
                    "goal" => format!("{word} 2h"),
                    "city" => format!("{word} lima"),
                    "say" => format!("{word} hola"),
                    _ => word.to_string(),
                };
                assert!(parse(&text).is_some(), "{text}");
            }
        }
        for (kind, names) in KINDS {
            for name in *names {
                assert_eq!(parse(name), Some(Command::Play(*kind)));
            }
        }
        assert_eq!(KINDS.len(), 15, "every activity has a name");
    }

    #[test]
    fn promising_follows_what_could_still_be_typed() {
        assert!(promising(""));
        assert!(promising("bre"));
        assert!(promising("play"));
        assert!(!promising("xq"));
    }
}
