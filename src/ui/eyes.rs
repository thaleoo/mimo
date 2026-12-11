//! Rasterizes MIMO's eyes onto the pixel canvas.
//!
//! Each eye is a rounded pill. Lids are cuts through it: a straight, slanted
//! cut from above and an arched cut from below (the smiling eye).

use super::canvas::PixelCanvas;
use super::palette::{GLINT, Rgb};
use crate::mimo::{EyeShape, LEFT, Mimo, RIGHT};

/// Everything needed to draw one eye.
pub struct Eye {
    /// Center in pixels.
    pub center: (f32, f32),
    /// Base half width and half height in pixels, before the shape scales it.
    pub half: (f32, f32),
    pub shape: EyeShape,
    /// 0 = open, 1 = closed.
    pub closure: f32,
    /// `1.0` when the nose is to the right of this eye (MIMO's left eye),
    /// `-1.0` otherwise. Lid slants mirror with it.
    pub inner: f32,
    pub color: Rgb,
    /// Where the eye is looking, to nudge the glint. `None` hides it.
    pub glint: Option<(f32, f32)>,
}

pub fn draw_eye(canvas: &mut PixelCanvas, eye: &Eye) {
    let open = 1.0 - eye.closure.clamp(0.0, 1.0);
    let hw = (eye.half.0 * eye.shape.width).max(0.6);
    let full_hh = eye.half.1 * eye.shape.height;
    // A closed eye still shows as a thin line.
    let hh = (full_hh * open).max(0.55);
    // Centers snap to the pixel grid so both halves of the eye sample alike.
    let cx = eye.center.0.round();
    // Lids meet a little below the middle, like real ones. Vertically the
    // center sits on a pixel's middle, so a closed eye is a one-pixel line.
    let cy =
        (eye.center.1 + eye.shape.offset_y * eye.half.1 + (full_hh - hh) * 0.3 - 0.5).round() + 0.5;

    // Lid cuts fade out as the eye closes, so the closed line stays whole.
    let cut = (open * 1.6).min(1.0);
    let lid_top = eye.shape.lid_top * cut;
    let lid_tilt = eye.shape.lid_tilt * cut;
    let lid_bottom = eye.shape.lid_bottom * cut;

    let radius = hw.min(hh) * 0.92;
    let (x0, x1) = ((cx - hw).floor() as i32, (cx + hw).ceil() as i32);
    let (y0, y1) = ((cy - hh).floor() as i32, (cy + hh).ceil() as i32);

    for py in y0..=y1 {
        for px in x0..=x1 {
            let (sx, sy) = (px as f32 + 0.5, py as f32 + 0.5);
            if rounded_rect_distance(sx - cx, sy - cy, hw, hh, radius) > 0.0 {
                continue;
            }
            let xr = ((sx - cx) / hw).clamp(-1.0, 1.0);
            let top = cy - hh + 2.0 * hh * lid_top + lid_tilt * hh * 0.6 * xr * eye.inner;
            if sy < top {
                continue;
            }
            if lid_bottom > 0.01 {
                let bottom = cy + hh - lid_bottom * 2.0 * hh * (1.0 - 0.65 * xr * xr);
                if sy > bottom {
                    continue;
                }
            }
            canvas.set(px, py, eye.color);
        }
    }

    // A small highlight, only where the eye is drawn and big enough to carry it.
    if let Some((lx, ly)) = eye.glint
        && hh >= 2.5
        && hw >= 2.0
    {
        let gx = cx - hw * 0.4 + lx * hw * 0.15;
        let gy = cy - hh * 0.45 + ly * hh * 0.1;
        let r = (hw.min(hh) * 0.2).max(0.75);
        for py in (gy - r).floor() as i32..=(gy + r).ceil() as i32 {
            for px in (gx - r).floor() as i32..=(gx + r).ceil() as i32 {
                let (dx, dy) = (px as f32 + 0.5 - gx, py as f32 + 0.5 - gy);
                if dx * dx + dy * dy <= r * r && canvas.get(px, py) == Some(eye.color) {
                    canvas.set(px, py, GLINT.mix(eye.color, 0.25));
                }
            }
        }
    }
}

