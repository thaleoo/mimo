//! MIMO's mind: when to blink, where to look, how to react, and how it
//! drifts from attentive to asleep when nobody is around.

use std::collections::VecDeque;

use super::{Expression, LEFT, Mimo, RIGHT};
use crate::anim::{chance, random, sign};
use crate::sound::{self, Sfx};

/// How MIMO feels about being left alone, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Awake,
    Bored,
    Drowsy,
    Asleep,
}

impl State {
    pub fn label(self) -> &'static str {
        match self {
            State::Awake => crate::lang::tr("awake", "despierto"),
            State::Bored => crate::lang::tr("bored", "aburrido"),
            State::Drowsy => crate::lang::tr("drowsy", "adormilado"),
            State::Asleep => crate::lang::tr("asleep", "dormido"),
        }
    }

    /// Base expression while nothing else is going on.
    fn expression(self) -> Expression {
        match self {
            State::Awake | State::Bored => Expression::Neutral,
            State::Drowsy | State::Asleep => Expression::Sleepy,
        }
    }

    /// Seconds MIMO stays in this state, while idle, before the next one.
    /// At night it gets sleepy sooner.
    fn duration(self, night: bool) -> f32 {
        let seconds = match self {
            State::Awake => random(15.0, 25.0),
            State::Bored => random(25.0, 40.0),
            State::Drowsy => random(18.0, 28.0),
            State::Asleep => f32::INFINITY,
        };
        if night { seconds * 0.55 } else { seconds }
    }

    fn next(self) -> State {
        match self {
            State::Awake => State::Bored,
            State::Bored => State::Drowsy,
            State::Drowsy | State::Asleep => State::Asleep,
        }
    }
}

/// Something MIMO would like to do on its own when it gets bored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// Put on a screensaver and watch it (which one is up to the app).
    Screensaver,
}

/// One beat of a reaction: hold an expression for a while.
#[derive(Clone, Copy, Debug)]
struct Beat {
    expression: Expression,
    seconds: f32,
    blink: bool,
}

const fn beat(expression: Expression, seconds: f32) -> Beat {
    Beat {
        expression,
        seconds,
        blink: false,
    }
}

const fn beat_blink(expression: Expression, seconds: f32) -> Beat {
    Beat {
        expression,
        seconds,
        blink: true,
    }
}

/// A point to look at and how long to stay there.
#[derive(Clone, Copy, Debug)]
struct Glance {
    x: f32,
    y: f32,
    hold: f32,
}

const fn glance(x: f32, y: f32, hold: f32) -> Glance {
    Glance { x, y, hold }
}

pub struct Personality {
    state: State,
    /// Seconds in the current state without user input.
    in_state: f32,
    state_limit: f32,
    /// Seconds since the user last did anything.
    idle: f32,
    /// Seconds left on the beat being shown, if a reaction is playing.
    beat_left: Option<f32>,
    upcoming: VecDeque<Beat>,
    glances: VecDeque<Glance>,
    glance_left: f32,
    blink_in: f32,
    /// Next bored fidget or drowsy nod.
    fidget_in: f32,
    /// Seconds left of a drowsy nod (eyes drooping shut).
    nodding: f32,
    /// Times of recent pets, to notice when MIMO is being poked a lot.
    pets: VecDeque<f32>,
    /// Seconds into boredom when MIMO looks for something to do.
    restless_at: f32,
    /// Whether it already found something during this idle stretch.
    wished: bool,
    wish: Option<Wish>,
    /// A little word to show next to MIMO, and for how long.
    words: Option<(&'static str, f32)>,
    /// Times of recent pokes in the eye.
    pokes: VecDeque<f32>,
    /// When the terminal lost focus, if it has.
    away_since: Option<f32>,
    /// Last time a sleeping MIMO stirred, so it does not twitch nonstop.
    stirred_at: f32,
    night: bool,
    clock: f32,
}

impl Default for Personality {
    fn default() -> Self {
        Self {
            state: State::Awake,
            in_state: 0.0,
            state_limit: State::Awake.duration(false),
            idle: 0.0,
            beat_left: None,
            upcoming: VecDeque::new(),
            glances: VecDeque::new(),
            glance_left: 0.5,
            blink_in: random(1.0, 3.0),
            fidget_in: random(6.0, 12.0),
            nodding: 0.0,
            pets: VecDeque::new(),
            restless_at: 0.0,
            wished: false,
            wish: None,
            words: None,
            pokes: VecDeque::new(),
            away_since: None,
            stirred_at: f32::NEG_INFINITY,
            night: false,
            clock: 0.0,
        }
    }
}

impl Personality {
    #[cfg(test)]
    pub fn state(&self) -> State {
        self.state
    }

