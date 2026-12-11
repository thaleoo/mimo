//! Application state: which room you are in, and what each key and click does.

use chrono::{DateTime, Local, Timelike};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

use crate::activities::{Activity, Hall, Kind, World};
use crate::bar::{Bar, BarKey};
use crate::command::{self, Command};
use crate::events::{Input, Mouse, Pointer};
use crate::focus::{self, Focus};
use crate::health::{self, Sampler};
use crate::home::Home;
use crate::info::{self as info_room, Info, InfoKey, Tab};
use crate::lang::{self, tr};
use crate::menu::Menu;
use crate::mimo::personality::{Personality, Wish};
use crate::mimo::{Expression, Mimo};
use crate::net::{self, Check};
use crate::options::{Options, Row};
use crate::settings::Settings;
use crate::sound::{self, Sfx};
use crate::ui;
use crate::ui::info::InfoLayout;
use crate::ui::menu::MenuLayout;
use crate::ui::options::OptionsLayout;
use crate::ui::outfit::{Hat, Helmet, Outfit};
use crate::weather::{self, Service, Sky};

/// An activity in progress, and whether MIMO started it on its own.
pub struct Running {
    pub activity: Activity,
    pub autonomous: bool,
    /// Seconds before MIMO tires of an activity it started itself.
    pub patience: f32,
}

/// Where you are.
pub enum View {
    /// MIMO's own room.
    Home,
    /// Browsing a hall of screensavers or games.
    Menu(Menu),
    Playing(Running),
    /// Sound and other preferences.
    Options(Options),
    /// Things to glance at: the computer, the weather.
    Info(Info),
}

pub struct App {
    pub mimo: Mimo,
    pub personality: Personality,
    pub home: Home,
    pub view: View,
    /// The stage, from the last frame.
    stage: Rect,
    now: DateTime<Local>,
    running: bool,
    pub settings: Settings,
    /// Whether changed settings are written to disk (not in tests).
    persist: bool,
    /// The last music beat MIMO nodded to.
    beat: u32,
    /// The track playing, and seconds since it started.
    track: Option<(&'static str, &'static str)>,
    track_shown: f32,
    /// The command bar, and a short line of feedback above the footer.
    pub bar: Bar,
    notice: Option<(String, f32)>,
    /// What MIMO wears around the house, and when it changes next.
    pub wardrobe: Outfit,
    wardrobe_in: f32,
    /// Effective time today, and seconds since you last touched MIMO.
    pub focus: Focus,
    since_input: f32,
    /// How the computer is doing, and the weather.
    pub health: Sampler,
    pub weather: Service,
    /// The internet check, run only when asked.
    pub net: Check,
    /// The git repository MIMO was opened in.
    pub repo: crate::repo::Watch,
    /// What MIMO was asked to say, and for how long it shows.
    echo: Option<(String, f32)>,
    /// Whether the speech was loud a moment ago (to bob on each syllable).
    was_loud: bool,
    /// Seconds left to type an energy level after `c` (or `:energy`).
    energy_asking: f32,
    /// MIMO's last take on the info tab, to react when it changes.
    take: Option<&'static str>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            mimo: Mimo::default(),
            personality: Personality::default(),
            home: Home::default(),
            view: View::Home,
            stage: Rect::default(),
            now: Local::now(),
            running: true,
            settings: Settings::default(),
            persist: false,
            beat: 0,
            track: None,
            track_shown: 0.0,
            bar: Bar::default(),
            notice: None,
            wardrobe: Outfit::NONE,
            wardrobe_in: 0.0,
            focus: Focus::default(),
            since_input: 0.0,
            health: Sampler::default(),
            weather: Service::new("", false),
            net: Check::default(),
            energy_asking: 0.0,
            repo: crate::repo::Watch::new(std::env::current_dir().unwrap_or_default()),
            echo: None,
            was_loud: false,
            take: None,
        }
    }
}

