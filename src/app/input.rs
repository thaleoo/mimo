//! Keys, the mouse and the command bar: what each input does where.

use super::*;

impl App {
    pub(super) fn on_key(&mut self, key: KeyEvent) {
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

    pub(super) fn close_bar(&mut self) {
        self.bar.close();
        sound::cue(Sfx::Back);
    }

    pub(super) fn bar_key(&mut self, key: KeyEvent) {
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
    pub(super) fn on_typed(&mut self, before: &str) {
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

    pub(super) fn dispatch_key(&mut self, code: KeyCode) {
        let size = self.stage_px();
        match &mut self.view {
            View::Home => self.home_key(code),
            View::Menu(menu) => {
                let before = menu.selected;
                let columns = if menu.hall == Hall::Games {
                    // One shelf: up and down have nowhere to go.
                    menu.cards().len()
                } else {
                    MenuLayout::new(self.stage, menu.cards().len()).columns()
                };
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

    pub(super) fn home_key(&mut self, code: KeyCode) {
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

    pub(super) fn on_mouse(&mut self, mouse: Mouse) {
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
            View::Menu(menu) if menu.hall == Hall::Games => {
                self.personality.on_input(&mut self.mimo);
                let layout = KonsolaLayout::new(stage, menu.cards().len());
                let cart = layout.cart_at(mouse.column, mouse.row);
                let busy = menu.is_choosing();
                match (mouse.kind, cart) {
                    (Pointer::Move, Some(cart)) if !busy && menu.selected != cart => {
                        sound::cue(Sfx::Tick);
                        menu.selected = cart;
                    }
                    // A click on the one already up puts it in.
                    (Pointer::Press, Some(cart)) if !busy && menu.selected != cart => {
                        sound::cue(Sfx::Tick);
                        menu.selected = cart;
                    }
                    (Pointer::Press, Some(cart)) => {
                        menu.choose(cart, &mut self.personality);
                        sound::cue(Sfx::Choose);
                    }
                    (Pointer::Press, None) if layout.screen_at(mouse.column, mouse.row) => {
                        let selected = menu.selected;
                        menu.choose(selected, &mut self.personality);
                        sound::cue(Sfx::Choose);
                    }
                    _ => {}
                }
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
}
