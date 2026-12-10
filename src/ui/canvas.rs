//! A tiny pixel canvas drawn with half blocks.
//!
//! Every terminal cell holds two vertical pixels (`▀` / `▄` / `█`), so pixels
//! come out roughly square. Half blocks render reliably in common terminals,
//! unlike some denser glyph sets.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::palette::Rgb;

pub struct PixelCanvas {
    width: usize,
    height: usize,
    pixels: Vec<Option<Rgb>>,
}

impl PixelCanvas {
    /// A canvas covering `cols × rows` cells (`cols × 2·rows` pixels).
    pub fn new(cols: u16, rows: u16) -> Self {
        let width = cols as usize;
        let height = rows as usize * 2;
        Self {
            width,
            height,
            pixels: vec![None; width * height],
        }
    }

    pub fn width(&self) -> f32 {
        self.width as f32
    }

    pub fn height(&self) -> f32 {
        self.height as f32
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Rgb> {
        self.index(x, y).and_then(|i| self.pixels[i])
    }

    /// Sets a pixel; anything outside the canvas is ignored.
    pub fn set(&mut self, x: i32, y: i32, color: Rgb) {
        if let Some(i) = self.index(x, y) {
            self.pixels[i] = Some(color);
        }
    }

    /// Fills the pixels whose centers fall inside the circle.
    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: Rgb) {
        let r2 = radius * radius;
        for y in (cy - radius).floor() as i32..=(cy + radius).ceil() as i32 {
            for x in (cx - radius).floor() as i32..=(cx + radius).ceil() as i32 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                if dx * dx + dy * dy <= r2 {
                    self.set(x, y, color);
                }
            }
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let in_bounds = x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height;
        in_bounds.then(|| y as usize * self.width + x as usize)
    }

    /// Writes the canvas into `area`. Empty cells are left untouched, so the
    /// terminal background shows through and text can share the space.
    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        let cols = self.width.min(area.width as usize);
        let rows = (self.height / 2).min(area.height as usize);
        for row in 0..rows {
            for col in 0..cols {
                let top = self.pixels[(row * 2) * self.width + col];
                let bottom = self.pixels[(row * 2 + 1) * self.width + col];
                let Some(cell) = buf.cell_mut((area.x + col as u16, area.y + row as u16)) else {
                    continue;
                };
                match (top, bottom) {
                    (Some(t), Some(b)) if t == b => {
                        cell.set_char('█').set_fg(t.color());
                    }
                    (Some(t), Some(b)) => {
                        cell.set_char('▀').set_fg(t.color()).set_bg(b.color());
                    }
                    (Some(t), None) => {
                        cell.set_char('▀').set_fg(t.color());
                    }
                    (None, Some(b)) => {
                        cell.set_char('▄').set_fg(b.color());
                    }
                    (None, None) => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_blocks_combine_two_pixels_per_cell() {
        let red = Rgb(255, 0, 0);
        let blue = Rgb(0, 0, 255);
        let mut canvas = PixelCanvas::new(4, 1);
        canvas.set(0, 0, red);
        canvas.set(0, 1, red);
        canvas.set(1, 0, red);
        canvas.set(2, 1, blue);
        canvas.set(3, 0, red);
        canvas.set(3, 1, blue);

        let area = Rect::new(0, 0, 4, 1);
        let mut buf = Buffer::empty(area);
        canvas.render(area, &mut buf);
        assert_eq!(buf[(0, 0)].symbol(), "█");
        assert_eq!(buf[(1, 0)].symbol(), "▀");
        assert_eq!(buf[(2, 0)].symbol(), "▄");
        assert_eq!(buf[(3, 0)].symbol(), "▀");
    }

    #[test]
    fn drawing_outside_is_ignored() {
        let mut canvas = PixelCanvas::new(2, 2);
        canvas.set(-1, 0, Rgb(1, 1, 1));
        canvas.set(2, 0, Rgb(1, 1, 1));
        canvas.set(0, 4, Rgb(1, 1, 1));
        canvas.fill_circle(0.0, 0.0, 10.0, Rgb(2, 2, 2));
        assert_eq!(canvas.get(1, 3), Some(Rgb(2, 2, 2)));
    }

    #[test]
    fn render_is_clipped_to_a_smaller_area() {
        let mut canvas = PixelCanvas::new(10, 10);
        canvas.fill_circle(5.0, 10.0, 20.0, Rgb(9, 9, 9));
        let area = Rect::new(0, 0, 3, 2);
        let mut buf = Buffer::empty(area);
        canvas.render(area, &mut buf);
    }
}
