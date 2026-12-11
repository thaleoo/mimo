//! Drawing the info room: the tabs on top; below, MIMO with its take on
//! things beside a framed panel (or above it, when the terminal is narrow).

use chrono::{Datelike, NaiveDate, Timelike};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use super::canvas::PixelCanvas;
use super::eyes::{self, Face};
use super::palette::{DIM, EYE, FAINT, Rgb, TEXT};
use crate::app::App;
use crate::focus::{self, Focus, Gap, State as FocusState};
use crate::info::health::{self, Health};
use crate::info::net::{self, Check};
use crate::info::weather::{self, Service, State};
use crate::info::{self, Breath, Breathing, Tab};
use crate::lang::tr;

mod breathe;
mod focus_tab;
mod lines;
#[cfg(test)]
mod tests;

use breathe::*;
use focus_tab::*;
use lines::*;

/// The widest the panel gets.
const PANEL: u16 = 66;
/// MIMO's column, beside the panel, when there is room.
const SIDE: u16 = 24;
const WARM: Rgb = Rgb(232, 176, 74);
const HOT: Rgb = Rgb(226, 100, 96);
const BAR: usize = 12;

pub struct InfoLayout {
    pub tabs: Rect,
    /// MIMO's place, and where its take goes.
    pub face: Rect,
    pub take: Rect,
    pub panel: Rect,
    /// MIMO beside the panel (true) or above it.
    pub wide: bool,
}

impl InfoLayout {
    pub fn new(stage: Rect) -> InfoLayout {
        let top = stage.y + u16::from(stage.height > 14);
        // The tabs and the line under them.
        let tabs = Rect::new(
            stage.x,
            top,
            stage.width,
            2.min(stage.bottom().saturating_sub(top)),
        );
        let content_y = (top + 3).min(stage.bottom());
        let content_h = stage.bottom().saturating_sub(content_y);
        let wide = stage.width >= SIDE + 2 + 44 && content_h >= 8;
        if wide {
            let panel_w = PANEL.min(stage.width - SIDE - 2);
            let total = SIDE + 2 + panel_w;
            let left = stage.x + (stage.width - total) / 2;
            let face_h = (content_h.saturating_sub(4)).clamp(3, 7);
            let face = Rect::new(left, content_y + 1, SIDE, face_h);
            let take = Rect::new(
                left,
                face.bottom() + 1,
                SIDE,
                3.min(stage.bottom().saturating_sub(face.bottom() + 1)),
            );
            let panel = Rect::new(left + SIDE + 2, content_y, panel_w, content_h);
            InfoLayout {
                tabs,
                face,
                take,
                panel,
                wide,
            }
        } else {
            let face_h = (content_h / 5).clamp(2, 4).min(content_h);
            let face = Rect::new(stage.x, content_y, stage.width, face_h);
            let take_y = face.bottom().min(stage.bottom());
            let take = Rect::new(
                stage.x,
                take_y,
                stage.width,
                u16::from(take_y < stage.bottom()),
            );
            let panel_y = (take.bottom() + 1).min(stage.bottom());
            let panel_w = PANEL.min(stage.width);
            let panel = Rect::new(
                stage.x + (stage.width - panel_w) / 2,
                panel_y,
                panel_w,
                stage.bottom().saturating_sub(panel_y),
            );
            InfoLayout {
                tabs,
                face,
                take,
                panel,
                wide,
            }
        }
    }

    /// Which tab, if any, is under a click.
    pub fn tab_at(&self, column: u16, row: u16) -> Option<Tab> {
        if row != self.tabs.y {
            return None;
        }
        tab_positions(self.tabs)
            .into_iter()
            .find(|&(_, x, w)| column >= x && column < x + w)
            .map(|(t, _, _)| t)
    }

