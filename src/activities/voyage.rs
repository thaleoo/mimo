//! Voyage: MIMO travels the universe. Each stop is a place drawn with
//! shaded spheres and noise (a ringed giant, a world whose night side is
//! dotted with city lights, a spiral galaxy, a nebula, a black hole, a young
//! star), and between stops it jumps through hyperspace.

use super::World;
use crate::anim::random;
use crate::lang::tr;
use crate::mimo::{Expression, Mimo};
use crate::sound::{self, Sfx};
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{self, Face};
use crate::ui::noise::{fbm, noise};
use crate::ui::palette::{EYE, NIGHT, Rgb};

/// Darker than the background: the unlit side of things.
const SHADOW: Rgb = Rgb(6, 7, 11);
const STAR: Rgb = Rgb(220, 226, 240);
/// Seconds in hyperspace, and at each place.
const WARP: f32 = 2.2;
const STAY: (f32, f32) = (20.0, 30.0);
const FADE: f32 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Giant,
    Inhabited,
    Galaxy,
    Nebula,
    BlackHole,
    YoungStar,
}

impl Place {
    const ALL: [Place; 6] = [
        Place::Giant,
        Place::Inhabited,
        Place::Galaxy,
        Place::Nebula,
        Place::BlackHole,
        Place::YoungStar,
    ];

    fn label(self) -> &'static str {
        match self {
            Place::Giant => tr("ringed giant", "gigante con anillos"),
            Place::Inhabited => tr("a world with lights", "un mundo con luces"),
            Place::Galaxy => tr("spiral galaxy", "galaxia espiral"),
            Place::Nebula => tr("nebula", "nebulosa"),
            Place::BlackHole => tr("black hole", "agujero negro"),
            Place::YoungStar => tr("young star", "estrella joven"),
        }
    }

    fn feeling(self) -> Expression {
        match self {
            Place::Giant | Place::Nebula => Expression::Curious,
            Place::Inhabited | Place::YoungStar => Expression::Happy,
            Place::Galaxy | Place::BlackHole => Expression::Surprised,
        }
    }
}

/// A made-up name for a place, from a few soft syllables.
fn name() -> String {
    const SYLLABLES: [&str; 16] = [
        "ka", "ve", "lo", "ri", "tha", "nu", "ze", "o", "mi", "sor", "an", "el", "qui", "ra",
        "dun", "is",
    ];
    let count = fastrand::usize(2..4);
    let mut name: String = (0..count)
        .map(|_| SYLLABLES[fastrand::usize(..SYLLABLES.len())])
        .collect();
    if let Some(first) = name.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    if fastrand::f32() < 0.3 {
        name.push_str(&format!(" {}", fastrand::u32(2..99)));
    }
    name
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Warp(f32),
    Visit { t: f32, stay: f32 },
}

/// A star streaking past during the jump: angle and distance from center.
struct Streak {
    angle: f32,
    distance: f32,
}

/// One dot of the galaxy: distance from the core (0..1), angle, color.
struct Dust {
    radius: f32,
    angle: f32,
    color: Rgb,
}

pub struct Voyage {
    size: (f32, f32),
    clock: f32,
    phase: Phase,
    place: Place,
    name: String,
    seed: u32,
    /// Background stars: position in 0..1 and brightness.
    stars: Vec<(f32, f32, f32)>,
    streaks: Vec<Streak>,
    dust: Vec<Dust>,
    /// Colors for this place (bands, nebula gas…).
    colors: [Rgb; 3],
}

impl Default for Voyage {
    fn default() -> Self {
        let mut voyage = Self {
            size: (0.0, 0.0),
            clock: 0.0,
            phase: Phase::Warp(0.0),
            place: Place::Giant,
            name: String::new(),
            seed: 0,
            stars: Vec::new(),
            streaks: (0..70)
                .map(|_| Streak {
                    angle: random(0.0, std::f32::consts::TAU),
                    distance: random(0.0, 1.0),
                })
                .collect(),
            dust: Vec::new(),
            colors: [NIGHT; 3],
        };
        voyage.arrive(Place::ALL[fastrand::usize(..Place::ALL.len())]);
        voyage.phase = Phase::Visit {
            t: 0.0,
            stay: random(STAY.0, STAY.1),
        };
        voyage
    }
}

