//! Focus ("Ritmo"): you decide how much effective time you want today and
//! when to pause; MIMO keeps count. Nothing is detected automatically and
//! nothing nags: one invitation to take a break per long block, at most.
//!
//! Like notomate, time comes from what you said you were doing, not from
//! a countdown: focus, a break you chose (`rest`), or the world pulling
//! you out (`away`); plus how your energy was, 1 to 5, when you said.
//!
//! Each day is a small text file in `~/.local/share/mimo/focus/`, one line
//! per block (`start end label`), per pause (`rest start end`, `away start
//! end`), per check-in (`energy time level`) and the day's goal, easy to
//! read or delete.

use std::path::PathBuf;

use chrono::{DateTime, Duration, Local, NaiveDate, NaiveTime};

/// A block of effective time, in seconds since midnight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub start: u32,
    pub end: u32,
    pub label: String,
}

impl Block {
    fn seconds(&self) -> u32 {
        self.end.saturating_sub(self.start)
    }
}

/// Not focusing, on purpose or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    /// A break you chose to take.
    Rest,
    /// An interruption: something pulled you out.
    Away,
}

impl Gap {
    fn word(self) -> &'static str {
        match self {
            Gap::Rest => "rest",
            Gap::Away => "away",
        }
    }
}

/// What you are doing now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    Focus,
    Rest,
    Away,
}

/// A stretch of a pause, in seconds since midnight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pause {
    pub start: u32,
    pub end: u32,
    pub kind: Gap,
}

/// Everything a day's file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Day {
    blocks: Vec<Block>,
    pauses: Vec<Pause>,
    energy: Vec<(u32, u8)>,
    goal: Option<u32>,
}

/// After this long without touching MIMO while focusing, it asks whether
/// you were still at it.
pub const AWAY: f32 = 2.0 * 3600.0;
/// A long block gets one gentle invitation to take a break.
pub const BREAK_AFTER: u32 = 50 * 60;

#[derive(Debug, PartialEq)]
pub enum Event {
    /// The day's goal was just reached.
    GoalReached,
    /// A long stretch: maybe a break?
    BreakTime,
}

#[derive(Default)]
pub struct Focus {
    pub day: Option<NaiveDate>,
    pub blocks: Vec<Block>,
    /// The block going on now: when it started and its label.
    pub active: Option<(u32, String)>,
    /// Today's goal, in seconds.
    pub goal: Option<u32>,
    /// Past pauses today, and the one going on now (since, kind).
    pub pauses: Vec<Pause>,
    pub paused: Option<(u32, Gap)>,
    /// Energy check-ins today: (when, 1..=5).
    pub energy: Vec<(u32, u8)>,
    goal_celebrated: bool,
    break_offered: bool,
    /// Set when you come back after a long silence: since when.
    pub asking: Option<u32>,
    /// Whether to read and write the files (not in tests).
    persist: bool,
}

fn seconds_of(now: &DateTime<Local>) -> u32 {
    now.time().num_seconds_from_midnight()
}

use chrono::Timelike;

impl Focus {
    /// Today's focus, read from its file.
    pub fn load(now: DateTime<Local>) -> Focus {
        let day = now.date_naive();
        let mut focus = Focus {
            persist: true,
            ..Focus::default()
        };
        focus.open_day(day);
        focus
    }

    fn open_day(&mut self, day: NaiveDate) {
        self.day = Some(day);
        self.blocks.clear();
        self.pauses.clear();
        self.energy.clear();
        self.goal = None;
        if self.persist
            && let Some(text) = path(day).and_then(|p| std::fs::read_to_string(p).ok())
        {
            let day = parse(&text);
            self.blocks = day.blocks;
            self.pauses = day.pauses;
            self.energy = day.energy;
            self.goal = day.goal;
        }
        self.goal_celebrated = self.goal.is_some_and(|g| self.done(0) >= g);
    }

