//! MIMO's sounds. Everything is synthesized on the fly: no audio files, no
//! network. The audio thread owns an [`Engine`]; the rest of the program
//! talks to it through a channel with [`cue`] and [`configure`], which do
//! nothing when there is no sound device (or in tests).

// Without the `sound` feature nothing plays, but the mixer stays (and
// is tested).
#[cfg_attr(not(feature = "sound"), allow(dead_code))]
mod engine;
mod lofi;
mod sfx;
mod speech;
mod synth;

use std::sync::OnceLock;
use std::sync::mpsc::Sender;

use engine::Command;
pub use engine::Mix;
pub use sfx::Sfx;

static SENDER: OnceLock<Sender<Command>> = OnceLock::new();

#[cfg(feature = "sound")]
mod device {
    use std::sync::mpsc::channel;

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SizedSample};

    use super::SENDER;
    use super::engine::{Engine, Mix};

    /// Keeps the audio stream alive; sound stops when it is dropped.
    pub struct Audio {
        _stream: cpal::Stream,
    }

    /// Opens the default output device. `None` if there is no usable device.
    pub fn start(mix: Mix) -> Option<Audio> {
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        let supported = device.default_output_config().ok()?;
        let format = supported.sample_format();
        let config = supported.config();
        let (tx, rx) = channel();
        let engine = Engine::new(config.sample_rate as f32, rx, mix);
        let channels = config.channels as usize;
        let stream = match format {
            cpal::SampleFormat::F32 => build::<f32>(&device, config, engine, channels),
            cpal::SampleFormat::I16 => build::<i16>(&device, config, engine, channels),
            cpal::SampleFormat::U16 => build::<u16>(&device, config, engine, channels),
            cpal::SampleFormat::I32 => build::<i32>(&device, config, engine, channels),
            _ => None,
        }?;
        stream.play().ok()?;
        // Only the first stream gets to talk; there is only ever one.
        let _ = SENDER.set(tx);
        Some(Audio { _stream: stream })
    }

    fn build<T>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        mut engine: Engine,
        channels: usize,
    ) -> Option<cpal::Stream>
    where
        T: SizedSample + FromSample<f32>,
    {
        device
            .build_output_stream(
                config,
                move |out: &mut [T], _| {
                    for frame in out.chunks_mut(channels.max(1)) {
                        let value = T::from_sample(engine.next_sample());
                        frame.fill(value);
                    }
                },
                // Audio hiccups are not worth interrupting anyone for.
                |_| {},
                None,
            )
            .ok()
    }
}

/// Built without the `sound` feature: MIMO stays quiet.
#[cfg(not(feature = "sound"))]
mod device {
    use super::engine::Mix;

    pub struct Audio;

    // Like the real one, it is dropped on the way out (nothing to stop).
    impl Drop for Audio {
        fn drop(&mut self) {}
    }

    pub fn start(_mix: Mix) -> Option<Audio> {
        None
    }
}

pub use device::start;

/// Plays a sound, if sound is on and its category is enabled.
/// While set, cues and speech make no sound (the games' demos).
static MUTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_muted(on: bool) {
    MUTED.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn muted() -> bool {
    MUTED.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn cue(sfx: Sfx) {
    if muted() {
        return;
    }
    if let Some(tx) = SENDER.get() {
        let _ = tx.send(Command::Play(sfx));
    }
}

/// MIMO says `text` out loud, in its robot voice (if sound and its voice
/// are on). Made in a thread of its own; returns how long it will last.
pub fn say(text: &str, lang: crate::lang::Lang) -> f32 {
    let text: String = text.chars().take(speech::MAX_CHARS).collect();
    let estimate = text.chars().count() as f32 * 0.075 + 0.3;
    if let Some(tx) = SENDER.get().filter(|_| !muted()) {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let samples = speech::render(&text, lang, 190.0);
            let _ = tx.send(Command::Speak(samples));
        });
    }
    estimate
}

/// How loud MIMO's speech is right now, 0..1 (its eyes bob along).
pub fn speaking() -> f32 {
    f32::from_bits(engine::SPEAKING.load(std::sync::atomic::Ordering::Relaxed))
}

/// Changes the volume and what is allowed to play.
pub fn configure(mix: Mix) {
    if let Some(tx) = SENDER.get() {
        let _ = tx.send(Command::Mix(mix));
    }
}

/// Skips to the next lo-fi track, if music is playing.
pub fn next_track() {
    if let Some(tx) = SENDER.get() {
        let _ = tx.send(Command::NextTrack);
    }
}

/// The lo-fi track playing now, if any, as (English, Spanish) names.
pub fn now_playing() -> Option<(&'static str, &'static str)> {
    lofi::now_playing().map(|track| (track.name, track.nombre))
}

/// Beats played by the music so far (MIMO nods along).
pub fn beat() -> u32 {
    lofi::BEAT.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether a sound device was found.
pub fn available() -> bool {
    SENDER.get().is_some()
}

#[cfg(test)]
mod mute_tests {
    #[test]
    fn muted_sound_stays_muted_until_unmuted() {
        super::set_muted(true);
        assert!(super::muted());
        super::set_muted(false);
        assert!(!super::muted());
    }
}