impl Voyage {
    pub fn status(&self) -> String {
        match self.phase {
            Phase::Warp(_) => tr("voyage · hyperspace", "viaje · hiperespacio").to_string(),
            Phase::Visit { .. } => format!(
                "{} · {} {}",
                tr("voyage", "viaje"),
                self.place.label(),
                self.name
            ),
        }
    }

    /// Sets up a new place (called halfway through the jump).
    fn arrive(&mut self, place: Place) {
        self.place = place;
        self.name = name();
        self.seed = fastrand::u32(..);
        let count = 90;
        self.stars = (0..count)
            .map(|_| (fastrand::f32(), fastrand::f32(), random(0.2, 1.0)))
            .collect();
        const PALETTES: [[Rgb; 3]; 4] = [
            [Rgb(214, 170, 120), Rgb(160, 110, 80), Rgb(236, 214, 180)],
            [Rgb(120, 170, 214), Rgb(80, 110, 170), Rgb(200, 226, 240)],
            [Rgb(210, 120, 170), Rgb(90, 190, 200), Rgb(240, 200, 230)],
            [Rgb(230, 150, 90), Rgb(100, 120, 220), Rgb(250, 220, 170)],
        ];
        self.colors = PALETTES[fastrand::usize(..PALETTES.len())];
        self.dust.clear();
        if place == Place::Galaxy {
            let arms = fastrand::usize(2..4);
            self.dust = (0..900)
                .map(|_| {
                    let radius = fastrand::f32().powf(0.7);
                    let arm = fastrand::usize(..arms) as f32;
                    let jitter = (fastrand::f32() - 0.5) * (0.25 + 0.5 * (1.0 - radius));
                    let angle = arm * std::f32::consts::TAU / arms as f32
                        - (radius + 0.05).ln() * 2.4
                        + jitter;
                    let color = if radius < 0.18 {
                        Rgb(250, 232, 196)
                    } else if fastrand::f32() < 0.1 {
                        Rgb(236, 140, 190)
                    } else {
                        Rgb(160, 190, 250).mix(Rgb(240, 240, 255), fastrand::f32() * 0.5)
                    };
                    Dust {
                        radius,
                        angle,
                        color,
                    }
                })
                .collect();
        }
    }

    /// Jumps to somewhere else right now.
    pub fn next(&mut self) {
        if matches!(self.phase, Phase::Visit { .. }) {
            self.phase = Phase::Warp(0.0);
        }
    }

    /// Center and size of the place's main body, in pixels.
    fn focus(&self) -> ((f32, f32), f32) {
        let (w, h) = self.size;
        ((w * 0.56, h * 0.48), (h * 0.34).min(w * 0.22))
    }

    fn face(&self) -> Face {
        let (w, h) = self.size;
        let mut face = Face::fit(w, h, 0.08);
        let (fw, fh) = face.extent();
        face.center = (fw / 2.0 + 1.0, h - fh / 2.0);
        face
    }

    /// How visible the place is: fades in on arrival and out before leaving.
    fn fade(&self) -> f32 {
        match self.phase {
            Phase::Warp(_) => 0.0,
            Phase::Visit { t, stay } => (t / FADE).min((stay - t) / FADE).clamp(0.0, 1.0),
        }
    }

    pub fn update(&mut self, dt: f32, world: World) {
        self.size = world.size;
        self.clock += dt;
        let face = self.face();
        self.phase = match self.phase {
            Phase::Warp(t) => {
                let t = t + dt;
                let speed = (t / WARP * std::f32::consts::PI).sin().max(0.05) * 3.0;
                for streak in &mut self.streaks {
                    streak.distance += (streak.distance + 0.05) * speed * dt;
                    if streak.distance > 1.4 {
                        streak.angle = random(0.0, std::f32::consts::TAU);
                        streak.distance = random(0.0, 0.2);
                    }
                }
                world.mimo.look(0.3, -0.1);
                if t >= WARP {
                    let mut place = self.place;
                    while place == self.place {
                        place = Place::ALL[fastrand::usize(..Place::ALL.len())];
                    }
                    self.arrive(place);
                    world.personality.feel(place.feeling(), 2.5);
                    Phase::Visit {
                        t: 0.0,
                        stay: random(STAY.0, STAY.1),
                    }
                } else {
                    Phase::Warp(t)
                }
            }
            Phase::Visit { t, stay } => {
                let (center, _) = self.focus();
                let (gx, gy) = face.gaze_toward(center);
                world.personality.look_now(world.mimo, gx, gy, 0.5);
                if t + dt >= stay {
                    world.mimo.squash(0.6);
                    world.personality.feel(Expression::Excited, 1.2);
                    sound::cue(Sfx::Swish);
                    Phase::Warp(0.0)
                } else {
                    Phase::Visit { t: t + dt, stay }
                }
            }
        };
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        let fade = self.fade();
        match self.phase {
            Phase::Warp(t) => self.draw_warp(canvas, t),
            Phase::Visit { .. } => {
                self.draw_stars(canvas, fade);
                match self.place {
                    Place::Giant => self.draw_giant(canvas, fade),
                    Place::Inhabited => self.draw_inhabited(canvas, fade),
                    Place::Galaxy => self.draw_galaxy(canvas, fade),
                    Place::Nebula => self.draw_nebula(canvas, fade),
                    Place::BlackHole => self.draw_black_hole(canvas, fade),
                    Place::YoungStar => self.draw_young_star(canvas, fade),
                }
            }
        }
        eyes::draw_face(canvas, &self.face(), mimo, EYE)
    }