    fn save(&self) {
        if !self.persist {
            return;
        }
        let Some(path) = self.day.and_then(path) else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let day = Day {
            blocks: self.blocks.clone(),
            pauses: self.pauses.clone(),
            energy: self.energy.clone(),
            goal: self.goal,
        };
        let _ = std::fs::write(path, to_text(&day));
    }

    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub fn state(&self) -> State {
        match (&self.active, self.paused) {
            (Some(_), _) => State::Focus,
            (None, Some((_, Gap::Rest))) => State::Rest,
            (None, Some((_, Gap::Away))) => State::Away,
            (None, None) => State::Idle,
        }
    }

    /// Since when (seconds since midnight) the current state has lasted.
    pub fn since(&self) -> Option<u32> {
        match (&self.active, self.paused) {
            (Some((start, _)), _) => Some(*start),
            (None, Some((start, _))) => Some(start),
            _ => None,
        }
    }

    /// The label being worked on now, or the last one used today.
    pub fn label(&self) -> &str {
        match &self.active {
            Some((_, label)) => label,
            None => self.blocks.last().map_or("", |b| b.label.as_str()),
        }
    }

    /// Seconds of a kind of pause today, counting the one going on now.
    pub fn paused_for(&self, kind: Gap, now: &DateTime<Local>) -> u32 {
        let secs = seconds_of(now);
        let past: u32 = self
            .pauses
            .iter()
            .filter(|p| p.kind == kind)
            .map(|p| p.end.saturating_sub(p.start))
            .sum();
        let current = match self.paused {
            Some((start, k)) if k == kind => secs.saturating_sub(start),
            _ => 0,
        };
        past + current
    }

    /// Today as stretches of each state, in order, up to now.
    pub fn timeline(&self, now: &DateTime<Local>) -> Vec<(u32, u32, State)> {
        let secs = seconds_of(now);
        let mut all: Vec<(u32, u32, State)> = self
            .blocks
            .iter()
            .map(|b| (b.start, b.end, State::Focus))
            .chain(self.pauses.iter().map(|p| {
                let state = match p.kind {
                    Gap::Rest => State::Rest,
                    Gap::Away => State::Away,
                };
                (p.start, p.end, state)
            }))
            .collect();
        if let Some((start, _)) = &self.active {
            all.push((*start, secs.max(*start), State::Focus));
        }
        if let Some((start, kind)) = self.paused {
            let state = if kind == Gap::Rest {
                State::Rest
            } else {
                State::Away
            };
            all.push((start, secs.max(start), state));
        }
        all.sort_by_key(|s| s.0);
        all
    }

    /// Notes how your energy is now, 1 to 5.
    pub fn check_in(&mut self, now: DateTime<Local>, level: u8) {
        self.roll_day(now);
        self.energy.push((seconds_of(&now), level.clamp(1, 5)));
        self.save();
    }

    /// Takes a break you chose: focus stops, a rest starts.
    pub fn rest(&mut self, now: DateTime<Local>) -> Option<u32> {
        self.pause_as(now, Gap::Rest)
    }

    /// Something pulled you out: focus (or a rest) stops, an interruption
    /// starts.
    pub fn interrupt(&mut self, now: DateTime<Local>) -> Option<u32> {
        self.pause_as(now, Gap::Away)
    }

    /// Ends whatever was going on, focus or pause, and leaves nothing open.
    pub fn end(&mut self, now: DateTime<Local>) -> Option<u32> {
        let lasted = self.pause(now);
        self.close_pause(seconds_of(&now));
        lasted
    }

    fn close_pause(&mut self, end: u32) {
        if let Some((start, kind)) = self.paused.take() {
            if end > start {
                self.pauses.push(Pause { start, end, kind });
            }
            self.save();
        }
    }

    fn pause_as(&mut self, now: DateTime<Local>, kind: Gap) -> Option<u32> {
        self.roll_day(now);
        let secs = seconds_of(&now);
        if self.paused.is_some_and(|(_, k)| k == kind) {
            return None;
        }
        let lasted = self.pause(now);
        self.close_pause(secs);
        // Nothing to pause from: nothing to start either.
        if lasted.is_none() && self.pauses.is_empty() && self.blocks.is_empty() {
            return None;
        }
        self.paused = Some((secs, kind));
        lasted
    }

