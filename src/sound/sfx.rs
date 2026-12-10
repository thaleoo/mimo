//! The sound catalog: MIMO's voice, interface clicks and game effects, each
//! a handful of synthesized notes.

use super::synth::{Note, Wave};

/// Which switch in the settings a sound answers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    /// MIMO's chirps and murmurs.
    Voice,
    /// Moving around the interface.
    Click,
    /// Games and screensavers.
    Effect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    // MIMO's voice.
    Hey,
    StopIt,
    Giggle,
    Whoa,
    Mm,
    Hi,
    Startle,
    Wish,
    Brr,
    Purr,
    Yawn,
    Snore,
    // The interface.
    Tick,
    Choose,
    Back,
    // Games and screensavers.
    Bounce,
    Point,
    Miss,
    Win,
    Lose,
    /// A brick breaking; higher rows sound higher.
    Brick(u8),
    Star,
    Heart,
    Rock,
    Jump,
    Crash,
    Swish,
    Beep,
    Go,
    Corner,
    Plop,
    Thunder,
    /// One of the four tones of the follow-the-eyes game.
    Tone(u8),
}

use Wave::{Noise, Sine, Square, Triangle};

/// A little variety, so MIMO never sounds exactly the same twice.
fn wobble() -> f32 {
    0.94 + fastrand::f32() * 0.12
}

impl Sfx {
    /// The sound for something MIMO says, if it has one.
    pub fn for_words(words: &str) -> Option<Sfx> {
        Some(match words {
            "hey!" => Sfx::Hey,
            "stop it" => Sfx::StopIt,
            "hehe" => Sfx::Giggle,
            "whoa" => Sfx::Whoa,
            "mm" => Sfx::Mm,
            "hi!" => Sfx::Hi,
            "!" => Sfx::Startle,
            "*wish*" => Sfx::Wish,
            "brr" => Sfx::Brr,
            _ => return None,
        })
    }

    pub fn category(self) -> Category {
        match self {
            Sfx::Hey
            | Sfx::StopIt
            | Sfx::Giggle
            | Sfx::Whoa
            | Sfx::Mm
            | Sfx::Hi
            | Sfx::Startle
            | Sfx::Wish
            | Sfx::Brr
            | Sfx::Purr
            | Sfx::Yawn
            | Sfx::Snore => Category::Voice,
            Sfx::Tick | Sfx::Choose | Sfx::Back => Category::Click,
            _ => Category::Effect,
        }
    }

