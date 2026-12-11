//! Running what was typed in the command bar, and MIMO's answers.

use super::*;

impl App {
    /// MIMO says something out loud (and shows it while it does).
    pub fn say(&mut self, text: &str) {
        let seconds = sound::say(text, lang::current());
        self.echo = Some((text.to_string(), seconds + 1.5));
        self.personality.engaged();
        self.personality.feel(Expression::Happy, seconds + 0.5);
        if !(self.settings.sound && self.settings.voice && sound::available()) {
            self.notify(
                tr(
                    "(its voice is off · settings)",
                    "(su voz está apagada · ajustes)",
                ),
                2.5,
            );
        }
    }

    pub fn echo(&self) -> Option<&str> {
        self.echo.as_ref().map(|(text, _)| text.as_str())
    }

    pub(super) fn notify(&mut self, text: impl Into<String>, seconds: f32) {
        self.notice = Some((text.into(), seconds));
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice.as_ref().map(|(text, _)| text.as_str())
    }

    /// Carries out what was typed in the bar.
    pub fn run(&mut self, text: &str) {
        let Some(found) = command::parse(text) else {
            self.personality.feel(Expression::Confused, 1.6);
            self.personality.speak("mm", 1.2);
            self.notify(format!("“{text}”? {}", tr("try help", "prueba ayuda")), 3.0);
            return;
        };
        sound::cue(Sfx::Choose);
        match found {
            Command::Home => self.go_home(),
            Command::Open(hall) => self.open(hall),
            Command::Settings => self.open_options(),
            Command::Play(kind) => self.play(kind, false),
            Command::Random(hall) => {
                let kinds: Vec<Kind> = match hall {
                    Some(hall) => hall.kinds().to_vec(),
                    None => [Hall::Screensavers, Hall::Games]
                        .iter()
                        .flat_map(|h| h.kinds().iter().copied())
                        .collect(),
                };
                let kind = kinds[fastrand::usize(..kinds.len())];
                self.play(kind, false);
                self.notify(
                    format!("{}: {}", tr("mimo picks", "mimo elige"), kind.name()),
                    2.5,
                );
            }
            Command::Music(on) => {
                self.settings.music = on.unwrap_or(!self.settings.music);
                self.apply_settings();
                let note = match (self.settings.music, self.settings.sound) {
                    (true, false) => tr(
                        "♪ music on, but sound is off · try unmute",
                        "♪ música encendida, pero el sonido está apagado · prueba sonido sí",
                    ),
                    (true, true) => tr("♪ music on", "♪ música encendida"),
                    (false, _) => tr("music off", "música apagada"),
                };
                self.notify(note, 2.5);
                self.personality.feel(Expression::Happy, 1.2);
            }
            Command::NextSong => {
                if self.settings.sound && self.settings.music {
                    sound::next_track();
                    self.notify(tr("♪ next song", "♪ siguiente canción"), 2.0);
                    self.personality.feel(Expression::Curious, 1.0);
                } else {
                    self.notify(
                        tr(
                            "no music playing · try music",
                            "no suena música · prueba música",
                        ),
                        2.5,
                    );
                }
            }
            Command::Volume(level) => {
                self.settings.volume = level;
                self.apply_settings();
                sound::cue(Sfx::Hi);
                self.notify(format!("{} {level}", tr("volume", "volumen")), 2.0);
            }
            Command::Sound(on) => {
                self.settings.sound = on;
                self.apply_settings();
                sound::cue(Sfx::Hi);
                let note = if on {
                    tr("sound on", "sonido encendido")
                } else {
                    tr("sound off", "sonido apagado")
                };
                self.notify(note, 2.0);
                let feeling = if on {
                    Expression::Happy
                } else {
                    Expression::Sleepy
                };
                self.personality.feel(feeling, 1.0);
            }
            Command::Sleep => {
                self.go_home();
                self.personality.doze_off();
                self.notify(tr("goodnight", "buenas noches"), 2.0);
            }
            Command::Wake => {
                self.personality.feel(Expression::Happy, 1.5);
                self.personality.speak("hi!", 1.2);
            }
            Command::Pet => {
                self.go_home();
                self.personality.on_pet(&mut self.mimo);
            }
            Command::Hello => {
                self.personality.feel(Expression::Happy, 1.5);
                self.personality.speak("hi!", 1.5);
            }
            Command::Love => {
                self.mimo.squash(0.5);
                self.personality.feel(Expression::Happy, 2.5);
                self.personality.speak("hehe", 1.5);
            }
            Command::Dress => {
                self.go_home();
                self.wardrobe = Outfit::random();
                self.mimo.squash(0.4);
                self.personality.feel(Expression::Happy, 1.6);
                self.personality.speak("hehe", 1.2);
            }
            Command::Undress => {
                self.wardrobe = Outfit::NONE;
                self.personality.feel(Expression::Neutral, 1.0);
            }
            Command::Focus(label) => self.start_focus(label.as_deref()),
            Command::Pause => self.pause_focus(),
            Command::Interrupt => self.interrupt_focus(),
            Command::End => self.end_focus(),
            Command::Energy(Some(level)) => self.check_in(level),
            Command::Energy(None) => self.ask_energy(),
            Command::Goal(goal) => {
                self.focus.set_goal(self.now, goal);
                let text = match goal {
                    Some(_) => format!(
                        "{} · {}",
                        tr("goal set", "meta lista"),
                        self.focus_progress()
                    ),
                    None => {
                        tr("no goal today, it just adds up", "sin meta hoy, solo suma").to_string()
                    }
                };
                self.notify(text, 3.0);
                self.personality.feel(Expression::Happy, 1.0);
            }
            Command::Today => self.notify(self.today_summary(), 8.0),
            Command::Week => self.notify(self.week_summary(), 10.0),
            Command::Answer(kept) => {
                if self.focus.asking.is_some() {
                    self.focus.answer(self.now, kept);
                    let text = if kept {
                        tr("counted, all of it", "contado, todo")
                    } else {
                        tr("left out the time away", "quité el tiempo fuera")
                    };
                    self.notify(format!("{text} · {}", self.focus_progress()), 3.0);
                } else {
                    self.personality.feel(Expression::Confused, 1.0);
                }
            }
            Command::Info(tab) => self.open_info(tab.unwrap_or(Tab::Focus)),
            Command::Say(lower) => {
                // As typed: what follows the first word.
                let raw = text.trim().trim_start_matches(':').trim();
                let said = raw
                    .split_once(char::is_whitespace)
                    .map(|(_, rest)| rest.trim())
                    .filter(|rest| {
                        rest.to_lowercase()
                            .split_whitespace()
                            .eq(lower.split_whitespace())
                    })
                    .map_or(lower.clone(), str::to_string);
                self.say(&said);
            }
            Command::City(city) => {
                // As typed (the parser lower-cases everything): what
                // follows the first word.
                let city = city.map(|lower| {
                    let raw = text.trim().trim_start_matches(':').trim();
                    raw.split_once(char::is_whitespace)
                        .map(|(_, rest)| rest.trim())
                        .filter(|rest| rest.to_lowercase() == lower)
                        .map_or(lower.clone(), str::to_string)
                });
                self.settings.city = city.clone().unwrap_or_default();
                self.apply_settings();
                self.weather.set_city(&self.settings.city);
                let text = match city {
                    Some(city) => format!(
                        "{} {city}…",
                        tr("asking the weather in", "preguntando el clima en")
                    ),
                    None => tr("no city · weather off", "sin ciudad · clima apagado").to_string(),
                };
                self.notify(text, 2.5);
                if self.settings.city.is_empty() {
                    self.personality.feel(Expression::Neutral, 1.0);
                } else {
                    self.open_info(Tab::Weather);
                    self.personality.feel(Expression::Curious, 1.2);
                }
            }
            Command::Help => {
                // Help keeps the bar open, to try something right away.
                self.bar.open();
                self.notify(command::help(), 10.0);
            }
            Command::Quit => self.running = false,
        }
    }
}