/// Signed distance from a point (relative to the center) to a rounded rect.
fn rounded_rect_distance(x: f32, y: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = x.abs() - (hw - r);
    let qy = y.abs() - (hh - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// Where and how big MIMO's face is inside some area.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub center: (f32, f32),
    /// Base half size of each eye.
    pub half: (f32, f32),
    /// Distance between the eye centers.
    pub spacing: f32,
    /// How far the eyes travel when looking around.
    pub reach: (f32, f32),
}

impl Face {
    /// A face centered in a `width × height` pixel area, with eyes whose
    /// half height is about `size` of the area's height, shrunk to fit.
    pub fn fit(width: f32, height: f32, size: f32) -> Face {
        let mut hh = (height * size).clamp(1.5, 14.0);
        // Eye half width, spacing and reach in units of the half width.
        const ASPECT: f32 = 0.8;
        const SPACING: f32 = 3.1;
        const REACH: f32 = 1.0;
        let needed = hh * ASPECT * (SPACING + 2.5 + 2.0 * REACH);
        if needed > width * 0.92 {
            hh *= width * 0.92 / needed;
        }
        let hw = hh * ASPECT;
        Face {
            center: (width / 2.0, height / 2.0),
            half: (hw, hh),
            spacing: hw * SPACING,
            reach: (hw * REACH, hh * 0.5),
        }
    }

    /// Bounding box of the whole face (both eyes, any gaze), in pixels:
    /// `(width, height)`.
    pub fn extent(&self) -> (f32, f32) {
        (
            self.spacing + self.half.0 * 2.5 + self.reach.0 * 2.0,
            self.half.1 * 2.6 + self.reach.1 * 2.0,
        )
    }

    /// Where one eye's center is for a given gaze.
    pub fn eye_center(&self, side: usize, gaze: (f32, f32)) -> (f32, f32) {
        let dir = if side == LEFT { -1.0 } else { 1.0 };
        (
            self.center.0 + dir * self.spacing / 2.0 + gaze.0 * self.reach.0,
            self.center.1 + gaze.1 * self.reach.1,
        )
    }

    /// Which eye, if any, is under a point (with a little slack, since
    /// terminal cells are coarse).
    pub fn eye_at(&self, point: (f32, f32), gaze: (f32, f32)) -> Option<usize> {
        [LEFT, RIGHT].into_iter().find(|&side| {
            let (cx, cy) = self.eye_center(side, gaze);
            (point.0 - cx).abs() <= self.half.0 * 1.25 + 0.5
                && (point.1 - cy).abs() <= self.half.1 * 1.2 + 0.5
        })
    }

    /// Whether a point is near the face: inside its extent grown by `grow`.
    pub fn near(&self, point: (f32, f32), grow: f32) -> bool {
        let (w, h) = self.extent();
        (point.0 - self.center.0).abs() <= w / 2.0 * grow
            && (point.1 - self.center.1).abs() <= h / 2.0 * grow
    }

    /// The gaze that looks at a point.
    pub fn gaze_toward(&self, point: (f32, f32)) -> (f32, f32) {
        let x = (point.0 - self.center.0) / (self.spacing / 2.0 + self.half.0 * 2.0);
        let y = (point.1 - self.center.1) / (self.half.1 * 2.0);
        (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0))
    }
}