    fn draw_warp(&self, canvas: &mut PixelCanvas, t: f32) {
        let (w, h) = self.size;
        let (cx, cy) = (w / 2.0, h / 2.0);
        let reach = w.hypot(h) / 2.0;
        let speed = (t / WARP * std::f32::consts::PI).sin().max(0.0);
        for streak in &self.streaks {
            let (dx, dy) = (streak.angle.cos(), streak.angle.sin());
            let head = streak.distance * reach;
            let tail = (head - (2.0 + speed * 10.0) * streak.distance).max(0.0);
            let steps = ((head - tail) * 1.5).ceil().max(1.0) as usize;
            for i in 0..=steps {
                let d = tail + (head - tail) * i as f32 / steps as f32;
                let light = (i as f32 / steps as f32) * (0.3 + 0.7 * streak.distance.min(1.0));
                canvas.set(
                    (cx + dx * d) as i32,
                    (cy + dy * d) as i32,
                    NIGHT.mix(STAR.mix(EYE, 0.3), light),
                );
            }
        }
    }

    fn draw_stars(&self, canvas: &mut PixelCanvas, fade: f32) {
        let (w, h) = self.size;
        for (i, &(x, y, brightness)) in self.stars.iter().enumerate() {
            // A slow drift to the left: we are still moving a little.
            let x = (x * w - self.clock * 0.4 * brightness).rem_euclid(w);
            let twinkle = 0.75 + 0.25 * (self.clock * 1.7 + i as f32).sin();
            let light = brightness * twinkle * (0.3 + 0.7 * fade);
            canvas.set(x as i32, (y * h) as i32, NIGHT.mix(STAR, light));
        }
    }

    /// Shades a sphere pixel by pixel. `surface` gets the surface point
    /// (rotated by `spin` around the vertical axis) and how lit it is.
    fn sphere(
        canvas: &mut PixelCanvas,
        center: (f32, f32),
        radius: f32,
        spin: f32,
        fade: f32,
        mut surface: impl FnMut([f32; 3], f32) -> Rgb,
    ) {
        let light = normalize([-0.6, -0.4, 0.7]);
        let (cx, cy) = center;
        let (sin, cos) = spin.sin_cos();
        for py in (cy - radius).floor() as i32..=(cy + radius).ceil() as i32 {
            for px in (cx - radius).floor() as i32..=(cx + radius).ceil() as i32 {
                let dx = (px as f32 + 0.5 - cx) / radius;
                let dy = (py as f32 + 0.5 - cy) / radius;
                let d2 = dx * dx + dy * dy;
                if d2 > 1.0 {
                    continue;
                }
                let n = [dx, dy, (1.0 - d2).sqrt()];
                let lit = n[0] * light[0] + n[1] * light[1] + n[2] * light[2];
                let p = [n[0] * cos + n[2] * sin, n[1], -n[0] * sin + n[2] * cos];
                let color = surface(p, lit);
                canvas.set(px, py, NIGHT.mix(color, fade));
            }
        }
    }

