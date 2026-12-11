//! The info room: tabs with useful things to glance at (how the computer
//! is doing, the weather), with MIMO's own take on each.

use ratatui::crossterm::event::KeyCode;

use crate::health::Health;
use crate::lang::tr;
use crate::mimo::Expression;
use crate::weather::{self, Sky, Weather};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Health,
    Weather,
}

impl Tab {
    pub const ALL: [Tab; 2] = [Tab::Health, Tab::Weather];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Health => tr("computer", "equipo"),
            Tab::Weather => tr("weather", "clima"),
        }
    }
}

#[derive(Default)]
pub struct Info {
    pub tab: Tab,
}

impl Info {
    pub fn new(tab: Tab) -> Info {
        Info { tab }
    }

    /// ←→ or tab switch tabs. Returns whether the tab changed.
    pub fn on_key(&mut self, key: KeyCode) -> bool {
        let i = Tab::ALL.iter().position(|&t| t == self.tab).unwrap_or(0);
        let n = Tab::ALL.len();
        let next = match key {
            KeyCode::Left | KeyCode::Char('h') | KeyCode::BackTab => (i + n - 1) % n,
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => (i + 1) % n,
            _ => return false,
        };
        self.tab = Tab::ALL[next];
        true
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
            tr("all calm, and charging", "todo tranquilo, y cargando"),
            Expression::Happy,
        );
    }
    (
        tr("all calm around here", "todo tranquilo por aquí"),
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
    use crate::health::Battery;

    #[test]
    fn tabs_wrap_around() {
        let mut info = Info::default();
        assert!(info.on_key(KeyCode::Right));
        assert_eq!(info.tab, Tab::Weather);
        assert!(info.on_key(KeyCode::Right));
        assert_eq!(info.tab, Tab::Health);
        assert!(!info.on_key(KeyCode::Up));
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