    /// Effective seconds today, counting the block going on now.
    pub fn done(&self, now_seconds: u32) -> u32 {
        let past: u32 = self.blocks.iter().map(Block::seconds).sum();
        let current = self
            .active
            .as_ref()
            .map_or(0, |(start, _)| now_seconds.saturating_sub(*start));
        past + current
    }

    pub fn today(&self, now: &DateTime<Local>) -> u32 {
        self.done(seconds_of(now))
    }

    pub fn start(&mut self, now: DateTime<Local>, label: Option<&str>) {
        self.roll_day(now);
        // Starting again while active closes the block and opens another
        // (with a new label, say). Without a label it carries on the last.
        if let Some((start, old)) = self.active.take() {
            self.close(start, seconds_of(&now), old);
        }
        self.close_pause(seconds_of(&now));
        let label = match label {
            Some(label) => label.to_string(),
            None => self
                .blocks
                .last()
                .map(|b| b.label.clone())
                .unwrap_or_default(),
        };
        self.active = Some((seconds_of(&now), label));
        self.break_offered = false;
        self.asking = None;
    }

    fn close(&mut self, start: u32, end: u32, label: String) {
        if end > start {
            self.blocks.push(Block { start, end, label });
        }
        self.save();
    }

    /// Pauses; returns the seconds the block lasted.
    pub fn pause(&mut self, now: DateTime<Local>) -> Option<u32> {
        let (start, label) = self.active.take()?;
        let end = seconds_of(&now).max(start);
        self.close(start, end, label);
        self.asking = None;
        Some(end - start)
    }

    pub fn set_goal(&mut self, now: DateTime<Local>, seconds: Option<u32>) {
        self.roll_day(now);
        self.goal = seconds.filter(|&s| s > 0);
        self.goal_celebrated = self.goal.is_some_and(|g| self.today(&now) >= g);
        self.save();
    }

    /// Back after a long silence: was the time away still focus? If not,
    /// it is taken out of the block.
    pub fn answer(&mut self, now: DateTime<Local>, kept: bool) {
        let Some(since) = self.asking.take() else {
            return;
        };
        if kept {
            return;
        }
        if let Some((start, label)) = self.active.take() {
            self.close(start, since.max(start), label.clone());
            self.active = Some((seconds_of(&now), label));
        }
    }

    /// Noticed when you come back: if you were gone long while focusing,
    /// MIMO will ask.
    pub fn came_back(&mut self, now: DateTime<Local>, idle: f32) {
        if self.active.is_some() && idle >= AWAY {
            let since = seconds_of(&now).saturating_sub(idle as u32);
            self.asking = Some(since);
        }
    }

    /// Keeps time: a new day splits the block at midnight, and the goal
    /// and long blocks raise events.
    pub fn tick(&mut self, now: DateTime<Local>) -> Option<Event> {
        self.roll_day(now);
        let (start, _) = self.active.as_ref()?;
        let secs = seconds_of(&now);
        if let Some(goal) = self.goal
            && !self.goal_celebrated
            && self.done(secs) >= goal
        {
            self.goal_celebrated = true;
            return Some(Event::GoalReached);
        }
        if !self.break_offered && secs.saturating_sub(*start) >= BREAK_AFTER {
            self.break_offered = true;
            return Some(Event::BreakTime);
        }
        None
    }

    fn roll_day(&mut self, now: DateTime<Local>) {
        let today = now.date_naive();
        match self.day {
            Some(day) if day == today => {}
            Some(_) => {
                // Whatever was going on ends at midnight and goes on today.
                let active = self.active.take();
                if let Some((start, label)) = &active {
                    self.close(*start, 24 * 3600 - 1, label.clone());
                }
                let paused = self.paused;
                self.close_pause(24 * 3600 - 1);
                let goal = self.goal;
                self.open_day(today);
                self.goal = self.goal.or(goal);
                self.active = active.map(|(_, label)| (0, label));
                self.paused = paused.map(|(_, kind)| (0, kind));
                self.break_offered = false;
            }
            None => self.open_day(today),
        }
    }

