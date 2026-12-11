//! One frame of life: MIMO, the activity, the room, the timers.

use super::*;

impl App {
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
            View::Menu(menu) if menu.hall == Hall::Games => {
                let picked = menu.update(dt, &mut self.personality);
                let layout = KonsolaLayout::new(self.stage, menu.cards().len());
                let (x, y) = layout.gaze_to(menu.selected);
                self.mimo.look(x, y);
                // The focused game plays itself on the screen ("?" has none).
                let focused = menu.cards().get(menu.selected).copied().flatten();
                match focused {
                    Some(kind) if self.demo.as_ref().map(Demo::kind) != Some(kind) => {
                        self.demo = Some(Demo::new(kind));
                    }
                    None => self.demo = None,
                    _ => {}
                }
                if let (Some(demo), Some(size)) = (&mut self.demo, layout.screen_pixels()) {
                    demo.update(dt, size);
                }
                if let Some(kind) = picked {
                    self.play(kind, false);
                }
            }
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
                let finished = if running.autonomous {
                    None
                } else {
                    let kind = running.activity.kind();
                    running.activity.take_result().map(|score| (kind, score))
                };
                running.patience -= dt;
                let bored = running.patience <= 0.0;
                if let Some((kind, score)) = finished {
                    self.record(kind, score);
                }
                if bored {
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
}
