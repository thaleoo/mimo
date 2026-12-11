//! Terminal input, read without blocking the animation.

use std::io;
use std::time::Duration;

use ratatui::crossterm::event::{
    self, Event, KeyEvent, KeyEventKind, MouseButton, MouseEvent, MouseEventKind,
};

/// The terminal events MIMO cares about.
#[derive(Clone, Copy, Debug)]
pub enum Input {
    Key(KeyEvent),
    /// A key came up (only with the kitty keyboard protocol).
    Release(KeyEvent),
    Mouse(Mouse),
    /// The terminal window gained (`true`) or lost focus.
    Focus(bool),
    Resize,
}

/// A pointer event at a terminal cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mouse {
    pub kind: Pointer,
    pub column: u16,
    pub row: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    Move,
    Press,
    Drag,
    Release,
    ScrollUp,
    ScrollDown,
}

/// Waits at most `timeout` for input, then drains whatever else is already
/// queued. Never waits longer than `timeout`, so frames keep their pace.
pub fn poll(timeout: Duration) -> io::Result<Vec<Input>> {
    let mut inputs = Vec::new();
    if !event::poll(timeout)? {
        return Ok(inputs);
    }
    loop {
        let input = match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Release => Some(Input::Release(key)),
            Event::Key(key) => Some(Input::Key(key)),
            Event::Mouse(mouse) => pointer(mouse).map(Input::Mouse),
            Event::FocusGained => Some(Input::Focus(true)),
            Event::FocusLost => Some(Input::Focus(false)),
            Event::Resize(..) => Some(Input::Resize),
            _ => None,
        };
        inputs.extend(input);
        if !event::poll(Duration::ZERO)? {
            return Ok(inputs);
        }
    }
}

/// Only the left button matters; other buttons count as plain movement.
fn pointer(mouse: MouseEvent) -> Option<Mouse> {
    let kind = match mouse.kind {
        MouseEventKind::Down(MouseButton::Left) => Pointer::Press,
        MouseEventKind::Drag(MouseButton::Left) => Pointer::Drag,
        MouseEventKind::Up(MouseButton::Left) => Pointer::Release,
        MouseEventKind::Moved | MouseEventKind::Down(_) | MouseEventKind::Drag(_) => Pointer::Move,
        MouseEventKind::ScrollUp => Pointer::ScrollUp,
        MouseEventKind::ScrollDown => Pointer::ScrollDown,
        _ => return None,
    };
    Some(Mouse {
        kind,
        column: mouse.column,
        row: mouse.row,
    })
}
