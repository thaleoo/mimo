//! Lo-fi music, made up as it plays. A handful of tracks, each with its own
//! character (tempo, instrument, drums, ambience), take turns: each plays
//! for a few minutes, a short breath, then the next, in shuffled order.
//!
//! Inside a track: jazzy chords voiced without the root, a soft bass, swung
//! drums with a little human looseness, a melody now and then, and the
//! crackle and wobble of an old record.

use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// Counts beats as they play, so MIMO can nod along.
pub static BEAT: AtomicU32 = AtomicU32::new(0);
/// The track playing now, as an index into [`TRACKS`] (`usize::MAX`: none).
pub static NOW_PLAYING: AtomicUsize = AtomicUsize::new(usize::MAX);

const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const PENTATONIC: [i32; 5] = [0, 2, 4, 7, 9];
const MAX_HITS: usize = 56;
/// Seconds of quiet between tracks.
const BREATH: f32 = 2.5;

/// The instrument that plays the chords.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keys {
    /// Electric piano: round, with a slow tremolo.
    Rhodes,
    /// A felted upright: soft attack, short and warm.
    Felt,
    /// Vibraphone: bell-like, with a strong shimmer.
    Vibes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drums {
    /// Kick on one and the "and" of two, snare on two and four.
    BoomBap,
    /// Laid back: snare only on three, the kick a little sparser.
    HalfTime,
    /// Brushes: soft swishes instead of a snare, a gentle kick.
    Brushes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lead {
    /// A soft, breathy whistle.
    Whistle,
    /// A little glockenspiel.
    Glock,
}

pub struct Track {
    pub name: &'static str,
    /// The name in Spanish.
    pub nombre: &'static str,
    bpm: (f32, f32),
    swing: f32,
    keys: Keys,
    drums: Drums,
    lead: Lead,
    /// How often the melody plays (0..1).
    melody: f32,
    /// Chord progressions to draw from, as degrees of the major scale.
    progressions: &'static [[usize; 4]],
    /// Rain in the background, and how much record crackle.
    rain: bool,
    crackle: f32,
    /// How much the record wobbles.
    wow: f32,
}

pub const TRACKS: [Track; 7] = [
    Track {
        name: "late bus",
        nombre: "bus de medianoche",
        bpm: (74.0, 80.0),
        swing: 0.6,
        keys: Keys::Rhodes,
        drums: Drums::BoomBap,
        lead: Lead::Whistle,
        melody: 0.22,
        progressions: &[[1, 4, 0, 5], [0, 5, 1, 4]],
        rain: false,
        crackle: 1.0,
        wow: 1.0,
    },
    Track {
        name: "rainy window",
        nombre: "ventana con lluvia",
        bpm: (62.0, 68.0),
        swing: 0.56,
        keys: Keys::Felt,
        drums: Drums::Brushes,
        lead: Lead::Glock,
        melody: 0.12,
        progressions: &[[3, 2, 5, 1], [5, 3, 0, 4]],
        rain: true,
        crackle: 0.5,
        wow: 0.6,
    },
    Track {
        name: "sunday pancakes",
        nombre: "pancakes de domingo",
        bpm: (82.0, 88.0),
        swing: 0.62,
        keys: Keys::Vibes,
        drums: Drums::BoomBap,
        lead: Lead::Glock,
        melody: 0.3,
        progressions: &[[0, 5, 1, 4], [3, 4, 2, 5]],
        rain: false,
        crackle: 0.7,
        wow: 0.8,
    },
    Track {
        name: "night shift",
        nombre: "turno de noche",
        bpm: (66.0, 72.0),
        swing: 0.58,
        keys: Keys::Rhodes,
        drums: Drums::HalfTime,
        lead: Lead::Whistle,
        melody: 0.16,
        progressions: &[[5, 1, 4, 0], [5, 3, 1, 4]],
        rain: false,
        crackle: 1.2,
        wow: 1.2,
    },
    Track {
        name: "paper planes",
        nombre: "aviones de papel",
        bpm: (72.0, 78.0),
        swing: 0.58,
        keys: Keys::Felt,
        drums: Drums::BoomBap,
        lead: Lead::Whistle,
        melody: 0.32,
        progressions: &[[3, 4, 2, 5], [0, 3, 1, 4]],
        rain: false,
        crackle: 0.8,
        wow: 0.7,
    },
    Track {
        name: "cassette dreams",
        nombre: "sueños de casete",
        bpm: (68.0, 74.0),
        swing: 0.6,
        keys: Keys::Vibes,
        drums: Drums::HalfTime,
        lead: Lead::Whistle,
        melody: 0.18,
        progressions: &[[3, 2, 5, 1], [1, 4, 0, 5]],
        rain: false,
        crackle: 1.6,
        wow: 2.4,
    },
    Track {
        name: "tea and moss",
        nombre: "té y musgo",
        bpm: (64.0, 70.0),
        swing: 0.57,
        keys: Keys::Rhodes,
        drums: Drums::Brushes,
        lead: Lead::Glock,
        melody: 0.2,
        progressions: &[[0, 3, 5, 4], [3, 0, 1, 4]],
        rain: true,
        crackle: 0.9,
        wow: 0.9,
    },
];

/// The track playing now, if any.
pub fn now_playing() -> Option<&'static Track> {
    TRACKS.get(NOW_PLAYING.load(Ordering::Relaxed))
}

