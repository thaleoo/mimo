//! Night sky: MIMO sits on a hill under the stars. The Milky Way crosses the
//! sky, a crescent moon glows, a cabin far away keeps a window lit, a
//! satellite drifts by now and then, and when a shooting star crosses MIMO
//! follows it and closes its eyes to make a wish.

use super::World;
use crate::anim::{chance, random, sign};
use crate::mimo::Mimo;
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{self, Face};
use crate::ui::noise::fbm;
use crate::ui::palette::{EYE, GLINT, NIGHT, Rgb};

const SKY_TOP: Rgb = Rgb(9, 11, 22);
const SKY_LOW: Rgb = Rgb(36, 40, 74);
const MILKY: Rgb = Rgb(120, 122, 160);
const MOON: Rgb = Rgb(238, 232, 206);
const FAR_HILL: Rgb = Rgb(17, 19, 32);
const NEAR_HILL: Rgb = Rgb(8, 9, 13);
const RIM: Rgb = Rgb(48, 54, 82);
const WINDOW: Rgb = Rgb(255, 196, 110);
const STAR_COLORS: [Rgb; 4] = [
    Rgb(220, 226, 240),
    Rgb(190, 210, 255),
    Rgb(255, 230, 200),
    Rgb(255, 210, 180),
];

struct Star {
    /// Position as a fraction of the stage, so resizing keeps the sky.
    pos: (f32, f32),
    phase: f32,
    speed: f32,
    brightness: f32,
    color: Rgb,
}

struct Shooting {
    pos: (f32, f32),
    velocity: (f32, f32),
    /// Seconds left before it burns out.
    life: f32,
}

/// A satellite crossing slowly: start, end (fractions) and progress.
struct Satellite {
    from: (f32, f32),
    to: (f32, f32),
    t: f32,
}

pub struct Night {
    size: (f32, f32),
    stars: Vec<Star>,
    shooting: Option<Shooting>,
    next_shooting: f32,
    satellite: Option<Satellite>,
    next_satellite: f32,
    /// Phases that shape the hills, and where the cabin and trees stand.
    hills: [f32; 4],
    cabin: f32,
    trees: Vec<f32>,
    seed: u32,
    clock: f32,
}

impl Default for Night {
    fn default() -> Self {
        let band = |x: f32| 0.12 + x * 0.45;
        let stars = (0..170)
            .map(|i| {
                // A third of the stars crowd around the Milky Way.
                let x = fastrand::f32();
                let y = if i % 3 == 0 {
                    (band(x) + random(-0.08, 0.08)).clamp(0.0, 1.0)
                } else {
                    fastrand::f32() * 0.8
                };
                Star {
                    pos: (x, y),
                    phase: random(0.0, std::f32::consts::TAU),
                    speed: random(0.4, 2.0),
                    brightness: if chance(0.12) { 1.0 } else { random(0.2, 0.6) },
                    color: STAR_COLORS[fastrand::usize(..STAR_COLORS.len())],
                }
            })
            .collect();
        Self {
            size: (0.0, 0.0),
            stars,
            shooting: None,
            next_shooting: random(4.0, 9.0),
            satellite: None,
            next_satellite: random(8.0, 20.0),
            hills: [0.0; 4].map(|_| random(0.0, std::f32::consts::TAU)),
            cabin: random(0.62, 0.9),
            trees: (0..fastrand::usize(3..7))
                .map(|_| random(0.0, 1.0))
                .collect(),
            seed: fastrand::u32(..),
            clock: 0.0,
        }
    }
}

impl Night {
    /// Top of the near hill (where MIMO sits) at pixel column `x`.
    fn near_hill(&self, x: f32) -> f32 {
        let (_, h) = self.size;
        let [a, b, ..] = self.hills;
        h * 0.85 + ((x * 0.06 + a).sin() * 0.4 + (x * 0.025 + b).sin()) * h * 0.045
    }

    /// Top of the far hills.
    fn far_hill(&self, x: f32) -> f32 {
        let (_, h) = self.size;
        let [.., c, d] = self.hills;
        h * 0.72 + ((x * 0.05 + c).sin() * 0.5 + (x * 0.017 + d).sin()) * h * 0.08
    }

    fn face(&self) -> Face {
        let (w, h) = self.size;
        let mut face = Face::fit(w, h, 0.12);
        let x = w * 0.3;
        face.center = (x, self.near_hill(x) - face.half.1 * 1.05);
        face
    }

