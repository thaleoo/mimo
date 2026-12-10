//! What can be typed in the command bar: parsing, completion and help.
//! Pure logic; `App` carries the commands out.

use crate::activities::{Hall, Kind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    Help,
    Quit,
}

/// The words the bar knows, for completion, in the order they are offered.
const WORDS: &[&str] = &[
    "help",
    "home",
    "games",
    "screensavers",
    "settings",
    "play",
    "random",
    "music",
    "next",
    "volume",
    "mute",
    "unmute",
    "sleep",
    "wake",
    "pet",
    "hello",
    "love",
    "quit",
];

/// Names for each activity: the first is the one offered when completing.
const KINDS: &[(Kind, &[&str])] = &[
    (Kind::Fireflies, &["fireflies"]),
    (Kind::Aquarium, &["aquarium", "fish"]),
    (Kind::Night, &["night", "sky", "stars"]),
    (Kind::Rain, &["rain"]),
    (Kind::Snow, &["snow"]),
    (Kind::Voyage, &["voyage", "space", "universe"]),
    (Kind::Dvd, &["dvd"]),
    (Kind::Simon, &["simon", "follow"]),
    (Kind::Shells, &["shells", "shell"]),
    (Kind::Stare, &["stare", "staring"]),
    (Kind::Runner, &["runner", "run"]),
    (Kind::Breakout, &["breakout", "bricks"]),
    (Kind::Catch, &["catch"]),
    (Kind::Pong, &["pong"]),
];

pub const HELP: &str = "home · games · screensavers · settings · play <name> · random · \
music · next · volume <0-10> · mute · sleep · pet · quit";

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
    let words: Vec<&str> = text.split_whitespace().collect();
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
    let names: Vec<&str> = match head {
        None => WORDS
            .iter()
            .copied()
            .chain(KINDS.iter().map(|(_, names)| names[0]))
            .collect(),
        Some("play") => KINDS
            .iter()
            .map(|(_, names)| names[0])
            .chain(["games", "screensavers"])
            .collect(),
        Some("random") => vec!["games", "screensavers"],
        Some("music") | Some("sound") => vec!["on", "off"],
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
        assert_eq!(complete("Bre").as_deref(), Some("breakout"));
        assert_eq!(complete("İ"), None, "no slicing through odd letters");
        assert_eq!(complete("games"), None, "already complete");
        assert_eq!(complete("zzz"), None);
        assert_eq!(complete(""), None);
        assert_eq!(complete("volume "), None);
    }

    #[test]
    fn every_offered_word_parses() {
        for word in WORDS {
            let text = match *word {
                "play" | "random" | "music" | "sleep" => word.to_string(),
                "volume" => "volume 5".to_string(),
                w => w.to_string(),
            };
            assert!(parse(&text).is_some(), "{text}");
        }
        for (kind, names) in KINDS {
            for name in *names {
                assert_eq!(parse(name), Some(Command::Play(*kind)));
            }
        }
        assert_eq!(KINDS.len(), 14, "every activity has a name");
    }

    #[test]
    fn promising_follows_what_could_still_be_typed() {
        assert!(promising(""));
        assert!(promising("bre"));
        assert!(promising("play"));
        assert!(!promising("xq"));
    }
}