fn midi_to_hz(note: i32) -> f32 {
    440.0 * 2f32.powf((note - 69) as f32 / 12.0)
}

/// The note `index` steps up the major scale from `root` (any index).
fn scale_note(root: i32, index: i32) -> i32 {
    root + MAJOR[index.rem_euclid(7) as usize] + 12 * index.div_euclid(7)
}

/// Moves a note by octaves into `low..=high`.
fn fold(mut note: i32, low: i32, high: i32) -> i32 {
    while note < low {
        note += 12;
    }
    while note > high {
        note -= 12;
    }
    note
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Keys { freq: f32, until: f32, keys: Keys },
    Bass { freq: f32, until: f32 },
    Kick,
    Snare,
    Brush,
    Hat,
    Lead { freq: f32, lead: Lead },
    Drop,
}

impl Part {
    /// How long it can sound at most, in seconds.
    fn length(&self) -> f32 {
        match *self {
            Part::Keys { until, .. } | Part::Bass { until, .. } => until + 0.2,
            Part::Kick => 0.5,
            Part::Snare => 0.35,
            Part::Brush => 0.45,
            Part::Hat => 0.12,
            Part::Lead { .. } => 1.4,
            Part::Drop => 0.05,
        }
    }
}

struct Hit {
    part: Part,
    /// Seconds until it starts (negative once it has started).
    wait: f32,
    volume: f32,
    phase: f32,
    noise_low: f32,
    noise_low2: f32,
}

/// A tiny noise source that needs no allocation.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

pub struct Lofi {
    dt: f32,
    track: usize,
    /// Tracks still to play before the order is shuffled again.
    queue: Vec<usize>,
    /// Seconds per eighth note, and the swing (how late the off-beat falls).
    eighth: f32,
    /// Time until the next eighth note is due.
    next_eighth: f32,
    eighth_index: u32,
    bar: u32,
    /// Bars this track plays for.
    bars: u32,
    /// Quiet seconds left before the next track (between tracks).
    resting: f32,
    root: i32,
    progression: [usize; 4],
    hits: Vec<Hit>,
    noise: Noise,
    wobble: f32,
    low: f32,
    hiss_low: f32,
    rain_low: f32,
    duck: f32,
    clock: f32,
}

impl Lofi {
    pub fn new(rate: f32) -> Lofi {
        let mut lofi = Lofi {
            dt: 1.0 / rate.max(1.0),
            // No track yet, so any can come first.
            track: TRACKS.len(),
            queue: Vec::new(),
            eighth: 0.4,
            next_eighth: 0.3,
            eighth_index: 0,
            bar: 0,
            bars: 0,
            resting: 0.0,
            root: 48,
            progression: [0, 5, 1, 4],
            hits: Vec::with_capacity(MAX_HITS),
            noise: Noise(fastrand::u32(1..)),
            wobble: fastrand::f32() * TAU,
            low: 0.0,
            hiss_low: 0.0,
            rain_low: 0.0,
            duck: 0.0,
            clock: 0.0,
        };
        lofi.next_track();
        lofi
    }

