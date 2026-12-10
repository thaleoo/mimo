//! Rain: drops fall and splash, MIMO gets drowsy listening, and once in a
//! while thunder lights everything up and startles it.

use super::{World, rescale};
use crate::anim::{chance, random};
use crate::mimo::Mimo;
use crate::sound::{self, Sfx};
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{self, Face};
use crate::ui::palette::{EYE, NIGHT, Rgb};

const DROP: Rgb = Rgb(120, 150, 186);
const FLASH: Rgb = Rgb(70, 76, 96);
/// How long a lightning flash lasts, in seconds.
const FLASH_TIME: f32 = 0.18;

struct Drop {
    pos: (f32, f32),
    speed: f32,
}

struct Splash {
    pos: (f32, f32),
    age: f32,
}

#[derive(Default)]
pub struct Rain {
    size: (f32, f32),
    drops: Vec<Drop>,
    splashes: Vec<Splash>,
    /// Sideways drift, the same for every drop (the wind).
    wind: f32,
    next_thunder: f32,
    flash: f32,
}

impl Rain {
    fn new_drop(size: (f32, f32), anywhere: bool) -> Drop {
        let y = if anywhere {
            random(0.0, size.1)
        } else {
            random(-6.0, 0.0)
        };
        Drop {
            pos: (random(-4.0, size.0 + 4.0), y),
            speed: random(28.0, 42.0),
        }
    }

    fn resize(&mut self, size: (f32, f32)) {
        let old = self.size;
        self.size = size;
        let count = ((size.0 * size.1) / 55.0).clamp(10.0, 220.0) as usize;
        if old == (0.0, 0.0) {
            self.drops = (0..count).map(|_| Rain::new_drop(size, true)).collect();
            self.wind = random(-4.0, 4.0);
            self.next_thunder = random(12.0, 25.0);
            return;
        }
        for drop in &mut self.drops {
            drop.pos = (
                rescale(drop.pos.0, old.0, size.0),
                rescale(drop.pos.1, old.1, size.1),
            );
        }
        self.drops.truncate(count);
        while self.drops.len() < count {
            self.drops.push(Rain::new_drop(size, true));
        }
        self.splashes.clear();
    }

    pub fn update(&mut self, dt: f32, world: World) {
        if world.size != self.size {
            self.resize(world.size);
        }
        let size = self.size;
        let ground = size.1 - 1.0;

        for drop in &mut self.drops {
            drop.pos.1 += drop.speed * dt;
            drop.pos.0 += self.wind * dt;
            if drop.pos.1 >= ground {
                if chance(0.5) {
                    self.splashes.push(Splash {
                        pos: (drop.pos.0, ground),
                        age: 0.0,
                    });
                }
                *drop = Rain::new_drop(size, false);
            }
        }
        for splash in &mut self.splashes {
            splash.age += dt;
        }
        self.splashes.retain(|s| s.age < 0.2);

        self.flash = (self.flash - dt).max(0.0);
        self.next_thunder -= dt;
        if self.next_thunder <= 0.0 {
            self.next_thunder = random(20.0, 45.0);
            self.flash = FLASH_TIME;
            sound::cue(Sfx::Thunder);
            world.personality.on_startle(world.mimo);
        }

        // Watching the rain come down.
        if !world.personality.is_asleep() && chance(0.01) {
            world.mimo.look(random(-0.6, 0.6), random(-0.6, 0.4));
        }
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        let (w, h) = (canvas.width(), canvas.height());
        if self.flash > 0.0 {
            // Lightning: the whole sky lights up for an instant.
            let light = self.flash / FLASH_TIME;
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    canvas.set(x, y, NIGHT.mix(FLASH, light));
                }
            }
        }
        for drop in &self.drops {
            let (x, y) = (drop.pos.0 as i32, drop.pos.1 as i32);
            canvas.set(x, y, DROP);
            canvas.set(x, y - 1, DROP.mix(NIGHT, 0.5));
        }
        for splash in &self.splashes {
            let spread = 1 + (splash.age * 10.0) as i32;
            let color = DROP.mix(NIGHT, splash.age * 4.0);
            let (x, y) = (splash.pos.0 as i32, splash.pos.1 as i32);
            canvas.set(x - spread, y, color);
            canvas.set(x + spread, y, color);
        }

        let face = Face::fit(w, h, 0.18);
        eyes::draw_face(canvas, &face, mimo, EYE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::personality::Personality;

    #[test]
    fn drops_keep_falling_and_thunder_startles_mimo() {
        fastrand::seed(2);
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut rain = Rain::default();
        let mut startled = false;
        for _ in 0..(50 * 30) {
            rain.update(
                1.0 / 30.0,
                World {
                    mimo: &mut mimo,
                    personality: &mut p,
                    size: (80.0, 44.0),
                },
            );
            p.update(1.0 / 30.0, &mut mimo);
            startled |= p.words() == Some("!");
            for drop in &rain.drops {
                assert!(drop.pos.1 <= 44.0);
            }
        }
        assert!(startled, "thunder within 50 seconds");
        assert!(!rain.drops.is_empty());
    }
}