    /// Seconds since the user last interacted.
    #[cfg(test)]
    pub fn idle(&self) -> f32 {
        self.idle
    }

    pub fn is_asleep(&self) -> bool {
        self.state == State::Asleep
    }

    /// The word MIMO is saying right now, if any.
    pub fn words(&self) -> Option<&'static str> {
        self.words.map(|(w, _)| w)
    }

    /// Nights make MIMO sleepy sooner.
    pub fn set_night(&mut self, night: bool) {
        self.night = night;
    }

    /// Says something on request (from the command bar).
    pub fn speak(&mut self, words: &'static str, seconds: f32) {
        self.say(words, seconds);
    }

    /// Told to sleep: a yawn, and it nods off within a few seconds.
    pub fn doze_off(&mut self) {
        sound::cue(Sfx::Yawn);
        self.enter(State::Drowsy);
        self.state_limit = 3.0;
    }

    /// Says something: the words float by MIMO and it makes the sound.
    fn say(&mut self, words: &'static str, seconds: f32) {
        self.words = Some((words, seconds));
        if let Some(sfx) = Sfx::for_words(words) {
            sound::cue(sfx);
        }
    }

    fn reacting(&self) -> bool {
        self.beat_left.is_some() || !self.upcoming.is_empty()
    }

    /// A short word for the status line.
    pub fn mood(&self, mimo: &Mimo) -> &'static str {
        match self.state {
            State::Asleep => crate::lang::tr("asleep", "dormido"),
            _ if self.reacting() => mimo.expression().label(),
            state => state.label(),
        }
    }

    pub fn update(&mut self, dt: f32, mimo: &mut Mimo) {
        self.clock += dt;
        self.idle += dt;
        self.in_state += dt;

        if self.in_state >= self.state_limit {
            let next = self.state.next();
            if next == State::Drowsy {
                sound::cue(Sfx::Yawn);
            }
            self.enter(next);
        }
        // A soft snore now and then while it sleeps.
        if self.state == State::Asleep && (self.in_state % 5.5) < dt && self.in_state > 2.0 {
            sound::cue(Sfx::Snore);
        }

        self.update_reaction(dt, mimo);
        self.update_blinks(dt, mimo);
        self.update_gaze(dt, mimo);
        self.update_fidgets(dt, mimo);
        self.update_wishes();
        if let Some((_, left)) = &mut self.words {
            *left -= dt;
            if *left <= 0.0 {
                self.words = None;
            }
        }

        mimo.set_asleep(self.state == State::Asleep || self.nodding > 0.0);
    }

    /// The user did something. Whatever MIMO was doing, it pays attention,
    /// and reacts in proportion to how long it was left alone.
    pub fn on_input(&mut self, mimo: &mut Mimo) {
        let previous = self.state;
        self.idle = 0.0;
        self.nodding = 0.0;
        self.wished = false;
        self.wish = None;
        self.enter(State::Awake);
        mimo.set_asleep(false);
        if previous != State::Awake {
            // The wake-up reaction brings its own blinks; don't let a stale
            // timer blink right over the surprised look.
            self.blink_in = random(2.0, 4.0);
        }

        match previous {
            State::Asleep => {
                self.react(&[
                    beat(Expression::Surprised, 0.7),
                    beat_blink(Expression::Neutral, 0.35),
                    beat_blink(Expression::Happy, 1.4),
                ]);
                mimo.squash(-0.6);
                self.look_now(mimo, 0.0, -0.1, 1.5);
            }
            State::Drowsy => {
                self.react(&[
                    beat(Expression::Surprised, 0.4),
                    beat_blink(Expression::Neutral, 0.2),
                ]);
                self.look_now(mimo, 0.0, 0.0, 1.2);
            }
            State::Bored => {
                self.react(&[beat_blink(Expression::Happy, 1.2)]);
                self.look_now(mimo, 0.0, 0.0, 1.2);
            }
            State::Awake => {}
        }
    }

    /// The user poked MIMO. A few pokes are nice; too many get confusing.
    pub fn on_pet(&mut self, mimo: &mut Mimo) {
        self.pets.push_back(self.clock);
        while self.pets.front().is_some_and(|&t| self.clock - t > 3.0) {
            self.pets.pop_front();
        }
        mimo.squash(0.5);
        sound::cue(Sfx::Purr);

        match self.pets.len() {
            n if n >= 7 => {
                self.pets.clear();
                self.react(&[
                    beat(Expression::Confused, 1.4),
                    beat(Expression::Mischievous, 1.0),
                ]);
                self.look_now(mimo, 0.7 * sign(), -0.3, 1.0);
            }
            n if n >= 4 => self.react(&[beat(Expression::Excited, 1.8)]),
            _ if chance(0.25) => {
                mimo.wink(if fastrand::bool() { LEFT } else { RIGHT });
                self.react(&[beat(Expression::Mischievous, 1.0)]);
            }
            _ => self.react(&[beat(Expression::Happy, 1.3)]),
        }
    }

    /// Something startling happened (thunder). A sleeping MIMO jolts awake
    /// but stays drowsy, so it will doze off again.
    pub fn on_startle(&mut self, mimo: &mut Mimo) {
        if self.state == State::Asleep {
            self.enter(State::Drowsy);
        }
        self.nodding = 0.0;
        // Wide awake for a moment: no blink right on top of the jolt.
        self.blink_in = random(2.0, 4.0);
        mimo.set_asleep(false);
        mimo.squash(-0.7);
        self.react(&[
            beat(Expression::Surprised, 0.8),
            beat_blink(Expression::Confused, 0.6),
        ]);
        self.say("!", 0.8);
    }

    /// Shakes something off its eyes (snow): a quick shiver from side to side.
    pub fn on_shiver(&mut self, mimo: &mut Mimo) {
        self.glances.clear();
        for i in 0..6 {
            let side = if i % 2 == 0 { -0.45 } else { 0.45 };
            self.glances.push_back(glance(side, 0.0, 0.06));
        }
        self.glances.push_back(glance(0.0, 0.0, 0.8));
        self.glance_left = 0.0;
        mimo.squash(0.9);
        self.react(&[beat(Expression::Confused, 0.8)]);
        self.say("brr", 1.0);
    }

    /// Makes a wish on a shooting star: eyes shut for a moment, then a smile.
    pub fn on_wish(&mut self, mimo: &mut Mimo) {
        mimo.squeeze(super::LEFT, 1.2);
        mimo.squeeze(super::RIGHT, 1.2);
        self.react(&[beat(Expression::Sleepy, 1.2), beat(Expression::Happy, 1.2)]);
        self.say("*wish*", 1.6);
    }

    /// Keeps MIMO attentive during a game, without any reaction: someone is
    /// clearly there even if no key is being pressed.
    pub fn engaged(&mut self) {
        self.idle = 0.0;
        self.nodding = 0.0;
        if self.state == State::Awake {
            self.in_state = 0.0;
        } else {
            self.enter(State::Awake);
        }
    }

    /// Poked in one eye: it shuts it and complains. Keep at it and MIMO
    /// gets properly annoyed.
    pub fn on_poke(&mut self, mimo: &mut Mimo, side: usize) {
        self.pokes.push_back(self.clock);
        while self.pokes.front().is_some_and(|&t| self.clock - t > 4.0) {
            self.pokes.pop_front();
        }
        mimo.squeeze(side, 0.7);
        mimo.squash(-0.5);
        if self.pokes.len() >= 3 {
            self.pokes.clear();
            self.react(&[beat(Expression::Mischievous, 1.6)]);
            self.say("stop it", 1.4);
            self.look_now(mimo, 0.85 * sign(), 0.2, 1.6);
        } else {
            self.react(&[beat(Expression::Confused, 1.0)]);
            self.say("hey!", 0.9);
        }
    }

    /// Something rubbed quickly over its eyes.
    pub fn on_tickle(&mut self, mimo: &mut Mimo) {
        mimo.squash(0.7);
        self.react(&[beat(Expression::Excited, 1.2), beat(Expression::Happy, 0.8)]);
        self.say("hehe", 1.2);
    }

    /// Dragged around and let go: the eyes spin for a moment.
    pub fn on_dizzy(&mut self, mimo: &mut Mimo) {
        self.glances.clear();
        for i in 0..14 {
            let a = i as f32 * 0.9;
            self.glances
                .push_back(glance(a.cos() * 0.8, a.sin() * 0.7, 0.08));
        }
        self.glances.push_back(glance(0.0, 0.0, 1.0));
        self.glance_left = 0.0;
        mimo.squash(-0.6);
        self.react(&[beat(Expression::Confused, 1.8)]);
        self.say("whoa", 1.2);
    }

    /// Something brushed past a sleeping MIMO. It stirs but keeps sleeping.
    pub fn on_stir(&mut self, mimo: &mut Mimo) {
        if self.clock - self.stirred_at < 3.0 {
            return;
        }
        self.stirred_at = self.clock;
        mimo.squash(0.25);
        self.say("mm", 1.0);
    }

    /// The terminal gained or lost focus: you came back, or went elsewhere.
    pub fn on_focus(&mut self, mimo: &mut Mimo, gained: bool) {
        if !gained {
            self.away_since = Some(self.clock);
            return;
        }
        let away = self.away_since.take().map_or(0.0, |t| self.clock - t);
        if away < 8.0 {
            return;
        }
        let was_asleep = self.state == State::Asleep;
        self.on_input(mimo);
        if !was_asleep {
            self.react(&[beat_blink(Expression::Happy, 1.4)]);
            self.look_now(mimo, 0.0, 0.1, 1.5);
        }
        self.say("hi!", 1.2);
    }

    /// Look somewhere because something asked (arrow keys, activities).
    pub fn look_now(&mut self, mimo: &mut Mimo, x: f32, y: f32, hold: f32) {
        self.glances.clear();
        mimo.look(x, y);
        self.glance_left = hold;
    }

    /// Hold an expression for a while (expression showcase, activities).
    pub fn feel(&mut self, expression: Expression, seconds: f32) {
        self.react(&[beat_blink(expression, seconds)]);
    }

    fn enter(&mut self, state: State) {
        self.in_state = 0.0;
        if state == self.state {
            return;
        }
        self.state = state;
        self.state_limit = state.duration(self.night);
        self.fidget_in = random(4.0, 8.0);
        self.restless_at = random(6.0, 14.0);
        self.glances.clear();
        self.glance_left = 0.0;
    }

    /// Something MIMO decided to do on its own, if any. Taking it clears it.
    pub fn take_wish(&mut self) -> Option<Wish> {
        self.wish.take()
    }

    /// A while into being bored, MIMO looks for something to do: watch
    /// fireflies, bounce around, or just keep drifting towards a nap.
    fn update_wishes(&mut self) {
        if self.state != State::Bored || self.wished || self.in_state < self.restless_at {
            return;
        }
        self.wished = true;
        // Most of the time it puts something on; sometimes it just naps.
        self.wish = chance(0.85).then_some(Wish::Screensaver);
    }

    fn react(&mut self, beats: &[Beat]) {
        self.upcoming.clear();
        self.upcoming.extend(beats.iter().copied());
        self.beat_left = None;
    }

    fn update_reaction(&mut self, dt: f32, mimo: &mut Mimo) {
        if let Some(left) = &mut self.beat_left {
            *left -= dt;
            if *left <= 0.0 {
                self.beat_left = None;
            }
        }
        if self.beat_left.is_none()
            && let Some(beat) = self.upcoming.pop_front()
        {
            mimo.set_expression(beat.expression);
            if beat.blink {
                mimo.blink();
            }
            self.beat_left = Some(beat.seconds);
        }
        if !self.reacting() {
            mimo.set_expression(self.state.expression());
        }
    }

    fn update_blinks(&mut self, dt: f32, mimo: &mut Mimo) {
        if self.state == State::Asleep || self.nodding > 0.0 {
            return;
        }
        self.blink_in -= dt;
        if self.blink_in > 0.0 {
            return;
        }
        if self.state == State::Drowsy {
            mimo.slow_blink();
        } else {
            mimo.blink();
        }
        self.blink_in = match self.state {
            // Now and then a quick double blink.
            State::Awake if chance(0.18) => 0.3,
            State::Awake => random(2.0, 6.0),
            State::Bored => random(2.5, 7.0),
            State::Drowsy => random(1.8, 4.0),
            State::Asleep => f32::INFINITY,
        };
    }

    fn update_gaze(&mut self, dt: f32, mimo: &mut Mimo) {
        self.glance_left -= dt;
        if self.glance_left > 0.0 {
            return;
        }
        if self.glances.is_empty() {
            self.plan_glances();
        }
        if let Some(g) = self.glances.pop_front() {
            mimo.look(g.x, g.y);
            self.glance_left = g.hold;
        }
    }

    /// Queues the next few places to look, depending on the mood.
    fn plan_glances(&mut self) {
        let plan = &mut self.glances;
        match self.state {
            State::Awake => {
                let r = fastrand::f32();
                if r < 0.45 {
                    plan.push_back(glance(
                        random(-0.35, 0.35),
                        random(-0.25, 0.25),
                        random(0.8, 2.8),
                    ));
                } else if r < 0.6 {
                    plan.push_back(glance(0.0, 0.0, random(1.5, 3.0)));
                } else if r < 0.72 {
                    // Look one way, then the other.
                    let s = sign();
                    plan.push_back(glance(-0.8 * s, 0.05, random(0.5, 0.9)));
                    plan.push_back(glance(0.8 * s, 0.05, random(0.5, 0.9)));
                    plan.push_back(glance(0.0, 0.0, random(1.0, 2.0)));
                } else if r < 0.84 {
                    // Something in a corner.
                    plan.push_back(glance(0.85 * sign(), 0.75 * sign(), random(0.9, 1.6)));
                    plan.push_back(glance(0.0, 0.0, random(1.0, 2.0)));
                } else {
                    // Tiny saccades, the way eyes never quite stay still.
                    for _ in 0..3 {
                        plan.push_back(glance(
                            random(-0.12, 0.12),
                            random(-0.1, 0.1),
                            random(0.25, 0.5),
                        ));
                    }
                }
            }
            State::Bored => {
                for _ in 0..fastrand::usize(2..=4) {
                    plan.push_back(glance(
                        random(-0.95, 0.95),
                        random(-0.75, 0.6),
                        random(0.7, 2.2),
                    ));
                }
                if chance(0.3) {
                    // Stare at the ceiling for a bit.
                    plan.push_back(glance(random(-0.2, 0.2), -0.85, random(1.5, 2.5)));
                }
            }
            State::Drowsy => {
                plan.push_back(glance(
                    random(-0.3, 0.3),
                    random(0.25, 0.55),
                    random(2.0, 5.0),
                ));
            }
            State::Asleep => plan.push_back(glance(0.0, 0.2, 5.0)),
        }
    }

    /// Small things MIMO does on its own: a curious look, a sigh, a nod.
    fn update_fidgets(&mut self, dt: f32, mimo: &mut Mimo) {
        if self.nodding > 0.0 {
            self.nodding -= dt;
            if self.nodding <= 0.0 {
                // Jolts awake from the nod.
                self.nodding = 0.0;
                self.react(&[
                    beat(Expression::Surprised, 0.3),
                    beat_blink(Expression::Sleepy, 0.1),
                ]);
                mimo.squash(-0.4);
            }
            return;
        }
        if self.reacting() {
            return;
        }
        self.fidget_in -= dt;
        if self.fidget_in > 0.0 {
            return;
        }
        match self.state {
            State::Awake => {
                self.fidget_in = random(8.0, 16.0);
                if chance(0.4) {
                    self.react(&[beat(Expression::Curious, random(1.0, 1.8))]);
                    self.look_now(mimo, random(-0.5, 0.5), -0.6, 1.4);
                }
            }
            State::Bored => {
                self.fidget_in = random(5.0, 10.0);
                match fastrand::u8(0..4) {
                    0 => {
                        self.react(&[beat(Expression::Curious, 1.6)]);
                        self.look_now(mimo, 0.9 * sign(), 0.7 * sign(), 1.6);
                    }
                    1 => {
                        self.react(&[beat(Expression::Mischievous, 1.3)]);
                        self.look_now(mimo, 0.9 * sign(), 0.1, 1.3);
                    }
                    2 => self.react(&[beat_blink(Expression::Sleepy, 1.2)]),
                    _ => self.react(&[beat(Expression::Confused, 1.0)]),
                }
            }
            State::Drowsy => {
                self.fidget_in = random(6.0, 12.0);
                self.nodding = random(0.9, 1.6);
            }
            State::Asleep => self.fidget_in = f32::INFINITY,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(p: &mut Personality, mimo: &mut Mimo, seconds: f32) {
        for _ in 0..(seconds * 30.0) as usize {
            p.update(1.0 / 30.0, mimo);
            mimo.update(1.0 / 30.0);
        }
    }

    #[test]
    fn left_alone_mimo_gets_bored_then_drowsy_then_falls_asleep() {
        let (mut p, mut mimo) = (Personality::default(), Mimo::default());
        let mut seen = vec![p.state()];
        for _ in 0..(100 * 30) {
            run(&mut p, &mut mimo, 1.0 / 30.0);
            if seen.last() != Some(&p.state()) {
                seen.push(p.state());
            }
        }
        assert_eq!(
            seen,
            [State::Awake, State::Bored, State::Drowsy, State::Asleep]
        );
        run(&mut p, &mut mimo, 3.0);
        assert!(mimo.closure(LEFT) > 0.95);
        assert_eq!(p.mood(&mimo), "asleep");
    }

    #[test]
    fn any_input_wakes_mimo_up_with_a_reaction() {
        let (mut p, mut mimo) = (Personality::default(), Mimo::default());
        run(&mut p, &mut mimo, 120.0);
        assert_eq!(p.state(), State::Asleep);

        p.on_input(&mut mimo);
        assert_eq!(p.state(), State::Awake);
        assert_eq!(p.idle(), 0.0);
        p.update(1.0 / 30.0, &mut mimo);
        assert_eq!(mimo.expression(), Expression::Surprised);
        run(&mut p, &mut mimo, 0.5);
        assert!(mimo.closure(LEFT) < 0.5, "eyes open quickly");
        run(&mut p, &mut mimo, 4.0);
        assert_eq!(mimo.expression(), Expression::Neutral);
    }

    #[test]
    fn when_bored_mimo_sometimes_finds_something_to_do_once() {
        let mut wished = 0;
        for seed in 0..20 {
            fastrand::seed(seed);
            let (mut p, mut mimo) = (Personality::default(), Mimo::default());
            let mut wishes = 0;
            for _ in 0..(100 * 30) {
                run(&mut p, &mut mimo, 1.0 / 30.0);
                if p.take_wish().is_some() {
                    wishes += 1;
                    assert_eq!(p.state(), State::Bored);
                }
            }
            assert!(wishes <= 1, "one wish per idle stretch");
            wished += wishes;
        }
        assert!(
            wished >= 10,
            "most of the time it wants something: {wished}/20"
        );
    }

    #[test]
    fn poking_an_eye_shuts_it_and_too_many_pokes_annoy_mimo() {
        let (mut p, mut mimo) = (Personality::default(), Mimo::default());
        p.on_poke(&mut mimo, RIGHT);
        run(&mut p, &mut mimo, 0.2);
        assert!(mimo.closure(RIGHT) > 0.9);
        assert!(mimo.closure(LEFT) < 0.1);
        assert_eq!(p.words(), Some("hey!"));
        p.on_poke(&mut mimo, LEFT);
        p.on_poke(&mut mimo, LEFT);
        run(&mut p, &mut mimo, 0.1);
        assert_eq!(mimo.expression(), Expression::Mischievous);
        run(&mut p, &mut mimo, 3.0);
        assert_eq!(p.words(), None);
    }

    #[test]
    fn thunder_jolts_a_sleeping_mimo_into_drowsiness() {
        let (mut p, mut mimo) = (Personality::default(), Mimo::default());
        run(&mut p, &mut mimo, 120.0);
        assert!(p.is_asleep());
        p.on_startle(&mut mimo);
        run(&mut p, &mut mimo, 0.3);
        assert_eq!(p.state(), State::Drowsy);
        assert!(mimo.closure(LEFT) < 0.5, "eyes open");
        run(&mut p, &mut mimo, 60.0);
        assert!(p.is_asleep(), "and dozes off again");
    }

    #[test]
    fn coming_back_to_the_terminal_gets_a_hello() {
        let (mut p, mut mimo) = (Personality::default(), Mimo::default());
        p.on_focus(&mut mimo, false);
        run(&mut p, &mut mimo, 2.0);
        p.on_focus(&mut mimo, true);
        assert_eq!(p.words(), None, "too short to miss you");
        p.on_focus(&mut mimo, false);
        run(&mut p, &mut mimo, 10.0);
        p.on_focus(&mut mimo, true);
        assert_eq!(p.words(), Some("hi!"));
    }

    #[test]
    fn a_game_keeps_mimo_from_getting_bored() {
        let (mut p, mut mimo) = (Personality::default(), Mimo::default());
        for _ in 0..(60 * 30) {
            p.engaged();
            run(&mut p, &mut mimo, 1.0 / 30.0);
        }
        assert_eq!(p.state(), State::Awake);
    }

    #[test]
    fn nights_are_sleepier() {
        let mut day = 0.0;
        let mut night = 0.0;
        for seed in 0..10 {
            for (is_night, total) in [(false, &mut day), (true, &mut night)] {
                fastrand::seed(seed);
                let (mut p, mut mimo) = (Personality::default(), Mimo::default());
                p.set_night(is_night);
                let mut t = 0.0;
                while !p.is_asleep() && t < 200.0 {
                    run(&mut p, &mut mimo, 1.0);
                    t += 1.0;
                }
                *total += t;
            }
        }
        assert!(night < day * 0.8, "night {night} vs day {day}");
    }

    #[test]
    fn lots_of_pets_confuse_mimo() {
        let (mut p, mut mimo) = (Personality::default(), Mimo::default());
        for _ in 0..7 {
            p.on_pet(&mut mimo);
            run(&mut p, &mut mimo, 0.1);
        }
        assert_eq!(mimo.expression(), Expression::Confused);
    }

    #[test]
    fn a_feeling_fades_back_to_the_mood() {
        let (mut p, mut mimo) = (Personality::default(), Mimo::default());
        p.feel(Expression::Curious, 1.0);
        run(&mut p, &mut mimo, 0.1);
        assert_eq!(mimo.expression(), Expression::Curious);
        assert_eq!(p.mood(&mimo), "curious");
        run(&mut p, &mut mimo, 1.0);
        assert_ne!(mimo.expression(), Expression::Curious);
    }
}
