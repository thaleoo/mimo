//! The info room: tabs with useful things to glance at (how the computer
//! is doing, the weather), with MIMO's own take on each.

pub mod health;
pub mod net;
pub mod repo;
pub mod weather;

use ratatui::crossterm::event::KeyCode;

use crate::lang::tr;
use crate::mimo::Expression;
use health::Health;
use weather::{Sky, Weather};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    /// Being focused: the session going on now, notomate-style.
    #[default]
    Focus,
    /// Your day: focus time, blocks, the week.
    Today,
    /// The git repository MIMO was opened in.
    Repo,
    Health,
    Network,
    Weather,
    /// A one-minute breathing break.
    Breathe,
}

impl Tab {
    pub const ALL: [Tab; 7] = [
        Tab::Focus,
        Tab::Today,
        Tab::Repo,
        Tab::Health,
        Tab::Network,
        Tab::Weather,
        Tab::Breathe,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Focus => tr("focus", "enfoque"),
            Tab::Today => tr("today", "hoy"),
            Tab::Repo => "repo",
            Tab::Health => tr("computer", "equipo"),
            Tab::Network => tr("network", "red"),
            Tab::Weather => tr("weather", "clima"),
            Tab::Breathe => tr("breathe", "respira"),
        }
    }
}

/// Breathing in, holding, breathing out: seconds of each.
pub const IN: f32 = 4.0;
pub const HOLD: f32 = 4.0;
pub const OUT: f32 = 6.0;
pub const CYCLES: u32 = 4;
const CYCLE: f32 = IN + HOLD + OUT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breath {
    In,
    Hold,
    Out,
}

/// A breathing break in progress (or just finished).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Breathing {
    /// Seconds since it started; `None` when not breathing.
    pub t: Option<f32>,
    /// Set when a full break was done, with the tip to show.
    pub finished: Option<usize>,
}

impl Breathing {
    pub fn total() -> f32 {
        CYCLE * CYCLES as f32
    }

    /// The phase, how far into it (0..1) and whole seconds left in it.
    pub fn phase(t: f32) -> (Breath, f32, u32) {
        let c = t % CYCLE;
        let (phase, start, length) = if c < IN {
            (Breath::In, 0.0, IN)
        } else if c < IN + HOLD {
            (Breath::Hold, IN, HOLD)
        } else {
            (Breath::Out, IN + HOLD, OUT)
        };
        let into = (c - start) / length;
        (phase, into, (length - (c - start)).ceil() as u32)
    }

    /// How big MIMO's eyes are: they swell breathing in, shrink breathing out.
    pub fn scale(t: f32) -> f32 {
        let ease = |x: f32| 0.5 - 0.5 * (x * std::f32::consts::PI).cos();
        match Breathing::phase(t) {
            (Breath::In, into, _) => 0.45 + 0.55 * ease(into),
            (Breath::Hold, _, _) => 1.0,
            (Breath::Out, into, _) => 1.0 - 0.55 * ease(into),
        }
    }

    /// Advances; returns true the moment a whole break is done.
    pub fn update(&mut self, dt: f32) -> bool {
        let Some(t) = &mut self.t else {
            return false;
        };
        *t += dt;
        if *t >= Breathing::total() {
            self.t = None;
            self.finished = Some(fastrand::usize(..TIPS));
            return true;
        }
        false
    }

    pub fn toggle(&mut self) {
        self.t = match self.t {
            Some(_) => None,
            None => Some(0.0),
        };
        self.finished = None;
    }
}

const TIPS: usize = 6;

/// Something small for the body, after breathing.
pub fn tip(i: usize) -> &'static str {
    match i % TIPS {
        0 => tr(
            "roll your shoulders a few times",
            "gira los hombros unas veces",
        ),
        1 => tr(
            "look at something far away for 20 s",
            "mira algo lejano durante 20 s",
        ),
        2 => tr("a glass of water?", "¿un vaso de agua?"),
        3 => tr(
            "stand up and stretch your back",
            "ponte de pie y estira la espalda",
        ),
        4 => tr(
            "open and close your hands slowly",
            "abre y cierra las manos despacio",
        ),
        _ => tr(
            "relax your jaw and your brow",
            "relaja la mandíbula y el ceño",
        ),
    }
}

/// What a key in the info room did.
#[derive(Debug, PartialEq, Eq)]
pub enum InfoKey {
    TabChanged,
    /// Space or enter: the tab's action (breathe, test the network).
    Act,
    Nothing,
}

#[derive(Default)]
pub struct Info {
    pub tab: Tab,
    pub breathing: Breathing,
}

impl Info {
    pub fn new(tab: Tab) -> Info {
        Info {
            tab,
            ..Info::default()
        }
    }

