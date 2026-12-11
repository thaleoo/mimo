//! MIMO talking, like an old speech chip: letters become sounds by simple
//! rules (Spanish is spelled as it sounds; English gets a fair guess),
//! and each sound is a buzz shaped by three resonances (vowels, m, l…),
//! a hiss (s, f, j…) or a stop and a pop (p, t, k…). It is meant to sound
//! robotic. A sentence takes a few milliseconds to make.

use std::f32::consts::{PI, TAU};

use crate::lang::Lang;

/// Samples per second the speech is made at; the mixer resamples.
pub const RATE: f32 = 22_050.0;
/// Longest text spoken.
pub const MAX_CHARS: usize = 120;

/// One sound of speech.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sound {
    /// Voiced, shaped by formants (F1, F2, F3) at a loudness.
    Voiced {
        f: [f32; 3],
        loud: f32,
        length: f32,
    },
    /// A hiss around a frequency, maybe with some voice under it.
    Hiss {
        center: f32,
        width: f32,
        loud: f32,
        voice: f32,
        length: f32,
    },
    /// A closure then a short pop around a frequency; voiced or not.
    Stop {
        burst: f32,
        voiced: bool,
    },
    /// A tap of the tongue (Spanish r) or a trill (rr).
    Tap {
        trills: u8,
    },
    Pause(f32),
}

const A: [f32; 3] = [750.0, 1250.0, 2600.0];
const E: [f32; 3] = [450.0, 1900.0, 2600.0];
const I: [f32; 3] = [300.0, 2300.0, 3000.0];
const O: [f32; 3] = [480.0, 900.0, 2500.0];
const U: [f32; 3] = [330.0, 750.0, 2400.0];
const SCHWA: [f32; 3] = [550.0, 1500.0, 2500.0];

fn vowel(f: [f32; 3]) -> Sound {
    Sound::Voiced {
        f,
        loud: 1.0,
        length: 0.11,
    }
}

fn voiced(f: [f32; 3], loud: f32) -> Sound {
    Sound::Voiced {
        f,
        loud,
        length: 0.07,
    }
}

fn hiss(center: f32, width: f32, loud: f32) -> Sound {
    Sound::Hiss {
        center,
        width,
        loud,
        voice: 0.0,
        length: 0.09,
    }
}

const M: Sound = Sound::Voiced {
    f: [280.0, 1100.0, 2300.0],
    loud: 0.45,
    length: 0.07,
};
const N: Sound = Sound::Voiced {
    f: [280.0, 1700.0, 2600.0],
    loud: 0.45,
    length: 0.07,
};

