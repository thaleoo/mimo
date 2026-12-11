//! The audio thread's side: a little mixer that turns commands into notes
//! and notes into samples. It never blocks and never allocates much.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::Receiver;

use super::lofi::Lofi;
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
    /// How loud the lo-fi music plays; 0 is off.
    pub music: f32,
}

impl Mix {
    pub const SILENT: Mix = Mix {
        volume: 0.0,
        voice: false,
        clicks: false,
        effects: false,
        music: 0.0,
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
    /// Skip to the next lo-fi track.
    NextTrack,
    /// Speech, as samples at [`super::speech::RATE`].
    Speak(Vec<f32>),
}

/// How loud the speech is now (f32 bits), for MIMO to bob along.
pub static SPEAKING: AtomicU32 = AtomicU32::new(0);

pub struct Engine {
    rate: f32,
    dt: f32,
    rx: Receiver<Command>,
    mix: Mix,
    /// The volume actually applied, gliding towards `mix.volume`.
    volume: f32,
    voices: Vec<Voice>,
    music: Option<Lofi>,
    /// The music level actually applied: it fades in and out.
    music_gain: f32,
    /// Speech playing: its samples and where we are in them.
    speech: Option<(Vec<f32>, f64)>,
    /// A follower of the speech's loudness.
    speech_level: f32,
}

impl Engine {
    pub fn new(rate: f32, rx: Receiver<Command>, mix: Mix) -> Engine {
        Engine {
            rate,
            dt: 1.0 / rate.max(1.0),
            rx,
            mix,
            volume: mix.volume,
            voices: Vec::with_capacity(MAX_VOICES),
            music: None,
            music_gain: 0.0,
            speech: None,
            speech_level: 0.0,
        }
    }

    fn receive(&mut self) {
        while let Ok(command) = self.rx.try_recv() {
            match command {
                Command::Mix(mix) => self.mix = mix,
                Command::NextTrack => {
                    if let Some(lofi) = &mut self.music {
                        lofi.skip();
                    }
                }
                Command::Speak(samples) => {
                    if self.mix.volume > 0.0 && self.mix.allows(Category::Voice) {
                        self.speech = Some((samples, 0.0));
                    }
                }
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
        if (self.voices.is_empty() && self.speech.is_none()) || fastrand::u8(..) == 0 {
            self.receive();
        }
        self.volume += (self.mix.volume - self.volume) * 0.0005;
        let mut sum = 0.0;
        for voice in &mut self.voices {
            sum += voice.sample(self.dt);
        }
        self.voices.retain(|v| !v.finished());

        // Speech, resampled from its own rate.
        let mut said = 0.0;
        if let Some((samples, at)) = &mut self.speech {
            let i = *at as usize;
            if i + 1 < samples.len() {
                let frac = (*at - i as f64) as f32;
                said = samples[i] * (1.0 - frac) + samples[i + 1] * frac;
                *at += super::speech::RATE as f64 / self.rate as f64;
            } else {
                self.speech = None;
            }
        }
        let target = said.abs();
        let speed = if target > self.speech_level {
            0.01
        } else {
            0.0005
        };
        self.speech_level += (target - self.speech_level) * speed;
        if fastrand::u8(..) < 4 {
            SPEAKING.store(self.speech_level.min(1.0).to_bits(), Ordering::Relaxed);
        }
        sum += said * 0.55;

        // The music fades in when switched on, and out before it stops.
        if self.mix.music > 0.0 && self.music.is_none() {
            self.music = Some(Lofi::new(self.rate));
        }
        // About 0.4 s to fade, whatever the sample rate.
        self.music_gain += (self.mix.music - self.music_gain) * (self.dt / 0.4).min(1.0);
        let mut music = 0.0;
        if let Some(lofi) = &mut self.music {
            music = lofi.next_sample() * self.music_gain;
            if self.mix.music <= 0.0 && self.music_gain < 0.001 {
                self.music = None;
                super::lofi::NOW_PLAYING.store(usize::MAX, std::sync::atomic::Ordering::Relaxed);
            }
        }
        // A soft limiter, so many sounds at once never clip.
        (sum * self.volume + music).tanh()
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
        music: 0.0,
    };

    #[test]
    fn music_fades_in_and_stops_after_fading_out() {
        let (tx, rx) = channel();
        let mut e = Engine::new(16_000.0, rx, Mix { music: 0.5, ..ON });
        let early = loudness(&mut e, 0.05);
        let later = loudness(&mut e, 4.0);
        assert!(later > early, "fades in");
        assert!(later > 0.02);
        tx.send(Command::Mix(ON)).unwrap();
        loudness(&mut e, 4.0);
        assert!(e.music.is_none(), "stopped once silent");
    }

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