    pub fn on_key(&mut self, key: KeyCode) -> InfoKey {
        let i = Tab::ALL.iter().position(|&t| t == self.tab).unwrap_or(0);
        let n = Tab::ALL.len();
        let next = match key {
            KeyCode::Left | KeyCode::Char('h') | KeyCode::BackTab => (i + n - 1) % n,
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => (i + 1) % n,
            KeyCode::Char(' ') | KeyCode::Enter => return InfoKey::Act,
            _ => return InfoKey::Nothing,
        };
        self.tab = Tab::ALL[next];
        // Leaving the tab ends the breathing.
        self.breathing = Breathing::default();
        InfoKey::TabChanged
    }
}

/// What MIMO makes of the session: keeping you company in each state.
pub fn focus_take(state: crate::focus::State, lasted: u32) -> (&'static str, Expression) {
    use crate::focus::State;
    match state {
        State::Idle => (
            tr("shall we? · space", "¿empezamos? · espacio"),
            Expression::Neutral,
        ),
        State::Focus if lasted >= crate::focus::BREAK_AFTER => (
            tr("a long stretch · a rest?", "un buen rato · ¿descanso?"),
            Expression::Sleepy,
        ),
        State::Focus => (tr("right here with you", "aquí contigo"), Expression::Happy),
        State::Rest => (
            tr("rest · i'll mind the time", "descansa · yo cuido el tiempo"),
            Expression::Happy,
        ),
        State::Away => (tr("i'll wait for you", "te espero"), Expression::Curious),
    }
}

/// What MIMO makes of the repository.
pub fn repo_take(state: &crate::info::repo::State) -> Option<(&'static str, Expression)> {
    use crate::info::repo::State;
    let repo = match state {
        State::Unknown => return None,
        State::None => {
            return Some((
                tr(
                    "no repo here · open mimo in a project",
                    "aquí no hay repo · abre mimo en un proyecto",
                ),
                Expression::Confused,
            ));
        }
        State::Ready(repo) => repo,
    };
    let behind = repo.upstream.as_ref().map_or(0, |u| u.2);
    let ahead = repo.upstream.as_ref().map_or(0, |u| u.1);
    Some(if repo.changes.conflicts > 0 {
        (
            tr("conflicts! careful", "¡conflictos! con cuidado"),
            Expression::Surprised,
        )
    } else if repo.changes.total() >= 15 {
        (
            tr(
                "lots of changes · a commit?",
                "muchos cambios · ¿un commit?",
            ),
            Expression::Surprised,
        )
    } else if behind > 0 {
        (
            tr("there's news upstream", "hay cambios por traer"),
            Expression::Curious,
        )
    } else if ahead > 0 && repo.changes.total() == 0 {
        (
            tr("all committed · a push?", "todo en commits · ¿un push?"),
            Expression::Curious,
        )
    } else if repo.changes.total() == 0 && repo.today() > 0 {
        (
            tr("clean, and commits today", "limpio, y con commits hoy"),
            Expression::Excited,
        )
    } else if repo.changes.total() == 0 {
        (tr("all clean", "todo limpio"), Expression::Happy)
    } else {
        (
            tr("work in progress", "manos a la obra"),
            Expression::Neutral,
        )
    })
}

/// What MIMO makes of your day so far.
pub fn today_take(done: u32, goal: Option<u32>, active: bool) -> (&'static str, Expression) {
    match goal {
        Some(goal) if done >= goal => (
            tr("goal done today!", "¡meta cumplida hoy!"),
            Expression::Excited,
        ),
        Some(goal) if done * 2 >= goal => {
            (tr("past halfway", "más de la mitad"), Expression::Happy)
        }
        _ if active => (tr("we're on it", "en eso estamos"), Expression::Curious),
        _ if done < 60 => (
            tr("a fresh day · f to focus", "día nuevo · f para enfocarte"),
            Expression::Neutral,
        ),
        _ => (tr("good going", "vas bien"), Expression::Happy),
    }
}

/// What MIMO makes of the network test.
pub fn network_take(report: &crate::info::net::Report) -> (&'static str, Expression) {
    match report.best() {
        None => (
            tr("is the internet there?", "¿hay internet?"),
            Expression::Confused,
        ),
        Some(ms) if ms < 30.0 => (tr("lightning fast", "rapidísimo"), Expression::Excited),
        Some(ms) if ms < 90.0 => (tr("all good", "todo bien"), Expression::Happy),
        Some(ms) if ms < 200.0 => (tr("a bit slow", "algo lento"), Expression::Neutral),
        Some(_) => (tr("sloooow", "leeento"), Expression::Sleepy),
    }
}

