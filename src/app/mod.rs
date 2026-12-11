//! Application state: which room you are in, and what each key and click does.

use chrono::{DateTime, Local, Timelike};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

use crate::activities::{Activity, Hall, Kind, World};
use crate::bar::{Bar, BarKey};
use crate::command::{self, Command};
use crate::demo::Demo;
use crate::events::{Input, Mouse, Pointer};
use crate::focus::{self, Focus};
use crate::home::Home;
use crate::info::health::{self, Sampler};
use crate::info::net::{self, Check};
use crate::info::weather::{self, Service, Sky};
use crate::info::{self as info_room, Info, InfoKey, Tab};
use crate::lang::{self, tr};
use crate::menu::Menu;
use crate::mimo::personality::{Personality, Wish};
use crate::mimo::{Expression, Mimo};
use crate::options::{Options, Row};
use crate::records::Records;
use crate::settings::Settings;
use crate::sound::{self, Sfx};
use crate::ui;
use crate::ui::info::InfoLayout;
use crate::ui::konsola::KonsolaLayout;
use crate::ui::menu::MenuLayout;
use crate::ui::options::OptionsLayout;
use crate::ui::outfit::{Hat, Helmet, Outfit};

mod commands;
mod focusing;
mod input;
mod looks;
#[cfg(test)]
mod tests;
mod update;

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
    /// The games' history, on disk.
    pub records: Records,
    /// The focused game playing itself on the konsola's screen.
    pub demo: Option<Demo>,
    since_input: f32,
    /// How the computer is doing, and the weather.
    pub health: Sampler,
    pub weather: Service,
    /// The internet check, run only when asked.
    pub net: Check,
    /// The git repository MIMO was opened in.
    pub repo: crate::info::repo::Watch,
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
            records: Records::load(),
            demo: None,
            since_input: 0.0,
            health: Sampler::default(),
            weather: Service::new("", false),
            net: Check::default(),
            energy_asking: 0.0,
            repo: crate::info::repo::Watch::new(std::env::current_dir().unwrap_or_default()),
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

    /// On the way out: an open focus block is paused, so it is saved, and
    /// a game in play counts.
    pub fn shutdown(&mut self) {
        self.settle_game();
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
        self.settle_game();
        self.demo = None;
        // Whatever was going on, MIMO is free to blink again.
        self.mimo.hold_blinks(false);
    }

    /// When a game is left: its finished round, or else the one in play,
    /// counts in the history. Only once: taking it clears it.
    fn settle_game(&mut self) {
        let View::Playing(running) = &mut self.view else {
            return;
        };
        if running.autonomous || running.activity.kind().hall() != Hall::Games {
            return;
        }
        let kind = running.activity.kind();
        let score = running
            .activity
            .take_result()
            .or_else(|| running.activity.open_score());
        if let Some(score) = score {
            self.record(kind, score);
        }
    }

    /// Counts a play; a new best gets celebrated.
    pub fn record(&mut self, kind: Kind, score: u32) {
        let today = self.today();
        let best = self.records.add(kind, score, today);
        self.records.save();
        if best && score > 0 {
            self.personality.feel(Expression::Excited, 2.0);
            self.notify(
                format!("{} {score}", tr("new record!", "¡récord nuevo!")),
                3.0,
            );
        }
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
}