    fn draw_giant(&self, canvas: &mut PixelCanvas, fade: f32) {
        let (center, radius) = self.focus();
        let radius = radius * 0.72;
        let [a, b, c] = self.colors;
        let seed = self.seed;
        // The far half of the rings goes behind the planet, the near half
        // in front.
        self.draw_rings(canvas, center, radius, fade, true);
        let storm = normalize([0.4, 0.35, 0.85]);
        Voyage::sphere(canvas, center, radius, self.clock * 0.08, fade, |p, lit| {
            let warp = fbm([p[0] * 2.0, p[1] * 2.0, p[2] * 2.0], 3, seed) - 0.5;
            let band = ((p[1] * 5.5 + warp * 1.6) * std::f32::consts::PI).sin() * 0.5 + 0.5;
            let mut color = a.mix(b, band).mix(c, (warp + 0.5).powi(3));
            let to_storm = (p[0] - storm[0])
                .hypot(p[1] - storm[1])
                .hypot(p[2] - storm[2]);
            if to_storm < 0.2 {
                color = color.mix(Rgb(220, 110, 90), (1.0 - to_storm / 0.2) * 0.8);
            }
            SHADOW.mix(color, (lit * 1.1 + 0.08).clamp(0.0, 1.0))
        });
        self.draw_rings(canvas, center, radius, fade, false);
    }

    fn draw_rings(
        &self,
        canvas: &mut PixelCanvas,
        center: (f32, f32),
        radius: f32,
        fade: f32,
        far: bool,
    ) {
        let (inner, outer, tilt) = (1.35, 2.15, 0.26);
        let (cx, cy) = center;
        let ring = self.colors[2].mix(self.colors[0], 0.3);
        let span = radius * outer;
        for py in (cy - span * tilt).floor() as i32..=(cy + span * tilt).ceil() as i32 {
            let dy = py as f32 + 0.5 - cy;
            if (dy < 0.0) != far {
                continue;
            }
            for px in (cx - span).floor() as i32..=(cx + span).ceil() as i32 {
                let dx = px as f32 + 0.5 - cx;
                let r = dx.hypot(dy / tilt) / radius;
                if !(inner..=outer).contains(&r) {
                    continue;
                }
                // Ringlets and one clear gap.
                if (1.72..1.8).contains(&r) {
                    continue;
                }
                let ringlet = 0.55 + 0.45 * (r * 40.0).sin().abs();
                // Behind the planet the near side is hidden by it.
                let behind = far && dx.hypot(dy) < radius;
                if behind {
                    continue;
                }
                let color = NIGHT.mix(ring, ringlet * 0.85);
                canvas.set(px, py, NIGHT.mix(color, fade));
            }
        }
    }