    pub fn notes(self) -> Vec<Note> {
        let w = wobble();
        let mut notes = match self {
            Sfx::Hey => vec![
                Note::new(Triangle, 900.0, 520.0, 0.13, 0.32),
                Note::new(Sine, 520.0, 500.0, 0.06, 0.2).at(0.12),
            ],
            Sfx::StopIt => vec![
                Note::new(Square, 420.0, 330.0, 0.12, 0.22),
                Note::new(Square, 330.0, 220.0, 0.2, 0.22).at(0.15),
            ],
            Sfx::Giggle => [1050.0, 1250.0, 1100.0, 1300.0]
                .iter()
                .enumerate()
                .map(|(i, &f)| Note::new(Sine, f, f * 1.15, 0.05, 0.22).at(i as f32 * 0.075))
                .collect(),
            Sfx::Whoa => vec![
                Note::new(Sine, 950.0, 300.0, 0.7, 0.3)
                    .vibrato(8.0, 0.07)
                    .envelope(0.02, 0.2),
            ],
            Sfx::Mm => vec![
                Note::new(Sine, 330.0, 290.0, 0.35, 0.18)
                    .vibrato(5.0, 0.02)
                    .envelope(0.06, 0.15),
            ],
            Sfx::Hi => vec![
                Note::new(Sine, 660.0, 700.0, 0.08, 0.28),
                Note::new(Sine, 990.0, 1060.0, 0.14, 0.28).at(0.09),
            ],
            Sfx::Startle => vec![Note::new(Triangle, 480.0, 1500.0, 0.12, 0.3)],
            Sfx::Wish => [1319.0, 1568.0, 1760.0, 2093.0]
                .iter()
                .enumerate()
                .map(|(i, &f)| {
                    Note::new(Sine, f, f, 0.5, 0.12)
                        .at(i as f32 * 0.08)
                        .envelope(0.01, 0.4)
                })
                .collect(),
            Sfx::Brr => vec![
                Note::new(Square, 190.0, 170.0, 0.45, 0.16)
                    .vibrato(28.0, 0.12)
                    .envelope(0.02, 0.1),
            ],
            Sfx::Purr => vec![
                Note::new(Sine, 520.0, 780.0, 0.1, 0.2),
                Note::new(Sine, 780.0, 700.0, 0.12, 0.16).at(0.09),
            ],
            Sfx::Yawn => vec![
                Note::new(Sine, 520.0, 240.0, 0.9, 0.16)
                    .vibrato(4.0, 0.03)
                    .envelope(0.15, 0.4),
                Note::new(Noise, 900.0, 500.0, 0.8, 0.05).envelope(0.2, 0.4),
            ],
            Sfx::Snore => vec![Note::new(Noise, 260.0, 380.0, 1.2, 0.07).envelope(0.5, 0.6)],

            Sfx::Tick => vec![Note::new(Sine, 2100.0, 1900.0, 0.018, 0.1).envelope(0.001, 0.012)],
            Sfx::Choose => vec![
                Note::new(Sine, 880.0, 880.0, 0.05, 0.18),
                Note::new(Sine, 1320.0, 1320.0, 0.08, 0.18).at(0.05),
            ],
            Sfx::Back => vec![
                Note::new(Sine, 1320.0, 1320.0, 0.04, 0.15),
                Note::new(Sine, 880.0, 880.0, 0.07, 0.15).at(0.045),
            ],

            Sfx::Bounce => vec![Note::new(Triangle, 620.0, 560.0, 0.04, 0.2)],
            Sfx::Point => vec![
                Note::new(Sine, 1047.0, 1047.0, 0.07, 0.2),
                Note::new(Sine, 1568.0, 1568.0, 0.12, 0.2).at(0.07),
            ],
            Sfx::Miss => vec![Note::new(Triangle, 440.0, 180.0, 0.3, 0.26)],
            Sfx::Win => [523.0, 659.0, 784.0, 1047.0]
                .iter()
                .enumerate()
                .map(|(i, &f)| Note::new(Square, f, f, 0.12, 0.13).at(i as f32 * 0.1))
                .collect(),
            Sfx::Lose => [523.0, 415.0, 349.0, 262.0]
                .iter()
                .enumerate()
                .map(|(i, &f)| Note::new(Triangle, f, f * 0.97, 0.16, 0.2).at(i as f32 * 0.14))
                .collect(),
            Sfx::Brick(row) => {
                let f = 520.0 + row as f32 * 90.0;
                vec![Note::new(Square, f, f * 0.9, 0.05, 0.13)]
            }
            Sfx::Star => vec![Note::new(Sine, 1568.0, 2093.0, 0.07, 0.18)],
            Sfx::Heart => vec![
                Note::new(Sine, 1047.0, 1047.0, 0.08, 0.18),
                Note::new(Sine, 1319.0, 1319.0, 0.08, 0.18).at(0.08),
                Note::new(Sine, 1568.0, 1568.0, 0.16, 0.18).at(0.16),
            ],
            Sfx::Rock => vec![
                Note::new(Noise, 400.0, 150.0, 0.16, 0.4),
                Note::new(Sine, 140.0, 70.0, 0.16, 0.3),
            ],
            Sfx::Jump => vec![Note::new(Sine, 380.0, 820.0, 0.11, 0.2)],
            Sfx::Crash => vec![
                Note::new(Noise, 900.0, 200.0, 0.3, 0.35),
                Note::new(Triangle, 300.0, 90.0, 0.35, 0.25),
            ],
            Sfx::Swish => vec![Note::new(Noise, 1800.0, 3200.0, 0.09, 0.08).envelope(0.03, 0.05)],
            Sfx::Beep => vec![Note::new(Sine, 880.0, 880.0, 0.09, 0.2)],
            Sfx::Go => vec![Note::new(Sine, 1760.0, 1760.0, 0.18, 0.2)],
            Sfx::Corner => [784.0, 988.0, 1175.0, 1568.0, 1976.0]
                .iter()
                .enumerate()
                .map(|(i, &f)| Note::new(Sine, f, f, 0.18, 0.15).at(i as f32 * 0.06))
                .collect(),
            Sfx::Plop => vec![Note::new(Sine, 420.0, 160.0, 0.09, 0.25)],
            Sfx::Thunder => vec![
                Note::new(Noise, 300.0, 60.0, 2.2, 0.5).envelope(0.02, 1.6),
                Note::new(Noise, 2000.0, 400.0, 0.25, 0.25).envelope(0.002, 0.2),
            ],
            Sfx::Tone(dir) => {
                // Four tones a fourth and a third apart, like a little chord.
                let f = [659.0, 554.0, 440.0, 330.0][dir as usize % 4];
                vec![Note::new(Triangle, f, f, 0.28, 0.24).envelope(0.01, 0.12)]
            }
        };
        if self.category() == Category::Voice {
            notes = notes.into_iter().map(|n| n.pitched(w)).collect();
        }
        notes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_mimo_says_has_a_sound_in_its_voice() {
        for words in [
            "hey!", "stop it", "hehe", "whoa", "mm", "hi!", "!", "*wish*", "brr",
        ] {
            let sfx = Sfx::for_words(words).unwrap_or_else(|| panic!("{words}"));
            assert_eq!(sfx.category(), Category::Voice);
        }
        assert_eq!(Sfx::for_words("nothing"), None);
    }

    #[test]
    fn every_sound_is_short_and_not_too_loud() {
        let all = [
            Sfx::Hey,
            Sfx::StopIt,
            Sfx::Giggle,
            Sfx::Whoa,
            Sfx::Mm,
            Sfx::Hi,
            Sfx::Startle,
            Sfx::Wish,
            Sfx::Brr,
            Sfx::Purr,
            Sfx::Yawn,
            Sfx::Snore,
            Sfx::Tick,
            Sfx::Choose,
            Sfx::Back,
            Sfx::Bounce,
            Sfx::Point,
            Sfx::Miss,
            Sfx::Win,
            Sfx::Lose,
            Sfx::Brick(6),
            Sfx::Star,
            Sfx::Heart,
            Sfx::Rock,
            Sfx::Jump,
            Sfx::Crash,
            Sfx::Swish,
            Sfx::Beep,
            Sfx::Go,
            Sfx::Corner,
            Sfx::Plop,
            Sfx::Thunder,
            Sfx::Tone(3),
        ];
        for sfx in all {
            let notes = sfx.notes();
            assert!(!notes.is_empty());
            let end = notes.iter().map(|n| n.delay + n.length).fold(0.0, f32::max);
            assert!(end <= 2.5, "{sfx:?} lasts {end}");
            // The loudest moment: notes that sound at the same time.
            let loudest = (0..250)
                .map(|i| {
                    let t = i as f32 * 0.01;
                    notes
                        .iter()
                        .filter(|n| t >= n.delay && t < n.delay + n.length)
                        .map(|n| n.volume)
                        .sum::<f32>()
                })
                .fold(0.0, f32::max);
            assert!(loudest <= 0.8, "{sfx:?} peaks at {loudest}");
        }
    }
}