    pub fn update(&mut self, dt: f32, world: World) {
        if world.size != self.size {
            self.size = world.size;
            self.shooting = None;
        }
        self.clock += dt;
        let (w, h) = self.size;
        let face = self.face();

        self.next_shooting -= dt;
        if self.next_shooting <= 0.0 && self.shooting.is_none() {
            self.next_shooting = random(10.0, 25.0);
            let dir = sign();
            let speed = w.max(40.0) * random(0.6, 0.9);
            let x = if dir > 0.0 {
                random(0.0, w * 0.4)
            } else {
                random(w * 0.6, w)
            };
            self.shooting = Some(Shooting {
                pos: (x, random(0.0, h * 0.25)),
                velocity: (dir * speed, speed * random(0.25, 0.4)),
                life: random(0.8, 1.2),
            });
        }

        self.next_satellite -= dt;
        if self.next_satellite <= 0.0 && self.satellite.is_none() {
            self.next_satellite = random(25.0, 60.0);
            let left = chance(0.5);
            let (a, b) = (random(0.05, 0.4), random(0.05, 0.4));
            self.satellite = Some(Satellite {
                from: (if left { -0.02 } else { 1.02 }, a),
                to: (if left { 1.02 } else { -0.02 }, b),
                t: 0.0,
            });
        }
        if let Some(satellite) = &mut self.satellite {
            satellite.t += dt / 18.0;
            if satellite.t >= 1.0 {
                self.satellite = None;
            }
        }

        if let Some(star) = &mut self.shooting {
            star.pos.0 += star.velocity.0 * dt;
            star.pos.1 += star.velocity.1 * dt;
            star.life -= dt;
            let (gx, gy) = face.gaze_toward(star.pos);
            world.personality.look_now(world.mimo, gx, gy, 0.4);
            if star.life <= 0.0 {
                self.shooting = None;
                if !world.personality.is_asleep() {
                    world.personality.on_wish(world.mimo);
                }
            }
        }
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        let (w, h) = (canvas.width(), canvas.height());
        let band = |x: f32| (0.12 + x / w.max(1.0) * 0.45) * h;

        // The sky: darker overhead, a little lighter near the hills, with
        // the Milky Way's haze across it.
        for py in 0..h as i32 {
            for px in 0..w as i32 {
                let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
                if y >= self.far_hill(x) {
                    continue;
                }
                let depth = (y / h).powf(1.6);
                let mut sky = SKY_TOP.mix(SKY_LOW, depth);
                let off = (y - band(x)) / (h * 0.13);
                let haze = (-off * off).exp();
                if haze > 0.05 {
                    let clouds = fbm([x / w * 7.0, y / h * 5.0, 0.0], 4, self.seed);
                    sky = sky.mix(MILKY, haze * ((clouds - 0.35) * 0.9).clamp(0.0, 0.32));
                }
                canvas.set(px, py, sky);
            }
        }

        for star in &self.stars {
            let (x, y) = (star.pos.0 * w, star.pos.1 * h);
            if y >= self.far_hill(x) - 1.0 {
                continue;
            }
            let twinkle = 0.5 + 0.5 * (self.clock * star.speed + star.phase).sin();
            let light = star.brightness * (0.45 + 0.55 * twinkle);
            let under = canvas.get(x as i32, y as i32).unwrap_or(NIGHT);
            canvas.set(x as i32, y as i32, under.mix(star.color, light));
        }

        self.draw_moon(canvas, (w * 0.84, h * 0.16), (h * 0.075).clamp(2.5, 6.0));

        if let Some(satellite) = &self.satellite {
            let x = (satellite.from.0 + (satellite.to.0 - satellite.from.0) * satellite.t) * w;
            let y = (satellite.from.1 + (satellite.to.1 - satellite.from.1) * satellite.t) * h;
            let under = canvas.get(x as i32, y as i32).unwrap_or(NIGHT);
            canvas.set(x as i32, y as i32, under.mix(GLINT, 0.7));
        }

        if let Some(star) = &self.shooting {
            // A bright head and a tail that fades behind it.
            let speed = star.velocity.0.hypot(star.velocity.1).max(1.0);
            let (ux, uy) = (star.velocity.0 / speed, star.velocity.1 / speed);
            for i in 0..10 {
                let back = i as f32 * 1.2;
                let (px, py) = (
                    (star.pos.0 - ux * back) as i32,
                    (star.pos.1 - uy * back) as i32,
                );
                let under = canvas.get(px, py).unwrap_or(NIGHT);
                canvas.set(px, py, under.mix(GLINT, 1.0 - i as f32 / 10.0));
            }
        }

        self.draw_hills(canvas);
        eyes::draw_face(canvas, &self.face(), mimo, EYE)
    }

