//! Aquarium: fish swim, bubbles rise, plants sway, and MIMO watches from the
//! other side of the glass. Space (or a click) drops a snack.

use ratatui::crossterm::event::KeyCode;

use super::{World, rescale};
use crate::anim::{chance, random, sign};
use crate::events::Pointer;
use crate::mimo::{Expression, Mimo};
use crate::sound::{self, Sfx};
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{self, Face};
use crate::ui::palette::{EYE, NIGHT, Rgb};

const FISH_COLORS: [Rgb; 5] = [
    Rgb(255, 179, 138),
    Rgb(138, 200, 255),
    Rgb(185, 166, 255),
    Rgb(245, 224, 138),
    Rgb(255, 143, 140),
];
const PLANT: Rgb = Rgb(86, 150, 112);
const SAND: Rgb = Rgb(118, 104, 82);
const BUBBLE: Rgb = Rgb(150, 192, 214);
const FOOD: Rgb = Rgb(222, 172, 112);
/// Snacks nobody eats dissolve after this many seconds.
const FOOD_LIFETIME: f32 = 25.0;

struct Fish {
    pos: (f32, f32),
    /// Horizontal heading: `1.0` right, `-1.0` left.
    facing: f32,
    speed: f32,
    /// Half length of the body, in pixels.
    length: f32,
    color: Rgb,
    /// Height the fish likes to cruise at, and a phase for its bobbing.
    depth: f32,
    phase: f32,
}

struct Bubble {
    pos: (f32, f32),
    speed: f32,
    phase: f32,
}

struct Snack {
    pos: (f32, f32),
    age: f32,
}

#[derive(Default)]
pub struct Aquarium {
    size: (f32, f32),
    fish: Vec<Fish>,
    bubbles: Vec<Bubble>,
    snacks: Vec<Snack>,
    /// Plant x positions and heights.
    plants: Vec<(f32, f32)>,
    bubble_in: f32,
    /// The fish MIMO is watching, if any.
    watching: Option<usize>,
    watch_for: f32,
    clock: f32,
}

impl Aquarium {
    fn floor(&self) -> f32 {
        self.size.1 - 2.0
    }

    fn resize(&mut self, size: (f32, f32)) {
        let old = self.size;
        self.size = size;
        if old == (0.0, 0.0) {
            self.populate();
            return;
        }
        for fish in &mut self.fish {
            fish.pos = (
                rescale(fish.pos.0, old.0, size.0),
                rescale(fish.pos.1, old.1, size.1),
            );
            fish.depth = rescale(fish.depth, old.1, size.1);
        }
        for plant in &mut self.plants {
            plant.0 = rescale(plant.0, old.0, size.0);
            plant.1 = rescale(plant.1, old.1, size.1);
        }
        self.bubbles.clear();
        self.snacks.clear();
    }

    fn populate(&mut self) {
        let (w, h) = self.size;
        let count = ((w * h) / 420.0).clamp(3.0, 9.0) as usize;
        self.fish = (0..count)
            .map(|i| Fish {
                pos: (random(0.0, w), random(h * 0.15, h * 0.8)),
                facing: sign(),
                speed: random(3.0, 7.0),
                length: random(2.2, 3.6),
                color: FISH_COLORS[i % FISH_COLORS.len()],
                depth: random(h * 0.15, h * 0.8),
                phase: random(0.0, std::f32::consts::TAU),
            })
            .collect();
        let plants = ((w / 14.0) as usize).clamp(2, 8);
        self.plants = (0..plants)
            .map(|_| (random(2.0, w - 2.0), random(h * 0.15, h * 0.4)))
            .collect();
    }

    /// Drops a snack at `x`, from the surface.
    fn feed(&mut self, x: f32) {
        let x = x.clamp(1.0, (self.size.0 - 1.0).max(1.0));
        sound::cue(Sfx::Plop);
        for _ in 0..3 {
            self.snacks.push(Snack {
                pos: (x + random(-2.0, 2.0), random(0.0, 2.0)),
                age: 0.0,
            });
        }
    }

    pub fn on_key(&mut self, key: KeyCode) -> bool {
        if key == KeyCode::Char(' ') {
            let x = random(self.size.0 * 0.15, self.size.0 * 0.85);
            self.feed(x);
            return true;
        }
        false
    }

    pub fn on_mouse(&mut self, pointer: Pointer, at: (f32, f32)) -> bool {
        if pointer == Pointer::Press {
            self.feed(at.0);
            return true;
        }
        false
    }