    fn style(&self) -> &'static Track {
        &TRACKS[self.track]
    }

    /// Moves on to the next track in the shuffled order.
    pub fn next_track(&mut self) {
        if self.queue.is_empty() {
            self.queue = (0..TRACKS.len()).collect();
            fastrand::shuffle(&mut self.queue);
            // Never the same track twice in a row across a reshuffle.
            if self.queue.last() == Some(&self.track) && self.queue.len() > 1 {
                let last = self.queue.len() - 1;
                self.queue.swap(0, last);
            }
        }
        self.track = self.queue.pop().unwrap_or(0);
        let style = self.style();
        let bpm = style.bpm.0 + fastrand::f32() * (style.bpm.1 - style.bpm.0);
        self.eighth = 30.0 / bpm;
        // Two and a half to four minutes, in whole phrases of four bars.
        let seconds = 150.0 + fastrand::f32() * 90.0;
        let bar_seconds = self.eighth * 8.0;
        self.bars = ((seconds / bar_seconds / 4.0).round() as u32).max(2) * 4;
        self.bar = 0;
        self.eighth_index = 0;
        self.next_eighth = 0.2;
        const ROOTS: [i32; 6] = [48, 50, 51, 53, 55, 57];
        self.root = ROOTS[fastrand::usize(..ROOTS.len())];
        self.progression = style.progressions[fastrand::usize(..style.progressions.len())];
        NOW_PLAYING.store(self.track, Ordering::Relaxed);
    }

    /// Skips to the next track right away (after a short breath).
    pub fn skip(&mut self) {
        self.resting = BREATH * 0.6;
        self.hits.clear();
    }

    fn chord_degree(&self) -> usize {
        self.progression[(self.bar % 4) as usize]
    }

    fn add(&mut self, part: Part, wait: f32, volume: f32) {
        if self.hits.len() >= MAX_HITS {
            self.hits.remove(0);
        }
        // A little human looseness in the timing.
        let loose = (fastrand::f32() - 0.4) * 0.02;
        self.hits.push(Hit {
            part,
            wait: (wait + loose).max(0.0),
            volume,
            phase: fastrand::f32(),
            noise_low: 0.0,
            noise_low2: 0.0,
        });
    }

    /// Decides what plays on the eighth note that is due now.
    fn schedule(&mut self) {
        let step = self.eighth_index % 8;
        if step == 0 && self.eighth_index > 0 {
            self.bar += 1;
            if self.bar >= self.bars {
                // The track is over: rest a moment, then the next one.
                self.resting = BREATH;
                return;
            }
            // Halfway through, the track wanders to its other progression.
            if self.bar == self.bars / 2 {
                let style = self.style();
                self.progression = style.progressions[fastrand::usize(..style.progressions.len())];
            }
        }
        if step.is_multiple_of(2) {
            BEAT.fetch_add(1, Ordering::Relaxed);
        }
        let style = self.style();
        let beat = self.eighth * 2.0;
        let degree = self.chord_degree() as i32;
        let last_bar = self.bar + 1 == self.bars;

        // Drums.
        match style.drums {
            Drums::BoomBap => {
                if step == 0 || step == 5 || (step == 3 && fastrand::f32() < 0.25) {
                    self.add(Part::Kick, 0.0, 0.55);
                }
                if step == 2 || step == 6 {
                    self.add(Part::Snare, 0.0, 0.22);
                }
            }
            Drums::HalfTime => {
                if step == 0 || (step == 7 && fastrand::f32() < 0.35) {
                    self.add(Part::Kick, 0.0, 0.55);
                }
                if step == 4 {
                    self.add(Part::Snare, 0.0, 0.24);
                }
            }
            Drums::Brushes => {
                if step == 0 || (step == 5 && fastrand::f32() < 0.5) {
                    self.add(Part::Kick, 0.0, 0.35);
                }
                if step == 2 || step == 6 {
                    self.add(Part::Brush, 0.0, 0.16);
                }
            }
        }
        // The last bar of a track lets the hats go and leaves the chord ringing.
        if !last_bar && fastrand::f32() < 0.9 {
            let accent = if step.is_multiple_of(2) { 0.07 } else { 0.045 };
            let accent = if style.drums == Drums::Brushes {
                accent * 0.6
            } else {
                accent
            };
            self.add(Part::Hat, 0.0, accent);
        }

        // Chords: on one, sometimes pushed again later in the bar.
        let restrike = !last_bar && (step == 3 || step == 5) && fastrand::f32() < 0.3;
        if step == 0 || restrike {
            let until = beat * if step == 0 { 4.0 } else { 2.0 };
            let volume = match (style.keys, step == 0) {
                (Keys::Vibes, true) => 0.085,
                (_, true) => 0.1,
                (_, false) => 0.06,
            };
            // Rootless voicing: third, fifth, seventh and ninth.
            for (i, interval) in [2, 4, 6, 8].into_iter().enumerate() {
                let note = fold(scale_note(self.root, degree + interval), 55, 76);
                let part = Part::Keys {
                    freq: midi_to_hz(note),
                    until,
                    keys: style.keys,
                };
                // Roll the chord a touch, like a hand on the keys.
                self.add(part, i as f32 * 0.012, volume);
            }
        }

        // Bass: root on one, then the root or the fifth.
        if step == 0 || step == 4 || (step == 7 && fastrand::f32() < 0.3) {
            let interval = if step == 4 && fastrand::bool() { 4 } else { 0 };
            let note = fold(scale_note(self.root, degree + interval), 33, 45);
            let until = beat * if step == 0 { 1.8 } else { 0.9 };
            let freq = midi_to_hz(note);
            self.add(Part::Bass { freq, until }, 0.0, 0.32);
        }

        // A sparse melody, mostly in the later bars of each phrase.
        let chance = style.melody * if self.bar % 4 >= 2 { 1.0 } else { 0.4 };
        if step.is_multiple_of(2) && !last_bar && fastrand::f32() < chance {
            let pick = PENTATONIC[fastrand::usize(..PENTATONIC.len())];
            let note = fold(self.root + pick + 24, 67, 84);
            let lead = style.lead;
            let volume = if lead == Lead::Glock { 0.06 } else { 0.07 };
            self.add(
                Part::Lead {
                    freq: midi_to_hz(note),
                    lead,
                },
                0.0,
                volume,
            );
        }
    }

    pub fn next_sample(&mut self) -> f32 {
        let dt = self.dt;
        self.clock += dt;
        let style = self.style();

        if self.resting > 0.0 {
            self.resting -= dt;
            if self.resting <= 0.0 {
                self.next_track();
            }
        } else {
            self.next_eighth -= dt;
            if self.next_eighth <= 0.0 {
                // The off-beat lands late: that's the swing.
                let on_beat = self.eighth_index.is_multiple_of(2);
                let swing = style.swing;
                let share = if on_beat { swing } else { 1.0 - swing };
                self.schedule();
                self.eighth_index += 1;
                self.next_eighth += self.eighth * 2.0 * share;
            }
        }

        // A record that isn't quite flat: pitch wobbles very slightly.
        let wow = 1.0 + 0.0025 * style.wow * (TAU * 0.45 * self.clock + self.wobble).sin();

        let mut mix = 0.0;
        let mut kick_level = 0.0f32;
        for hit in &mut self.hits {
            hit.wait -= dt;
            if hit.wait > 0.0 {
                continue;
            }
            let t = -hit.wait;
            let s = match hit.part {
                Part::Keys { freq, until, keys } => {
                    hit.phase = (hit.phase + freq * wow * dt).fract();
                    let p = TAU * hit.phase;
                    let release = ((until + 0.2 - t) / 0.2).clamp(0.0, 1.0);
                    let tone = match keys {
                        Keys::Rhodes => {
                            let body = p.sin()
                                + 0.25 * (2.0 * p).sin() * (-t / 0.35).exp()
                                + 0.06 * (7.0 * p).sin() * (-t / 0.06).exp();
                            body * (1.0 + 0.12 * (TAU * 4.2 * t).sin())
                                * (-t / 2.2).exp()
                                * (t / 0.006).min(1.0)
                        }
                        Keys::Felt => {
                            let body = p.sin()
                                + 0.35 * (2.0 * p).sin() * (-t / 0.25).exp()
                                + 0.12 * (3.0 * p).sin() * (-t / 0.15).exp();
                            body * (-t / 1.5).exp() * (t / 0.012).min(1.0)
                        }
                        Keys::Vibes => {
                            let body = p.sin() + 0.18 * (4.0 * p).sin() * (-t / 0.5).exp();
                            body * (1.0 + 0.3 * (TAU * 5.5 * t).sin())
                                * (-t / 3.0).exp()
                                * (t / 0.003).min(1.0)
                        }
                    };
                    tone * release
                }
                Part::Bass { freq, until } => {
                    hit.phase = (hit.phase + freq * wow * dt).fract();
                    let p = TAU * hit.phase;
                    let release = ((until + 0.2 - t) / 0.2).clamp(0.0, 1.0);
                    let body = p.sin() + 0.18 * (2.0 * p).sin();
                    body * (-t / 0.9).exp() * (t / 0.01).min(1.0) * release
                }
                Part::Kick => {
                    let freq = 46.0 + 80.0 * (-t / 0.035).exp();
                    hit.phase = (hit.phase + freq * dt).fract();
                    let env = (-t / 0.2).exp();
                    kick_level = kick_level.max(env);
                    let click = if t < 0.004 {
                        self.noise.next() * 0.3
                    } else {
                        0.0
                    };
                    (TAU * hit.phase).sin() * env + click
                }
                Part::Snare => {
                    // Noise between two low-passes: a soft, dusty band.
                    let white = self.noise.next();
                    hit.noise_low += (white - hit.noise_low) * 0.35;
                    hit.noise_low2 += (hit.noise_low - hit.noise_low2) * 0.06;
                    let band = hit.noise_low - hit.noise_low2;
                    hit.phase = (hit.phase + 185.0 * dt).fract();
                    let body = (TAU * hit.phase).sin() * (-t / 0.05).exp() * 0.4;
                    band * 1.8 * (-t / 0.11).exp() + body
                }
                Part::Brush => {
                    // A swish: rises softly, then fades.
                    let white = self.noise.next();
                    hit.noise_low += (white - hit.noise_low) * 0.25;
                    hit.noise_low2 += (hit.noise_low - hit.noise_low2) * 0.04;
                    let band = hit.noise_low - hit.noise_low2;
                    band * 2.0 * (t / 0.04).min(1.0) * (-t / 0.18).exp()
                }
                Part::Hat => {
                    let white = self.noise.next();
                    hit.noise_low += (white - hit.noise_low) * 0.5;
                    (white - hit.noise_low) * (-t / 0.028).exp()
                }
                Part::Lead { freq, lead } => {
                    let vibrato = 1.0 + 0.004 * (TAU * 5.0 * t).sin() * (t / 0.4).min(1.0);
                    hit.phase = (hit.phase + freq * wow * vibrato * dt).fract();
                    let p = TAU * hit.phase;
                    match lead {
                        Lead::Whistle => {
                            let tone = p.sin() + 0.12 * (3.0 * p).sin();
                            tone * (t / 0.03).min(1.0) * (-t / 0.7).exp()
                        }
                        Lead::Glock => {
                            let tone = p.sin() + 0.4 * (2.76 * p).sin() * (-t / 0.08).exp();
                            tone * (t / 0.002).min(1.0) * (-t / 0.5).exp()
                        }
                    }
                }
                Part::Drop => {
                    // A raindrop on the window: a tiny high blip.
                    hit.phase = (hit.phase + (2600.0 - t * 20000.0) * dt).fract();
                    (TAU * hit.phase).sin() * (-t / 0.012).exp()
                }
            };
            mix += s * hit.volume;
        }
        self.hits.retain(|h| h.wait > -h.part.length());

        // Everything else breathes with the kick.
        self.duck += (kick_level - self.duck) * 0.01;
        let pumped = mix * (1.0 - 0.2 * self.duck);

        // Vinyl: a faint hiss and the odd crackle.
        let white = self.noise.next();
        self.hiss_low += (white - self.hiss_low) * 0.2;
        let mut texture = self.hiss_low * 0.012;
        if fastrand::f32() < style.crackle / 6000.0 {
            texture += self.noise.next() * 0.12;
        }
        // Rain: a soft wash of noise and the odd drop.
        if style.rain {
            let white = self.noise.next();
            self.rain_low += (white - self.rain_low) * 0.08;
            texture += self.rain_low * 0.05;
            if fastrand::u32(..9000) == 0 && self.hits.len() < MAX_HITS {
                self.hits.push(Hit {
                    part: Part::Drop,
                    wait: 0.0,
                    volume: 0.03,
                    phase: 0.0,
                    noise_low: 0.0,
                    noise_low2: 0.0,
                });
            }
        }

        // Warm it up: a gentle low-pass takes the edge off the top.
        self.low += (pumped + texture - self.low) * 0.35;
        self.low
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 16_000.0;

    fn render(lofi: &mut Lofi, seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE) as usize)
            .map(|_| lofi.next_sample())
            .collect()
    }

    #[test]
    fn every_track_plays_steadily_without_clipping() {
        fastrand::seed(3);
        for (track, style) in TRACKS.iter().enumerate() {
            let mut lofi = Lofi::new(RATE);
            lofi.track = track;
            lofi.queue.clear();
            let samples = render(&mut lofi, 6.0);
            let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let name = style.name;
            assert!(peak > 0.1, "{name} is audible: {peak}");
            assert!(peak < 1.5, "{name} is not too hot: {peak}");
            // No long silences: every half second has something in it.
            for (i, chunk) in samples.chunks((RATE * 0.5) as usize).enumerate().skip(1) {
                let loud = chunk.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                assert!(loud > 0.02, "{name}: silence around {}s", i as f32 * 0.5);
            }
            assert!(lofi.hits.len() <= MAX_HITS);
        }
    }

    #[test]
    fn tracks_take_turns_without_repeating_until_all_have_played() {
        fastrand::seed(5);
        let mut lofi = Lofi::new(RATE);
        let mut played = vec![lofi.track];
        for _ in 1..TRACKS.len() {
            lofi.next_track();
            played.push(lofi.track);
        }
        let mut unique = played.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), TRACKS.len(), "{played:?}");
        for _ in 0..30 {
            let before = lofi.track;
            lofi.next_track();
            assert_ne!(lofi.track, before, "never the same twice in a row");
        }
    }

    #[test]
    fn a_track_ends_with_a_breath_and_the_next_one_starts() {
        fastrand::seed(8);
        let mut lofi = Lofi::new(RATE);
        let first = lofi.track;
        // Pretend this track is nearly over.
        lofi.bars = 2;
        // Two slow bars and the breath fit in 14 seconds.
        let samples = render(&mut lofi, 14.0);
        assert_ne!(lofi.track, first);
        assert!(lofi.bars > 8, "the new track is a full one");
        // Somewhere in there it got quiet for a moment.
        let quiet = samples
            .chunks((RATE * 0.5) as usize)
            .any(|c| c.iter().fold(0.0f32, |m, s| m.max(s.abs())) < 0.05);
        assert!(quiet);
    }

    #[test]
    fn skipping_moves_on_quickly() {
        let mut lofi = Lofi::new(RATE);
        let first = lofi.track;
        lofi.skip();
        render(&mut lofi, BREATH);
        assert_ne!(lofi.track, first);
    }

    #[test]
    fn chords_sit_in_the_piano_range_and_bass_stays_low() {
        for root in [48, 50, 51, 53, 55, 57] {
            for degree in 0..7 {
                for interval in [2, 4, 6, 8] {
                    let note = fold(scale_note(root, degree + interval), 55, 76);
                    assert!((55..=76).contains(&note));
                }
                let bass = fold(scale_note(root, degree), 33, 45);
                assert!((33..=45).contains(&bass));
            }
        }
        assert_eq!(scale_note(60, 7), 72, "an octave up the scale");
        assert_eq!(scale_note(60, -1), 59, "and one step below");
        assert!((midi_to_hz(69) - 440.0).abs() < 0.01);
    }

    #[test]
    fn every_track_has_a_name_and_sensible_tempo() {
        for track in &TRACKS {
            assert!(!track.name.is_empty() && !track.nombre.is_empty());
            assert!(track.bpm.0 >= 55.0 && track.bpm.1 <= 95.0 && track.bpm.0 <= track.bpm.1);
            assert!((0.5..0.7).contains(&track.swing));
            assert!(!track.progressions.is_empty());
        }
    }
}
