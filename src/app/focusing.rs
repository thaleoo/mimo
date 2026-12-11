//! Focus time from the app's side: starting, resting, check-ins, summaries.

use super::*;

impl App {
    /// Back after a long silence while focusing: MIMO asks whether it
    /// still counts.
    pub(super) fn welcome_back(&mut self) {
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

    pub(super) fn start_focus(&mut self, label: Option<&str>) {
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

    pub(super) fn pause_focus(&mut self) {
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

    pub(super) fn toggle_focus(&mut self) {
        if self.focus.is_active() {
            self.pause_focus();
        } else {
            self.start_focus(None);
        }
    }

    /// Something pulled you out: the time stops counting as focus, and
    /// as a rest you chose.
    pub(super) fn interrupt_focus(&mut self) {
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

    pub(super) fn end_focus(&mut self) {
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

    pub(super) fn ask_energy(&mut self) {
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

    pub(super) fn check_in(&mut self, level: u8) {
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
    pub(super) fn focus_progress(&self) -> String {
        let done = focus::short(self.focus.today(&self.now));
        match self.focus.goal {
            Some(goal) => format!("{done} / {}", focus::short(goal).replace(" 00m", "")),
            None => done,
        }
    }

    pub(super) fn today_summary(&self) -> String {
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

    pub(super) fn week_summary(&self) -> String {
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
}