    pub fn update(&mut self, dt: f32, world: World) {
        if world.size != self.size {
            self.resize(world.size);
        }
        self.clock += dt;
        let (w, h) = self.size;
        let floor = self.floor();

        // Snacks sink, rest on the sand, and dissolve eventually.
        for snack in &mut self.snacks {
            snack.age += dt;
            snack.pos.1 = (snack.pos.1 + 3.0 * dt).min(floor);
            snack.pos.0 += (self.clock * 2.0 + snack.age).sin() * 0.6 * dt;
        }
        self.snacks.retain(|s| s.age < FOOD_LIFETIME);

        let mut eaten = false;
        for fish in &mut self.fish {
            let nearest = self
                .snacks
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let da = (a.pos.0 - fish.pos.0).hypot(a.pos.1 - fish.pos.1);
                    let db = (b.pos.0 - fish.pos.0).hypot(b.pos.1 - fish.pos.1);
                    da.total_cmp(&db)
                })
                .map(|(i, s)| (i, s.pos));
            match nearest {
                Some((i, target)) => {
                    // Hungry: swim straight for it, a little faster.
                    let (dx, dy) = (target.0 - fish.pos.0, target.1 - fish.pos.1);
                    let dist = dx.hypot(dy).max(0.001);
                    if dx.abs() > 0.5 {
                        fish.facing = dx.signum();
                    }
                    let step = (fish.speed * 1.6 * dt).min(dist);
                    fish.pos.0 += dx / dist * step;
                    fish.pos.1 += dy / dist * step;
                    if dist < 1.5 {
                        self.snacks.swap_remove(i);
                        fish.length = (fish.length + 0.08).min(4.5);
                        eaten = true;
                    }
                }
                None => {
                    // Cruising: along its depth with a gentle bob.
                    fish.pos.0 += fish.facing * fish.speed * dt;
                    let bob = (self.clock * 0.7 + fish.phase).sin() * 1.5;
                    fish.pos.1 += (fish.depth + bob - fish.pos.1) * dt;
                    let margin = fish.length * 2.0;
                    if (fish.pos.0 < margin && fish.facing < 0.0)
                        || (fish.pos.0 > w - margin && fish.facing > 0.0)
                        || chance(0.002)
                    {
                        fish.facing = -fish.facing;
                        if chance(0.5) {
                            fish.depth = random(h * 0.15, h * 0.8);
                        }
                    }
                }
            }
            fish.pos.0 = fish.pos.0.clamp(0.0, w);
            fish.pos.1 = fish.pos.1.clamp(1.0, (floor - 1.0).max(1.0));
        }
        if eaten && chance(0.5) {
            world.personality.feel(Expression::Happy, 1.0);
        }

        // Bubbles rise from the plants and pop at the surface.
        self.bubble_in -= dt;
        if self.bubble_in <= 0.0 && !self.plants.is_empty() {
            self.bubble_in = random(0.4, 1.4);
            let (x, _) = self.plants[fastrand::usize(..self.plants.len())];
            self.bubbles.push(Bubble {
                pos: (x, floor - 1.0),
                speed: random(4.0, 7.0),
                phase: random(0.0, std::f32::consts::TAU),
            });
        }
        for bubble in &mut self.bubbles {
            bubble.pos.1 -= bubble.speed * dt;
            bubble.pos.0 += (self.clock * 3.0 + bubble.phase).sin() * 1.2 * dt;
        }
        self.bubbles.retain(|b| b.pos.1 > 0.0);

        // MIMO watches falling snacks first, otherwise a favourite fish.
        self.watch_for -= dt;
        if self.watch_for <= 0.0 {
            self.watch_for = random(3.0, 7.0);
            self.watching =
                (!self.fish.is_empty() && !chance(0.2)).then(|| fastrand::usize(..self.fish.len()));
        }
        let target = match (
            self.snacks.first(),
            self.watching.and_then(|i| self.fish.get(i)),
        ) {
            (Some(snack), _) => Some(snack.pos),
            (None, Some(fish)) => Some(fish.pos),
            (None, None) => None,
        };
        match target {
            Some((x, y)) => world.mimo.look((x / w - 0.5) * 2.0, (y / h - 0.5) * 2.0),
            None => world.mimo.look(0.0, 0.5),
        }
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        let (w, h) = (canvas.width(), canvas.height());
        let floor = self.floor();

        // Sand: a dotted line with a little texture.
        for x in 0..w as i32 {
            let y = floor as i32 + 1;
            if (x * 7 + 3) % 5 != 0 {
                canvas.set(x, y, SAND.mix(NIGHT, 0.35));
            }
            if (x * 13) % 7 == 0 {
                canvas.set(x, y + 1, SAND.mix(NIGHT, 0.6));
            }
        }

        // Plants sway from their base.
        for &(x, height) in &self.plants {
            let steps = height as i32;
            for i in 0..steps {
                let up = i as f32 / height.max(1.0);
                let sway = (self.clock * 0.9 + x * 0.3 + up * 2.0).sin() * up * 2.0;
                canvas.set(
                    (x + sway) as i32,
                    (floor - i as f32) as i32,
                    PLANT.mix(NIGHT, up * 0.4),
                );
            }
        }

        for bubble in &self.bubbles {
            canvas.set(
                bubble.pos.0 as i32,
                bubble.pos.1 as i32,
                BUBBLE.mix(NIGHT, 0.3),
            );
        }
        for snack in &self.snacks {
            let fade = (snack.age / FOOD_LIFETIME).powi(2) * 0.8;
            canvas.set(
                snack.pos.0 as i32,
                snack.pos.1 as i32,
                FOOD.mix(NIGHT, fade),
            );
        }
        for fish in &self.fish {
            draw_fish(canvas, fish);
        }

        // MIMO, in front of the glass.
        let face = Face::fit(w, h, 0.16);
        eyes::draw_face(canvas, &face, mimo, EYE)
    }
}

