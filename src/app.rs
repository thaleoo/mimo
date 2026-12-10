//! Application state: which room you are in, and what each key and click does.

use chrono::{DateTime, Local, Timelike};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

use crate::activities::{Activity, Hall, Kind, World};
use crate::events::{Input, Mouse, Pointer};
use crate::home::Home;
use crate::menu::Menu;
use crate::mimo::personality::{Personality, Wish};
use crate::mimo::{Expression, Mimo};
use crate::options::{Options, Row};
use crate::settings::Settings;
use crate::sound::{self, Sfx};
use crate::ui;
use crate::ui::menu::MenuLayout;
use crate::ui::options::OptionsLayout;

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
    track: Option<&'static str>,
    track_shown: f32,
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
        }
    }
}

impl App {
    /// The app as you run it: with your saved settings, saving changes.
    pub fn with_settings(settings: Settings) -> App {
        App {
            settings,
            persist: true,
            ..App::default()
        }
    }

    pub fn is_running(&self) -> bool {
        self.running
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
        match input {
            Input::Key(key) => self.on_key(key),
            Input::Mouse(mouse) => self.on_mouse(mouse),
            Input::Focus(gained) => self.personality.on_focus(&mut self.mimo, gained),
            // The stage size is taken from each drawn frame.
            Input::Resize => {}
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

    pub fn open_options(&mut self) {
        self.leave();
        self.view = View::Options(Options::default());
    }

    /// Applies changed settings: to the sound right away, and to the file.
    fn settings_changed(&mut self, row: Row) {
        sound::configure(self.settings.mix());
        if self.persist {
            self.settings.save();
        }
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
            Kind::Stare | Kind::Shells => Expression::Mischievous,
            Kind::Catch => Expression::Happy,
            Kind::Fireflies | Kind::Aquarium | Kind::Night | Kind::Snow | Kind::Voyage => {
                Expression::Curious
            }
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
        if ctrl_c || key.code == KeyCode::Char('q') {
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

        match key.code {
            KeyCode::Char('1') => self.go_home(),
            KeyCode::Char('2') => self.open(Hall::Screensavers),
            KeyCode::Char('3') => self.open(Hall::Games),
            KeyCode::Char('4') => self.open_options(),
            KeyCode::Esc => self.back(),
            // A key that only woke MIMO up does nothing else.
            _ if interrupted => {}
            code => self.dispatch_key(code),
        }
    }

    fn dispatch_key(&mut self, code: KeyCode) {
        let size = self.stage_px();
        match &mut self.view {
            View::Home => self.home_key(code),
            View::Menu(menu) => {
                let before = menu.selected;
                let chosen = menu.on_key(code, &mut self.personality);
                if menu.selected != before {
                    sound::cue(Sfx::Tick);
                }
                if let Some(kind) = chosen {
                    sound::cue(Sfx::Choose);
                    self.play(kind, false);
                }
            }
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

        let size = self.stage_px();
        match &mut self.view {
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
        self.mimo.update(dt);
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
        let mood = match track {
            // The track's name shows a while after it starts, then just ♪.
            Some(name) if self.track_shown < 8.0 => format!("♪ {name} · {mood}"),
            _ if music => format!("♪ {mood}"),
            _ => mood.to_string(),
        };
        match &self.view {
            View::Home => mood.to_string(),
            View::Menu(menu) => format!("{mood} · {}", menu.hall.label()),
            View::Playing(running) => format!("{mood} · {}", running.activity.status()),
            View::Options(_) => format!("{mood} · settings"),
        }
    }

    /// Keyboard hints for the footer, most important first.
    pub fn hints(&self) -> Vec<(&'static str, &'static str)> {
        match &self.view {
            View::Home => vec![
                ("space", "pet"),
                ("2", "screensavers"),
                ("3", "games"),
                ("4", "settings"),
                ("e", "faces"),
                ("q", "quit"),
                ("←→↑↓", "look"),
            ],
            View::Menu(_) => vec![
                ("←→", "choose"),
                ("enter", "go"),
                ("m", "mimo picks"),
                ("esc", "back"),
                ("q", "quit"),
            ],
            View::Options(_) => {
                let mut hints = vec![("↑↓", "choose"), ("←→", "change")];
                if self.settings.music {
                    hints.push(("n", "next song"));
                }
                hints.extend([("esc", "back"), ("q", "quit")]);
                hints
            }
            View::Playing(running) => {
                let mut hints = running.activity.hints().to_vec();
                hints.extend([("esc", "back"), ("q", "quit")]);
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
    fn leaving_a_staring_contest_lets_mimo_blink_again() {
        let mut app = app();
        app.play(Kind::Stare, false);
        press(&mut app, KeyCode::Char(' '));
        for _ in 0..(5 * 30) {
            app.update(1.0 / 30.0);
        }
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