/// Text to sounds, by the rules of a language.
fn sounds(text: &str, lang: Lang) -> Vec<Sound> {
    let text: String = text.to_lowercase().chars().take(MAX_CHARS).collect();
    let text = spell_digits(&text, lang);
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let at = |j: usize| chars.get(j).copied().unwrap_or(' ');
    let front = |c: char| matches!(c, 'e' | 'i' | 'é' | 'í' | 'y');
    while i < chars.len() {
        let (c, next) = (chars[i], at(i + 1));
        let mut used = 1;
        let english = lang == Lang::En;
        match c {
            'a' | 'á' if english && next == 'y' => {
                out.extend([vowel(E), vowel(I)]);
                used = 2;
            }
            'a' | 'á' => out.push(vowel(if english && next == 'w' { O } else { A })),
            'e' | 'é' if english && (next == 'e' || next == 'a') => {
                out.push(vowel(I));
                used = 2;
            }
            // A silent e at the end of English words.
            'e' if english && !at(i + 1).is_alphabetic() && vowel_before(&chars, i) => {
                used = 1;
            }
            'e' | 'é' => out.push(vowel(E)),
            'i' | 'í' | 'ï' => out.push(vowel(if english && next == 'g' && at(i + 2) == 'h' {
                used = 3;
                A
            } else {
                I
            })),
            'o' | 'ó' if english && next == 'o' => {
                out.push(vowel(U));
                used = 2;
            }
            'o' | 'ó' if english && (next == 'u' || next == 'w') => {
                out.extend([vowel(A), vowel(U)]);
                used = 2;
            }
            'o' | 'ó' => out.push(vowel(O)),
            'u' | 'ú' | 'ü' => out.push(vowel(if english { SCHWA } else { U })),
            'y' if !at(i + 1).is_alphabetic() || !english && !"aeiouáéíóú".contains(next) => {
                out.push(vowel(I))
            }
            'y' => out.push(voiced([280.0, 2200.0, 2900.0], 0.5)),
            'w' => out.push(voiced([300.0, 700.0, 2300.0], 0.55)),
            'm' => out.push(M),
            'n' if next == 'g' && english => {
                out.push(N);
                used = 2;
            }
            'n' => out.push(N),
            'ñ' => out.extend([N, voiced([280.0, 2200.0, 2900.0], 0.5)]),
            'l' if next == 'l' && !english => {
                out.push(voiced([280.0, 2200.0, 2900.0], 0.5));
                used = 2;
            }
            'l' => out.push(voiced([360.0, 1300.0, 2700.0], 0.6)),
            'r' if next == 'r' || i == 0 || !at(i - 1).is_alphabetic() => {
                out.push(Sound::Tap {
                    trills: if english { 0 } else { 3 },
                });
                used = if next == 'r' { 2 } else { 1 };
            }
            'r' if english => out.push(voiced([450.0, 1200.0, 1600.0], 0.6)),
            'r' => out.push(Sound::Tap { trills: 1 }),
            's' if next == 'h' => {
                out.push(hiss(3000.0, 1500.0, 0.5));
                used = 2;
            }
            's' | 'z' if english && c == 'z' => out.push(Sound::Hiss {
                center: 5500.0,
                width: 2500.0,
                loud: 0.4,
                voice: 0.4,
                length: 0.08,
            }),
            's' | 'z' => out.push(hiss(5500.0, 2500.0, 0.45)),
            'c' if next == 'h' => {
                out.extend([
                    Sound::Stop {
                        burst: 3500.0,
                        voiced: false,
                    },
                    hiss(3000.0, 1500.0, 0.5),
                ]);
                used = 2;
            }
            'c' if next == 'k' => {
                out.push(Sound::Stop {
                    burst: 2000.0,
                    voiced: false,
                });
                used = 2;
            }
            'c' if front(next) => out.push(hiss(5500.0, 2500.0, 0.45)),
            'c' | 'k' | 'q' => {
                out.push(Sound::Stop {
                    burst: 2000.0,
                    voiced: false,
                });
                if c == 'q' && next == 'u' {
                    used = 2;
                }
            }
            'g' if !english && next == 'u' && front(at(i + 2)) => {
                out.push(Sound::Stop {
                    burst: 1800.0,
                    voiced: true,
                });
                used = 2;
            }
            'g' if !english && front(next) => out.push(hiss(1800.0, 800.0, 0.35)),
            'g' => out.push(Sound::Stop {
                burst: 1800.0,
                voiced: true,
            }),
            'j' if english => out.extend([
                Sound::Stop {
                    burst: 3500.0,
                    voiced: true,
                },
                hiss(3000.0, 1500.0, 0.35),
            ]),
            'j' => out.push(hiss(1800.0, 800.0, 0.4)),
            'x' => out.extend([
                Sound::Stop {
                    burst: 2000.0,
                    voiced: false,
                },
                hiss(5500.0, 2500.0, 0.45),
            ]),
            'h' if english => out.push(hiss(1500.0, 1500.0, 0.18)),
            'h' => {}
            'p' if next == 'h' => {
                out.push(hiss(4500.0, 4000.0, 0.25));
                used = 2;
            }
            'p' => out.push(Sound::Stop {
                burst: 800.0,
                voiced: false,
            }),
            'b' | 'v' if !english => out.push(Sound::Stop {
                burst: 800.0,
                voiced: true,
            }),
            'b' => out.push(Sound::Stop {
                burst: 800.0,
                voiced: true,
            }),
            'v' => out.push(Sound::Hiss {
                center: 4500.0,
                width: 4000.0,
                loud: 0.2,
                voice: 0.5,
                length: 0.07,
            }),
            't' if next == 'h' && english => {
                out.push(hiss(4500.0, 4000.0, 0.25));
                used = 2;
            }
            't' => out.push(Sound::Stop {
                burst: 4000.0,
                voiced: false,
            }),
            'd' => out.push(Sound::Stop {
                burst: 4000.0,
                voiced: true,
            }),
            'f' => out.push(hiss(4500.0, 4000.0, 0.25)),
            ',' | ';' | ':' => pause(&mut out, 0.2),
            '.' | '!' | '?' | '¿' | '¡' | '…' => pause(&mut out, 0.28),
            c if (c.is_whitespace() || c == '-')
                && !matches!(out.last(), Some(Sound::Pause(_)) | None) =>
            {
                out.push(Sound::Pause(0.06));
            }
            _ => {}
        }
        i += used;
    }
    out
}