    /// Shrinks the panel to `rows` and centers it (and MIMO beside it)
    /// in the space it had.
    pub fn fit(mut self, rows: u16) -> InfoLayout {
        if !self.wide {
            // Stacked: the panel as low as it fits, MIMO in what is left.
            let room = Rect::new(
                self.face.x,
                self.face.y,
                self.face.width,
                self.panel.bottom().saturating_sub(self.face.y),
            );
            let rows = rows.min(room.height.saturating_sub(4));
            self.panel = Rect::new(self.panel.x, room.bottom() - rows, self.panel.width, rows);
            let above = self.panel.y.saturating_sub(room.y + 1);
            // Face, its take below, and a blank line before the panel.
            let face_h = above.saturating_sub(1).min(7);
            let top = room.y + (above - face_h - 1.min(above)) / 2;
            self.face = Rect::new(room.x, top, room.width, face_h);
            let take_y = self.face.bottom();
            self.take = Rect::new(room.x, take_y, room.width, u16::from(take_y < self.panel.y));
            return self;
        }
        let space = self.panel;
        let rows = rows.min(space.height);
        let spare = space.height - rows;
        self.panel = Rect::new(space.x, space.y + spare / 2, space.width, rows);
        if self.wide {
            let column = self.face.height + 1 + self.take.height;
            let middle = self.panel.y + self.panel.height / 2;
            let top = middle.saturating_sub(column / 2).max(space.y);
            let shift = top.saturating_sub(self.face.y);
            self.face.y += shift;
            self.take.y += shift;
        }
        self
    }

    /// Where MIMO looks to read the panel.
    pub fn gaze(&self) -> (f32, f32) {
        if self.wide { (0.75, 0.25) } else { (0.0, 0.85) }
    }
}

/// Each tab's x and width, centered in the row.
fn tab_positions(row: Rect) -> Vec<(Tab, u16, u16)> {
    let widths: Vec<u16> = Tab::ALL
        .iter()
        .map(|t| t.label().chars().count() as u16 + 2)
        .collect();
    let gaps = widths.len() as u16 - 1;
    let labels: u16 = widths.iter().sum();
    // As much air between tabs as fits, two at most.
    let gap = (row.width.saturating_sub(labels) / gaps.max(1)).min(2);
    let total = labels + gap * gaps;
    let mut x = row.x + row.width.saturating_sub(total) / 2;
    let mut out = Vec::new();
    for (tab, w) in Tab::ALL.iter().zip(widths) {
        out.push((*tab, x, w));
        x += w + gap;
    }
    out
}

fn put(buf: &mut Buffer, x: u16, y: u16, text: &str, right: u16, style: Style) {
    if x < right && y < buf.area.bottom() {
        buf.set_stringn(x, y, text, right.saturating_sub(x) as usize, style);
    }
}

fn centered(buf: &mut Buffer, area: Rect, y: u16, text: &str, style: Style) {
    if y >= area.bottom() {
        return;
    }
    let width = (text.chars().count() as u16).min(area.width);
    let x = area.x + area.width.saturating_sub(width) / 2;
    put(buf, x, y, text, area.right(), style);
}