    fn draw_inhabited(&self, canvas: &mut PixelCanvas, fade: f32) {
        let (center, radius) = self.focus();
        let radius = radius * 0.8;
        let seed = self.seed;
        let clock = self.clock;

        // A moon goes around; behind the planet half of the time.
        let orbit = clock * 0.22;
        let moon = (
            center.0 + orbit.cos() * radius * 1.75,
            center.1 + orbit.sin() * radius * 0.35,
        );
        let moon_radius = (radius * 0.22).max(1.5);
        let draw_moon = |canvas: &mut PixelCanvas| {
            Voyage::sphere(canvas, moon, moon_radius, 0.0, fade, |p, lit| {
                let craters = fbm([p[0] * 3.0, p[1] * 3.0, p[2] * 3.0], 3, seed ^ 7);
                let rock = Rgb(150, 150, 156).mix(Rgb(96, 96, 104), craters);
                SHADOW.mix(rock, (lit + 0.1).clamp(0.0, 1.0))
            })
        };
        if orbit.sin() < 0.0 {
            draw_moon(canvas);
        }

        // A thin glow of atmosphere around the lit side.
        let (cx, cy) = center;
        let halo = radius * 1.12;
        for py in (cy - halo) as i32..=(cy + halo) as i32 {
            for px in (cx - halo) as i32..=(cx + halo) as i32 {
                let (dx, dy) = (px as f32 + 0.5 - cx, py as f32 + 0.5 - cy);
                let d = dx.hypot(dy);
                if d > radius && d < halo && dx + dy < radius * 0.6 {
                    let glow = 1.0 - (d - radius) / (halo - radius);
                    canvas.set(px, py, NIGHT.mix(Rgb(90, 150, 230), glow * 0.6 * fade));
                }
            }
        }

        Voyage::sphere(canvas, center, radius, clock * 0.1, fade, |p, lit| {
            let height = fbm([p[0] * 2.2, p[1] * 2.2, p[2] * 2.2], 4, seed);
            let land = height > 0.53;
            let ice = p[1].abs() > 0.86 - (height - 0.5) * 0.3;
            let ground = if ice {
                Rgb(226, 236, 244)
            } else if land {
                Rgb(96, 150, 88).mix(Rgb(170, 146, 96), ((height - 0.53) * 5.0).min(1.0))
            } else {
                Rgb(24, 60, 120).mix(Rgb(50, 120, 170), ((height - 0.4) * 6.0).clamp(0.0, 1.0))
            };
            // Clouds drift a little faster than the ground.
            let (s, c) = (clock * 0.03).sin_cos();
            let q = [p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c];
            let cloud = fbm([q[0] * 3.0, q[1] * 4.0, q[2] * 3.0], 3, seed ^ 99);
            let sky = ground.mix(Rgb(240, 244, 248), ((cloud - 0.56) * 5.0).clamp(0.0, 0.9));
            let day = SHADOW.mix(sky, (lit * 1.2 + 0.05).clamp(0.0, 1.0));
            // Night side: cities light up along the coasts and plains.
            if lit < 0.12 && land && !ice {
                let city = noise([p[0] * 22.0, p[1] * 22.0, p[2] * 22.0], seed ^ 3);
                if city > 0.74 {
                    let flicker = 0.8 + 0.2 * (clock * 3.0 + city * 40.0).sin();
                    let glow = ((city - 0.74) * 6.0).min(1.0) * flicker;
                    return day.mix(Rgb(255, 196, 110), glow * (0.12 - lit).min(0.12) / 0.12);
                }
            }
            day
        });

        if orbit.sin() >= 0.0 {
            draw_moon(canvas);
        }

        // Ships going back and forth between the world and its moon.
        for i in 0..3 {
            let t = ((clock * 0.12 + i as f32 / 3.0) % 1.0) * 2.0;
            let t = if t > 1.0 { 2.0 - t } else { t };
            let start = (center.0 + radius * 0.9, center.1 - radius * 0.3);
            let x = start.0 + (moon.0 - start.0) * t;
            let y =
                start.1 + (moon.1 - start.1) * t - (t * std::f32::consts::PI).sin() * radius * 0.4;
            let blink = (clock * 4.0 + i as f32).sin() > 0.0;
            if blink {
                canvas.set(x as i32, y as i32, NIGHT.mix(Rgb(255, 120, 110), fade));
            }
        }
    }

    fn draw_galaxy(&self, canvas: &mut PixelCanvas, fade: f32) {
        let (center, radius) = self.focus();
        let span = radius * 1.9;
        let tilt = 0.45;
        for dust in &self.dust {
            // Inner parts turn faster.
            let angle = dust.angle + self.clock * 0.12 / (0.25 + dust.radius);
            let x = center.0 + angle.cos() * dust.radius * span;
            let y = center.1 + angle.sin() * dust.radius * span * tilt;
            let (px, py) = (x as i32, y as i32);
            let under = canvas.get(px, py).unwrap_or(NIGHT);
            let strength = 0.45 + 0.4 * (1.0 - dust.radius);
            canvas.set(px, py, under.mix(dust.color, strength * fade));
        }
        // A bright core.
        let core = (radius * 0.22).max(1.5);
        for py in (center.1 - core) as i32..=(center.1 + core) as i32 {
            for px in (center.0 - core * 1.8) as i32..=(center.0 + core * 1.8) as i32 {
                let dx = (px as f32 + 0.5 - center.0) / 1.8;
                let dy = py as f32 + 0.5 - center.1;
                let d = dx.hypot(dy) / core;
                if d < 1.0 {
                    let under = canvas.get(px, py).unwrap_or(NIGHT);
                    canvas.set(px, py, under.mix(Rgb(255, 244, 220), (1.0 - d) * fade));
                }
            }
        }
    }

