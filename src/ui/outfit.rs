//! MIMO's wardrobe: hats, scarves, a coat, glasses and helmets, drawn
//! around its eyes. MIMO is only eyes, so everything hangs off an imagined
//! head that follows its gaze.
//!
//! What it wears is set for each frame with [`wear`]; `draw_face` puts it
//! on, in two layers (behind and in front of the eyes).

use std::cell::Cell;
use std::f32::consts::{PI, TAU};

use super::canvas::PixelCanvas;
use super::eyes::Face;
use super::palette::{NIGHT, Rgb};
use crate::anim::chance;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hat {
    Beanie,
    Topper,
    Party,
    Crown,
    Chef,
    Cap,
    Bow,
    /// A sou'wester, for the rain.
    Sou,
    Nightcap,
    Headphones,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Neck {
    Scarf,
    BowTie,
    /// A coat collar with buttons (and the hint of a body).
    Coat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eyewear {
    Glasses,
    Monocle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Helmet {
    Astronaut,
    Diver,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outfit {
    pub hat: Option<Hat>,
    pub neck: Option<Neck>,
    pub eyewear: Option<Eyewear>,
    pub helmet: Option<Helmet>,
    /// Main colors of the hat and of what goes around the neck.
    pub hat_color: Option<Rgb>,
    pub neck_color: Option<Rgb>,
}

/// Cheerful wool and felt colors.
const COLORS: [Rgb; 7] = [
    Rgb(214, 86, 86),
    Rgb(232, 176, 74),
    Rgb(96, 168, 140),
    Rgb(120, 140, 214),
    Rgb(176, 112, 196),
    Rgb(226, 132, 164),
    Rgb(200, 200, 206),
];

const GOLD: Rgb = Rgb(240, 200, 96);
const BRASS: Rgb = Rgb(196, 146, 70);
const WHITE: Rgb = Rgb(236, 236, 240);
const DARK: Rgb = Rgb(36, 36, 44);
const RAIN_YELLOW: Rgb = Rgb(240, 204, 72);
const STEEL: Rgb = Rgb(190, 196, 206);
const COAT: Rgb = Rgb(150, 104, 76);

fn any_color() -> Rgb {
    COLORS[fastrand::usize(..COLORS.len())]
}

impl Outfit {
    pub const NONE: Outfit = Outfit {
        hat: None,
        neck: None,
        eyewear: None,
        helmet: None,
        hat_color: None,
        neck_color: None,
    };

    pub fn helmet(helmet: Helmet) -> Outfit {
        Outfit {
            helmet: Some(helmet),
            ..Outfit::NONE
        }
    }

    #[cfg(test)]
    fn hat(hat: Hat) -> Outfit {
        Outfit {
            hat: Some(hat),
            hat_color: Some(any_color()),
            ..Outfit::NONE
        }
    }

    /// A woolly hat and a scarf, for snow and cold nights.
    pub fn winter() -> Outfit {
        Outfit {
            hat: Some(Hat::Beanie),
            neck: Some(Neck::Scarf),
            hat_color: Some(COLORS[0]),
            neck_color: Some(COLORS[1]),
            ..Outfit::NONE
        }
    }

    /// Something to wear at home: a random mix, never a helmet.
    pub fn random() -> Outfit {
        const HATS: [Hat; 7] = [
            Hat::Beanie,
            Hat::Topper,
            Hat::Party,
            Hat::Crown,
            Hat::Chef,
            Hat::Cap,
            Hat::Bow,
        ];
        const NECKS: [Neck; 3] = [Neck::Scarf, Neck::BowTie, Neck::Coat];
        let mut outfit = Outfit {
            hat: chance(0.8).then(|| HATS[fastrand::usize(..HATS.len())]),
            neck: chance(0.5).then(|| NECKS[fastrand::usize(..NECKS.len())]),
            eyewear: chance(0.2).then(|| {
                if chance(0.7) {
                    Eyewear::Glasses
                } else {
                    Eyewear::Monocle
                }
            }),
            helmet: None,
            hat_color: Some(any_color()),
            neck_color: Some(any_color()),
        };
        if outfit.is_bare() {
            outfit.hat = Some(Hat::Beanie);
        }
        outfit
    }

    pub fn is_bare(&self) -> bool {
        self.hat.is_none() && self.neck.is_none() && self.eyewear.is_none() && self.helmet.is_none()
    }

    /// The same, with another hat on.
    pub fn with_hat(self, hat: Hat) -> Outfit {
        Outfit {
            hat: Some(hat),
            hat_color: self.hat_color.or(Some(COLORS[3])),
            ..self
        }
    }
}

thread_local! {
    static WORN: Cell<Outfit> = const { Cell::new(Outfit::NONE) };
}

/// What MIMO wears in what is drawn next.
pub fn wear(outfit: Outfit) {
    WORN.with(|w| w.set(outfit));
}

pub fn worn() -> Outfit {
    WORN.with(Cell::get)
}

/// The imagined head: where the hat sits, where the neck is, how wide.
struct Head {
    x: f32,
    top: f32,
    bottom: f32,
    /// Half its width.
    half: f32,
    /// The unit everything scales by (an eye's half height).
    unit: f32,
    mid_y: f32,
}

fn head(face: &Face, gaze: (f32, f32)) -> Head {
    let x = face.center.0 + gaze.0 * face.reach.0;
    let mid_y = face.center.1 + gaze.1 * face.reach.1;
    Head {
        x,
        top: mid_y - face.half.1 - 1.0,
        bottom: mid_y + face.half.1 + 1.0,
        half: face.spacing / 2.0 + face.half.0 * 1.15,
        unit: face.half.1,
        mid_y,
    }
}

/// Too small to dress: it would just be noise.
fn too_small(face: &Face) -> bool {
    face.half.1 < 2.0 || face.half.0 < 1.5
}

fn fill_rect(canvas: &mut PixelCanvas, x0: f32, y0: f32, x1: f32, y1: f32, color: Rgb) {
    for y in y0.round() as i32..y1.round() as i32 {
        for x in x0.round() as i32..x1.round() as i32 {
            canvas.set(x, y, color);
        }
    }
}

fn ring(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    r: f32,
    width: f32,
    color: Rgb,
    skip: impl Fn(f32) -> bool,
) {
    let steps = (r * 10.0) as usize + 12;
    for w in 0..width.ceil().max(1.0) as usize {
        let rr = r - w as f32 * 0.9;
        for i in 0..steps {
            let a = i as f32 / steps as f32 * TAU;
            if skip(a) {
                continue;
            }
            canvas.set(
                (cx + a.cos() * rr).round() as i32,
                (cy + a.sin() * rr).round() as i32,
                color,
            );
        }
    }
}

/// The layer behind the eyes: helmet glass and the coat.
pub fn draw_behind(canvas: &mut PixelCanvas, face: &Face, gaze: (f32, f32)) {
    let outfit = worn();
    if outfit.is_bare() || too_small(face) {
        return;
    }
    let head = head(face, gaze);
    if let Some(helmet) = outfit.helmet {
        // Tinted glass, faint, over whatever is behind MIMO.
        let r = head.half * 1.3;
        let tint = match helmet {
            Helmet::Astronaut => Rgb(150, 190, 230),
            Helmet::Diver => Rgb(110, 190, 170),
        };
        for y in (head.mid_y - r) as i32..=(head.mid_y + r) as i32 {
            for x in (head.x - r) as i32..=(head.x + r) as i32 {
                let (dx, dy) = (x as f32 + 0.5 - head.x, y as f32 + 0.5 - head.mid_y);
                if dx * dx + dy * dy <= r * r {
                    let under = canvas.get(x, y).unwrap_or(NIGHT);
                    canvas.set(x, y, under.mix(tint, 0.12));
                }
            }
        }
    }
    if outfit.neck == Some(Neck::Coat) {
        let color = COAT;
        let top = head.bottom + head.unit * 0.2;
        let height = head.unit * 1.6;
        for i in 0..height.ceil() as i32 {
            let y = top + i as f32;
            // Shoulders widen as they go down.
            let half = head.half * (0.55 + 0.5 * (i as f32 / height).sqrt());
            fill_rect(
                canvas,
                head.x - half,
                y,
                head.x + half,
                y + 1.0,
                color.mix(NIGHT, 0.1 + 0.25 * (i as f32 / height)),
            );
        }
        // Lapels: a dark V, and buttons down the middle.
        for i in 0..(height * 0.7) as i32 {
            let y = (top + i as f32) as i32;
            let spread = i as f32 * 0.45;
            canvas.set((head.x - spread) as i32, y, color.mix(NIGHT, 0.55));
            canvas.set((head.x + spread) as i32, y, color.mix(NIGHT, 0.55));
        }
        let mut y = top + height * 0.45;
        while y < top + height - 0.5 {
            canvas.set(head.x as i32, y as i32, GOLD);
            y += (head.unit * 0.5).max(2.0);
        }
    }
}

/// The layer in front of the eyes: hats, scarves, glasses, helmet rims.
pub fn draw_front(canvas: &mut PixelCanvas, face: &Face, gaze: (f32, f32)) {
    let outfit = worn();
    if outfit.is_bare() || too_small(face) {
        return;
    }
    let head = head(face, gaze);
    let hat_color = outfit.hat_color.unwrap_or(COLORS[0]);
    let neck_color = outfit.neck_color.unwrap_or(COLORS[1]);

    if let Some(eyewear) = outfit.eyewear {
        let r = face.half.0.max(face.half.1) + 1.2;
        let left = face.eye_center(crate::mimo::LEFT, gaze);
        let right = face.eye_center(crate::mimo::RIGHT, gaze);
        match eyewear {
            Eyewear::Glasses => {
                ring(canvas, left.0, left.1, r, 1.0, DARK, |_| false);
                ring(canvas, right.0, right.1, r, 1.0, DARK, |_| false);
                fill_rect(
                    canvas,
                    left.0 + r - 0.5,
                    left.1 - 1.0,
                    right.0 - r + 0.5,
                    left.1,
                    DARK,
                );
            }
            Eyewear::Monocle => {
                ring(canvas, right.0, right.1, r, 1.0, GOLD, |_| false);
                // The chain hangs from the bottom of the rim.
                for i in 0..(face.half.1 * 1.5) as i32 {
                    let x = right.0 + r * 0.6 + (i as f32 * 0.35).sin();
                    canvas.set(
                        x as i32,
                        (right.1 + r + i as f32) as i32,
                        GOLD.mix(NIGHT, 0.3),
                    );
                }
            }
        }
    }

    if let Some(neck) = outfit.neck {
        let y = head.bottom + head.unit * 0.15;
        match neck {
            Neck::Scarf => {
                let thick = (head.unit * 0.55).max(2.0);
                let half = head.half * 0.95;
                for row in 0..thick.ceil() as i32 {
                    for x in (head.x - half) as i32..(head.x + half) as i32 {
                        // Stripes every few pixels.
                        let stripe = ((x as f32 - head.x).abs() / 3.0) as i32 % 2 == 0;
                        let color = if stripe {
                            neck_color
                        } else {
                            neck_color.mix(WHITE, 0.45)
                        };
                        canvas.set(x, (y + row as f32) as i32, color);
                    }
                }
                // A tail hanging down on one side, with a fringe.
                let tx = head.x + half * 0.55;
                let length = head.unit * 1.4;
                for i in 0..length as i32 {
                    let color = if i % 4 < 2 {
                        neck_color
                    } else {
                        neck_color.mix(WHITE, 0.45)
                    };
                    fill_rect(
                        canvas,
                        tx,
                        y + thick + i as f32,
                        tx + thick,
                        y + thick + i as f32 + 1.0,
                        color,
                    );
                }
            }
            Neck::BowTie => {
                let s = (head.unit * 0.45).max(1.5);
                for i in 0..=(s as i32) {
                    let spread = s - i as f32;
                    fill_rect(
                        canvas,
                        head.x - s * 1.6 + i as f32,
                        y + spread * 0.5 - s * 0.5,
                        head.x - s * 1.6 + i as f32 + 1.0,
                        y - spread * 0.5 + s * 0.5 + 1.0,
                        neck_color,
                    );
                    fill_rect(
                        canvas,
                        head.x + s * 1.6 - i as f32 - 1.0,
                        y + spread * 0.5 - s * 0.5,
                        head.x + s * 1.6 - i as f32,
                        y - spread * 0.5 + s * 0.5 + 1.0,
                        neck_color,
                    );
                }
                fill_rect(
                    canvas,
                    head.x - 1.0,
                    y - 0.5,
                    head.x + 1.0,
                    y + 1.5,
                    neck_color.mix(NIGHT, 0.3),
                );
            }
            Neck::Coat => {
                // A collar turned up around the neck (the rest is behind).
                let half = head.half * 0.6;
                fill_rect(
                    canvas,
                    head.x - half,
                    y,
                    head.x + half,
                    y + (head.unit * 0.35).max(1.0),
                    COAT.mix(WHITE, 0.15),
                );
            }
        }
    }

    if let Some(hat) = outfit.hat {
        draw_hat(canvas, &head, hat, hat_color);
    }

    if let Some(helmet) = outfit.helmet {
        let r = head.half * 1.3;
        match helmet {
            Helmet::Astronaut => {
                ring(canvas, head.x, head.mid_y, r, 1.0, STEEL, |_| false);
                // A curved glint on the glass, top left.
                ring(
                    canvas,
                    head.x,
                    head.mid_y,
                    r - 2.0,
                    1.0,
                    WHITE.mix(NIGHT, 0.3),
                    |a| !(PI * 1.1..PI * 1.45).contains(&a),
                );
                // The collar where the helmet meets the suit.
                let y = head.mid_y + r * 0.92;
                fill_rect(
                    canvas,
                    head.x - r * 0.55,
                    y,
                    head.x + r * 0.55,
                    y + (head.unit * 0.5).max(2.0),
                    STEEL.mix(NIGHT, 0.2),
                );
                // A little antenna with a light.
                let top = head.mid_y - r;
                for i in 0..(head.unit * 0.8) as i32 {
                    canvas.set((head.x + r * 0.35) as i32, (top - i as f32) as i32, STEEL);
                }
                canvas.set(
                    (head.x + r * 0.35) as i32,
                    (top - head.unit * 0.8) as i32,
                    Rgb(240, 90, 90),
                );
            }
            Helmet::Diver => {
                ring(
                    canvas,
                    head.x,
                    head.mid_y,
                    r,
                    (head.unit * 0.35).max(2.0),
                    BRASS,
                    |_| false,
                );
                // Bolts around the porthole.
                for k in 0..8 {
                    let a = k as f32 / 8.0 * TAU + PI / 8.0;
                    let rr = r - (head.unit * 0.18).max(1.0);
                    canvas.set(
                        (head.x + a.cos() * rr).round() as i32,
                        (head.mid_y + a.sin() * rr).round() as i32,
                        GOLD.mix(WHITE, 0.3),
                    );
                }
                // The heavy collar below.
                let y = head.mid_y + r * 0.95;
                fill_rect(
                    canvas,
                    head.x - r * 0.75,
                    y,
                    head.x + r * 0.75,
                    y + (head.unit * 0.6).max(2.0),
                    BRASS.mix(NIGHT, 0.15),
                );
            }
        }
    }
}

fn draw_hat(canvas: &mut PixelCanvas, head: &Head, hat: Hat, color: Rgb) {
    // Tall hats shrink to fit the room above the head.
    let u = head.unit.min((head.top - 1.0).max(1.5) / 2.0);
    let base = head.top;
    let x = head.x;
    let w = head.half;
    match hat {
        Hat::Beanie => {
            let height = u * 1.1;
            for i in 0..height.ceil() as i32 {
                let t = i as f32 / height;
                let half = w * 0.95 * (1.0 - t * t).sqrt().max(0.25);
                let y = base - i as f32;
                fill_rect(
                    canvas,
                    x - half,
                    y - 1.0,
                    x + half,
                    y,
                    color.mix(NIGHT, 0.12 * t),
                );
            }
            // The folded cuff, a shade darker.
            fill_rect(
                canvas,
                x - w,
                base - (u * 0.35).max(1.0),
                x + w,
                base + 0.5,
                color.mix(NIGHT, 0.25),
            );
            canvas.fill_circle(
                x,
                base - height - u * 0.15,
                (u * 0.3).max(1.0),
                color.mix(WHITE, 0.55),
            );
        }
        Hat::Topper => {
            fill_rect(
                canvas,
                x - w * 1.05,
                base - 1.0,
                x + w * 1.05,
                base + 0.5,
                DARK,
            );
            let crown = u * 1.6;
            fill_rect(
                canvas,
                x - w * 0.6,
                base - crown,
                x + w * 0.6,
                base - 1.0,
                DARK,
            );
            fill_rect(
                canvas,
                x - w * 0.6,
                base - (u * 0.5).max(2.0),
                x + w * 0.6,
                base - 1.0,
                color,
            );
        }
        Hat::Party => {
            let height = u * 1.9;
            for i in 0..height.ceil() as i32 {
                let t = i as f32 / height;
                let half = w * 0.45 * (1.0 - t);
                let stripe = (i / 2) % 2 == 0;
                let c = if stripe { color } else { color.mix(WHITE, 0.5) };
                // Worn at a tilt: it leans as it goes up.
                let lean = t * w * 0.25;
                fill_rect(
                    canvas,
                    x - half + lean,
                    base - i as f32 - 1.0,
                    x + half + lean + 0.5,
                    base - i as f32,
                    c,
                );
            }
            canvas.fill_circle(x + w * 0.25, base - height - 0.5, (u * 0.25).max(1.0), GOLD);
        }
        Hat::Crown => {
            let height = u * 0.9;
            fill_rect(
                canvas,
                x - w * 0.7,
                base - height * 0.45,
                x + w * 0.7,
                base + 0.5,
                GOLD,
            );
            for k in [-1.0f32, 0.0, 1.0] {
                let px = x + k * w * 0.55;
                for i in 0..(height * 0.6) as i32 {
                    let half = (height * 0.6 - i as f32) * 0.35;
                    fill_rect(
                        canvas,
                        px - half,
                        base - height * 0.45 - i as f32 - 1.0,
                        px + half + 1.0,
                        base - height * 0.45 - i as f32,
                        GOLD,
                    );
                }
                canvas.set(px as i32, (base - height * 0.2) as i32, Rgb(214, 86, 86));
            }
        }
        Hat::Chef => {
            fill_rect(
                canvas,
                x - w * 0.6,
                base - u * 0.5,
                x + w * 0.6,
                base + 0.5,
                WHITE.mix(NIGHT, 0.1),
            );
            for k in [-0.4f32, 0.0, 0.4] {
                canvas.fill_circle(x + k * w, base - u * 1.05, u * 0.55, WHITE);
            }
        }
        Hat::Cap => {
            for i in 0..(u * 0.9).ceil() as i32 {
                let t = i as f32 / (u * 0.9);
                let half = w * 0.85 * (1.0 - t * t).sqrt().max(0.3);
                fill_rect(
                    canvas,
                    x - half,
                    base - i as f32 - 1.0,
                    x + half,
                    base - i as f32,
                    color,
                );
            }
            // The visor sticks out to one side.
            fill_rect(
                canvas,
                x + w * 0.4,
                base - 1.0,
                x + w * 1.45,
                base + 0.5,
                color.mix(NIGHT, 0.3),
            );
            canvas.set(x as i32, (base - u * 0.9) as i32, color.mix(WHITE, 0.5));
        }
        Hat::Bow => {
            let s = (u * 0.5).max(1.5);
            let bx = x + w * 0.55;
            let by = base - s * 0.6;
            canvas.fill_circle(bx - s, by, s, color);
            canvas.fill_circle(bx + s, by, s, color);
            canvas.fill_circle(bx, by, s * 0.45, color.mix(NIGHT, 0.3));
        }
        Hat::Sou => {
            // A sou'wester: a round crown and a wide brim, longer at the back.
            for i in 0..(u * 0.9).ceil() as i32 {
                let t = i as f32 / (u * 0.9);
                let half = w * 0.7 * (1.0 - t * t).sqrt().max(0.3);
                fill_rect(
                    canvas,
                    x - half,
                    base - i as f32 - 1.0,
                    x + half,
                    base - i as f32,
                    RAIN_YELLOW,
                );
            }
            for i in 0..(w * 1.25) as i32 {
                let droop = (i as f32 / w).powi(2) * u * 0.25;
                canvas.set(
                    (x - i as f32) as i32,
                    (base + droop) as i32,
                    RAIN_YELLOW.mix(NIGHT, 0.15),
                );
                canvas.set(
                    (x + i as f32) as i32,
                    (base + droop) as i32,
                    RAIN_YELLOW.mix(NIGHT, 0.15),
                );
            }
        }
        Hat::Nightcap => {
            // A long cone that rises, then flops over to one side.
            let up = u * 1.9;
            let steps = (up * 3.0) as i32 + 6;
            let mut tip = (x, base);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let px = x + w * 1.05 * t * t;
                let py = base - 1.0 - up * (t * 2.2).sin() / 2.2f32.sin().max(0.8) * 0.85;
                let half = w * 0.72 * (1.0 - t) + 0.6;
                let c = if (i / 4) % 2 == 0 {
                    color
                } else {
                    color.mix(WHITE, 0.6)
                };
                fill_rect(canvas, px - half, py - 0.5, px + half, py + 1.0, c);
                tip = (px, py);
            }
            canvas.fill_circle(tip.0 + 0.5, tip.1 + 1.0, (u * 0.3).max(1.0), WHITE);
            // The white band around the bottom.
            fill_rect(
                canvas,
                x - w * 0.8,
                base - (u * 0.35).max(1.0),
                x + w * 0.8,
                base + 0.5,
                WHITE.mix(NIGHT, 0.1),
            );
        }
        Hat::Headphones => {
            // A band over the top and a cup on each side.
            ring(
                canvas,
                x,
                head.mid_y,
                w * 1.05,
                1.0,
                DARK.mix(WHITE, 0.25),
                |a| !(PI * 1.08..PI * 1.92).contains(&a),
            );
            for side in [-1.0f32, 1.0] {
                let cx = x + side * w * 1.05;
                fill_rect(
                    canvas,
                    cx - u * 0.35,
                    head.mid_y - u * 0.6,
                    cx + u * 0.35,
                    head.mid_y + u * 0.6,
                    color,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(canvas: &PixelCanvas) -> usize {
        let mut n = 0;
        for y in 0..canvas.height() as i32 {
            for x in 0..canvas.width() as i32 {
                n += canvas.get(x, y).is_some() as usize;
            }
        }
        n
    }

    #[test]
    fn every_piece_draws_something_and_nothing_draws_nothing() {
        let hats = [
            Hat::Beanie,
            Hat::Topper,
            Hat::Party,
            Hat::Crown,
            Hat::Chef,
            Hat::Cap,
            Hat::Bow,
            Hat::Sou,
            Hat::Nightcap,
            Hat::Headphones,
        ];
        let face = Face::fit(80.0, 44.0, 0.2);
        let mut outfits: Vec<Outfit> = hats.iter().map(|&h| Outfit::hat(h)).collect();
        for neck in [Neck::Scarf, Neck::BowTie, Neck::Coat] {
            outfits.push(Outfit {
                neck: Some(neck),
                ..Outfit::NONE
            });
        }
        for eyewear in [Eyewear::Glasses, Eyewear::Monocle] {
            outfits.push(Outfit {
                eyewear: Some(eyewear),
                ..Outfit::NONE
            });
        }
        outfits.push(Outfit::helmet(Helmet::Astronaut));
        outfits.push(Outfit::helmet(Helmet::Diver));
        for outfit in outfits {
            wear(outfit);
            let mut canvas = PixelCanvas::new(80, 22);
            draw_behind(&mut canvas, &face, (0.3, -0.2));
            draw_front(&mut canvas, &face, (0.3, -0.2));
            assert!(lit(&canvas) > 5, "{outfit:?}");
        }
        wear(Outfit::NONE);
        let mut canvas = PixelCanvas::new(80, 22);
        draw_behind(&mut canvas, &face, (0.0, 0.0));
        draw_front(&mut canvas, &face, (0.0, 0.0));
        assert_eq!(lit(&canvas), 0);
    }

    #[test]
    fn tiny_faces_go_undressed_and_edges_are_safe() {
        wear(Outfit::winter().with_hat(Hat::Party));
        let tiny = Face::fit(10.0, 6.0, 0.1);
        let mut canvas = PixelCanvas::new(10, 3);
        draw_front(&mut canvas, &tiny, (0.0, 0.0));
        assert_eq!(lit(&canvas), 0);
        // A big face hanging off the canvas must not panic.
        let mut big = Face::fit(80.0, 44.0, 0.3);
        big.center = (2.0, 2.0);
        let mut canvas = PixelCanvas::new(20, 10);
        draw_behind(&mut canvas, &big, (1.0, 1.0));
        draw_front(&mut canvas, &big, (-1.0, -1.0));
        wear(Outfit::NONE);
    }

    #[test]
    fn random_outfits_are_never_bare_nor_helmets() {
        for _ in 0..200 {
            let outfit = Outfit::random();
            assert!(!outfit.is_bare());
            assert!(outfit.helmet.is_none());
        }
    }
}