/// Draws both eyes following MIMO's current state. Returns the top-right
/// corner of the right eye, a good anchor for things like sleepy "z"s.
pub fn draw_face(canvas: &mut PixelCanvas, face: &Face, mimo: &Mimo, color: Rgb) -> (f32, f32) {
    let (gx, gy) = mimo.gaze();
    let color = mimo.tint(color);
    let mut anchor = face.center;
    super::outfit::draw_behind(canvas, face, (gx, gy));
    for side in [LEFT, RIGHT] {
        let dir = if side == LEFT { -1.0 } else { 1.0 };
        // The eye on the side MIMO looks towards grows a touch: fake perspective.
        let perspective = 1.0 + 0.07 * gx * dir;
        let center = face.eye_center(side, (gx, gy));
        let half = (face.half.0 * perspective, face.half.1 * perspective);
        draw_eye(
            canvas,
            &Eye {
                center,
                half,
                shape: mimo.shape(side),
                closure: mimo.closure(side),
                inner: -dir,
                color,
                glint: Some((gx, gy)),
            },
        );
        if side == RIGHT {
            anchor = (center.0 + half.0, center.1 - half.1);
        }
    }
    super::outfit::draw_front(canvas, face, (gx, gy));
    anchor
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::Expression;

    const COLOR: Rgb = Rgb(1, 2, 3);

    fn eye(shape: EyeShape, closure: f32) -> Eye {
        Eye {
            center: (20.0, 20.0),
            half: (8.0, 10.0),
            shape,
            closure,
            inner: 1.0,
            color: COLOR,
            glint: None,
        }
    }

    fn lit(canvas: &PixelCanvas) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        for y in 0..canvas.height() as i32 {
            for x in 0..canvas.width() as i32 {
                if canvas.get(x, y).is_some() {
                    out.push((x, y));
                }
            }
        }
        out
    }

    fn rows(canvas: &PixelCanvas) -> usize {
        let mut ys: Vec<i32> = lit(canvas).into_iter().map(|(_, y)| y).collect();
        ys.dedup();
        ys.len()
    }

    #[test]
    fn an_open_eye_is_a_symmetric_pill() {
        let mut canvas = PixelCanvas::new(40, 20);
        draw_eye(&mut canvas, &eye(EyeShape::OPEN, 0.0));
        let pixels = lit(&canvas);
        assert!(pixels.len() > 150);
        for &(x, y) in &pixels {
            assert!(canvas.get(39 - x, y).is_some(), "mirror of {x},{y}");
        }
    }

    #[test]
    fn a_closed_eye_is_a_thin_line() {
        let mut canvas = PixelCanvas::new(40, 20);
        draw_eye(&mut canvas, &eye(Expression::Sleepy.eyes()[0], 1.0));
        assert_eq!(rows(&canvas), 1);
    }

    #[test]
    fn lids_remove_part_of_the_eye() {
        let count = |shape| {
            let mut canvas = PixelCanvas::new(40, 20);
            draw_eye(&mut canvas, &eye(shape, 0.0));
            lit(&canvas).len()
        };
        let open = count(EyeShape::OPEN);
        let happy = count(Expression::Happy.eyes()[0]);
        let sleepy = count(Expression::Sleepy.eyes()[0]);
        assert!(happy < open * 3 / 4, "{happy} vs {open}");
        assert!(sleepy < open * 3 / 4, "{sleepy} vs {open}");
    }

    #[test]
    fn hit_testing_finds_the_eye_under_the_pointer() {
        let face = Face::fit(80.0, 40.0, 0.22);
        let left = face.eye_center(LEFT, (0.0, 0.0));
        let right = face.eye_center(RIGHT, (0.0, 0.0));
        assert_eq!(face.eye_at(left, (0.0, 0.0)), Some(LEFT));
        assert_eq!(face.eye_at(right, (0.0, 0.0)), Some(RIGHT));
        assert_eq!(face.eye_at(face.center, (0.0, 0.0)), None);
        assert_eq!(face.eye_at((1.0, 1.0), (0.0, 0.0)), None);
        assert!(face.near(face.center, 1.0));
        assert!(!face.near((0.0, 0.0), 1.0));
        let (gx, _) = face.gaze_toward((79.0, 20.0));
        assert!(gx > 0.9);
    }

    #[test]
    fn the_face_fits_narrow_areas() {
        for (w, h) in [(20.0, 12.0), (80.0, 44.0), (300.0, 120.0), (30.0, 200.0)] {
            let face = Face::fit(w, h, 0.22);
            let (fw, fh) = face.extent();
            assert!(fw <= w, "{w}x{h}: {fw}");
            assert!(fh <= h, "{w}x{h}: {fh}");
        }
    }
}
