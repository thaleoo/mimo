//! Moving MIMO's face from side to side with the arrows or the mouse, for
//! games where the face is the paddle or the basket.

use ratatui::crossterm::event::KeyCode;

use super::hold::Hold;
use crate::anim::approach;
use crate::events::Pointer;

/// A horizontal position that glides towards where you want it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Slide {
    pub x: f32,
    pub(super) target: f32,
    hold: Hold,
}

fn direction(key: KeyCode) -> Option<f32> {
    match key {
        KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('a') => Some(-1.0),
        KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('d') => Some(1.0),
        _ => None,
    }
}

impl Slide {
    pub fn place(&mut self, x: f32) {
        self.x = x;
        self.target = x;
    }

    /// Arrow keys move while held. Returns `true` if used.
    pub fn on_key(&mut self, key: KeyCode) -> bool {
        match direction(key) {
            Some(dir) => {
                self.hold.press(dir);
                true
            }
            None => false,
        }
    }

    pub fn on_release(&mut self, key: KeyCode) {
        if let Some(dir) = direction(key) {
            self.hold.release(dir);
        }
    }

    /// The pointer pulls the target along. Returns `true` if used.
    pub fn on_mouse(&mut self, pointer: Pointer, at: (f32, f32)) -> bool {
        match pointer {
            Pointer::Move | Pointer::Drag | Pointer::Press => {
                self.hold.stop();
                self.target = at.0;
                true
            }
            _ => false,
        }
    }

    /// Glides towards the target, kept within `min..=max`.
    pub fn update(&mut self, dt: f32, min: f32, max: f32) {
        let (min, max) = (min.min(max), max.max(min));
        // Held keys cross the whole width in about a second.
        let speed = (max - min).max(8.0) * 1.1;
        let share = self.hold.update(dt);
        if share != 0.0 {
            self.x = (self.x + share * speed * dt).clamp(min, max);
            self.target = self.x;
            return;
        }
        self.target = self.target.clamp(min, max);
        self.x = approach(self.x, self.target, 18.0, dt).clamp(min, max);
    }
}