/// Breaks text into lines of at most `width` characters, at spaces.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split(' ') {
        match lines.last_mut() {
            Some(last) if last.chars().count() + 1 + word.chars().count() <= width => {
                last.push(' ');
                last.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

fn draw_tabs(buf: &mut Buffer, row: Rect, selected: Tab) {
    let positions = tab_positions(row);
    // Under the tabs, if the stage goes that far down.
    let underline = if row.height > 1 { row.y + 1 } else { u16::MAX };
    if let (Some(first), Some(last)) = (positions.first(), positions.last()) {
        let from = first.1.saturating_sub(2).max(row.x);
        let to = (last.1 + last.2 + 2).min(row.right());
        for x in from..to {
            put(
                buf,
                x,
                underline,
                "─",
                row.right(),
                Style::new().fg(FAINT.color()),
            );
        }
    }
    for (tab, x, w) in positions {
        let on = tab == selected;
        let mut style = Style::new().fg(if on { EYE } else { DIM }.color());
        if on {
            style = style.add_modifier(Modifier::BOLD);
            for ux in x..x + w {
                put(
                    buf,
                    ux,
                    underline,
                    "━",
                    row.right(),
                    Style::new().fg(EYE.color()),
                );
            }
        }
        put(buf, x + 1, row.y, tab.label(), row.right(), style);
    }
}

/// A rounded frame with a note in its bottom edge; returns the inside.
fn frame(buf: &mut Buffer, area: Rect, note: &str) -> Rect {
    if area.width < 4 || area.height < 3 {
        return area;
    }
    let style = Style::new().fg(FAINT.color());
    let (l, r, t, b) = (area.x, area.right() - 1, area.y, area.bottom() - 1);
    for x in l + 1..r {
        put(buf, x, t, "─", area.right(), style);
        put(buf, x, b, "─", area.right(), style);
    }
    for y in t + 1..b {
        put(buf, l, y, "│", area.right(), style);
        put(buf, r, y, "│", area.right(), style);
    }
    put(buf, l, t, "╭", area.right(), style);
    put(buf, r, t, "╮", area.right(), style);
    put(buf, l, b, "╰", area.right(), style);
    put(buf, r, b, "╯", area.right(), style);
    if !note.is_empty() && area.width > 8 {
        let note = format!(" {note} ");
        let width = note.chars().count() as u16;
        let x = r.saturating_sub(width + 1).max(l + 2);
        put(buf, x, b, &note, r, Style::new().fg(DIM.color()));
    }
    Rect::new(l + 3, t + 1, area.width.saturating_sub(6), area.height - 2)
}

/// MIMO in `area`, at `size` of its height, then grown or shrunk by
/// `scale` (after fitting, so a tall terminal can't flatten the change).
fn draw_face(buf: &mut Buffer, area: Rect, app: &App, size: f32, scale: f32) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let mut canvas = PixelCanvas::new(area.width, area.height);
    let mut face = Face::fit(canvas.width(), canvas.height(), size);
    face.half = (face.half.0 * scale, face.half.1 * scale);
    face.spacing *= scale;
    face.reach = (face.reach.0 * scale, face.reach.1 * scale);
    eyes::draw_face(&mut canvas, &face, &app.mimo, EYE);
    canvas.render(area, buf);
}

/// MIMO's take, wrapped under its face.
fn draw_take(buf: &mut Buffer, layout: &InfoLayout, app: &App, tab: Tab) {
    if let Some((take, _)) = app.info_take(tab) {
        let style = Style::new().fg(TEXT.color());
        let lines = wrap(take, layout.take.width.max(1) as usize);
        for (i, text) in lines.iter().enumerate().take(layout.take.height as usize) {
            centered(buf, layout.take, layout.take.y + i as u16, text, style);
        }
    }
}

pub fn draw(buf: &mut Buffer, stage: Rect, app: &App, tab: Tab, breathing: &Breathing) {
    let layout = InfoLayout::new(stage);
    draw_tabs(buf, layout.tabs, tab);

    let note = match tab {
        Tab::Focus => tr("no countdowns", "sin cuentas atrás"),
        Tab::Today => tr("f focus · :goal 4h", "f enfoque · :meta 4h"),
        Tab::Repo => tr("git, read locally", "git, leído en local"),
        Tab::Health => tr("read locally", "leído en local"),
        Tab::Network if app.net.running() => "",
        Tab::Network => tr("space: test", "espacio: medir"),
        Tab::Weather if matches!(app.weather.state, State::Off) => "",
        Tab::Weather => tr(
            "open-meteo.com · :city <name>",
            "open-meteo.com · :ciudad <nombre>",
        ),
        Tab::Breathe if breathing.t.is_some() => tr("space: stop", "espacio: parar"),
        Tab::Breathe => tr("space: start", "espacio: empezar"),
    };

    if tab == Tab::Breathe {
        // MIMO is the content: one frame around everything below the tabs.
        let top = layout.face.y.min(layout.panel.y);
        let width = PANEL.min(stage.width);
        let left = stage.x + (stage.width - width) / 2;
        let area = Rect::new(left, top, width, stage.bottom().saturating_sub(top));
        let inside = frame(buf, area, note);
        draw_breathing(buf, inside, app, breathing);
        return;
    }

    if tab == Tab::Focus {
        let rows = focus_rows(layout.panel.height.saturating_sub(2));
        let layout = layout.fit(rows + 2);
        draw_face(buf, layout.face, app, 0.3, 1.0);
        draw_take(buf, &layout, app, tab);
        let inside = frame(buf, layout.panel, note);
        draw_focus(buf, inside, &app.focus, &app.now());
        return;
    }

    let lines = match tab {
        Tab::Focus => Vec::new(),
        Tab::Today => today_lines(&app.focus, &app.now()),
        Tab::Repo => repo_lines(&app.repo.state, app.now().timestamp()),
        Tab::Health => health_lines(&app.health.health),
        Tab::Network => network_lines(&app.net),
        Tab::Weather => weather_lines(&app.weather, app.today()),
        Tab::Breathe => Vec::new(),
    };
    // The panel as tall as its lines (plus frame and a line of air each
    // side), and everything centered in the room there is.
    let layout = layout.fit(lines.len() as u16 + 4);
    draw_face(buf, layout.face, app, 0.3, 1.0);
    draw_take(buf, &layout, app, tab);
    let inside = frame(buf, layout.panel, note);
    draw_lines(buf, inside, &lines);
}
