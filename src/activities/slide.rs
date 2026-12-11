//! Moving MIMO's face from side to side with the arrows or the mouse, for
//! games where the face is the paddle or the basket.

use ratatui::crossterm::event::KeyCode;

use crate::anim::approach;
use crate::events::Pointer;

/// A horizontal position that glides towards where you want it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Slide {
    pub x: f32,
    pub(super) target: f32,
}

impl Slide {
    pub fn place(&mut self, x: f32) {
        self.x = x;
        self.target = x;
    }

    /// Arrow keys nudge the target by `step`. Returns `true` if used.
    pub fn on_key(&mut self, key: KeyCode, step: f32) -> bool {
        match key {
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('a') => self.target -= step,
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('d') => self.target += step,
            _ => return false,
        }
        true
    }

    /// The pointer pulls the target along. Returns `true` if used.
    pub fn on_mouse(&mut self, pointer: Pointer, at: (f32, f32)) -> bool {
        match pointer {
            Pointer::Move | Pointer::Drag | Pointer::Press => {
                self.target = at.0;
                true
            }
            _ => false,
        }
    }

    /// Glides towards the target, kept within `min..=max`.
    pub fn update(&mut self, dt: f32, min: f32, max: f32) {
        let (min, max) = (min.min(max), max.max(min));
        self.target = self.target.clamp(min, max);
        self.x = approach(self.x, self.target, 18.0, dt).clamp(min, max);
    }
}
