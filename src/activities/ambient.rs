//! Ambient mode: a few fireflies drift around while MIMO watches them.

use super::{World, rescale};
use crate::anim::{chance, random};
use crate::mimo::Mimo;
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{self, Face};
use crate::ui::palette::{EYE, NIGHT, Rgb};

const FIREFLY: Rgb = Rgb(246, 222, 132);

struct Firefly {
    pos: (f32, f32),
    heading: f32,
    speed: f32,
    /// Glow pulse: phase and angular frequency.
    phase: f32,
    pulse: f32,
}

impl Firefly {
    fn new(size: (f32, f32)) -> Self {
        Self {
            pos: (random(0.0, size.0), random(0.0, size.1)),
            heading: random(0.0, std::f32::consts::TAU),
            speed: random(1.5, 4.5),
            phase: random(0.0, std::f32::consts::TAU),
            pulse: random(0.6, 1.6),
        }
    }

    /// Brightness `0..=1`: mostly dim, glowing now and then.
    fn glow(&self, clock: f32) -> f32 {
        let wave = 0.5 + 0.5 * (clock * self.pulse + self.phase).sin();
        wave * wave * wave
    }
}

#[derive(Default)]
pub struct Ambient {
    size: (f32, f32),
    fireflies: Vec<Firefly>,
    /// The firefly MIMO is following, if any.
    watching: Option<usize>,
    watch_for: f32,
    clock: f32,
}

impl Ambient {
    pub fn update(&mut self, dt: f32, world: World) {
        if world.size != self.size {
            self.resize(world.size);
        }
        self.clock += dt;
        let (w, h) = self.size;
        let margin = 3.0;
        for fly in &mut self.fireflies {
            // A gentle random walk that turns back towards the middle near
            // the edges.
            fly.heading += random(-1.0, 1.0) * 1.8 * dt;
            let near_edge = fly.pos.0 < margin
                || fly.pos.0 > w - margin
                || fly.pos.1 < margin
                || fly.pos.1 > h - margin;
            if near_edge {
                let home = (h / 2.0 - fly.pos.1).atan2(w / 2.0 - fly.pos.0);
                let turn = (home - fly.heading).sin();
                fly.heading += turn * 2.0 * dt;
            }
            fly.pos.0 = (fly.pos.0 + fly.heading.cos() * fly.speed * dt).clamp(0.0, w);
            fly.pos.1 = (fly.pos.1 + fly.heading.sin() * fly.speed * dt).clamp(0.0, h);
        }

        // Every few seconds, MIMO picks a firefly to follow, or just gazes.
        self.watch_for -= dt;
        if self.watch_for <= 0.0 {
            self.watch_for = random(3.0, 8.0);
            self.watching = if self.fireflies.is_empty() || chance(0.25) {
                None
            } else {
                Some(fastrand::usize(..self.fireflies.len()))
            };
        }
        match self.watching.and_then(|i| self.fireflies.get(i)) {
            Some(fly) => world
                .mimo
                .look((fly.pos.0 / w - 0.5) * 2.0, (fly.pos.1 / h - 0.5) * 2.0),
            None => world.mimo.look(0.0, -0.4),
        }
    }

    fn resize(&mut self, size: (f32, f32)) {
        let count = ((size.0 * size.1) / 260.0).clamp(6.0, 36.0) as usize;
        for fly in &mut self.fireflies {
            fly.pos = (
                rescale(fly.pos.0, self.size.0, size.0),
                rescale(fly.pos.1, self.size.1, size.1),
            );
        }
        self.fireflies.truncate(count);
        while self.fireflies.len() < count {
            self.fireflies.push(Firefly::new(size));
        }
        self.size = size;
        self.watching = None;
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        for fly in &self.fireflies {
            let glow = fly.glow(self.clock);
            let (x, y) = (fly.pos.0 as i32, fly.pos.1 as i32);
            canvas.set(x, y, NIGHT.mix(FIREFLY, 0.2 + 0.8 * glow));
            if glow > 0.55 {
                let halo = NIGHT.mix(FIREFLY, (glow - 0.55) * 0.7);
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    if canvas.get(x + dx, y + dy).is_none() {
                        canvas.set(x + dx, y + dy, halo);
                    }
                }
            }
        }
        // MIMO sits a little smaller, in front of the fireflies.
        let face = Face::fit(canvas.width(), canvas.height(), 0.16);
        eyes::draw_face(canvas, &face, mimo, EYE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::personality::Personality;

    #[test]
    fn fireflies_stay_on_the_stage_and_follow_its_size() {
        let (mut mimo, mut personality) = (Mimo::default(), Personality::default());
        let mut ambient = Ambient::default();
        for size in [(80.0, 40.0), (200.0, 100.0), (30.0, 16.0)] {
            for _ in 0..(30 * 30) {
                let world = World {
                    mimo: &mut mimo,
                    personality: &mut personality,
                    size,
                };
                ambient.update(1.0 / 30.0, world);
            }
            assert!(ambient.fireflies.len() >= 6);
            for fly in &ambient.fireflies {
                assert!(fly.pos.0 >= 0.0 && fly.pos.0 <= size.0);
                assert!(fly.pos.1 >= 0.0 && fly.pos.1 <= size.1);
            }
        }
    }
}