    /// Time by label today, longest first.
    pub fn by_label(&self, now: &DateTime<Local>) -> Vec<(String, u32)> {
        let mut totals: Vec<(String, u32)> = Vec::new();
        let secs = seconds_of(now);
        let current = self
            .active
            .as_ref()
            .map(|(start, label)| (label.clone(), secs.saturating_sub(*start)));
        let all = self
            .blocks
            .iter()
            .map(|b| (b.label.clone(), b.seconds()))
            .chain(current);
        for (label, seconds) in all {
            match totals.iter_mut().find(|(l, _)| *l == label) {
                Some((_, total)) => *total += seconds,
                None => totals.push((label, seconds)),
            }
        }
        totals.sort_by_key(|t| std::cmp::Reverse(t.1));
        totals
    }

    /// The last seven days, oldest first, with today's live total.
    pub fn week(&self, now: &DateTime<Local>) -> Vec<(NaiveDate, u32)> {
        let today = now.date_naive();
        (0..7)
            .rev()
            .map(|back| {
                let day = today - Duration::days(back);
                let seconds = if day == today {
                    self.today(now)
                } else if self.persist {
                    path(day)
                        .and_then(|p| std::fs::read_to_string(p).ok())
                        .map_or(0, |t| parse(&t).blocks.iter().map(Block::seconds).sum())
                } else {
                    0
                };
                (day, seconds)
            })
            .collect()
    }
}

fn path(day: NaiveDate) -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("mimo").join("focus").join(format!("{day}.txt")))
}

fn clock(seconds: u32) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn parse_clock(text: &str) -> Option<u32> {
    let time = NaiveTime::parse_from_str(text, "%H:%M:%S").ok()?;
    Some(time.num_seconds_from_midnight())
}

fn to_text(day: &Day) -> String {
    let mut text =
        String::from("# mimo focus: start end label · rest|away start end · energy time 1-5\n");
    if let Some(goal) = day.goal {
        text.push_str(&format!("goal {}\n", goal / 60));
    }
    for block in &day.blocks {
        text.push_str(&format!(
            "{} {} {}\n",
            clock(block.start),
            clock(block.end),
            block.label
        ));
    }
    for pause in &day.pauses {
        text.push_str(&format!(
            "{} {} {}\n",
            pause.kind.word(),
            clock(pause.start),
            clock(pause.end)
        ));
    }
    for (at, level) in &day.energy {
        text.push_str(&format!("energy {} {level}\n", clock(*at)));
    }
    text
}

