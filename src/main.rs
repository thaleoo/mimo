//! MIMO: a little creature that lives in your terminal.

mod activities;
mod anim;
mod app;
mod events;
mod home;
mod menu;
mod mimo;
mod ui;

use std::io::{self, stdout};
use std::time::{Duration, Instant};

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    DisableFocusChange, DisableMouseCapture, EnableFocusChange, EnableMouseCapture,
};
use ratatui::crossterm::execute;

use app::App;

/// About 30 frames per second: smooth, and gentle on the CPU.
const FRAME: Duration = Duration::from_millis(33);
/// Longest step the simulation takes at once (after a stall or suspend).
const MAX_STEP: f32 = 0.1;

fn main() -> io::Result<()> {
    // `try_init` installs a panic hook that restores the terminal; ours runs
    // first and also hands the mouse back.
    let mut terminal = match ratatui::try_init() {
        Ok(terminal) => terminal,
        Err(err) => {
            restore();
            return Err(err);
        }
    };
    let ratatui_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        release_input();
        ratatui_hook(info);
    }));

    let result =
        execute!(stdout(), EnableMouseCapture, EnableFocusChange).and_then(|()| run(&mut terminal));
    restore();
    result
}

/// Stops capturing the mouse and focus changes. Errors are ignored: this
/// runs while tearing down, when there is nothing better to do.
fn release_input() {
    let _ = execute!(stdout(), DisableMouseCapture, DisableFocusChange);
}

fn restore() {
    release_input();
    ratatui::restore();
}

fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let mut app = App::default();
    let mut last = Instant::now();
    while app.is_running() {
        let frame = terminal.draw(|frame| ui::draw(frame, &app))?;
        app.set_screen(frame.area);

        // Handle input as it arrives until the next frame is due.
        let next_frame = last + FRAME;
        loop {
            let timeout = next_frame.saturating_duration_since(Instant::now());
            for input in events::poll(timeout)? {
                app.handle(input);
            }
            if !app.is_running() || Instant::now() >= next_frame {
                break;
            }
        }

        let now = Instant::now();
        let dt = (now - last).as_secs_f32().min(MAX_STEP);
        last = now;
        app.update(dt);
    }
    Ok(())
}
