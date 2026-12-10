//! The classic bouncing screensaver, except the logo is MIMO's eyes.

use super::{World, rescale};
use crate::anim::{chance, random, sign};
use crate::mimo::{Expression, Mimo};
use crate::sound::{self, Sfx};
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{self, Face};
use crate::ui::palette::{EYE, Rgb};

/// Colors the logo cycles through when it hits a corner.
const COLORS: [Rgb; 6] = [
    EYE,
    Rgb(255, 179, 138),
    Rgb(185, 166, 255),
    Rgb(245, 224, 138),
    Rgb(138, 200, 255),
    Rgb(255, 143, 177),
];

/// Two walls touched within this many pixels of travel make a corner.
const CORNER_SLACK: f32 = 1.0;

pub struct Dvd {
    size: (f32, f32),
    /// Center of the logo, in pixels.
    pos: (f32, f32),
    /// Direction of travel, normalized.
    dir: (f32, f32),
    color: usize,
    corners: u32,
    /// Seconds since the last bounce on each axis.
    since_hit: (f32, f32),
}

impl Default for Dvd {
    fn default() -> Self {
        let angle = random(0.45, 0.75);
        Self {
            size: (0.0, 0.0),
            pos: (0.0, 0.0),
            dir: (angle.cos() * sign(), angle.sin() * sign()),
            color: 0,
            corners: 0,
            since_hit: (f32::INFINITY, f32::INFINITY),
        }
    }
}

/// What happened on a step.
#[derive(Debug, PartialEq, Eq)]
enum Hit {
    None,
    Wall,
    Corner,
}

impl Dvd {
    pub fn corners(&self) -> u32 {
        self.corners
    }

    /// The logo: MIMO's eyes, smaller, centered on `pos`.
    fn face(&self) -> Face {
        let (w, h) = self.size;
        let hh = (h * 0.13).clamp(2.5, 6.0).min(w * 0.045).max(1.0);
        let hw = hh * 0.8;
        Face {
            center: self.pos,
            half: (hw, hh),
            spacing: hw * 3.1,
            reach: (hw * 0.25, hh * 0.2),
        }
    }

    /// Half extent of the logo's bounding box.
    fn half_extent(&self) -> (f32, f32) {
        let (w, h) = self.face().extent();
        (w / 2.0, h / 2.0)
    }

    pub fn update(&mut self, dt: f32, world: World) {
        if world.size != self.size {
            self.resize(world.size);
        }
        match self.step(dt) {
            Hit::Corner => {
                self.corners += 1;
                sound::cue(Sfx::Corner);
                self.color = (self.color + 1) % COLORS.len();
                world.mimo.squash(0.9);
                world.personality.feel(Expression::Excited, 1.8);
            }
            Hit::Wall => {
                world.mimo.squash(0.45);
                if chance(0.4) {
                    world.mimo.blink();
                }
            }
            Hit::None => {}
        }
        // Look where it's going.
        world.mimo.look(self.dir.0 * 0.9, self.dir.1 * 0.9);
    }

    fn resize(&mut self, size: (f32, f32)) {
        if self.size == (0.0, 0.0) {
            self.size = size;
            self.pos = (size.0 * random(0.3, 0.7), size.1 * random(0.3, 0.7));
        } else {
            self.pos = (
                rescale(self.pos.0, self.size.0, size.0),
                rescale(self.pos.1, self.size.1, size.1),
            );
            self.size = size;
        }
        let (ex, ey) = self.half_extent();
        self.pos.0 = self
            .pos
            .0
            .clamp(ex.min(size.0 / 2.0), (size.0 - ex).max(size.0 / 2.0));
        self.pos.1 = self
            .pos
            .1
            .clamp(ey.min(size.1 / 2.0), (size.1 - ey).max(size.1 / 2.0));
    }