fn parse(text: &str) -> Day {
    let mut day = Day::default();
    for line in text.lines().map(str::trim) {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if let Some(minutes) = line.strip_prefix("goal ") {
            day.goal = minutes.trim().parse::<u32>().ok().map(|m| m * 60);
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let kind = match words.first() {
            Some(&"rest") => Some(Gap::Rest),
            Some(&"away") => Some(Gap::Away),
            _ => None,
        };
        if let Some(kind) = kind {
            if let (Some(start), Some(end)) = (
                words.get(1).and_then(|w| parse_clock(w)),
                words.get(2).and_then(|w| parse_clock(w)),
            ) && end >= start
            {
                day.pauses.push(Pause { start, end, kind });
            }
            continue;
        }
        if words.first() == Some(&"energy") {
            if let (Some(at), Some(level)) = (
                words.get(1).and_then(|w| parse_clock(w)),
                words.get(2).and_then(|w| w.parse::<u8>().ok()),
            ) {
                day.energy.push((at, level.clamp(1, 5)));
            }
            continue;
        }
        let mut parts = line.splitn(3, ' ');
        let (Some(start), Some(end)) = (
            parts.next().and_then(parse_clock),
            parts.next().and_then(parse_clock),
        ) else {
            continue;
        };
        if end >= start {
            let label = parts.next().unwrap_or("").trim().to_string();
            day.blocks.push(Block { start, end, label });
        }
    }
    day
}

/// `4h`, `90m`, `1h30`, `1h30m`, `1.5h`, or plain minutes.
pub fn parse_duration(text: &str) -> Option<u32> {
    let text = text.trim().to_lowercase();
    if let Ok(minutes) = text.parse::<f32>() {
        return (minutes > 0.0 && minutes <= 24.0 * 60.0).then_some((minutes * 60.0) as u32);
    }
    let (hours, rest) = match text.split_once('h') {
        Some((h, rest)) => (h.replace(',', ".").parse::<f32>().ok()?, rest),
        None => (0.0, text.as_str()),
    };
    let rest = rest.trim_end_matches("min").trim_end_matches('m');
    let minutes = if rest.is_empty() {
        0.0
    } else {
        rest.parse::<f32>().ok()?
    };
    let seconds = (hours * 3600.0 + minutes * 60.0) as u32;
    (seconds > 0 && seconds <= 24 * 3600).then_some(seconds)
}

/// `2h 05m`, `45m`, `0m`.
pub fn short(seconds: u32) -> String {
    let (h, m) = (seconds / 3600, seconds / 60 % 60);
    if h > 0 {
        format!("{h}h {m:02}m")
    } else {
        format!("{m}m")
    }
}

/// A time today, for tests and for turning a stored clock into a moment.
#[cfg(test)]
use chrono::TimeZone;

#[cfg(test)]
fn at(h: u32, m: u32) -> DateTime<Local> {
    let day = NaiveDate::from_ymd_opt(2026, 12, 10).unwrap();
    Local
        .from_local_datetime(&day.and_hms_opt(h, m, 0).unwrap())
        .single()
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_add_up_and_labels_are_kept() {
        let mut f = Focus::default();
        f.start(at(9, 0), Some("code"));
        assert_eq!(f.today(&at(9, 30)), 30 * 60);
        assert_eq!(f.pause(at(10, 0)), Some(3600));
        f.start(at(11, 0), Some("reading"));
        f.pause(at(11, 20));
        // Resuming without a label carries on the last one.
        f.start(at(12, 0), None);
        assert_eq!(f.active.as_ref().unwrap().1, "reading");
        assert_eq!(f.today(&at(12, 10)), 90 * 60);
        let labels = f.by_label(&at(12, 10));
        assert_eq!(labels[0], ("code".to_string(), 3600));
        assert_eq!(labels[1], ("reading".to_string(), 30 * 60));
        assert_eq!(f.pause(at(12, 10)), Some(600));
        assert_eq!(f.pause(at(12, 30)), None, "already paused");
    }

    #[test]
    fn the_goal_and_a_long_block_each_speak_once() {
        let mut f = Focus::default();
        f.set_goal(at(8, 0), Some(3600));
        f.start(at(9, 0), None);
        assert_eq!(f.tick(at(9, 30)), None);
        assert_eq!(f.tick(at(9, 50)), Some(Event::BreakTime));
        assert_eq!(f.tick(at(9, 55)), None);
        assert_eq!(f.tick(at(10, 0)), Some(Event::GoalReached));
        assert_eq!(f.tick(at(11, 0)), None);
    }

    #[test]
    fn away_time_comes_out_only_if_you_say_so() {
        let mut f = Focus::default();
        f.start(at(9, 0), Some("code"));
        f.came_back(at(13, 0), 3.0 * 3600.0);
        assert_eq!(f.asking, Some(10 * 3600));
        f.answer(at(13, 0), false);
        assert_eq!(f.today(&at(13, 0)), 3600, "only the hour before leaving");
        assert!(f.is_active(), "and it goes on from now");
        assert_eq!(f.today(&at(13, 30)), 3600 + 1800);

        let mut g = Focus::default();
        g.start(at(9, 0), None);
        g.came_back(at(12, 0), 2.5 * 3600.0);
        g.answer(at(12, 0), true);
        assert_eq!(g.today(&at(12, 0)), 3 * 3600);
        // A short silence asks nothing.
        g.came_back(at(12, 30), 600.0);
        assert_eq!(g.asking, None);
    }

    #[test]
    fn midnight_splits_the_block() {
        let mut f = Focus::default();
        f.start(at(23, 30), Some("late"));
        let after = at(23, 30) + Duration::minutes(45);
        f.tick(after);
        assert_eq!(f.day, Some(after.date_naive()));
        assert_eq!(f.today(&after), 15 * 60);
    }

    #[test]
    fn files_round_trip() {
        let blocks = vec![
            Block {
                start: 9 * 3600,
                end: 10 * 3600 + 5,
                label: "deep work".into(),
            },
            Block {
                start: 11 * 3600,
                end: 11 * 3600 + 60,
                label: String::new(),
            },
        ];
        let day = Day {
            blocks,
            pauses: vec![
                Pause {
                    start: 10 * 3600 + 5,
                    end: 10 * 3600 + 900,
                    kind: Gap::Rest,
                },
                Pause {
                    start: 10 * 3600 + 900,
                    end: 11 * 3600,
                    kind: Gap::Away,
                },
            ],
            energy: vec![(9 * 3600, 4), (11 * 3600, 2)],
            goal: Some(4 * 3600),
        };
        assert_eq!(parse(&to_text(&day)), day);
        assert_eq!(
            parse("junk\n10:00:00\n12:00:00 11:00:00 backwards\nrest 9:00\nenergy x 3\n"),
            Day::default()
        );
        // Files from before pauses existed still read the same.
        let old = parse("goal 120\n09:00:00 10:00:00 code\n");
        assert_eq!((old.blocks.len(), old.goal), (1, Some(7200)));
    }

    #[test]
    fn rests_and_interruptions_are_kept_apart() {
        let mut f = Focus::default();
        assert_eq!(f.rest(at(8, 0)), None);
        assert_eq!(f.state(), State::Idle, "nothing to rest from");
        f.start(at(9, 0), Some("code"));
        assert_eq!(f.rest(at(10, 0)), Some(3600));
        assert_eq!(f.state(), State::Rest);
        assert_eq!(f.since(), Some(10 * 3600));
        assert_eq!(f.interrupt(at(10, 10)), None, "from a rest, not from focus");
        assert_eq!(f.state(), State::Away);
        f.start(at(10, 30), None);
        assert_eq!(f.label(), "code");
        let now = at(11, 0);
        assert_eq!(f.paused_for(Gap::Rest, &now), 10 * 60);
        assert_eq!(f.paused_for(Gap::Away, &now), 20 * 60);
        assert_eq!(f.today(&now), 90 * 60);
        let states: Vec<State> = f.timeline(&now).iter().map(|s| s.2).collect();
        assert_eq!(
            states,
            [State::Focus, State::Rest, State::Away, State::Focus]
        );
        f.check_in(now, 9);
        assert_eq!(f.energy, [(11 * 3600, 5)]);
        f.end(at(11, 15));
        assert_eq!(f.state(), State::Idle);
        assert_eq!(f.today(&at(12, 0)), 105 * 60);
    }

    #[test]
    fn durations_read_like_people_write_them() {
        assert_eq!(parse_duration("4h"), Some(4 * 3600));
        assert_eq!(parse_duration("90m"), Some(90 * 60));
        assert_eq!(parse_duration("90"), Some(90 * 60));
        assert_eq!(parse_duration("1h30"), Some(90 * 60));
        assert_eq!(parse_duration("1h30m"), Some(90 * 60));
        assert_eq!(parse_duration("1.5h"), Some(90 * 60));
        assert_eq!(parse_duration("2,5h"), Some(150 * 60));
        for bad in ["", "soon", "0", "30h", "-1"] {
            assert_eq!(parse_duration(bad), None, "{bad}");
        }
        assert_eq!(short(2 * 3600 + 5 * 60), "2h 05m");
        assert_eq!(short(45 * 60 + 59), "45m");
    }
}