/// An oval body with a forked tail and a dark eye.
fn draw_fish(canvas: &mut PixelCanvas, fish: &Fish) {
    let (cx, cy) = fish.pos;
    let (len, half_h) = (fish.length, (fish.length * 0.55).max(1.0));
    let tail = len * 0.7;
    let x0 = (cx - len - tail).floor() as i32;
    let x1 = (cx + len + tail).ceil() as i32;
    for py in (cy - half_h - 1.0).floor() as i32..=(cy + half_h + 1.0).ceil() as i32 {
        for px in x0..=x1 {
            let (sx, sy) = (px as f32 + 0.5, py as f32 + 0.5);
            // Body coordinates with +x towards the head.
            let bx = (sx - cx) * fish.facing;
            let by = sy - cy;
            let body = (bx / len).powi(2) + (by / half_h).powi(2) <= 1.0;
            let behind = -bx - len * 0.8;
            let tail_fin = behind >= 0.0 && behind <= tail && by.abs() <= behind * 0.9 + 0.3;
            if body || tail_fin {
                canvas.set(px, py, fish.color);
            }
        }
    }
    let eye_x = cx + fish.facing * len * 0.5;
    canvas.set(eye_x as i32, (cy - half_h * 0.2) as i32, NIGHT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::personality::Personality;

    fn tick(
        aquarium: &mut Aquarium,
        mimo: &mut Mimo,
        p: &mut Personality,
        size: (f32, f32),
        seconds: f32,
    ) {
        for _ in 0..(seconds * 30.0) as usize {
            let world = World {
                mimo,
                personality: p,
                size,
            };
            aquarium.update(1.0 / 30.0, world);
        }
    }

    #[test]
    fn fish_stay_in_the_water() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut aquarium = Aquarium::default();
        for size in [(80.0, 40.0), (200.0, 90.0), (30.0, 14.0)] {
            tick(&mut aquarium, &mut mimo, &mut p, size, 30.0);
            assert!(aquarium.fish.len() >= 3);
            for fish in &aquarium.fish {
                assert!(fish.pos.0 >= 0.0 && fish.pos.0 <= size.0);
                assert!(fish.pos.1 >= 0.0 && fish.pos.1 <= size.1);
            }
        }
    }

    #[test]
    fn fish_eat_the_snacks() {
        let (mut mimo, mut p) = (Mimo::default(), Personality::default());
        let mut aquarium = Aquarium::default();
        tick(&mut aquarium, &mut mimo, &mut p, (80.0, 40.0), 0.1);
        assert!(aquarium.on_key(KeyCode::Char(' ')));
        assert_eq!(aquarium.snacks.len(), 3);
        tick(
            &mut aquarium,
            &mut mimo,
            &mut p,
            (80.0, 40.0),
            FOOD_LIFETIME - 1.0,
        );
        assert!(aquarium.snacks.is_empty(), "all eaten before dissolving");
    }
}
