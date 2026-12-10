//! Lo-fi music, made up as it plays: jazzy chords on an electric piano, a
//! soft bass, swung boom-bap drums, now and then a few melody notes, and the
//! crackle and wobble of an old record. Every few minutes it moves on to a
//! new progression in a new key.

use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU32, Ordering};

/// Counts beats as they play, so MIMO can nod along.
pub static BEAT: AtomicU32 = AtomicU32::new(0);

/// Chord progressions, as degrees of the major scale (0 = I).
const PROGRESSIONS: [[usize; 4]; 6] = [
    [1, 4, 0, 5], // ii V I vi
    [0, 5, 1, 4], // I vi ii V
    [3, 2, 5, 1], // IV iii vi ii
    [5, 3, 0, 4], // vi IV I V
    [3, 4, 2, 5], // IV V iii vi
    [5, 1, 4, 0], // vi ii V I
];
const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const PENTATONIC: [i32; 5] = [0, 2, 4, 7, 9];
/// Bars before the music moves on to a new progression.
const BARS_PER_SONG: u32 = 24;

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
    Keys { freq: f32, until: f32 },
    Bass { freq: f32, until: f32 },
    Kick,
    Snare,
    Hat,
    Lead { freq: f32 },
}

impl Part {
    /// How long it can sound at most, in seconds.
    fn length(&self) -> f32 {
        match *self {
            Part::Keys { until, .. } | Part::Bass { until, .. } => until + 0.2,
            Part::Kick => 0.5,
            Part::Snare => 0.35,
            Part::Hat => 0.12,
            Part::Lead { .. } => 1.4,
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
    /// Seconds per eighth note, and the swing (how late the off-beat falls).
    eighth: f32,
    swing: f32,
    /// Time until the next eighth note is due.
    next_eighth: f32,
    eighth_index: u32,
    bar: u32,
    root: i32,
    progression: [usize; 4],
    hits: Vec<Hit>,
    noise: Noise,
    /// Tape wobble and the warm low-pass on everything.
    wobble: f32,
    low: f32,
    hiss_low: f32,
    /// How hard the kick ducks everything else (a soft pump).
    duck: f32,
    clock: f32,
}

impl Lofi {
    pub fn new(rate: f32) -> Lofi {
        let bpm = 68.0 + fastrand::f32() * 14.0;
        let mut lofi = Lofi {
            dt: 1.0 / rate.max(1.0),
            eighth: 30.0 / bpm,
            swing: 0.58 + fastrand::f32() * 0.06,
            next_eighth: 0.3,
            eighth_index: 0,
            bar: 0,
            root: 0,
            progression: PROGRESSIONS[0],
            hits: Vec::with_capacity(48),
            noise: Noise(fastrand::u32(1..)),
            wobble: fastrand::f32() * TAU,
            low: 0.0,
            hiss_low: 0.0,
            duck: 0.0,
            clock: 0.0,
        };
        lofi.new_song();
        lofi
    }

    fn new_song(&mut self) {
        // Keys that sit nicely for a mellow electric piano.
        const ROOTS: [i32; 6] = [48, 50, 51, 53, 55, 57];
        self.root = ROOTS[fastrand::usize(..ROOTS.len())];
        self.progression = PROGRESSIONS[fastrand::usize(..PROGRESSIONS.len())];
    }

    fn chord_degree(&self) -> usize {
        self.progression[(self.bar % 4) as usize]
    }

    fn add(&mut self, part: Part, wait: f32, volume: f32) {
        if self.hits.len() >= 48 {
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

    /// Decides what plays on the eighth note that is due, `delay` seconds
    /// from now.
    fn schedule(&mut self, delay: f32) {
        let step = self.eighth_index % 8;
        if step == 0 && self.eighth_index > 0 {
            self.bar += 1;
            if self.bar.is_multiple_of(BARS_PER_SONG) {
                self.new_song();
            }
        }
        if step.is_multiple_of(2) {
            BEAT.fetch_add(1, Ordering::Relaxed);
        }
        let beat = self.eighth * 2.0;
        let degree = self.chord_degree() as i32;

        // Drums: kick on one and the "and" of two, soft snare on two and four,
        // hats on every eighth (some dropped, the off-beats quieter).
        let kick = step == 0 || step == 5 || (step == 3 && fastrand::f32() < 0.25);
        if kick {
            self.add(Part::Kick, delay, 0.55);
        }
        if step == 2 || step == 6 {
            self.add(Part::Snare, delay, 0.22);
        }
        if fastrand::f32() < 0.9 {
            let accent = if step.is_multiple_of(2) { 0.07 } else { 0.045 };
            self.add(Part::Hat, delay, accent);
        }

        // Keys: the chord on one, sometimes pushed again later in the bar.
        let restrike = (step == 3 || step == 5) && fastrand::f32() < 0.3;
        if step == 0 || restrike {
            let until = beat * if step == 0 { 4.0 } else { 2.0 };
            let volume = if step == 0 { 0.1 } else { 0.06 };
            // Rootless voicing: third, fifth, seventh and ninth.
            for (i, interval) in [2, 4, 6, 8].into_iter().enumerate() {
                let note = fold(scale_note(self.root, degree + interval), 55, 76);
                let freq = midi_to_hz(note);
                // Roll the chord a touch, like a hand on the keys.
                self.add(Part::Keys { freq, until }, delay + i as f32 * 0.012, volume);
            }
        }

        // Bass: root on one, then the root or the fifth.
        if step == 0 || step == 4 || (step == 7 && fastrand::f32() < 0.3) {
            let interval = if step == 4 && fastrand::bool() { 4 } else { 0 };
            let note = fold(scale_note(self.root, degree + interval), 33, 45);
            let until = beat * if step == 0 { 1.8 } else { 0.9 };
            self.add(
                Part::Bass {
                    freq: midi_to_hz(note),
                    until,
                },
                delay,
                0.32,
            );
        }

        // A sparse melody, mostly in the later bars of each phrase.
        let chance = if self.bar % 4 >= 2 { 0.3 } else { 0.12 };
        if step.is_multiple_of(2) && fastrand::f32() < chance {
            let pick = PENTATONIC[fastrand::usize(..PENTATONIC.len())];
            let note = fold(self.root + pick + 24, 67, 84);
            self.add(
                Part::Lead {
                    freq: midi_to_hz(note),
                },
                delay,
                0.07,
            );
        }
    }

    pub fn next_sample(&mut self) -> f32 {
        let dt = self.dt;
        self.clock += dt;

        self.next_eighth -= dt;
        if self.next_eighth <= 0.0 {
            // The off-beat lands late: that's the swing.
            let on_beat = self.eighth_index.is_multiple_of(2);
            let length = self.eighth
                * 2.0
                * if on_beat {
                    self.swing
                } else {
                    1.0 - self.swing
                };
            self.schedule(0.0);
            self.eighth_index += 1;
            self.next_eighth += length;
        }

        // A record that isn't quite flat: pitch wobbles very slightly.
        let wow = 1.0 + 0.0025 * (TAU * 0.45 * self.clock + self.wobble).sin();

        let mut mix = 0.0;
        let mut kick_level = 0.0f32;
        for hit in &mut self.hits {
            hit.wait -= dt;
            if hit.wait > 0.0 {
                continue;
            }
            let t = -hit.wait;
            let s = match hit.part {
                Part::Keys { freq, until } => {
                    hit.phase = (hit.phase + freq * wow * dt).fract();
                    let p = TAU * hit.phase;
                    let tone = p.sin()
                        + 0.25 * (2.0 * p).sin() * (-t / 0.35).exp()
                        + 0.06 * (7.0 * p).sin() * (-t / 0.06).exp();
                    let tremolo = 1.0 + 0.12 * (TAU * 4.2 * t).sin();
                    let release = ((until + 0.2 - t) / 0.2).clamp(0.0, 1.0);
                    tone * (-t / 2.2).exp() * (t / 0.006).min(1.0) * tremolo * release
                }
                Part::Bass { freq, until } => {
                    hit.phase = (hit.phase + freq * wow * dt).fract();
                    let p = TAU * hit.phase;
                    let release = ((until + 0.2 - t) / 0.2).clamp(0.0, 1.0);
                    (p.sin() + 0.18 * (2.0 * p).sin())
                        * (-t / 0.9).exp()
                        * (t / 0.01).min(1.0)
                        * release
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
                    (band * 1.8 * (-t / 0.11).exp()) + body
                }
                Part::Hat => {
                    let white = self.noise.next();
                    hit.noise_low += (white - hit.noise_low) * 0.5;
                    (white - hit.noise_low) * (-t / 0.028).exp()
                }
                Part::Lead { freq } => {
                    let vibrato = 1.0 + 0.004 * (TAU * 5.0 * t).sin() * (t / 0.4).min(1.0);
                    hit.phase = (hit.phase + freq * wow * vibrato * dt).fract();
                    let p = TAU * hit.phase;
                    let tone = p.sin() + 0.12 * (3.0 * p).sin();
                    tone * (t / 0.03).min(1.0) * (-t / 0.7).exp()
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
        let mut vinyl = self.hiss_low * 0.012;
        if fastrand::u32(..6000) == 0 {
            vinyl += self.noise.next() * 0.12;
        }

        // Warm it up: a gentle low-pass takes the edge off the top.
        self.low += (pumped + vinyl - self.low) * 0.35;
        self.low
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 16_000.0;

    #[test]
    fn it_plays_steadily_without_clipping() {
        fastrand::seed(3);
        let mut lofi = Lofi::new(RATE);
        let seconds = 12.0;
        let samples: Vec<f32> = (0..(seconds * RATE) as usize)
            .map(|_| lofi.next_sample())
            .collect();
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.1, "it is audible: {peak}");
        assert!(peak < 1.5, "and not too hot: {peak}");
        // No long silences: every half second has something in it.
        for (i, chunk) in samples.chunks((RATE * 0.5) as usize).enumerate().skip(1) {
            let loud = chunk.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(loud > 0.02, "silence around {}s", i as f32 * 0.5);
        }
        assert!(lofi.bar >= 3, "bars go by: {}", lofi.bar);
        assert!(lofi.hits.len() <= 48);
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
    fn the_beat_counter_moves_with_the_music() {
        let before = BEAT.load(Ordering::Relaxed);
        let mut lofi = Lofi::new(RATE);
        for _ in 0..(RATE * 3.0) as usize {
            lofi.next_sample();
        }
        // Other tests may play too, so only check that it moved enough.
        assert!(BEAT.load(Ordering::Relaxed) - before >= 3);
    }
}