    fn draw_nebula(&self, canvas: &mut PixelCanvas, fade: f32) {
        let (w, h) = self.size;
        let [a, b, c] = self.colors;
        let drift = self.clock * 0.02;
        for py in 0..h as i32 {
            for px in 0..w as i32 {
                let (x, y) = (px as f32 / w * 3.0, py as f32 / h * 1.6);
                let gas = fbm([x, y, drift], 4, self.seed);
                let tint = fbm([x * 1.7 + 5.0, y * 1.7, drift * 1.3], 3, self.seed ^ 5);
                let density = ((gas - 0.42) * 3.2).clamp(0.0, 1.0);
                if density <= 0.0 {
                    continue;
                }
                let color = a.mix(b, tint).mix(c, (density - 0.75).max(0.0) * 2.0);
                let under = canvas.get(px, py).unwrap_or(NIGHT);
                canvas.set(px, py, under.mix(color, density * 0.75 * fade));
            }
        }
        // A few young stars shining through, with little crosses.
        for i in 0..5u32 {
            let x = noise([i as f32 * 3.1, 0.5, 0.5], self.seed) * w;
            let y = noise([0.5, i as f32 * 3.1, 0.5], self.seed) * h;
            let pulse = 0.75 + 0.25 * (self.clock * 1.3 + i as f32).sin();
            let (px, py) = (x as i32, y as i32);
            canvas.set(px, py, NIGHT.mix(Rgb(255, 255, 255), fade));
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let under = canvas.get(px + dx, py + dy).unwrap_or(NIGHT);
                canvas.set(px + dx, py + dy, under.mix(STAR, pulse * 0.6 * fade));
            }
        }
    }

    fn draw_black_hole(&self, canvas: &mut PixelCanvas, fade: f32) {
        let (center, radius) = self.focus();
        let (cx, cy) = center;
        let horizon = radius * 0.32;
        let (inner, outer, tilt) = (horizon * 1.5, radius * 1.7, 0.24);
        let clock = self.clock;
        let seed = self.seed;
        let disk = |canvas: &mut PixelCanvas, far: bool| {
            for py in (cy - outer * tilt).floor() as i32..=(cy + outer * tilt).ceil() as i32 {
                let dy = py as f32 + 0.5 - cy;
                if (dy < 0.0) != far {
                    continue;
                }
                for px in (cx - outer).floor() as i32..=(cx + outer).ceil() as i32 {
                    let dx = px as f32 + 0.5 - cx;
                    let r = dx.hypot(dy / tilt);
                    if r < inner || r > outer {
                        continue;
                    }
                    let angle = (dy / tilt).atan2(dx);
                    let k = (r - inner) / (outer - inner);
                    let swirl = noise([k * 6.0, angle * 2.0 + clock * 1.4 / (0.3 + k), 0.0], seed);
                    // The side coming towards us is brighter.
                    let doppler = 0.6 + 0.4 * angle.cos();
                    let heat = Rgb(255, 246, 220)
                        .mix(Rgb(240, 130, 60), k)
                        .mix(Rgb(140, 40, 30), k * k);
                    let light =
                        ((1.0 - k).powf(0.5) * (0.55 + 0.6 * swirl) * doppler * 1.3).min(1.0);
                    canvas.set(px, py, NIGHT.mix(heat, light * fade));
                }
            }
        };
        disk(canvas, true);
        // The far side of the disk, bent over the top by gravity.
        for py in (cy - horizon * 1.7) as i32..=(cy + horizon * 1.7) as i32 {
            for px in (cx - horizon * 1.7) as i32..=(cx + horizon * 1.7) as i32 {
                let (dx, dy) = (px as f32 + 0.5 - cx, py as f32 + 0.5 - cy);
                let d = dx.hypot(dy) / horizon;
                if (1.0..1.55).contains(&d) {
                    let top = (-dy / (d * horizon)).max(0.0);
                    let light = (1.0 - (d - 1.0) / 0.55) * (0.35 + 0.65 * top);
                    let under = canvas.get(px, py).unwrap_or(NIGHT);
                    canvas.set(px, py, under.mix(Rgb(255, 214, 160), light * fade));
                }
            }
        }
        canvas.fill_circle(cx, cy, horizon, SHADOW);
        disk(canvas, false);
    }

    fn draw_young_star(&self, canvas: &mut PixelCanvas, fade: f32) {
        let (center, radius) = self.focus();
        let radius = radius * 0.7;
        let (cx, cy) = center;
        let clock = self.clock;
        let seed = self.seed;

        // Corona: a soft, uneven glow.
        let corona = radius * 1.7;
        for py in (cy - corona) as i32..=(cy + corona) as i32 {
            for px in (cx - corona) as i32..=(cx + corona) as i32 {
                let (dx, dy) = (px as f32 + 0.5 - cx, py as f32 + 0.5 - cy);
                let d = dx.hypot(dy) / radius;
                if !(1.0..1.7).contains(&d) {
                    continue;
                }
                let angle = dy.atan2(dx);
                let ripple = noise([angle.cos() * 2.0, angle.sin() * 2.0, clock * 0.3], seed);
                let glow = ((1.7 - d) / 0.7).powi(2) * (0.4 + 0.6 * ripple);
                canvas.set(px, py, NIGHT.mix(Rgb(250, 170, 90), glow * 0.8 * fade));
            }
        }

        // Prominences: soft loops of hot gas rising over the edge. Drawn
        // before the star so their feet disappear behind it.
        for i in 0..3 {
            let base = noise([i as f32 * 2.3, 1.0, 1.0], seed) * std::f32::consts::TAU;
            let height = 0.22 + 0.1 * (clock * 0.35 + i as f32 * 2.0).sin();
            let steps = (radius * 2.0).max(12.0) as usize;
            for s in 0..=steps {
                let s = s as f32 / steps as f32;
                let angle = base + (s - 0.5) * 0.5;
                let lift = (s * std::f32::consts::PI).sin();
                for (thickness, glow) in [(0.0, 0.9), (0.9, 0.45), (-0.9, 0.45)] {
                    let r = radius * (1.0 + lift * height) + thickness;
                    let (px, py) = ((cx + angle.cos() * r) as i32, (cy + angle.sin() * r) as i32);
                    let under = canvas.get(px, py).unwrap_or(NIGHT);
                    let hot = Rgb(255, 110, 70).mix(Rgb(255, 190, 120), lift * 0.5);
                    canvas.set(px, py, under.mix(hot, glow * (0.4 + 0.6 * lift) * fade));
                }
            }
        }

        // The surface boils; the edge is darker.
        let star = |p: [f32; 3], _lit: f32| {
            let grain = fbm([p[0] * 6.0, p[1] * 6.0, p[2] * 6.0 + clock * 0.15], 3, seed);
            let limb = p[2].abs().max(0.0);
            Rgb(220, 90, 30)
                .mix(Rgb(255, 214, 120), grain)
                .mix(Rgb(255, 250, 230), (grain - 0.6).max(0.0) * 2.0)
                .mix(Rgb(160, 50, 20), (1.0 - limb).powi(3) * 0.8)
        };
        Voyage::sphere(canvas, center, radius, clock * 0.05, fade, star);
    }
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|c| c / len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::personality::Personality;

    #[test]
    fn it_travels_from_place_to_place() {
        fastrand::seed(9);
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut voyage = Voyage::default();
        let first = voyage.place;
        let mut visited = vec![first];
        let mut warped = false;
        for _ in 0..(120 * 30) {
            voyage.update(
                1.0 / 30.0,
                World {
                    mimo: &mut mimo,
                    personality: &mut p,
                    size: (80.0, 44.0),
                },
            );
            warped |= matches!(voyage.phase, Phase::Warp(_));
            if visited.last() != Some(&voyage.place) {
                visited.push(voyage.place);
            }
        }
        assert!(warped);
        assert!(visited.len() >= 4, "{visited:?}");
        assert!(
            visited.windows(2).all(|w| w[0] != w[1]),
            "never the same place twice in a row"
        );
    }

    #[test]
    fn every_place_draws_something_at_any_size() {
        let mimo = Mimo::default();
        for size in [(80u16, 22u16), (20, 6), (1, 1), (200, 60)] {
            for place in Place::ALL {
                let mut voyage = Voyage {
                    size: (size.0 as f32, size.1 as f32 * 2.0),
                    ..Voyage::default()
                };
                voyage.arrive(place);
                voyage.phase = Phase::Visit { t: 5.0, stay: 20.0 };
                let mut canvas = PixelCanvas::new(size.0, size.1);
                voyage.draw(&mut canvas, &mimo);
                if size.0 >= 20 {
                    let (cx, cy) = voyage.focus().0;
                    let lit = (-3..=3).any(|d| canvas.get(cx as i32 + d, cy as i32).is_some());
                    assert!(lit || place == Place::Nebula, "{place:?} at {size:?}");
                }
            }
        }
    }

    #[test]
    fn names_are_pronounceable_words() {
        for _ in 0..50 {
            let n = name();
            assert!(
                n.chars().next().is_some_and(|c| c.is_ascii_uppercase()),
                "{n}"
            );
            assert!(n.len() <= 14, "{n}");
        }
    }

    #[test]
    fn space_jumps_to_the_next_place() {
        let mut voyage = Voyage::default();
        voyage.next();
        assert!(matches!(voyage.phase, Phase::Warp(_)));
    }
}
