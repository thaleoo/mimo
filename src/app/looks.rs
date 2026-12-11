//! What the screen shows around MIMO: header, hints and outfit.

use super::*;

impl App {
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
            View::Menu(menu) if menu.hall == Hall::Games => vec![
                ("←→", tr("choose", "elegir")),
                ("enter", tr("play", "jugar")),
                ("m", tr("mimo picks", "mimo elige")),
                ("esc", tr("back", "volver")),
                ("q", tr("quit", "salir")),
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