    fn draw_moon(&self, canvas: &mut PixelCanvas, center: (f32, f32), r: f32) {
        let (mx, my) = center;
        let halo = r * 3.0;
        for py in (my - halo) as i32..=(my + halo) as i32 {
            for px in (mx - halo) as i32..=(mx + halo) as i32 {
                let (dx, dy) = (px as f32 + 0.5 - mx, py as f32 + 0.5 - my);
                let d = dx.hypot(dy);
                let under = canvas.get(px, py).unwrap_or(NIGHT);
                if d <= r {
                    // A crescent: the disc minus a shifted one, the dark part
                    // faintly visible (earthshine).
                    let (sx, sy) = (dx - r * 0.5, dy - r * 0.18);
                    let lit = sx.hypot(sy) > r;
                    let color = if lit { MOON } else { under.mix(MOON, 0.12) };
                    canvas.set(px, py, color);
                } else if d < halo {
                    let glow = (1.0 - (d - r) / (halo - r)).powi(2) * 0.22;
                    canvas.set(px, py, under.mix(MOON, glow));
                }
            }
        }
    }

    fn draw_hills(&self, canvas: &mut PixelCanvas) {
        let (w, h) = (canvas.width(), canvas.height());
        for px in 0..w as i32 {
            let x = px as f32 + 0.5;
            let (far, near) = (self.far_hill(x), self.near_hill(x));
            for py in far.round() as i32..h as i32 {
                let color = if (py as f32) < near.round() {
                    FAR_HILL
                } else if py == near.round() as i32 {
                    // Moonlight catches the top of the near hill.
                    NEAR_HILL.mix(RIM, 0.6)
                } else {
                    NEAR_HILL
                };
                canvas.set(px, py, color);
            }
        }

        // A cabin on the far hills, with a window that stays lit.
        let cx = self.cabin * w;
        let base = self.far_hill(cx).round();
        let size = (h * 0.035).clamp(2.0, 4.0);
        for dy in 0..size as i32 {
            for dx in -(size as i32)..=size as i32 {
                canvas.set(cx as i32 + dx, base as i32 - 1 - dy, NEAR_HILL);
            }
        }
        for i in 0..=size as i32 {
            for dx in -(size as i32 + 1 - i)..=(size as i32 + 1 - i) {
                canvas.set(cx as i32 + dx, base as i32 - size as i32 - 1 - i, NEAR_HILL);
            }
        }
        let flicker = 0.85 + 0.15 * (self.clock * 2.3).sin() * (self.clock * 0.7).sin();
        canvas.set(
            cx as i32 + 1,
            base as i32 - 2,
            NEAR_HILL.mix(WINDOW, flicker),
        );

        // Pines on the near hill, away from MIMO.
        let mimo_x = w * 0.3;
        for &t in &self.trees {
            let tx = t * w;
            if (tx - mimo_x).abs() < w * 0.12 {
                continue;
            }
            let ground = self.near_hill(tx);
            let height = (h * 0.24).clamp(7.0, 20.0) * (0.75 + 0.25 * t);
            for i in 0..height as i32 {
                // Tiers of branches, narrowing towards the top.
                let up = i as f32 / height;
                let tier = 1.0 - ((up * 3.0).fract() * 0.45);
                let half = ((1.0 - up) * height * 0.38 * tier).max(0.5);
                for dx in -(half as i32)..=half as i32 {
                    canvas.set(tx as i32 + dx, (ground - i as f32) as i32, NEAR_HILL);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::personality::Personality;

    #[test]
    fn a_shooting_star_crosses_and_mimo_makes_a_wish() {
        fastrand::seed(1);
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut night = Night::default();
        let mut saw_star = false;
        let mut wished = false;
        for _ in 0..(40 * 30) {
            night.update(
                1.0 / 30.0,
                World {
                    mimo: &mut mimo,
                    personality: &mut p,
                    size: (80.0, 44.0),
                },
            );
            p.update(1.0 / 30.0, &mut mimo);
            mimo.update(1.0 / 30.0);
            saw_star |= night.shooting.is_some();
            wished |= p.words() == Some("*wish*");
        }
        assert!(saw_star && wished);
    }

    #[test]
    fn mimo_sits_on_the_hill_inside_the_stage() {
        for size in [(80.0, 44.0), (30.0, 16.0), (200.0, 110.0)] {
            let night = Night {
                size,
                ..Night::default()
            };
            let face = night.face();
            let bottom = face.center.1 + face.half.1;
            let hill = night.near_hill(face.center.0);
            assert!((bottom - hill).abs() < 1.5, "{size:?}");
            assert!(face.center.1 - face.half.1 > 0.0);
        }
    }

    #[test]
    fn it_draws_at_any_size() {
        let mimo = Mimo::default();
        for (cols, rows) in [(1, 1), (10, 3), (80, 22), (200, 60)] {
            let night = Night {
                size: (cols as f32, rows as f32 * 2.0),
                ..Night::default()
            };
            let mut canvas = PixelCanvas::new(cols, rows);
            night.draw(&mut canvas, &mimo);
        }
    }
}
