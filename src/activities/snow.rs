//! Snow: flakes drift down, pile up on the ground, and settle on top of
//! MIMO's eyes until it shakes them off.

use super::{World, rescale};
use crate::anim::random;
use crate::mimo::{LEFT, Mimo, RIGHT};
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{self, Face};
use crate::ui::palette::{EYE, NIGHT, Rgb};

const FLAKE: Rgb = Rgb(226, 232, 242);
/// The ground never fills more than this share of the stage.
const MAX_DRIFT: f32 = 0.22;

struct Flake {
    pos: (f32, f32),
    speed: f32,
    phase: f32,
}

/// Flakes flung off when MIMO shakes.
struct Fling {
    pos: (f32, f32),
    velocity: (f32, f32),
    age: f32,
}

#[derive(Default)]
pub struct Snow {
    size: (f32, f32),
    flakes: Vec<Flake>,
    flings: Vec<Fling>,
    /// Snow height on the ground, per pixel column.
    ground: Vec<f32>,
    /// Flakes resting on each eye.
    piles: [f32; 2],
    clock: f32,
}

impl Snow {
    fn face(&self) -> Face {
        Face::fit(self.size.0, self.size.1, 0.2)
    }

    fn new_flake(size: (f32, f32), anywhere: bool) -> Flake {
        Flake {
            pos: (
                random(0.0, size.0),
                if anywhere {
                    random(0.0, size.1)
                } else {
                    random(-4.0, 0.0)
                },
            ),
            speed: random(3.0, 7.0),
            phase: random(0.0, std::f32::consts::TAU),
        }
    }

    fn resize(&mut self, size: (f32, f32)) {
        let old = self.size;
        self.size = size;
        let count = ((size.0 * size.1) / 90.0).clamp(10.0, 140.0) as usize;
        if old == (0.0, 0.0) {
            self.flakes = (0..count).map(|_| Snow::new_flake(size, true)).collect();
        } else {
            for flake in &mut self.flakes {
                flake.pos = (
                    rescale(flake.pos.0, old.0, size.0),
                    rescale(flake.pos.1, old.1, size.1),
                );
            }
            self.flakes.truncate(count);
            while self.flakes.len() < count {
                self.flakes.push(Snow::new_flake(size, true));
            }
        }
        self.ground = vec![0.0; size.0.max(0.0) as usize + 1];
        self.flings.clear();
    }

    /// How many flakes an eye holds before MIMO shakes them off.
    fn pile_limit(&self) -> f32 {
        self.face().half.0 * 4.0
    }