impl App {
    /// The app as you run it: with your saved settings, saving changes.
    pub fn with_settings(settings: Settings) -> App {
        lang::set(settings.lang);
        App {
            settings: settings.clone(),
            persist: true,
            // Some days it is already dressed up when you arrive.
            wardrobe: if fastrand::f32() < 0.35 {
                Outfit::random()
            } else {
                Outfit::NONE
            },
            wardrobe_in: crate::anim::random(300.0, 900.0),
            focus: Focus::load(Local::now()),
            weather: Service::new(&settings.city, true),
            ..App::default()
        }
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    /// On the way out: an open focus block is paused, so it is saved.
    pub fn shutdown(&mut self) {
        self.focus.end(Local::now());
    }

    /// Records the terminal size the last frame was drawn at.
    pub fn set_screen(&mut self, area: Rect) {
        self.stage = ui::areas(area).stage;
    }

    fn stage_px(&self) -> (f32, f32) {
        (self.stage.width as f32, self.stage.height as f32 * 2.0)
    }

    fn autonomous(&self) -> bool {
        matches!(&self.view, View::Playing(r) if r.autonomous)
    }

    pub fn handle(&mut self, input: Input) {
        if matches!(input, Input::Key(_) | Input::Mouse(_)) {
            self.welcome_back();
        }
        match input {
            Input::Key(key) => self.on_key(key),
            Input::Mouse(mouse) => self.on_mouse(mouse),
            Input::Focus(gained) => self.personality.on_focus(&mut self.mimo, gained),
            // The stage size is taken from each drawn frame.
            Input::Resize => {}
            Input::Release(key) => {
                if let View::Playing(running) = &mut self.view {
                    running.activity.on_release(key.code);
                }
            }
        }
    }

    // --- Rooms -----------------------------------------------------------

    fn leave(&mut self) {
        // Whatever was going on, MIMO is free to blink again.
        self.mimo.hold_blinks(false);
    }

    pub fn go_home(&mut self) {
        self.leave();
        self.view = View::Home;
    }

    pub fn open(&mut self, hall: Hall) {
        self.leave();
        self.view = View::Menu(Menu::new(hall));
    }

    pub fn open_info(&mut self, tab: Tab) {
        self.leave();
        self.take = None;
        self.view = View::Info(Info::new(tab));
    }

    /// Today's date, for things like the moon.
    pub fn today(&self) -> chrono::NaiveDate {
        self.now.date_naive()
    }

    pub fn now(&self) -> DateTime<Local> {
        self.now
    }

    /// What MIMO makes of what a tab of the info room shows.
    pub fn info_take(&self, tab: Tab) -> Option<(&'static str, Expression)> {
        match tab {
            Tab::Focus => {
                let since = self.focus.since().unwrap_or(0);
                let lasted = self
                    .now
                    .time()
                    .num_seconds_from_midnight()
                    .saturating_sub(since);
                Some(info_room::focus_take(self.focus.state(), lasted))
            }
            Tab::Repo => info_room::repo_take(&self.repo.state),
            Tab::Today => Some(info_room::today_take(
                self.focus.today(&self.now),
                self.focus.goal,
                self.focus.is_active(),
            )),
            Tab::Health => Some(info_room::health_take(&self.health.health)),
            Tab::Network => match &self.net.state {
                net::State::Idle => None,
                net::State::Running(_) => {
                    Some((tr("measuring…", "midiendo…"), Expression::Curious))
                }
                net::State::Done(report) => Some(info_room::network_take(report)),
            },
            Tab::Weather => self.weather.weather().map(info_room::weather_take),
            Tab::Breathe => None,
        }
    }

    pub fn open_options(&mut self) {
        self.leave();
        self.view = View::Options(Options::default());
    }

    /// Sends the settings to the sound, and saves them.
    fn apply_settings(&mut self) {
        sound::configure(self.settings.mix());
        if self.persist {
            self.settings.save();
        }
    }

    /// Applies a setting changed in the settings room, with a taste of it.
    fn settings_changed(&mut self, row: Row) {
        lang::set(self.settings.lang);
        self.apply_settings();
        // A taste of what was just changed (the music speaks for itself).
        match row {
            Row::Music | Row::MusicVolume => {}
            Row::Clicks => sound::cue(Sfx::Choose),
            Row::Effects => sound::cue(Sfx::Point),
            _ => sound::cue(Sfx::Hi),
        }
        let feeling = if self.settings.sound {
            Expression::Happy
        } else {
            Expression::Sleepy
        };
        self.personality.feel(feeling, 0.8);
    }

    pub fn play(&mut self, kind: Kind, autonomous: bool) {
        self.leave();
        // Bouncing gets old after a while; fish and fireflies are fine to
        // fall asleep to.
        let patience = match kind {
            Kind::Dvd if autonomous => crate::anim::random(40.0, 70.0),
            _ => f32::INFINITY,
        };
        self.view = View::Playing(Running {
            activity: Activity::new(kind),
            autonomous,
            patience,
        });
        let feeling = match kind {
            Kind::Dvd => Expression::Happy,
            Kind::Pong | Kind::Simon | Kind::Runner | Kind::Breakout => Expression::Excited,
            Kind::Mole | Kind::Shells => Expression::Mischievous,
            Kind::Catch => Expression::Happy,
            Kind::Fireflies
            | Kind::Aquarium
            | Kind::Night
            | Kind::Snow
            | Kind::Voyage
            | Kind::Snake => Expression::Curious,
            Kind::Rain => Expression::Sleepy,
        };
        self.personality.feel(feeling, 1.2);
    }

    /// Esc: one step back towards home.
    fn back(&mut self) {
        if !matches!(self.view, View::Home) {
            sound::cue(Sfx::Back);
        }
        match &self.view {
            View::Playing(r) if !r.autonomous => {
                // Back in the hall, with the card you just left selected.
                let kind = r.activity.kind();
                self.open(kind.hall());
                if let View::Menu(menu) = &mut self.view {
                    menu.select(kind);
                }
            }
            View::Home => {}
            _ => self.go_home(),
        }
    }

    /// Switches to the previous or next screensaver.
    fn cycle(&mut self, kind: Kind, step: isize) {
        let kinds = Hall::Screensavers.kinds();
        let Some(i) = kinds.iter().position(|&k| k == kind) else {
            return;
        };
        let next = (i as isize + step).rem_euclid(kinds.len() as isize) as usize;
        self.play(kinds[next], false);
    }

    // --- Input -----------------------------------------------------------

    fn on_key(&mut self, key: KeyEvent) {
        let ctrl_c =
            key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c');
        if ctrl_c {
            self.running = false;
            return;
        }
        // While the bar is open, every key is typing.
        if self.bar.open {
            self.personality.on_input(&mut self.mimo);
            self.bar_key(key);
            return;
        }
        if key.code == KeyCode::Char('q') {
            self.running = false;
            return;
        }

        // The user always comes first: any key gets MIMO's attention, and
        // whatever it was doing on its own stops right away.
        self.personality.on_input(&mut self.mimo);
        let interrupted = self.autonomous();
        if interrupted {
            self.go_home();
        }

        // Right after `c`, a number is your energy.
        if self.energy_asking > 0.0 {
            if let KeyCode::Char(c @ '1'..='5') = key.code {
                self.check_in(c as u8 - b'0');
                return;
            }
            self.energy_asking = 0.0;
        }

        match key.code {
            KeyCode::Char('1') => self.go_home(),
            KeyCode::Char('2') => self.open(Hall::Screensavers),
            KeyCode::Char('3') => self.open(Hall::Games),
            KeyCode::Char('4') => self.open_options(),
            KeyCode::Char('5') => self.open_info(Tab::Focus),
            KeyCode::Char(':') => self.open_bar(),
            KeyCode::Char('f')
                if matches!(self.view, View::Home | View::Menu(_) | View::Info(_)) =>
            {
                self.toggle_focus()
            }
            KeyCode::Esc => self.back(),
            // A key that only woke MIMO up does nothing else.
            _ if interrupted => {}
            code => self.dispatch_key(code),
        }
    }

    // --- Focus -------------------------------------------------------------

    /// Back after a long silence while focusing: MIMO asks whether it
    /// still counts.
    fn welcome_back(&mut self) {
        let away = self.since_input;
        self.since_input = 0.0;
        self.focus.came_back(self.now, away);
        if self.focus.asking.is_some() {
            self.notify(
                format!(
                    "{} {} · {}",
                    tr("you were away", "estuviste fuera"),
                    focus::short(away as u32),
                    tr("still focusing? :yes / :no", "¿seguías enfocado? :sí / :no"),
                ),
                20.0,
            );
            self.personality.feel(Expression::Curious, 2.0);
        }
    }

    fn start_focus(&mut self, label: Option<&str>) {
        let resumed = self.focus.today(&self.now) > 0;
        self.focus.start(self.now, label);
        sound::cue(Sfx::Go);
        self.mimo.squash(0.3);
        // Ready: MIMO perks up, and stays with you.
        self.personality.feel(
            if resumed {
                Expression::Happy
            } else {
                Expression::Excited
            },
            1.2,
        );
        let label = self
            .focus
            .active
            .as_ref()
            .map(|(_, l)| l.clone())
            .unwrap_or_default();
        let text = if label.is_empty() {
            tr(
                "focus on · :pause when you want",
                "enfoque · :pausa cuando quieras",
            )
            .to_string()
        } else {
            format!("{} · {label}", tr("focus on", "enfoque"))
        };
        self.notify(text, 2.5);
    }

    fn pause_focus(&mut self) {
        match self.focus.rest(self.now) {
            Some(seconds) => {
                sound::cue(Sfx::Back);
                self.personality.feel(Expression::Happy, 1.0);
                self.notify(
                    format!(
                        "{} · {} {}",
                        tr("a rest", "descanso"),
                        focus::short(seconds),
                        tr("this block", "este bloque"),
                    ),
                    2.5,
                );
            }
            None => self.notify(
                tr(
                    "not focusing · :focus to start",
                    "no estás en enfoque · :enfoque para empezar",
                ),
                2.5,
            ),
        }
    }

    fn toggle_focus(&mut self) {
        if self.focus.is_active() {
            self.pause_focus();
        } else {
            self.start_focus(None);
        }
    }

    /// Something pulled you out: the time stops counting as focus, and
    /// as a rest you chose.
    fn interrupt_focus(&mut self) {
        if self.focus.state() == focus::State::Idle {
            self.notify(
                tr(
                    "not focusing · :focus to start",
                    "no estás en enfoque · :enfoque para empezar",
                ),
                2.5,
            );
            return;
        }
        self.focus.interrupt(self.now);
        sound::cue(Sfx::Back);
        self.personality.feel(Expression::Curious, 1.2);
        self.notify(
            tr(
                "interrupted · space or f to come back",
                "interrupción · espacio o f para volver",
            ),
            3.0,
        );
    }

    fn end_focus(&mut self) {
        if self.focus.state() == focus::State::Idle {
            return;
        }
        self.focus.end(self.now);
        sound::cue(Sfx::Choose);
        self.personality.feel(Expression::Happy, 1.5);
        self.notify(
            format!(
                "{} · {} {}",
                tr("session over", "sesión terminada"),
                tr("today", "hoy"),
                self.focus_progress()
            ),
            4.0,
        );
    }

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

    fn ask_energy(&mut self) {
        self.energy_asking = 5.0;
        self.personality.feel(Expression::Curious, 1.0);
        self.notify(
            tr(
                "your energy? 1 (low) to 5 (high)",
                "¿tu energía? 1 (baja) a 5 (alta)",
            ),
            5.0,
        );
    }

    fn check_in(&mut self, level: u8) {
        self.energy_asking = 0.0;
        self.focus.check_in(self.now, level);
        sound::cue(Sfx::Tick);
        let (text, feeling) = match level {
            1 | 2 => (
                tr(
                    "noted · low energy, a rest?",
                    "anotado · energía baja, ¿un descanso?",
                ),
                Expression::Sleepy,
            ),
            3 => (
                tr("noted · steady", "anotado · constante"),
                Expression::Neutral,
            ),
            _ => (
                tr("noted · full steam!", "anotado · ¡con toda!"),
                Expression::Excited,
            ),
        };
        self.personality.feel(feeling, 1.5);
        self.notify(format!("{text} ({level}/5)"), 3.0);
    }

    /// `2h 05m / 4h`, or just the time when there is no goal.
    fn focus_progress(&self) -> String {
        let done = focus::short(self.focus.today(&self.now));
        match self.focus.goal {
            Some(goal) => format!("{done} / {}", focus::short(goal).replace(" 00m", "")),
            None => done,
        }
    }

    fn today_summary(&self) -> String {
        let mut text = format!("{} {}", tr("today", "hoy"), self.focus_progress());
        for (label, seconds) in self.focus.by_label(&self.now).into_iter().take(4) {
            let label = if label.is_empty() {
                tr("(no label)", "(sin etiqueta)").to_string()
            } else {
                label
            };
            text.push_str(&format!(" · {label} {}", focus::short(seconds)));
        }
        text
    }

    fn week_summary(&self) -> String {
        const BARS: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
        let week = self.focus.week(&self.now);
        let most = week.iter().map(|(_, s)| *s).max().unwrap_or(0).max(1);
        let days_en = ["mo", "tu", "we", "th", "fr", "sa", "su"];
        let days_es = ["lu", "ma", "mi", "ju", "vi", "sá", "do"];
        let total: u32 = week.iter().map(|(_, s)| s).sum();
        let mut parts = Vec::new();
        for (day, seconds) in week {
            use chrono::Datelike;
            let i = day.weekday().num_days_from_monday() as usize;
            let name = tr(days_en[i], days_es[i]);
            let bar = if seconds == 0 {
                "·"
            } else {
                BARS[((seconds * 7) / most) as usize]
            };
            parts.push(format!("{name} {bar} {}", focus::short(seconds)));
        }
        format!(
            "{} · {} {}",
            parts.join("  "),
            tr("total", "total"),
            focus::short(total)
        )
    }

    // --- Command bar -----------------------------------------------------

    pub fn open_bar(&mut self) {
        self.bar.open();
        // A pending question stays up while you answer it.
        if self.focus.asking.is_none() {
            self.notice = None;
        }
        sound::cue(Sfx::Tick);
        // Something is about to be said: MIMO leans in.
        self.personality.feel(Expression::Curious, 1.2);
    }

    fn close_bar(&mut self) {
        self.bar.close();
        sound::cue(Sfx::Back);
    }

    fn bar_key(&mut self, key: KeyEvent) {
        let before = self.bar.text.clone();
        match self.bar.on_key(key) {
            BarKey::Typed => self.on_typed(&before),
            BarKey::Run(text) => {
                self.bar.close();
                self.run(&text);
            }
            BarKey::Close => self.close_bar(),
            BarKey::Nothing => {}
        }
    }

    /// MIMO follows what you type: curious while it could be something,
    /// puzzled when it can't, and a little bounce for each letter.
    fn on_typed(&mut self, before: &str) {
        let text = self.bar.text.to_lowercase();
        if text.len() > before.len() {
            self.mimo.squash(0.06);
        }
        let named = |t: &str| t.split_whitespace().any(|w| w == "mimo");
        let feeling = if named(&text) && !named(&before.to_lowercase()) {
            self.personality.speak("hi!", 1.2);
            Expression::Happy
        } else if text.trim().is_empty() {
            Expression::Curious
        } else if let Some(found) = command::parse(&text) {
            match found {
                Command::Play(_) | Command::Random(_) => Expression::Excited,
                Command::Sleep => Expression::Sleepy,
                Command::Quit => Expression::Surprised,
                _ => Expression::Happy,
            }
        } else if command::promising(&text) {
            Expression::Curious
        } else {
            Expression::Confused
        };
        self.personality.feel(feeling, 1.0);
    }

    fn notify(&mut self, text: impl Into<String>, seconds: f32) {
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

    fn dispatch_key(&mut self, code: KeyCode) {
        let size = self.stage_px();
        match &mut self.view {
            View::Home => self.home_key(code),
            View::Menu(menu) => {
                let before = menu.selected;
                let columns = MenuLayout::new(self.stage, menu.cards().len()).columns();
                let chosen = menu.on_key(code, columns, &mut self.personality);
                if menu.selected != before {
                    sound::cue(Sfx::Tick);
                }
                if let Some(kind) = chosen {
                    sound::cue(Sfx::Choose);
                    self.play(kind, false);
                }
            }
            View::Info(info) if info.tab == Tab::Focus && code == KeyCode::Char('a') => {
                self.interrupt_focus()
            }
            View::Info(info) if info.tab == Tab::Focus && code == KeyCode::Char('e') => {
                self.end_focus()
            }
            View::Info(info) if info.tab == Tab::Focus && code == KeyCode::Char('c') => {
                self.ask_energy()
            }
            View::Info(info) => match info.on_key(code) {
                InfoKey::TabChanged => {
                    sound::cue(Sfx::Tick);
                    self.take = None;
                }
                InfoKey::Act => match info.tab {
                    Tab::Breathe => {
                        info.breathing.toggle();
                        sound::cue(Sfx::Choose);
                    }
                    Tab::Network if !self.net.running() => {
                        self.net.start();
                        sound::cue(Sfx::Choose);
                        self.personality.feel(Expression::Curious, 1.0);
                    }
                    Tab::Today | Tab::Focus => self.toggle_focus(),
                    Tab::Weather => self.weather.refresh(),
                    Tab::Repo => {
                        self.repo.refresh();
                        sound::cue(Sfx::Tick);
                    }
                    _ => {}
                },
                InfoKey::Nothing => {}
            },
            View::Options(_) if code == KeyCode::Char('n') && self.settings.music => {
                sound::next_track();
                self.personality.feel(Expression::Curious, 1.0);
            }
            View::Options(options) => {
                let before = options.selected;
                let row = options.row();
                if options.on_key(code, &mut self.settings) {
                    self.settings_changed(row);
                } else if options.selected != before {
                    sound::cue(Sfx::Tick);
                }
            }
            View::Playing(running) => {
                let world = World {
                    mimo: &mut self.mimo,
                    personality: &mut self.personality,
                    size,
                };
                if running.activity.on_key(code, world) {
                    return;
                }
                let kind = running.activity.kind();
                match code {
                    KeyCode::Char(' ') => self.back(),
                    KeyCode::Left if kind.hall() == Hall::Screensavers => self.cycle(kind, -1),
                    KeyCode::Right if kind.hall() == Hall::Screensavers => self.cycle(kind, 1),
                    _ => {}
                }
            }
        }
    }

    fn home_key(&mut self, code: KeyCode) {
        let (mimo, personality) = (&mut self.mimo, &mut self.personality);
        match code {
            KeyCode::Char(' ') => personality.on_pet(mimo),
            KeyCode::Left | KeyCode::Char('h') => personality.look_now(mimo, -0.9, 0.0, 1.6),
            KeyCode::Right | KeyCode::Char('l') => personality.look_now(mimo, 0.9, 0.0, 1.6),
            KeyCode::Up | KeyCode::Char('k') => personality.look_now(mimo, 0.0, -0.9, 1.6),
            KeyCode::Down | KeyCode::Char('j') => personality.look_now(mimo, 0.0, 0.9, 1.6),
            KeyCode::Char('e') => {
                let next = mimo.expression().next();
                personality.feel(next, 3.5);
            }
            _ => {}
        }
    }

    fn on_mouse(&mut self, mouse: Mouse) {
        let stage = self.stage;
        let inside = mouse.column >= stage.x
            && mouse.column < stage.right()
            && mouse.row >= stage.y
            && mouse.row < stage.bottom();
        if !inside {
            return;
        }
        // Stage pixels: the middle of the cell, horizontally and vertically.
        let at = (
            (mouse.column - stage.x) as f32 + 0.5,
            (mouse.row - stage.y) as f32 * 2.0 + 1.0,
        );

        // Like any screensaver, MIMO's own activities stop when you move the mouse.
        if self.autonomous() {
            self.personality.on_input(&mut self.mimo);
            self.go_home();
            return;
        }

        let size = self.stage_px();
        match &mut self.view {
            View::Home => {
                self.home
                    .on_mouse(mouse.kind, at, size, &mut self.mimo, &mut self.personality);
            }
            View::Menu(menu) => {
                self.personality.on_input(&mut self.mimo);
                let layout = MenuLayout::new(stage, menu.cards().len());
                let card = layout.card_at(mouse.column, mouse.row);
                match (mouse.kind, card) {
                    (Pointer::Move, Some(card)) if !menu.is_choosing() => {
                        if menu.selected != card {
                            sound::cue(Sfx::Tick);
                        }
                        menu.selected = card;
                    }
                    (Pointer::Press, Some(card)) => {
                        if let Some(kind) = menu.choose(card, &mut self.personality) {
                            sound::cue(Sfx::Choose);
                            self.play(kind, false);
                        }
                    }
                    _ => {}
                }
            }
            View::Info(info) => {
                self.personality.on_input(&mut self.mimo);
                let tab = InfoLayout::new(stage).tab_at(mouse.column, mouse.row);
                if let (Some(tab), Pointer::Press) = (tab, mouse.kind)
                    && tab != info.tab
                {
                    *info = Info::new(tab);
                    self.take = None;
                    sound::cue(Sfx::Tick);
                }
            }
            View::Options(options) => {
                self.personality.on_input(&mut self.mimo);
                let layout = OptionsLayout::new(stage);
                let Some(i) = layout.row_at(mouse.column, mouse.row) else {
                    return;
                };
                if options.selected != i {
                    sound::cue(Sfx::Tick);
                }
                options.selected = i;
                if mouse.kind != Pointer::Press {
                    return;
                }
                let row = options.row();
                let changed = match layout.slider_at(i, mouse.column) {
                    Some(fraction) if row.is_slider() => {
                        Options::set_slider(row, &mut self.settings, fraction)
                    }
                    _ => options.adjust(&mut self.settings, 0),
                };
                if changed {
                    self.settings_changed(row);
                }
            }
            View::Playing(running) => {
                self.personality.on_input(&mut self.mimo);
                let world = World {
                    mimo: &mut self.mimo,
                    personality: &mut self.personality,
                    size,
                };
                running.activity.on_mouse(mouse.kind, at, world);
            }
        }
    }

    // --- Time ------------------------------------------------------------

    pub fn update(&mut self, dt: f32) {
        self.now = Local::now();
        let hour = self.now.hour();
        self.personality.set_night(!(6..23).contains(&hour));
        self.personality.update(dt, &mut self.mimo);

        // MIMO only starts something on its own when you are not busy:
        // at home or idling in a hall.
        let free = match &self.view {
            View::Home => true,
            View::Menu(menu) => !menu.is_choosing(),
            View::Options(_) => true,
            // Left open as a little dashboard: MIMO doesn't wander off.
            View::Info(_) => false,
            View::Playing(_) => false,
        };
        if let Some(wish) = self.personality.take_wish()
            && free
        {
            let Wish::Screensaver = wish;
            let night = !(6..23).contains(&self.now.hour());
            self.play(Kind::pick_screensaver(night), true);
        }

        // A new track: show its name a moment, and MIMO perks up.
        let track = sound::now_playing();
        self.track_shown += dt;
        if track != self.track {
            if track.is_some() && matches!(self.view, View::Home) {
                self.personality.feel(Expression::Happy, 1.5);
            }
            self.track = track;
            self.track_shown = 0.0;
        }

        // With music on, MIMO nods along at home.
        let beat = sound::beat();
        if beat != self.beat {
            self.beat = beat;
            let listening = self.settings.sound && self.settings.music;
            if listening && matches!(self.view, View::Home) && !self.personality.is_asleep() {
                self.mimo
                    .squash(if beat.is_multiple_of(2) { 0.14 } else { 0.07 });
            }
        }

        if self.bar.update(dt) {
            self.close_bar();
        }
        // Focusing: MIMO stays with you (no naps, no wandering off), and
        // speaks up for the goal or after a long stretch.
        self.since_input += dt;
        self.energy_asking = (self.energy_asking - dt).max(0.0);
        // Talking: the words show a while, and the eyes bob on each
        // syllable.
        if let Some((_, left)) = &mut self.echo {
            *left -= dt;
            if *left <= 0.0 {
                self.echo = None;
            }
        }
        let loud = sound::speaking() > 0.12;
        if loud && !self.was_loud {
            self.mimo.squash(0.12);
        }
        self.was_loud = loud;
        if self.focus.is_active() {
            self.personality.engaged();
        }
        match self.focus.tick(self.now) {
            Some(focus::Event::GoalReached) => {
                sound::cue(Sfx::Win);
                self.mimo.squash(0.7);
                self.personality.feel(Expression::Excited, 2.5);
                self.personality.speak("done!", 2.0);
                self.notify(
                    format!(
                        "{} {}",
                        tr("goal reached!", "¡meta cumplida!"),
                        self.focus_progress()
                    ),
                    8.0,
                );
            }
            Some(focus::Event::BreakTime) => {
                self.mimo.squash(-0.4);
                self.personality.feel(Expression::Sleepy, 1.5);
                self.notify(
                    tr(
                        "a long stretch · a break? :pause, or :play something",
                        "un buen rato seguido · ¿un descanso? :pausa, o :jugar algo",
                    ),
                    15.0,
                );
            }
            None => {}
        }

        // The computer and the weather, kept up to date in the background.
        self.weather.update(dt);
        let repo_open = matches!(&self.view, View::Info(i) if i.tab == Tab::Repo);
        self.repo.update(dt, repo_open);
        if self.net.update().is_some() {
            sound::cue(Sfx::Point);
        }
        match self.health.update(dt) {
            Some(health::Change::PluggedIn) => {
                self.personality.feel(Expression::Happy, 1.5);
                self.personality.speak("hehe", 1.0);
                self.notify(tr("charging · thanks", "cargando · gracias"), 2.5);
            }
            Some(health::Change::Unplugged) => self.personality.feel(Expression::Curious, 1.0),
            Some(health::Change::BatteryLow) => {
                self.personality.feel(Expression::Sleepy, 2.0);
                self.notify(
                    tr("battery's low · charger?", "batería baja · ¿cargador?"),
                    6.0,
                );
            }
            Some(health::Change::Busy) => self.personality.feel(Expression::Surprised, 1.2),
            None => {}
        }

        // Now and then MIMO changes clothes, while you aren't looking.
        self.wardrobe_in -= dt;
        if self.wardrobe_in <= 0.0 && !matches!(self.view, View::Home) {
            self.wardrobe = if fastrand::f32() < 0.5 {
                Outfit::random()
            } else {
                Outfit::NONE
            };
            self.wardrobe_in = crate::anim::random(300.0, 900.0);
        }
        if let Some((_, left)) = &mut self.notice {
            *left -= dt;
            if *left <= 0.0 {
                self.notice = None;
            }
        }
        // A game waits while you type.
        let typing_in_game = self.bar.open
            && matches!(&self.view, View::Playing(r) if r.activity.kind().hall() == Hall::Games);

        let size = self.stage_px();
        match &mut self.view {
            View::Playing(_) if typing_in_game => {}
            View::Home => self.home.update(dt),
            View::Menu(menu) => {
                let picked = menu.update(dt, &mut self.personality);
                // MIMO looks at the card that is selected.
                let layout = MenuLayout::new(self.stage, menu.cards().len());
                let (x, y) = layout.gaze_to(menu.selected);
                self.mimo.look(x, y);
                if let Some(kind) = picked {
                    self.play(kind, false);
                }
            }
            View::Options(options) => {
                let (x, y) = OptionsLayout::new(self.stage).gaze_to(options.selected);
                self.mimo.look(x, y);
            }
            View::Info(info) if info.tab == Tab::Breathe => {
                // Breathing along with you, looking straight out.
                self.mimo.look(0.0, 0.0);
                if info.breathing.t.is_some() {
                    self.personality.engaged();
                }
                if info.breathing.update(dt) {
                    sound::cue(Sfx::Win);
                    self.personality.feel(Expression::Happy, 2.5);
                }
            }
            View::Info(info) => {
                // MIMO reads along, and reacts when its take changes.
                let (x, y) = InfoLayout::new(self.stage).gaze();
                self.mimo.look(x, y);
                let tab = info.tab;
                let take = self.info_take(tab);
                if let Some((text, feeling)) = take
                    && self.take != Some(text)
                {
                    self.take = Some(text);
                    self.personality.feel(feeling, 1.6);
                }
            }
            View::Playing(running) => {
                let world = World {
                    mimo: &mut self.mimo,
                    personality: &mut self.personality,
                    size,
                };
                running.activity.update(dt, world);
                running.patience -= dt;
                if running.patience <= 0.0 {
                    self.go_home();
                }
            }
        }
        // While you type, MIMO watches the cursor at the bottom.
        let watching = self.bar.open
            && !matches!(&self.view, View::Playing(r) if r.activity.kind().hall() == Hall::Screensavers);
        if watching && self.stage.width > 0 {
            let column = 4.0 + self.bar.text.chars().count() as f32;
            let half = self.stage.width as f32 / 2.0;
            self.mimo
                .look(((column - half) / half).clamp(-1.0, 1.0), 0.95);
        }
        self.mimo.update(dt);
    }

    /// What MIMO wears right now: dressed for the trip, or its own clothes.
    pub fn outfit(&self) -> Outfit {
        let at_home = match &self.view {
            View::Playing(running) => {
                return match running.activity.kind() {
                    Kind::Voyage => Outfit::helmet(Helmet::Astronaut),
                    Kind::Aquarium => Outfit::helmet(Helmet::Diver),
                    Kind::Snow | Kind::Night => Outfit::winter(),
                    Kind::Rain => Outfit::NONE.with_hat(Hat::Sou),
                    Kind::Fireflies => self.wardrobe,
                    _ => Outfit::NONE,
                };
            }
            View::Home => true,
            // Nothing on while breathing: just the eyes, swelling and easing.
            View::Info(info) if info.tab == Tab::Breathe => return Outfit::NONE,
            View::Info(info) if info.tab == Tab::Weather => {
                // Dressed for the weather it is reading about.
                if let Some(w) = self.weather.weather() {
                    let t = w.now.temperature;
                    match weather::sky(w.now.code) {
                        Sky::Rain | Sky::Storm => return Outfit::NONE.with_hat(Hat::Sou),
                        Sky::Snow => return Outfit::winter(),
                        _ if t <= 10.0 => return Outfit::winter(),
                        Sky::Clear if t >= 26.0 => return Outfit::NONE.with_hat(Hat::Cap),
                        _ => {}
                    }
                }
                false
            }
            View::Menu(_) | View::Options(_) | View::Info(_) => false,
        };
        if at_home && self.personality.is_asleep() {
            return self.wardrobe.with_hat(Hat::Nightcap);
        }
        let music = self.settings.sound && self.settings.music && sound::now_playing().is_some();
        if music && self.wardrobe.hat.is_none() {
            return self.wardrobe.with_hat(Hat::Headphones);
        }
        self.wardrobe
    }

    // --- Text ------------------------------------------------------------

    /// The local time, for the header.
    pub fn clock(&self) -> String {
        self.now.format("%H:%M").to_string()
    }

    /// The text on the right of the header.
    pub fn status(&self) -> String {
        let mood = self.personality.mood(&self.mimo);
        let music = self.settings.sound && self.settings.music && sound::available();
        let track = sound::now_playing().filter(|_| music);
        let mark = match self.focus.state() {
            focus::State::Focus => Some("▸"),
            focus::State::Rest => Some("‖"),
            focus::State::Away => Some("↯"),
            focus::State::Idle if self.focus.today(&self.now) > 0 || self.focus.goal.is_some() => {
                Some("·")
            }
            focus::State::Idle => None,
        };
        let mood = match mark {
            Some(mark) => format!("{mark} {} · {mood}", self.focus_progress()),
            None => mood.to_string(),
        };
        let mood = match track {
            // The track's name shows a while after it starts, then just ♪.
            Some((name, nombre)) if self.track_shown < 8.0 => {
                format!("♪ {} · {mood}", tr(name, nombre))
            }
            _ if music => format!("♪ {mood}"),
            _ => mood.to_string(),
        };
        match &self.view {
            View::Home => mood.to_string(),
            View::Menu(menu) => format!("{mood} · {}", menu.hall.label()),
            View::Playing(running) => format!("{mood} · {}", running.activity.status()),
            View::Options(_) => format!("{mood} · {}", tr("settings", "ajustes")),
            View::Info(info) => format!("{mood} · {}", info.tab.label()),
        }
    }

    /// Keyboard hints for the footer, most important first.
    pub fn hints(&self) -> Vec<(&'static str, &'static str)> {
        match &self.view {
            View::Home => vec![
                (tr("space", "espacio"), tr("pet", "acariciar")),
                ("2", tr("screensavers", "salvapantallas")),
                ("3", tr("games", "juegos")),
                ("4", tr("settings", "ajustes")),
                ("5", "info"),
                (":", tr("commands", "comandos")),
                (
                    "f",
                    if self.focus.is_active() {
                        tr("pause", "pausa")
                    } else {
                        tr("focus", "enfoque")
                    },
                ),
                ("e", tr("faces", "caras")),
                ("q", tr("quit", "salir")),
                ("←→↑↓", tr("look", "mirar")),
            ],
            View::Menu(_) => vec![
                ("←↑↓→", tr("choose", "elegir")),
                ("enter", tr("go", "ir")),
                ("m", tr("mimo picks", "mimo elige")),
                ("esc", tr("back", "volver")),
                ("q", tr("quit", "salir")),
            ],
            View::Info(info) => {
                let mut hints = vec![("←→", tr("tabs", "pestañas"))];
                if info.tab == Tab::Focus {
                    let act = match self.focus.state() {
                        focus::State::Focus => tr("rest", "descanso"),
                        _ => tr("focus", "enfoque"),
                    };
                    return vec![
                        ("←→", tr("tabs", "pestañas")),
                        (tr("space", "espacio"), act),
                        ("a", tr("away", "interrupción")),
                        ("e", tr("end", "terminar")),
                        ("c", tr("energy", "energía")),
                        ("esc", tr("back", "volver")),
                    ];
                }
                let act = match info.tab {
                    Tab::Focus => None,
                    Tab::Repo => Some(tr("refresh", "actualizar")),
                    Tab::Today => Some(tr("focus", "enfoque")),
                    Tab::Health => None,
                    Tab::Network => Some(tr("test", "medir")),
                    Tab::Weather => Some(tr("refresh", "actualizar")),
                    Tab::Breathe => Some(tr("breathe", "respirar")),
                };
                if let Some(act) = act {
                    hints.push((tr("space", "espacio"), act));
                }
                hints.extend([("esc", tr("back", "volver")), ("q", tr("quit", "salir"))]);
                hints
            }
            View::Options(_) => {
                let mut hints = vec![
                    ("↑↓", tr("choose", "elegir")),
                    ("←→", tr("change", "cambiar")),
                ];
                if self.settings.music {
                    hints.push(("n", tr("next song", "siguiente canción")));
                }
                hints.extend([("esc", tr("back", "volver")), ("q", tr("quit", "salir"))]);
                hints
            }
            View::Playing(running) => {
                let mut hints = running.activity.hints();
                hints.extend([("esc", tr("back", "volver")), ("q", tr("quit", "salir"))]);
                hints
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyEvent;

    fn press(app: &mut App, code: KeyCode) {
        app.handle(Input::Key(KeyEvent::from(code)));
    }

    fn app() -> App {
        let mut app = App::default();
        app.set_screen(Rect::new(0, 0, 80, 24));
        app
    }

    fn playing(app: &App) -> Option<(Kind, bool)> {
        match &app.view {
            View::Playing(r) => Some((r.activity.kind(), r.autonomous)),
            _ => None,
        }
    }

    fn hall(app: &App) -> Option<Hall> {
        match &app.view {
            View::Menu(m) => Some(m.hall),
            _ => None,
        }
    }

    fn type_line(app: &mut App, text: &str) {
        for c in text.chars() {
            press(app, KeyCode::Char(c));
        }
    }

    #[test]
    fn the_bar_opens_with_colon_and_runs_commands() {
        let mut app = app();
        press(&mut app, KeyCode::Char(':'));
        assert!(app.bar.open);
        // q is just a letter while typing.
        type_line(&mut app, "aquarium");
        assert!(app.is_running());
        press(&mut app, KeyCode::Enter);
        assert!(!app.bar.open);
        assert_eq!(playing(&app), Some((Kind::Aquarium, false)));

        press(&mut app, KeyCode::Char(':'));
        type_line(&mut app, "gam");
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::Enter);
        assert_eq!(hall(&app), Some(Hall::Games));

        press(&mut app, KeyCode::Char(':'));
        type_line(&mut app, "volume 3");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.settings.volume, 3);
        assert_eq!(app.notice(), Some("volume 3"));

        press(&mut app, KeyCode::Char(':'));
        type_line(&mut app, "music");
        press(&mut app, KeyCode::Enter);
        assert!(app.settings.music);

        press(&mut app, KeyCode::Char(':'));
        type_line(&mut app, "quit");
        press(&mut app, KeyCode::Enter);
        assert!(!app.is_running());
    }

    #[test]
    fn mimo_is_puzzled_by_nonsense_and_help_keeps_the_bar_open() {
        let mut app = app();
        press(&mut app, KeyCode::Char(':'));
        type_line(&mut app, "xqz");
        app.update(0.05);
        assert_eq!(app.mimo.expression(), Expression::Confused);
        press(&mut app, KeyCode::Enter);
        assert!(app.notice().is_some_and(|n| n.contains("try help")));
        assert!(matches!(app.view, View::Home));

        press(&mut app, KeyCode::Char(':'));
        type_line(&mut app, "help");
        press(&mut app, KeyCode::Enter);
        assert!(app.bar.open);
        assert!(app.notice().is_some_and(|n| n.contains("volume")));
    }

    #[test]
    fn an_empty_bar_closes_by_itself_and_esc_closes_it() {
        let mut app = app();
        press(&mut app, KeyCode::Char(':'));
        for _ in 0..((crate::bar::IDLE_CLOSE + 0.5) / 0.1) as usize {
            app.update(0.1);
        }
        assert!(!app.bar.open);

        press(&mut app, KeyCode::Char(':'));
        type_line(&mut app, "pon");
        for _ in 0..100 {
            app.update(0.1);
        }
        assert!(app.bar.open, "text keeps it open");
        press(&mut app, KeyCode::Esc);
        assert!(!app.bar.open);
        assert!(matches!(app.view, View::Home), "esc only closed the bar");
    }

    #[test]
    fn a_game_waits_while_you_type() {
        let mut app = app();
        app.play(Kind::Runner, false);
        press(&mut app, KeyCode::Char(':'));
        let before = match &app.view {
            View::Playing(r) => r.activity.status(),
            _ => unreachable!(),
        };
        for _ in 0..50 {
            app.update(0.1);
        }
        let after = match &app.view {
            View::Playing(r) => r.activity.status(),
            _ => unreachable!(),
        };
        assert_eq!(before, after);
    }

    #[test]
    fn f_starts_and_pauses_focus_and_the_header_shows_it() {
        let mut app = app();
        press(&mut app, KeyCode::Char('f'));
        assert!(app.focus.is_active());
        assert!(app.status().starts_with("▸ "), "{}", app.status());
        press(&mut app, KeyCode::Char('f'));
        assert!(!app.focus.is_active());
    }

    #[test]
    fn while_focusing_mimo_stays_awake_and_does_not_wander_off() {
        let mut app = app();
        press(&mut app, KeyCode::Char(':'));
        type_line(&mut app, "focus code");
        press(&mut app, KeyCode::Enter);
        for _ in 0..(20 * 60 * 2) {
            app.update(0.5);
        }
        assert!(!app.personality.is_asleep());
        assert!(matches!(app.view, View::Home), "no screensaver on its own");
    }

    #[test]
    fn coming_back_after_hours_mimo_asks_and_no_takes_the_time_out() {
        let mut app = app();
        // Three in the afternoon: the block started at noon.
        app.now = Local::now()
            .with_hour(15)
            .and_then(|t| t.with_minute(0))
            .unwrap();
        press(&mut app, KeyCode::Char('f'));
        app.focus.active.as_mut().unwrap().0 = 12 * 3600;
        app.since_input = 2.5 * 3600.0;
        press(&mut app, KeyCode::Char(':'));
        assert!(app.focus.asking.is_some());
        assert!(app.notice().is_some_and(|n| n.contains(":no")));
        type_line(&mut app, "no");
        press(&mut app, KeyCode::Enter);
        assert!(app.focus.asking.is_none());
        let counted = app.focus.today(&app.now);
        assert!((1700..=1900).contains(&counted), "{counted}");
    }

    #[test]
    fn sleep_sends_mimo_to_sleep_soon() {
        let mut app = app();
        press(&mut app, KeyCode::Char(':'));
        type_line(&mut app, "sleep");
        press(&mut app, KeyCode::Enter);
        for _ in 0..60 {
            app.update(0.1);
        }
        assert!(app.personality.is_asleep());
    }

    #[test]
    fn number_keys_open_the_halls_and_enter_starts_a_game() {
        let mut app = app();
        press(&mut app, KeyCode::Char('3'));
        assert_eq!(hall(&app), Some(Hall::Games));
        press(&mut app, KeyCode::Enter);
        assert_eq!(playing(&app), Some((Hall::Games.kinds()[0], false)));
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Esc);
        assert_eq!(hall(&app), Some(Hall::Games), "esc goes back to the hall");
        let View::Menu(menu) = &app.view else {
            unreachable!()
        };
        assert_eq!(menu.selected, 0, "with the game you left selected");
        press(&mut app, KeyCode::Esc);
        assert!(matches!(app.view, View::Home));
        press(&mut app, KeyCode::Char('2'));
        assert_eq!(hall(&app), Some(Hall::Screensavers));
        press(&mut app, KeyCode::Char('1'));
        assert!(matches!(app.view, View::Home));
    }

    #[test]
    fn arrows_flip_through_screensavers() {
        let mut app = app();
        app.play(Kind::Fireflies, false);
        press(&mut app, KeyCode::Right);
        assert_eq!(playing(&app), Some((Kind::Aquarium, false)));
        press(&mut app, KeyCode::Left);
        press(&mut app, KeyCode::Left);
        assert_eq!(playing(&app), Some((Kind::Dvd, false)));
    }

    #[test]
    fn any_key_interrupts_an_autonomous_activity() {
        let mut app = app();
        app.play(Kind::Dvd, true);
        press(&mut app, KeyCode::Char('x'));
        assert!(matches!(app.view, View::Home));
    }

    #[test]
    fn moving_the_mouse_interrupts_an_autonomous_activity() {
        let mut app = app();
        app.play(Kind::Aquarium, true);
        app.handle(Input::Mouse(Mouse {
            kind: Pointer::Move,
            column: 10,
            row: 10,
        }));
        assert!(matches!(app.view, View::Home));
    }

    #[test]
    fn a_hall_key_during_an_autonomous_activity_still_works() {
        let mut app = app();
        app.play(Kind::Dvd, true);
        press(&mut app, KeyCode::Char('3'));
        assert_eq!(hall(&app), Some(Hall::Games));
    }

    #[test]
    fn clicking_a_card_starts_it() {
        let mut app = app();
        press(&mut app, KeyCode::Char('2'));
        let layout = MenuLayout::new(app.stage, Hall::Screensavers.kinds().len() + 1);
        let card = layout.cards[1];
        app.handle(Input::Mouse(Mouse {
            kind: Pointer::Press,
            column: card.x + 2,
            row: card.y + 1,
        }));
        assert_eq!(playing(&app), Some((Hall::Screensavers.kinds()[1], false)));
    }

    #[test]
    fn left_alone_mimo_finds_a_screensaver_and_drops_it_for_you() {
        let mut started = false;
        for seed in 0..10 {
            fastrand::seed(seed);
            let mut app = app();
            for _ in 0..(70 * 30) {
                app.update(1.0 / 30.0);
                if let Some((kind, true)) = playing(&app) {
                    assert_eq!(kind.hall(), Hall::Screensavers);
                    started = true;
                    press(&mut app, KeyCode::Char('x'));
                    assert!(matches!(app.view, View::Home), "yields at once");
                    break;
                }
            }
        }
        assert!(started, "MIMO never entertained itself");
    }

    #[test]
    fn mimo_never_takes_over_a_game_you_are_playing() {
        fastrand::seed(3);
        let mut app = app();
        app.play(Kind::Pong, false);
        for _ in 0..(120 * 30) {
            app.update(1.0 / 30.0);
        }
        assert_eq!(playing(&app), Some((Kind::Pong, false)));
    }

    #[test]
    fn leaving_a_game_lets_mimo_blink_again() {
        let mut app = app();
        app.play(Kind::Simon, false);
        app.update(0.1);
        // As if the game were in the middle of holding them.
        app.mimo.hold_blinks(true);
        press(&mut app, KeyCode::Char('1'));
        app.mimo.blink();
        app.update(0.08);
        assert!(app.mimo.closure(crate::mimo::LEFT) > 0.5);
    }

    #[test]
    fn q_quits_from_anywhere() {
        let mut app = app();
        press(&mut app, KeyCode::Char('3'));
        press(&mut app, KeyCode::Char('q'));
        assert!(!app.is_running());
    }
}
