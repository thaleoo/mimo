//! The audio thread's side: a little mixer that turns commands into notes
//! and notes into samples. It never blocks and never allocates much.

use std::sync::mpsc::Receiver;

use super::sfx::{Category, Sfx};
use super::synth::Voice;

/// Most notes playing at once; the oldest give way to new ones.
const MAX_VOICES: usize = 32;

/// What may play, and how loud.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mix {
    /// Master volume, 0..1.
    pub volume: f32,
    pub voice: bool,
    pub clicks: bool,
    pub effects: bool,
}

impl Mix {
    pub const SILENT: Mix = Mix {
        volume: 0.0,
        voice: false,
        clicks: false,
        effects: false,
    };

    fn allows(&self, category: Category) -> bool {
        match category {
            Category::Voice => self.voice,
            Category::Click => self.clicks,
            Category::Effect => self.effects,
        }
    }
}

pub enum Command {
    Play(Sfx),
    Mix(Mix),
}

pub struct Engine {
    dt: f32,
    rx: Receiver<Command>,
    mix: Mix,
    /// The volume actually applied, gliding towards `mix.volume`.
    volume: f32,
    voices: Vec<Voice>,
}

impl Engine {
    pub fn new(rate: f32, rx: Receiver<Command>, mix: Mix) -> Engine {
        Engine {
            dt: 1.0 / rate.max(1.0),
            rx,
            mix,
            volume: mix.volume,
            voices: Vec::with_capacity(MAX_VOICES),
        }
    }

    fn receive(&mut self) {
        while let Ok(command) = self.rx.try_recv() {
            match command {
                Command::Mix(mix) => self.mix = mix,
                Command::Play(sfx) => {
                    if self.mix.volume <= 0.0 || !self.mix.allows(sfx.category()) {
                        continue;
                    }
                    for note in sfx.notes() {
                        if self.voices.len() >= MAX_VOICES {
                            self.voices.remove(0);
                        }
                        self.voices.push(Voice::new(note, 1.0));
                    }
                }
            }
        }
    }

    /// The next mono sample.
    pub fn next_sample(&mut self) -> f32 {
        // Commands are checked every few hundred samples: often enough to
        // feel instant, rarely enough to cost nothing.
        if self.voices.is_empty() || fastrand::u8(..) == 0 {
            self.receive();
        }
        self.volume += (self.mix.volume - self.volume) * 0.0005;
        let mut sum = 0.0;
        for voice in &mut self.voices {
            sum += voice.sample(self.dt);
        }
        self.voices.retain(|v| !v.finished());
        // A soft limiter, so many sounds at once never clip.
        (sum * self.volume).tanh()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn engine(mix: Mix) -> (Engine, std::sync::mpsc::Sender<Command>) {
        let (tx, rx) = channel();
        (Engine::new(48_000.0, rx, mix), tx)
    }

    fn loudness(engine: &mut Engine, seconds: f32) -> f32 {
        (0..(seconds * 48_000.0) as usize)
            .map(|_| engine.next_sample().abs())
            .fold(0.0, f32::max)
    }

    const ON: Mix = Mix {
        volume: 0.8,
        voice: true,
        clicks: true,
        effects: true,
    };

    #[test]
    fn a_cued_sound_plays_and_then_stops() {
        let (mut e, tx) = engine(ON);
        tx.send(Command::Play(Sfx::Hi)).unwrap();
        assert!(loudness(&mut e, 0.3) > 0.05);
        assert!(loudness(&mut e, 0.1) < 1e-6, "silence afterwards");
        assert!(e.voices.is_empty());
    }

    #[test]
    fn muted_categories_stay_silent() {
        let (mut e, tx) = engine(Mix { voice: false, ..ON });
        tx.send(Command::Play(Sfx::Giggle)).unwrap();
        assert!(loudness(&mut e, 0.3) < 1e-6);
        tx.send(Command::Play(Sfx::Point)).unwrap();
        assert!(loudness(&mut e, 0.3) > 0.05);

        let (mut e, tx) = engine(Mix::SILENT);
        tx.send(Command::Play(Sfx::Point)).unwrap();
        assert!(loudness(&mut e, 0.3) < 1e-6);
    }

    #[test]
    fn many_sounds_at_once_never_clip() {
        let (mut e, tx) = engine(Mix { volume: 1.0, ..ON });
        for _ in 0..40 {
            tx.send(Command::Play(Sfx::Thunder)).unwrap();
            tx.send(Command::Play(Sfx::Crash)).unwrap();
        }
        assert!(loudness(&mut e, 0.5) <= 1.0);
        assert!(e.voices.len() <= MAX_VOICES);
    }
}
