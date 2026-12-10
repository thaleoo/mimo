//! Night sky: stars twinkle, a thin moon hangs in a corner, and now and then
//! a shooting star crosses. MIMO follows it, then closes its eyes to make a
//! wish.

use super::{World, rescale};
use crate::anim::{chance, random, sign};
use crate::mimo::Mimo;
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{self, Face};
use crate::ui::palette::{EYE, GLINT, NIGHT, Rgb};

const STAR: Rgb = Rgb(214, 222, 240);
const MOON: Rgb = Rgb(236, 230, 206);

struct Star {
    pos: (f32, f32),
    phase: f32,
    speed: f32,
    /// Some stars are just a little brighter.
    brightness: f32,
}

struct Shooting {
    pos: (f32, f32),
    velocity: (f32, f32),
    /// Seconds left before it burns out.
    life: f32,
}

#[derive(Default)]
pub struct Night {
    size: (f32, f32),
    stars: Vec<Star>,
    shooting: Option<Shooting>,
    next_shooting: f32,
    clock: f32,
}

impl Night {
    fn face(&self) -> Face {
        // MIMO sits low, looking up at the sky.
        let (w, h) = self.size;
        let mut face = Face::fit(w, h, 0.16);
        face.center.1 = h * 0.68;
        face
    }

    fn resize(&mut self, size: (f32, f32)) {
        let old = self.size;
        self.size = size;
        if old == (0.0, 0.0) {
            let count = ((size.0 * size.1) / 70.0).clamp(15.0, 160.0) as usize;
            self.stars = (0..count)
                .map(|_| Star {
                    pos: (random(0.0, size.0), random(0.0, size.1 * 0.85)),
                    phase: random(0.0, std::f32::consts::TAU),
                    speed: random(0.4, 2.0),
                    brightness: if chance(0.15) {
                        1.0
                    } else {
                        random(0.25, 0.65)
                    },
                })
                .collect();
            self.next_shooting = random(4.0, 9.0);
            return;
        }
        for star in &mut self.stars {
            star.pos = (
                rescale(star.pos.0, old.0, size.0),
                rescale(star.pos.1, old.1, size.1),
            );
        }
        self.shooting = None;
    }

    pub fn update(&mut self, dt: f32, world: World) {
        if world.size != self.size {
            self.resize(world.size);
        }
        self.clock += dt;
        let (w, h) = self.size;
        let face = self.face();

        self.next_shooting -= dt;
        if self.next_shooting <= 0.0 && self.shooting.is_none() {
            self.next_shooting = random(10.0, 25.0);
            let dir = sign();
            let speed = w.max(40.0) * random(0.6, 0.9);
            self.shooting = Some(Shooting {
                pos: (
                    if dir > 0.0 {
                        random(0.0, w * 0.4)
                    } else {
                        random(w * 0.6, w)
                    },
                    random(0.0, h * 0.25),
                ),
                velocity: (dir * speed, speed * random(0.25, 0.4)),
                life: random(0.8, 1.2),
            });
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
        let (w, _) = (canvas.width(), canvas.height());
        for star in &self.stars {
            let twinkle = 0.5 + 0.5 * (self.clock * star.speed + star.phase).sin();
            let light = star.brightness * (0.45 + 0.55 * twinkle);
            canvas.set(star.pos.0 as i32, star.pos.1 as i32, NIGHT.mix(STAR, light));
        }

        // A thin crescent: a disc with a shifted disc taken out.
        let (mx, my, r): (f32, f32, f32) = (w * 0.85, 5.0, 3.2);
        for y in (my - r).floor() as i32..=(my + r).ceil() as i32 {
            for x in (mx - r).floor() as i32..=(mx + r).ceil() as i32 {
                let (dx, dy) = (x as f32 + 0.5 - mx, y as f32 + 0.5 - my);
                let in_moon = dx * dx + dy * dy <= r * r;
                let (sx, sy) = (dx - 1.6, dy - 0.6);
                let in_shadow = sx * sx + sy * sy <= r * r;
                if in_moon && !in_shadow {
                    canvas.set(x, y, MOON);
                }
            }
        }

        if let Some(star) = &self.shooting {
            // A bright head and a tail that fades behind it.
            let speed = star.velocity.0.hypot(star.velocity.1).max(1.0);
            let (ux, uy) = (star.velocity.0 / speed, star.velocity.1 / speed);
            for i in 0..10 {
                let back = i as f32 * 1.2;
                let color = GLINT.mix(NIGHT, i as f32 / 10.0);
                canvas.set(
                    (star.pos.0 - ux * back) as i32,
                    (star.pos.1 - uy * back) as i32,
                    color,
                );
            }
        }

        eyes::draw_face(canvas, &self.face(), mimo, EYE)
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
        assert!(night.stars.len() >= 15);
    }
}