/// A pause; next to another, the longer of the two.
fn pause(out: &mut Vec<Sound>, length: f32) {
    match out.last_mut() {
        Some(Sound::Pause(p)) => *p = p.max(length),
        _ => out.push(Sound::Pause(length)),
    }
}

/// Whether the word holding `chars[i]` has a vowel before it ("hope"
/// does; "the" doesn't, so its e is said).
fn vowel_before(chars: &[char], i: usize) -> bool {
    chars[..i]
        .iter()
        .rev()
        .take_while(|c| c.is_alphabetic())
        .skip(1)
        .any(|c| "aeiouy".contains(*c))
}

/// Digits read one by one, as words.
fn spell_digits(text: &str, lang: Lang) -> String {
    const EN: [&str; 10] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ];
    const ES: [&str; 10] = [
        "cero", "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve",
    ];
    let mut out = String::new();
    for c in text.chars() {
        match c.to_digit(10) {
            Some(d) => {
                out.push(' ');
                out.push_str(if lang == Lang::En {
                    EN[d as usize]
                } else {
                    ES[d as usize]
                });
                out.push(' ');
            }
            None => out.push(c),
        }
    }
    out
}

/// A two-pole band-pass resonator.
#[derive(Default, Clone, Copy)]
struct Resonator {
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Resonator {
    fn run(&mut self, x: f32, center: f32, width: f32) -> f32 {
        let w0 = TAU * center.min(RATE * 0.45) / RATE;
        let q = (center / width.max(1.0)).max(0.5);
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        let y =
            (alpha * x - alpha * self.x2 + 2.0 * w0.cos() * self.y1 - (1.0 - alpha) * self.y2) / a0;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// The voice as samples at [`RATE`], `pitch` in Hz (MIMO's is high).
pub fn render(text: &str, lang: Lang, pitch: f32) -> Vec<f32> {
    let sounds = sounds(text, lang);
    let question = text.trim_end().ends_with('?');
    let total: f32 = sounds.iter().map(length).sum();
    let mut out = Vec::with_capacity((total * RATE) as usize + 1);
    let mut formants = [Resonator::default(); 3];
    let mut noise_filter = Resonator::default();
    let mut phase = 0.0f32;
    let mut current = SCHWA;
    let mut t_all = 0.0f32;
    for sound in sounds {
        let n = (length(&sound) * RATE) as usize;
        for k in 0..n {
            let t = k as f32 / n.max(1) as f32;
            // Pitch: a gentle fall over the sentence, up at the end of a
            // question, with a robot's slight warble.
            let along = t_all / total.max(0.01);
            let mut f0 = pitch * (1.08 - 0.16 * along);
            if question && along > 0.75 {
                f0 *= 1.0 + (along - 0.75) * 1.6;
            }
            f0 *= 1.0 + 0.015 * (t_all * TAU * 6.0).sin();
            phase = (phase + f0 / RATE).fract();
            // A buzzy, square-ish source: the robot in the voice.
            let buzz = (phase * 2.0 - 1.0) * 0.6 + if phase < 0.5 { 0.4 } else { -0.4 };
            let noise = fastrand::f32() * 2.0 - 1.0;
            // Ease in and out of each sound.
            let edge = (t * 8.0).min((1.0 - t) * 8.0).min(1.0);
            let sample = match sound {
                Sound::Voiced { f, loud, .. } => {
                    // Formants glide from the last sound.
                    let g = (t * 4.0).min(1.0);
                    for (c, target) in current.iter_mut().zip(f) {
                        *c += (target - *c) * g * 0.02;
                    }
                    voiced_sample(&mut formants, current, buzz) * loud * edge
                }
                Sound::Hiss {
                    center,
                    width,
                    loud,
                    voice,
                    ..
                } => {
                    let h = noise_filter.run(noise, center, width) * loud * 0.9;
                    let v = voiced_sample(&mut formants, current, buzz) * voice * 0.5;
                    (h + v) * edge
                }
                Sound::Stop { burst, voiced } => {
                    // Silence (a murmur if voiced), then a short pop.
                    if t < 0.7 {
                        if voiced { buzz * 0.08 * edge } else { 0.0 }
                    } else {
                        let pop = 1.0 - (t - 0.7) / 0.3;
                        noise_filter.run(noise, burst, burst * 0.8) * 0.9 * pop
                    }
                }
                Sound::Tap { trills } => {
                    // The tongue taps: the voice dips quickly, `trills` times.
                    let taps = trills.max(1) as f32;
                    let dip = (t * taps * PI).sin().abs();
                    voiced_sample(&mut formants, [350.0, 1300.0, 2500.0], buzz) * (0.25 + 0.4 * dip)
                }
                Sound::Pause(_) => 0.0,
            };
            out.push(sample.clamp(-1.0, 1.0));
            t_all += 1.0 / RATE;
        }
    }
    // Normalize gently, so short and long phrases sound as loud.
    let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if peak > 0.0 {
        for s in &mut out {
            *s *= 0.8 / peak;
        }
    }
    out
}

fn voiced_sample(formants: &mut [Resonator; 3], f: [f32; 3], buzz: f32) -> f32 {
    let widths = [90.0, 120.0, 180.0];
    let gains = [1.0, 0.55, 0.25];
    let mut sum = 0.0;
    for i in 0..3 {
        // A smaller voice: everything a little higher.
        sum += formants[i].run(buzz, f[i] * 1.12, widths[i]) * gains[i] * 2.5;
    }
    sum
}

fn length(sound: &Sound) -> f32 {
    match *sound {
        Sound::Voiced { length, .. } | Sound::Hiss { length, .. } => length,
        Sound::Stop { .. } => 0.07,
        Sound::Tap { trills } => 0.03 + 0.03 * trills as f32,
        Sound::Pause(length) => length,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_is_spelled_as_it_sounds() {
        let s = sounds("queso", Lang::Es);
        assert_eq!(s.len(), 4, "qu is one sound: {s:?}");
        assert_eq!(sounds("hola", Lang::Es).len(), 3, "the h is silent");
        assert!(matches!(
            sounds("perro", Lang::Es)[2],
            Sound::Tap { trills: 3 }
        ));
        assert_eq!(sounds("gente", Lang::Es)[0], hiss(1800.0, 800.0, 0.35));
    }

    #[test]
    fn english_gets_a_fair_guess() {
        // "see" is s + one long i.
        assert_eq!(
            sounds("see", Lang::En),
            vec![hiss(5500.0, 2500.0, 0.45), vowel(I)]
        );
        // The final e of "hope" is silent.
        assert_eq!(sounds("hope", Lang::En).len(), 3);
        // But "the" keeps its vowel.
        assert_eq!(sounds("the", Lang::En).len(), 2);
    }

    #[test]
    fn speech_is_short_bounded_and_not_silent() {
        let samples = render("hola, soy mimo. ¿y tú?", Lang::Es, 190.0);
        let seconds = samples.len() as f32 / RATE;
        assert!((0.8..4.0).contains(&seconds), "{seconds}");
        assert!(samples.iter().all(|s| s.abs() <= 1.0));
        let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
        assert!(rms > 0.05, "rms {rms}");
        assert!(render("", Lang::En, 190.0).is_empty());
        assert!(render(&"a".repeat(1000), Lang::Es, 190.0).len() < (RATE * 20.0) as usize);
    }

    #[test]
    #[ignore = "writes a wav to listen to: cargo test speech_sample -- --ignored"]
    fn speech_sample() {
        let mut wav = Vec::new();
        let samples = render("hola, soy mimo. ¿quieres jugar?", Lang::Es, 190.0);
        let bytes = (samples.len() * 2) as u32;
        wav.extend(b"RIFF");
        wav.extend((36 + bytes).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend((RATE as u32).to_le_bytes());
        wav.extend((RATE as u32 * 2).to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(bytes.to_le_bytes());
        for s in samples {
            wav.extend(((s * 32000.0) as i16).to_le_bytes());
        }
        let path = std::env::temp_dir().join("mimo-speech.wav");
        std::fs::write(&path, wav).unwrap();
        println!("{}", path.display());
    }

    #[test]
    fn digits_are_read_out() {
        assert_eq!(spell_digits("r2", Lang::Es).trim(), "r dos");
    }

    #[test]
    fn pauses_merge() {
        let s = sounds("sí. ¿no?", Lang::Es);
        let pauses = s.iter().filter(|s| matches!(s, Sound::Pause(_))).count();
        assert_eq!(pauses, 2, "{s:?}");
    }
}
