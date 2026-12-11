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
    // The cartridge goes in, then the game starts.
    for _ in 0..20 {
        app.update(1.0 / 30.0);
    }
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

/// Runs a game standing still until it ends (the runner crashes by itself).
fn run_until_crash(app: &mut App) {
    for _ in 0..(30 * 40) {
        app.update(1.0 / 30.0);
        if app.records.get(Kind::Runner).is_some() {
            return;
        }
    }
    panic!("the runner never crashed");
}

#[test]
fn finishing_then_leaving_counts_one_play() {
    let mut app = app();
    app.play(Kind::Runner, false);
    press(&mut app, KeyCode::Char(' '));
    run_until_crash(&mut app);
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.records.get(Kind::Runner).unwrap().plays, 1);
}

#[test]
fn leaving_a_run_in_progress_counts_it() {
    let mut app = app();
    app.play(Kind::Runner, false);
    press(&mut app, KeyCode::Char(' '));
    for _ in 0..10 {
        app.update(1.0 / 30.0);
    }
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.records.get(Kind::Runner).unwrap().plays, 1);
}

#[test]
fn leaving_before_starting_counts_nothing() {
    let mut app = app();
    app.play(Kind::Runner, false);
    app.update(1.0 / 30.0);
    press(&mut app, KeyCode::Esc);
    assert!(app.records.get(Kind::Runner).is_none());
}