/// What MIMO makes of the computer's state: the most pressing thing first.
pub fn health_take(h: &Health) -> (&'static str, Expression) {
    if let Some(b) = h.battery
        && !b.charging
        && b.percent <= 15
    {
        return (
            tr("battery's low · charger?", "batería baja · ¿cargador?"),
            Expression::Sleepy,
        );
    }
    if h.temperature.is_some_and(|t| t >= 85.0) {
        return (
            tr("it's getting hot in here", "esto se está calentando"),
            Expression::Surprised,
        );
    }
    if h.cpu.is_some_and(|c| c >= 0.9) {
        return (
            tr("the cpu is flat out, phew", "la cpu va a tope, uf"),
            Expression::Surprised,
        );
    }
    if h.memory
        .is_some_and(|(used, total)| total > 0 && used as f32 / total as f32 >= 0.9)
    {
        return (
            tr("memory's nearly full", "la memoria está casi llena"),
            Expression::Confused,
        );
    }
    if h.battery.is_some_and(|b| b.charging) {
        return (
            tr("all chill, and charging", "todo chill, y cargando"),
            Expression::Happy,
        );
    }
    (
        tr("all chill around here", "todo chill por aquí"),
        Expression::Happy,
    )
}

/// What MIMO makes of the weather.
pub fn weather_take(w: &Weather) -> (&'static str, Expression) {
    let t = w.now.temperature;
    match weather::sky(w.now.code) {
        Sky::Storm => (tr("whoa, a storm", "uy, tormenta"), Expression::Surprised),
        Sky::Rain => (tr("take an umbrella", "lleva paraguas"), Expression::Sleepy),
        Sky::Snow => (tr("snow! wrap up", "¡nieve! abrígate"), Expression::Excited),
        _ if t >= 29.0 => (
            tr("it's hot out there", "hace calor afuera"),
            Expression::Sleepy,
        ),
        _ if t <= 8.0 => (
            tr("chilly · wrap up", "hace frío · abrígate"),
            Expression::Surprised,
        ),
        Sky::Clear => (tr("a lovely day", "lindo día"), Expression::Happy),
        Sky::Fog => (
            tr("can't see a thing", "no se ve nada"),
            Expression::Confused,
        ),
        Sky::Cloudy => (
            tr("a bit grey, but fine", "algo gris, pero bien"),
            Expression::Neutral,
        ),
    }
}

/// A one-character picture of the sky.
pub fn icon(sky: Sky) -> &'static str {
    match sky {
        Sky::Clear => "☼",
        Sky::Cloudy => "☁",
        Sky::Fog => "≋",
        Sky::Rain => "☂",
        Sky::Snow => "❄",
        Sky::Storm => "ϟ",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::info::health::Battery;

    #[test]
    fn tabs_wrap_around_and_space_acts() {
        let mut info = Info::default();
        assert_eq!(info.on_key(KeyCode::Left), InfoKey::TabChanged);
        assert_eq!(info.tab, Tab::Breathe);
        assert_eq!(info.on_key(KeyCode::Right), InfoKey::TabChanged);
        assert_eq!(info.tab, Tab::Focus);
        assert_eq!(info.on_key(KeyCode::Char(' ')), InfoKey::Act);
        assert_eq!(info.on_key(KeyCode::Up), InfoKey::Nothing);
    }

    #[test]
    fn breathing_goes_in_hold_out_and_ends_with_a_tip() {
        assert_eq!(Breathing::phase(0.5).0, Breath::In);
        assert_eq!(Breathing::phase(IN + 1.0).0, Breath::Hold);
        let (phase, _, left) = Breathing::phase(IN + HOLD + 0.5);
        assert_eq!((phase, left), (Breath::Out, 6));
        assert!((Breathing::scale(0.0) - 0.45).abs() < 1e-3);
        assert!((Breathing::scale(IN + 1.0) - 1.0).abs() < 1e-3);
        let mut b = Breathing::default();
        assert!(!b.update(1.0), "not started");
        b.toggle();
        let mut done = false;
        for _ in 0..((Breathing::total() + 1.0) * 10.0) as usize {
            done |= b.update(0.1);
        }
        assert!(done && b.t.is_none() && b.finished.is_some());
        assert!(!tip(b.finished.unwrap()).is_empty());
    }

    #[test]
    fn mimo_names_the_most_pressing_thing() {
        let mut h = Health::default();
        assert_eq!(health_take(&h).1, Expression::Happy);
        h.cpu = Some(0.95);
        assert_eq!(health_take(&h).1, Expression::Surprised);
        h.battery = Some(Battery {
            percent: 9,
            charging: false,
        });
        assert_eq!(
            health_take(&h).1,
            Expression::Sleepy,
            "the battery comes first"
        );
    }
}
