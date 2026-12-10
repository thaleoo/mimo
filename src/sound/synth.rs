//! A tiny synthesizer: notes with a waveform, a pitch glide, vibrato and a
//! simple envelope. Every sound MIMO makes is built from these.

use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Triangle,
    /// A rounded square: buzzier than a sine, never harsh.
    Square,
    /// Filtered noise; the note's pitch sets how bright it is.
    Noise,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// Seconds before the note starts.
    pub delay: f32,
    pub wave: Wave,
    /// Pitch at the start and at the end, in Hz (it glides between them).
    pub from: f32,
    pub to: f32,
    pub length: f32,
    pub volume: f32,
    /// Vibrato speed (Hz) and depth (a fraction of the pitch).
    pub vibrato: (f32, f32),
    pub attack: f32,
    pub release: f32,
}

impl Note {
    pub fn new(wave: Wave, from: f32, to: f32, length: f32, volume: f32) -> Note {
        Note {
            delay: 0.0,
            wave,
            from,
            to,
            length,
            volume,
            vibrato: (0.0, 0.0),
            attack: 0.004,
            release: (length * 0.4).min(0.06),
        }
    }

    pub fn at(mut self, delay: f32) -> Note {
        self.delay = delay;
        self
    }

    pub fn vibrato(mut self, rate: f32, depth: f32) -> Note {
        self.vibrato = (rate, depth);
        self
    }

    pub fn envelope(mut self, attack: f32, release: f32) -> Note {
        self.attack = attack;
        self.release = release;
        self
    }

    /// Shifts the pitch by a factor (for a little variety).
    pub fn pitched(mut self, factor: f32) -> Note {
        self.from *= factor;
        self.to *= factor;
        self
    }

    fn end(&self) -> f32 {
        self.delay + self.length
    }
}

/// A note being played.
pub struct Voice {
    note: Note,
    gain: f32,
    t: f32,
    phase: f32,
    /// Noise filter state and generator.
    low: f32,
    seed: u32,
}

impl Voice {
    pub fn new(note: Note, gain: f32) -> Voice {
        Voice {
            note,
            gain,
            t: 0.0,
            phase: 0.0,
            low: 0.0,
            seed: 0x1234_5678 ^ (note.from.to_bits()),
        }
    }

    pub fn finished(&self) -> bool {
        self.t >= self.note.end()
    }

    /// The next sample, advancing by `dt` seconds.
    pub fn sample(&mut self, dt: f32) -> f32 {
        let note = self.note;
        self.t += dt;
        let t = self.t - note.delay;
        if t < 0.0 || t > note.length {
            return 0.0;
        }

        let progress = (t / note.length).clamp(0.0, 1.0);
        let mut freq = note.from * (note.to / note.from).powf(progress);
        if note.vibrato.1 > 0.0 {
            freq *= 1.0 + note.vibrato.1 * (TAU * note.vibrato.0 * t).sin();
        }
        self.phase = (self.phase + freq * dt).fract();
        let s = (TAU * self.phase).sin();
        let raw = match note.wave {
            Wave::Sine => s,
            Wave::Triangle => (2.0 / std::f32::consts::PI) * s.asin(),
            Wave::Square => (s * 3.0).tanh() * 0.8,
            Wave::Noise => {
                // xorshift noise through a one-pole low-pass at `freq`.
                self.seed ^= self.seed << 13;
                self.seed ^= self.seed >> 17;
                self.seed ^= self.seed << 5;
                let white = (self.seed as f32 / u32::MAX as f32) * 2.0 - 1.0;
                let alpha = 1.0 - (-TAU * freq * dt).exp();
                self.low += (white - self.low) * alpha;
                self.low * 1.6
            }
        };

        let attack = if note.attack > 0.0 {
            (t / note.attack).min(1.0)
        } else {
            1.0
        };
        let release = if note.release > 0.0 {
            ((note.length - t) / note.release).min(1.0)
        } else {
            1.0
        };
        raw * attack * release * note.volume * self.gain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(note: Note) -> Vec<f32> {
        let mut voice = Voice::new(note, 1.0);
        let dt = 1.0 / 48_000.0;
        let mut out = Vec::new();
        while !voice.finished() {
            out.push(voice.sample(dt));
        }
        out
    }

    #[test]
    fn notes_start_and_end_quietly_and_stay_in_range() {
        for wave in [Wave::Sine, Wave::Triangle, Wave::Square, Wave::Noise] {
            let samples = render(Note::new(wave, 440.0, 880.0, 0.2, 0.5));
            assert!(samples.iter().all(|s| s.abs() <= 0.81), "{wave:?}");
            assert!(samples[0].abs() < 0.05, "{wave:?} clicks in");
            assert!(samples.last().unwrap().abs() < 0.05, "{wave:?} clicks out");
            assert!(samples.iter().any(|s| s.abs() > 0.1), "{wave:?} is audible");
        }
    }

    #[test]
    fn a_delayed_note_waits_in_silence() {
        let samples = render(Note::new(Wave::Sine, 440.0, 440.0, 0.1, 0.5).at(0.1));
        let silent = samples[..4_700].iter().all(|s| *s == 0.0);
        assert!(silent);
        assert!(samples[4_900..].iter().any(|s| s.abs() > 0.1));
    }
}
