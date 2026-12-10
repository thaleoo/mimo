//! MIMO's restrained palette, with a 256-color fallback for terminals that
//! do not advertise truecolor support.

use std::sync::OnceLock;

use ratatui::style::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// Linear mix towards `other` (`t = 0` keeps `self`).
    pub fn mix(self, other: Rgb, t: f32) -> Rgb {
        let t = t.clamp(0.0, 1.0);
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Rgb(m(self.0, other.0), m(self.1, other.1), m(self.2, other.2))
    }

    pub fn color(self) -> Color {
        if truecolor() {
            Color::Rgb(self.0, self.1, self.2)
        } else {
            Color::Indexed(ansi256(self))
        }
    }
}

/// Soft phosphor mint: MIMO's own color.
pub const EYE: Rgb = Rgb(126, 231, 214);
pub const GLINT: Rgb = Rgb(236, 255, 251);
pub const TEXT: Rgb = Rgb(196, 201, 209);
pub const DIM: Rgb = Rgb(112, 118, 130);
pub const FAINT: Rgb = Rgb(64, 69, 79);
/// The background MIMO assumes when fading things out.
pub const NIGHT: Rgb = Rgb(20, 22, 28);

fn truecolor() -> bool {
    static TRUECOLOR: OnceLock<bool> = OnceLock::new();
    *TRUECOLOR.get_or_init(|| {
        std::env::var("COLORTERM")
            .map(|v| v.contains("truecolor") || v.contains("24bit"))
            .unwrap_or(false)
    })
}

/// Nearest color in the xterm 256-color palette (6×6×6 cube or gray ramp).
fn ansi256(Rgb(r, g, b): Rgb) -> u8 {
    const STEPS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let nearest = |c: u8| {
        (0..6)
            .min_by_key(|&i| (STEPS[i] as i32 - c as i32).abs())
            .unwrap_or(0)
    };
    let (ri, gi, bi) = (nearest(r), nearest(g), nearest(b));
    let cube = Rgb(STEPS[ri], STEPS[gi], STEPS[bi]);

    let avg = (r as u16 + g as u16 + b as u16) / 3;
    let gray_index = ((avg.saturating_sub(8)) / 10).min(23) as u8;
    let gray_level = 8 + gray_index * 10;
    let gray = Rgb(gray_level, gray_level, gray_level);

    let distance = |c: Rgb| {
        let d = |a: u8, b: u8| (a as i32 - b as i32).pow(2);
        d(c.0, r) + d(c.1, g) + d(c.2, b)
    };
    if distance(gray) < distance(cube) {
        232 + gray_index
    } else {
        16 + 36 * ri as u8 + 6 * gi as u8 + bi as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mix_hits_both_ends() {
        assert_eq!(EYE.mix(NIGHT, 0.0), EYE);
        assert_eq!(EYE.mix(NIGHT, 1.0), NIGHT);
    }

    #[test]
    fn ansi_fallback_maps_pure_colors() {
        assert_eq!(ansi256(Rgb(0, 0, 0)), 16);
        assert_eq!(ansi256(Rgb(255, 255, 255)), 231);
        assert_eq!(ansi256(Rgb(255, 0, 0)), 196);
        // A mid gray lands on the gray ramp, not the cube.
        assert!(ansi256(Rgb(128, 128, 128)) >= 232);
    }
}
