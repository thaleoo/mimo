//! Screen layout: a header, the stage where MIMO lives, and a footer.

pub mod canvas;
pub mod eyes;
pub mod info;
pub mod konsola;
pub mod menu;
pub mod noise;
pub mod options;
pub mod outfit;
pub mod palette;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::app::{App, View};
use crate::lang::tr;
use crate::mimo::Mimo;
use canvas::PixelCanvas;
use palette::{DIM, EYE, FAINT, NIGHT, Rgb, TEXT};

/// Below this, MIMO politely asks for more room.
const MIN_WIDTH: u16 = 24;
const MIN_HEIGHT: u16 = 8;

pub struct Areas {
    pub header: Rect,
    pub stage: Rect,
    pub footer: Rect,
}

pub fn areas(area: Rect) -> Areas {
    let inner_x = area.x + 1;
    let inner_width = area.width.saturating_sub(2);
    Areas {
        header: Rect::new(inner_x, area.y, inner_width, 1),
        stage: Rect::new(
            area.x,
            area.y + 1,
            area.width,
            area.height.saturating_sub(2),
        ),
        footer: Rect::new(inner_x, area.bottom().saturating_sub(1), inner_width, 1),
    }
}

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let buf = frame.buffer_mut();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        draw_too_small(buf, area);
        return;
    }
    let Areas {
        header,
        stage,
        footer,
    } = areas(area);
    outfit::wear(app.outfit());

    match &app.view {
        View::Menu(menu) if menu.hall == crate::activities::Hall::Games => {
            konsola::draw(buf, stage, menu, app.demo.as_ref(), &app.records, &app.mimo)
        }
        View::Menu(menu) => menu::draw(buf, stage, menu, &app.mimo),
        View::Options(options) => options::draw(
            buf,
            stage,
            options,
            &app.settings,
            crate::sound::available(),
            &app.mimo,
        ),
        View::Info(room) => info::draw(buf, stage, app, room.tab, &room.breathing),
        View::Home => {
            let mut canvas = PixelCanvas::new(stage.width, stage.height);
            let face = app.home.face((canvas.width(), canvas.height()));
            let anchor = eyes::draw_face(&mut canvas, &face, &app.mimo, EYE);
            canvas.render(stage, buf);
            draw_sleep(buf, stage, anchor, &app.mimo);
            draw_words(buf, stage, anchor, app.personality.words());
            draw_echo(buf, stage, app.echo());
        }
        View::Playing(running) => {
            let mut canvas = PixelCanvas::new(stage.width, stage.height);
            let anchor = running.activity.draw(&mut canvas, &app.mimo);
            canvas.render(stage, buf);
            draw_sleep(buf, stage, anchor, &app.mimo);
            draw_words(buf, stage, anchor, app.personality.words());
            running.activity.draw_text(buf, stage);
        }
    }

    draw_header(buf, header, app);
    if let Some(notice) = app.notice() {
        draw_notice(buf, stage, notice);
    }
    if app.bar.open {
        draw_bar(buf, footer, &app.bar);
    } else {
        draw_hints(buf, footer, &app.hints());
    }
}

/// Feedback from the bar, just above the footer, wrapped and centered.
fn draw_notice(buf: &mut Buffer, stage: Rect, notice: &str) {
    let width = stage.width.saturating_sub(4) as usize;
    if width < 8 || stage.height < 3 {
        return;
    }
    let mut lines: Vec<String> = Vec::new();
    for word in notice.split(' ') {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.chars().take(width).collect()),
        }
    }
    let lines = &lines[..lines.len().min(3)];
    let top = stage.bottom().saturating_sub(lines.len() as u16);
    for (i, line) in lines.iter().enumerate() {
        let len = line.chars().count() as u16;
        let x = stage.x + (stage.width.saturating_sub(len)) / 2;
        let y = top + i as u16;
        // Clear the row under the text so the stage doesn't show through.
        for cx in x.saturating_sub(1)..(x + len + 1).min(stage.right()) {
            if let Some(cell) = buf.cell_mut((cx, y)) {
                cell.set_symbol(" ");
            }
        }
        buf.set_string(x, y, line, style(DIM));
    }
}

