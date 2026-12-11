//! MIMO: a little creature that lives in your terminal.

mod activities;
mod anim;
mod app;
mod bar;
mod command;
mod events;
mod focus;
mod health;
mod home;
mod info;
mod lang;
mod menu;
mod mimo;
mod net;
mod options;
mod paths;
mod repo;
mod settings;
mod sound;
mod ui;
mod weather;

use std::io::{self, stdout};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    DisableFocusChange, DisableMouseCapture, EnableFocusChange, EnableMouseCapture,
    KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::supports_keyboard_enhancement;

use app::App;
use settings::Settings;

/// About 30 frames per second: smooth, and gentle on the CPU.
const FRAME: Duration = Duration::from_millis(33);
/// Longest step the simulation takes at once (after a stall or suspend).
const MAX_STEP: f32 = 0.1;

fn main() -> io::Result<()> {
    // The sound library may print warnings to stderr, which would scribble
    // over the screen. Hide stderr while MIMO runs; it comes back on exit
    // and before any panic message.
    silence_stderr();
    let settings = Settings::load();
    let audio = sound::start(settings.mix());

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
        restore_stderr();
        ratatui_hook(info);
    }));

    // Where the terminal can say when a key comes up, held keys move
    // without the repeat delay.
    if supports_keyboard_enhancement().unwrap_or(false)
        && execute!(
            stdout(),
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::REPORT_EVENT_TYPES)
        )
        .is_ok()
    {
        activities::set_exact_keys(true);
        ENHANCED.store(true, Ordering::SeqCst);
    }
    let result = execute!(stdout(), EnableMouseCapture, EnableFocusChange)
        .and_then(|()| run(&mut terminal, settings));
    drop(audio);
    restore();
    result
}

/// Whether the kitty keyboard flags were pushed (and must be popped).
static ENHANCED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The real stderr while it is hidden.
#[cfg(unix)]
static SAVED_STDERR: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

/// Audio libraries (ALSA above all) print to stderr, which would scribble
/// over the screen. Windows' audio doesn't, so there it stays as it is.
#[cfg(not(unix))]
fn silence_stderr() {}

#[cfg(not(unix))]
fn restore_stderr() {}

#[cfg(unix)]
fn silence_stderr() {
    // SAFETY: plain file descriptor calls on our own process's stderr.
    unsafe {
        let saved = libc::dup(libc::STDERR_FILENO);
        let null = libc::open(c"/dev/null".as_ptr(), libc::O_WRONLY);
        if saved < 0 || null < 0 {
            return;
        }
        libc::dup2(null, libc::STDERR_FILENO);
        libc::close(null);
        SAVED_STDERR.store(saved, Ordering::SeqCst);
    }
}

#[cfg(unix)]
fn restore_stderr() {
    let saved = SAVED_STDERR.swap(-1, Ordering::SeqCst);
    if saved >= 0 {
        // SAFETY: `saved` is a descriptor we duplicated and still own.
        unsafe {
            libc::dup2(saved, libc::STDERR_FILENO);
            libc::close(saved);
        }
    }
}

/// Stops capturing the mouse and focus changes. Errors are ignored: this
/// runs while tearing down, when there is nothing better to do.
fn release_input() {
    if ENHANCED.swap(false, Ordering::SeqCst) {
        let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
    }
    let _ = execute!(stdout(), DisableMouseCapture, DisableFocusChange);
}

fn restore() {
    release_input();
    ratatui::restore();
    restore_stderr();
}

fn run(terminal: &mut DefaultTerminal, settings: Settings) -> io::Result<()> {
    let mut app = App::with_settings(settings);
    let result = run_loop(terminal, &mut app);
    // Leaving pauses whatever focus block was going on.
    app.shutdown();
    result
}

fn run_loop(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    let mut last = Instant::now();
    while app.is_running() {
        let frame = terminal.draw(|frame| ui::draw(frame, app))?;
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