    fn step(&mut self, dt: f32) -> Hit {
        let (w, h) = self.size;
        let (ex, ey) = self.half_extent();
        if w < ex * 2.0 + 2.0 || h < ey * 2.0 + 2.0 {
            // No room to bounce: stay in the middle.
            self.pos = (w / 2.0, h / 2.0);
            return Hit::None;
        }
        // A calm pace that scales with the screen.
        let speed = w.min(h * 2.0) * 0.16 + 6.0;
        self.pos.0 += self.dir.0 * speed * dt;
        self.pos.1 += self.dir.1 * speed * dt;

        let (min_x, max_x, min_y, max_y) = (ex, w - ex, ey, h - ey);
        self.since_hit.0 += dt;
        self.since_hit.1 += dt;
        let mut hit_x = false;
        let mut hit_y = false;
        if self.pos.0 <= min_x || self.pos.0 >= max_x {
            self.pos.0 = self.pos.0.clamp(min_x, max_x);
            self.dir.0 = if self.pos.0 <= min_x {
                self.dir.0.abs()
            } else {
                -self.dir.0.abs()
            };
            hit_x = true;
            self.since_hit.0 = 0.0;
        }
        if self.pos.1 <= min_y || self.pos.1 >= max_y {
            self.pos.1 = self.pos.1.clamp(min_y, max_y);
            self.dir.1 = if self.pos.1 <= min_y {
                self.dir.1.abs()
            } else {
                -self.dir.1.abs()
            };
            hit_y = true;
            self.since_hit.1 = 0.0;
        }

        // A corner is both walls within a pixel of travel. The second of the
        // two bounces makes the call, so a corner only counts once.
        let window = CORNER_SLACK / speed;
        let corner = (hit_x && self.since_hit.1 <= window) || (hit_y && self.since_hit.0 <= window);
        if corner {
            Hit::Corner
        } else if hit_x || hit_y {
            Hit::Wall
        } else {
            Hit::None
        }
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        eyes::draw_face(canvas, &self.face(), mimo, COLORS[self.color])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dvd(size: (f32, f32), pos: (f32, f32), dir: (f32, f32)) -> Dvd {
        Dvd {
            size,
            pos,
            dir,
            color: 0,
            corners: 0,
            since_hit: (f32::INFINITY, f32::INFINITY),
        }
    }

    #[test]
    fn a_near_corner_counts_once() {
        let size = (80.0, 40.0);
        let probe = dvd(size, (0.0, 0.0), (1.0, 0.0));
        let (ex, ey) = probe.half_extent();
        let s = std::f32::consts::FRAC_1_SQRT_2;
        // Reaches the right wall one frame before the top wall.
        let mut d = dvd(size, (80.0 - ex - 0.2, ey + 0.6), (s, -s));
        let hits: Vec<Hit> = (0..4).map(|_| d.step(1.0 / 30.0)).collect();
        let corners = hits.iter().filter(|h| **h == Hit::Corner).count();
        assert_eq!(corners, 1, "{hits:?}");
    }

    #[test]
    fn corners_are_rare() {
        let mut total = 0;
        for seed in 0..20 {
            fastrand::seed(seed);
            let mut d = Dvd::default();
            d.resize((80.0, 40.0));
            total += (0..(120 * 30))
                .filter(|_| d.step(1.0 / 30.0) == Hit::Corner)
                .count();
        }
        // On average, a corner every minute or so at most.
        assert!(total <= 20 * 2, "{total} corners in 20 runs of two minutes");
    }

    #[test]
    fn stays_inside_the_stage() {
        let mut d = dvd((80.0, 40.0), (40.0, 20.0), (0.8, 0.6));
        let (ex, ey) = d.half_extent();
        for _ in 0..5000 {
            d.step(1.0 / 30.0);
            assert!(d.pos.0 >= ex && d.pos.0 <= 80.0 - ex, "{:?}", d.pos);
            assert!(d.pos.1 >= ey && d.pos.1 <= 40.0 - ey, "{:?}", d.pos);
        }
    }

    #[test]
    fn heading_straight_into_a_corner_counts_as_a_corner() {
        let size = (80.0, 40.0);
        let probe = dvd(size, (0.0, 0.0), (1.0, 0.0));
        let (ex, ey) = probe.half_extent();
        // Just shy of the top-right corner, moving diagonally into it.
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let mut d = dvd(size, (80.0 - ex - 0.3, ey + 0.3), (s, -s));
        assert_eq!(d.step(1.0 / 30.0), Hit::Corner);
        assert!(d.dir.0 < 0.0 && d.dir.1 > 0.0, "bounced back out");
    }

    #[test]
    fn a_plain_wall_is_not_a_corner() {
        let size = (80.0, 40.0);
        let probe = dvd(size, (0.0, 0.0), (1.0, 0.0));
        let (ex, _) = probe.half_extent();
        let mut d = dvd(size, (80.0 - ex - 0.1, 20.0), (1.0, 0.0));
        assert_eq!(d.step(1.0 / 30.0), Hit::Wall);
        assert!(d.dir.0 < 0.0);
    }

    #[test]
    fn a_tiny_stage_does_not_panic() {
        let mut d = dvd((4.0, 4.0), (2.0, 2.0), (1.0, 0.0));
        assert_eq!(d.step(0.1), Hit::None);
    }
}