/// `: text▏completion`, with a quiet reminder of the keys on the right.
/// It fades in as it opens, and fades again when about to close itself.
fn draw_bar(buf: &mut Buffer, area: Rect, bar: &crate::bar::Bar) {
    let fading = if bar.text.is_empty() {
        ((crate::bar::IDLE_CLOSE - bar.idle) / 1.5).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let opening = (bar.age / 0.15).clamp(0.0, 1.0);
    let strength = fading.min(opening);
    let prompt_color = FAINT.mix(EYE, strength);
    let text_color = FAINT.mix(TEXT, strength);

    let width = area.width as usize;
    let mut x = area.x;
    buf.set_string(x, area.y, ":", style(prompt_color));
    x += 2;
    let room = width.saturating_sub(4);
    // Long text scrolls: the end, where the cursor is, stays in view.
    let count = bar.text.chars().count();
    let shown: String = bar.text.chars().skip(count.saturating_sub(room)).collect();
    buf.set_string(x, area.y, &shown, style(text_color));
    x += shown.chars().count() as u16;
    // The cursor blinks slowly, and stays on while you type.
    let on = bar.idle < 0.6 || (bar.age * 1.6).fract() < 0.6;
    if x < area.right() && on {
        buf.set_string(x, area.y, "▏", style(prompt_color));
    }
    if let Some(rest) = bar.suggestion() {
        let left = area.right().saturating_sub(x + 1) as usize;
        buf.set_stringn(x + 1, area.y, &rest, left, style(FAINT));
        x += 1 + rest.chars().count() as u16;
    }
    let keys = if bar.text.is_empty() {
        tr("help · esc close", "ayuda · esc cerrar")
    } else {
        tr(
            "tab complete · enter go · esc close",
            "tab completar · enter ir · esc cerrar",
        )
    };
    let keys_width = keys.chars().count() as u16;
    if x + 4 + keys_width <= area.right() {
        buf.set_string(area.right() - keys_width, area.y, keys, style(FAINT));
    }
}

fn style(color: Rgb) -> Style {
    Style::new().fg(color.color())
}

/// `● mimo` on the left, the time in the middle, the mood on the right.
fn draw_header(buf: &mut Buffer, area: Rect, app: &App) {
    buf.set_string(area.x, area.y, "●", style(app.mimo.tint(EYE)));
    buf.set_stringn(
        area.x + 2,
        area.y,
        "mimo",
        area.width.saturating_sub(2) as usize,
        style(TEXT),
    );

    let clock = app.clock();
    let clock_width = clock.chars().count() as u16;
    let clock_x = area.x + area.width.saturating_sub(clock_width) / 2;
    let status = app.status();
    let status_width = status.chars().count() as u16;
    let status_x = area.right().saturating_sub(status_width);

    // The time is shown when it does not crowd the rest of the header.
    let clock_fits = clock_x >= area.x + 8 && clock_x + clock_width + 2 <= status_x;
    if clock_fits {
        buf.set_string(clock_x, area.y, clock, style(DIM));
    }
    if status_width + 8 <= area.width {
        buf.set_string(status_x, area.y, status, style(DIM));
    }
}

/// `key label  key label …`, centered, dropping hints that do not fit.
fn draw_hints(buf: &mut Buffer, area: Rect, hints: &[(&str, &str)]) {
    const GAP: usize = 3;
    let width_of = |(key, label): &(&str, &str)| key.chars().count() + 1 + label.chars().count();
    let mut shown = 0;
    let mut total = 0;
    for hint in hints {
        let extra = width_of(hint) + if shown > 0 { GAP } else { 0 };
        if total + extra > area.width as usize {
            break;
        }
        total += extra;
        shown += 1;
    }

    let mut x = area.x + (area.width - total as u16) / 2;
    for (i, (key, label)) in hints.iter().take(shown).enumerate() {
        if i > 0 {
            x += GAP as u16;
        }
        let (after_key, _) = buf.set_stringn(x, area.y, key, usize::MAX, style(TEXT));
        let (after_label, _) =
            buf.set_stringn(after_key + 1, area.y, label, usize::MAX, style(FAINT));
        x = after_label;
    }
}

/// Puts text at a stage cell, if it fits entirely inside the stage.
fn put(buf: &mut Buffer, stage: Rect, x: i32, y: i32, text: &str, color: Rgb) {
    let width = text.chars().count() as i32;
    let inside = x >= stage.x as i32
        && y >= stage.y as i32
        && x + width <= stage.right() as i32
        && y < stage.bottom() as i32;
    if inside {
        buf.set_string(x as u16, y as u16, text, style(color));
    }
}

/// Drifting "z"s next to closed eyes.
fn draw_sleep(buf: &mut Buffer, stage: Rect, anchor: (f32, f32), mimo: &Mimo) {
    if mimo.sleepiness() < 0.85 {
        return;
    }
    let t = mimo.clock();
    for i in 0..3 {
        let p = (t * 0.22 + i as f32 / 3.0).fract();
        let x = stage.x as f32 + anchor.0 + 1.0 + p * 5.0;
        let y = stage.y as f32 + anchor.1 / 2.0 - p * 3.5;
        let glyph = if p < 0.45 { "z" } else { "Z" };
        let color = DIM.mix(NIGHT, p * p * 0.8);
        put(buf, stage, x.round() as i32, y.round() as i32, glyph, color);
    }
}

/// A little word next to MIMO's right eye ("hey!", "hehe"…).
fn draw_words(buf: &mut Buffer, stage: Rect, anchor: (f32, f32), words: Option<&'static str>) {
    let Some(words) = words else {
        return;
    };
    let x = stage.x as f32 + anchor.0 + 1.0;
    let y = stage.y as f32 + anchor.1 / 2.0 - 1.0;
    let words = crate::lang::words(words);
    put(buf, stage, x.round() as i32, y.round() as i32, words, TEXT);
}

/// What MIMO was asked to say, centered below it, in two lines at most.
fn draw_echo(buf: &mut Buffer, stage: Rect, echo: Option<&str>) {
    let Some(echo) = echo else {
        return;
    };
    let width = stage.width.saturating_sub(4).max(1) as usize;
    let mut lines: Vec<String> = Vec::new();
    for word in format!("«{echo}»").split(' ') {
        match lines.last_mut() {
            Some(last) if last.chars().count() + 1 + word.chars().count() <= width => {
                last.push(' ');
                last.push_str(word);
            }
            _ => lines.push(word.chars().take(width).collect()),
        }
    }
    let top = stage.y + stage.height * 4 / 5;
    for (i, line) in lines.iter().take(2).enumerate() {
        let y = top + i as u16;
        if y >= stage.bottom() {
            break;
        }
        let w = line.chars().count() as u16;
        let x = stage.x + stage.width.saturating_sub(w) / 2;
        buf.set_stringn(x, y, line, width, style(TEXT));
    }
}

fn draw_too_small(buf: &mut Buffer, area: Rect) {
    let message = tr("• •  more room, please", "• •  más espacio, por favor");
    let width = (message.chars().count() as u16).min(area.width);
    let x = area.x + (area.width - width) / 2;
    let y = area.y + area.height / 2;
    buf.set_stringn(x, y, message, width as usize, style(DIM));
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::activities::Hall;

    const SIZES: [(u16, u16); 7] = [
        (1, 1),
        (10, 3),
        (24, 8),
        (80, 24),
        (200, 60),
        (300, 10),
        (30, 90),
    ];

    fn exercise(app: &mut App) {
        for (w, h) in SIZES {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            for _ in 0..30 {
                let frame = terminal.draw(|f| draw(f, app)).unwrap();
                app.set_screen(frame.area);
                app.update(1.0 / 30.0);
            }
        }
    }

    #[test]
    fn every_view_draws_at_any_size_without_panicking() {
        exercise(&mut App::default());
        for hall in [Hall::Screensavers, Hall::Games] {
            let mut app = App::default();
            app.open(hall);
            exercise(&mut app);
            for &kind in hall.kinds() {
                let mut app = App::default();
                app.play(kind, false);
                exercise(&mut app);
            }
        }
    }

    #[test]
    fn the_eyes_show_up_on_screen() {
        let app = App::default();
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|f| draw(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();
        let blocks = buffer
            .content()
            .iter()
            .filter(|c| matches!(c.symbol(), "█" | "▀" | "▄"))
            .count();
        assert!(blocks > 40, "only {blocks} eye cells");
    }

    #[test]
    fn the_header_shows_the_time() {
        let app = App::default();
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|f| draw(f, &app)).unwrap();
        let top: String = (0..80)
            .map(|x| terminal.backend().buffer()[(x, 0)].symbol().to_string())
            .collect();
        assert!(top.contains(&app.clock()), "{top}");
    }

    #[test]
    fn a_hall_shows_its_cards() {
        let shown = |hall| {
            let mut app = App::default();
            app.open(hall);
            let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
            terminal.draw(|f| draw(f, &app)).unwrap();
            terminal
                .backend()
                .buffer()
                .content()
                .iter()
                .map(|c| c.symbol())
                .collect::<String>()
        };
        let screen = shown(Hall::Screensavers);
        for kind in Hall::Screensavers.kinds() {
            assert!(screen.contains(kind.name()), "missing {}", kind.name());
        }
        assert!(screen.contains("mimo picks"));
        // The konsola: a cartridge per game, the focused one on its card.
        let screen = shown(Hall::Games);
        for kind in Hall::Games.kinds() {
            assert!(screen.contains(kind.label()), "missing {}", kind.label());
        }
        assert!(screen.contains(&Hall::Games.kinds()[0].name().to_uppercase()));
    }
}

#[cfg(test)]
mod preview {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::mimo::Expression;

    /// `cargo test preview -- --ignored --nocapture` prints every expression.
    #[test]
    #[ignore]
    fn preview_expressions() {
        for e in Expression::ALL {
            let mut app = App::default();
            app.personality.feel(e, 100.0);
            for _ in 0..60 {
                app.update(1.0 / 30.0);
            }
            app.mimo.look(0.0, 0.0);
            for _ in 0..30 {
                app.mimo.update(1.0 / 30.0);
            }
            let mut terminal = Terminal::new(TestBackend::new(80, 22)).unwrap();
            terminal.draw(|f| draw(f, &app)).unwrap();
            let buf = terminal.backend().buffer();
            println!("=== {e:?}");
            for y in 0..buf.area.height {
                let line: String = (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol().to_string())
                    .collect();
                println!("{line}");
            }
        }
    }
}