    pub fn update(&mut self, dt: f32, world: World) {
        if world.size != self.size {
            self.resize(world.size);
        }
        self.clock += dt;
        let size = self.size;
        let face = self.face();
        let gaze = world.mimo.gaze();
        let max_drift = size.1 * MAX_DRIFT;

        for flake in &mut self.flakes {
            flake.pos.1 += flake.speed * dt;
            flake.pos.0 += (self.clock * 0.8 + flake.phase).sin() * 3.0 * dt;

            // Landing on an eye: it joins the pile on top of it.
            let landed_on = [LEFT, RIGHT].into_iter().find(|&side| {
                let (cx, cy) = face.eye_center(side, gaze);
                let top = cy - face.half.1 - self.piles[side] / (face.half.0 * 2.0);
                (flake.pos.0 - cx).abs() < face.half.0 * 0.8 && (flake.pos.1 - top).abs() < 1.0
            });
            if let Some(side) = landed_on {
                self.piles[side] += 1.0;
                *flake = Snow::new_flake(size, false);
                continue;
            }

            // Landing on the ground.
            let column = (flake.pos.0.max(0.0) as usize).min(self.ground.len().saturating_sub(1));
            let surface = size.1 - self.ground.get(column).copied().unwrap_or(0.0);
            if flake.pos.1 >= surface {
                if let Some(height) = self.ground.get_mut(column) {
                    *height = (*height + 0.35).min(max_drift);
                }
                *flake = Snow::new_flake(size, false);
            }
        }

        // The drift settles slowly so it never quite fills up.
        for height in &mut self.ground {
            *height = (*height - 0.02 * dt).max(0.0);
        }

        // Too much snow on an eye: shake it all off.
        let limit = self.pile_limit();
        if self.piles.iter().any(|&p| p >= limit) && !world.personality.is_asleep() {
            for side in [LEFT, RIGHT] {
                let (cx, cy) = face.eye_center(side, gaze);
                for _ in 0..(self.piles[side] as usize).min(12) {
                    self.flings.push(Fling {
                        pos: (cx + random(-face.half.0, face.half.0), cy - face.half.1),
                        velocity: (random(-14.0, 14.0), random(-12.0, -4.0)),
                        age: 0.0,
                    });
                }
            }
            self.piles = [0.0, 0.0];
            world.personality.on_shiver(world.mimo);
        }

        for fling in &mut self.flings {
            fling.age += dt;
            fling.velocity.1 += 30.0 * dt;
            fling.pos.0 += fling.velocity.0 * dt;
            fling.pos.1 += fling.velocity.1 * dt;
        }
        self.flings.retain(|f| f.age < 0.8);
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        let (w, h) = (canvas.width(), canvas.height());
        for (x, &height) in self.ground.iter().enumerate() {
            for i in 0..height.round() as i32 {
                canvas.set(x as i32, h as i32 - 1 - i, FLAKE.mix(NIGHT, 0.25));
            }
        }
        for flake in &self.flakes {
            canvas.set(
                flake.pos.0 as i32,
                flake.pos.1 as i32,
                FLAKE.mix(NIGHT, 0.15),
            );
        }
        for fling in &self.flings {
            canvas.set(
                fling.pos.0 as i32,
                fling.pos.1 as i32,
                FLAKE.mix(NIGHT, fling.age),
            );
        }

        let face = Face::fit(w, h, 0.2);
        let anchor = eyes::draw_face(canvas, &face, mimo, EYE);

        // Snow caps on the eyes, drawn after them so they sit on top.
        let gaze = mimo.gaze();
        for side in [LEFT, RIGHT] {
            let pile = self.piles[side];
            if pile < 1.0 {
                continue;
            }
            let (cx, cy) = face.eye_center(side, gaze);
            let width = face.half.0 * 1.6;
            let rows = (pile / width).ceil() as i32;
            let top = (cy - face.half.1 * mimo.shape(side).height).round() as i32;
            for row in 0..rows {
                // Each row is a little narrower: a soft mound.
                let half = width / 2.0 * (1.0 - row as f32 * 0.25).max(0.2);
                for x in (cx - half).round() as i32..=(cx + half).round() as i32 {
                    canvas.set(x, top - 1 - row, FLAKE);
                }
            }
        }
        anchor
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::personality::Personality;

    #[test]
    fn snow_piles_up_on_the_eyes_until_mimo_shakes_it_off() {
        fastrand::seed(4);
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut snow = Snow::default();
        let mut shook = false;
        let mut piled = 0.0f32;
        for _ in 0..(120 * 30) {
            p.engaged();
            snow.update(
                1.0 / 30.0,
                World {
                    mimo: &mut mimo,
                    personality: &mut p,
                    size: (80.0, 44.0),
                },
            );
            p.update(1.0 / 30.0, &mut mimo);
            mimo.update(1.0 / 30.0);
            piled = piled.max(snow.piles[0].max(snow.piles[1]));
            shook |= p.words() == Some("brr");
        }
        assert!(piled >= 1.0, "snow landed on an eye");
        assert!(shook, "and mimo shook it off");
        let deepest = snow.ground.iter().copied().fold(0.0, f32::max);
        assert!(deepest > 0.0 && deepest <= 44.0 * MAX_DRIFT);
    }
}
