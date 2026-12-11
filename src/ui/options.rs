//! Drawing the settings room: MIMO on top, looking at the row you are on,
//! and the switches and sliders below.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use super::canvas::PixelCanvas;
use super::eyes::{self, Face};
use super::palette::{DIM, EYE, FAINT, TEXT};
use crate::lang::tr;
use crate::mimo::Mimo;
use crate::options::{Options, Row};
use crate::settings::{MAX_VOLUME, Settings};

const WIDTH: u16 = 40;
/// Where values start: after the longest label (in the language in use).
fn value_at() -> u16 {
    let longest = Row::ALL
        .iter()
        .map(|r| r.label().chars().count())
        .max()
        .unwrap_or(0);
    longest as u16 + 4
}

pub struct OptionsLayout {
    pub face: Rect,
    pub rows: Vec<Rect>,
    /// A line for a note under the list.
    pub note: Option<Rect>,
}

impl OptionsLayout {
    pub fn new(stage: Rect) -> Self {
        let count = Row::ALL.len() as u16;
        let list_height = count * 2 - 1;
        let face_height = stage
            .height
            .saturating_sub(list_height + 3)
            .clamp(3, (stage.height / 2).max(3));
        let total = face_height + 1 + list_height + 2;
        let top = stage.y + stage.height.saturating_sub(total) / 2;
        let face = Rect::new(stage.x, top, stage.width, face_height.min(stage.height));
        let width = WIDTH.min(stage.width);
        let left = stage.x + stage.width.saturating_sub(width) / 2;
        let list_top = top + face_height + 1;
        let rows = (0..count)
            .map(|i| Rect::new(left, list_top + i * 2, width, 1))
            .filter(|row| row.bottom() <= stage.bottom())
            .collect();
        let note_y = list_top + list_height + 1;
        let note = (note_y < stage.bottom()).then(|| Rect::new(stage.x, note_y, stage.width, 1));
        OptionsLayout { face, rows, note }
    }

    pub fn row_at(&self, column: u16, row: u16) -> Option<usize> {
        self.rows
            .iter()
            .position(|r| row == r.y && column >= r.x && column < r.right())
    }

    /// Where along a slider's bar a column falls, 0..1, if it is on it.
    pub fn slider_at(&self, index: usize, column: u16) -> Option<f32> {
        let row = self.rows.get(index)?;
        let start = row.x + value_at();
        let width = MAX_VOLUME as u16;
        (column + 1 >= start && column <= start + width)
            .then(|| (column as f32 + 1.0 - start as f32) / width as f32)
    }

    pub fn gaze_to(&self, row: usize) -> (f32, f32) {
        let Some(rect) = self.rows.get(row) else {
            return (0.0, 0.8);
        };
        let below = (rect.y - self.face.bottom().min(rect.y)) as f32;
        (0.0, (0.5 + below * 0.06).min(1.0))
    }
}

pub fn draw(
    buf: &mut Buffer,
    stage: Rect,
    options: &Options,
    settings: &Settings,
    audio: bool,
    mimo: &Mimo,
) {
    let layout = OptionsLayout::new(stage);
    let mut canvas = PixelCanvas::new(layout.face.width, layout.face.height);
    let face = Face::fit(canvas.width(), canvas.height(), 0.3);
    eyes::draw_face(&mut canvas, &face, mimo, EYE);
    canvas.render(layout.face, buf);

    for (i, (rect, row)) in layout.rows.iter().zip(Row::ALL).enumerate() {
        let selected = i == options.selected;
        let dimmed = row.needs_sound() && !settings.sound;
        let color = match (selected, dimmed) {
            (true, _) => EYE,
            (false, true) => FAINT,
            (false, false) => TEXT,
        };
        let mut style = Style::new().fg(color.color());
        if selected {
            style = style.add_modifier(Modifier::BOLD);
        }
        let marker = if selected { "›" } else { " " };
        buf.set_stringn(rect.x, rect.y, marker, 1, style);
        buf.set_stringn(
            rect.x + 2,
            rect.y,
            row.label(),
            (value_at() - 2) as usize,
            style,
        );

        let value = match row {
            Row::Volume => slider(settings.volume),
            Row::MusicVolume => slider(settings.music_volume),
            Row::Music => switch(settings.music),
            Row::Sound => switch(settings.sound),
            Row::Voice => switch(settings.voice),
            Row::Clicks => switch(settings.clicks),
            Row::Effects => switch(settings.effects),
            Row::Language => format!("‹ {} ›", settings.lang.name()),
        };
        let room = rect.width.saturating_sub(value_at()) as usize;
        if room > 0 {
            buf.set_stringn(rect.x + value_at(), rect.y, value, room, style);
        }
    }

    if let Some(note) = layout.note {
        let text = if audio {
            tr(
                "←→ change · saved for next time",
                "←→ cambiar · se guarda para la próxima",
            )
        } else {
            tr(
                "no sound device found: settings are kept for later",
                "no hay dispositivo de sonido: los ajustes se guardan igual",
            )
        };
        let width = (text.chars().count() as u16).min(note.width);
        let x = note.x + (note.width - width) / 2;
        buf.set_stringn(
            x,
            note.y,
            text,
            width as usize,
            Style::new().fg(DIM.color()),
        );
    }
}

fn slider(level: u8) -> String {
    let level = level as usize;
    let bar = "▮".repeat(level) + &"▯".repeat((MAX_VOLUME as usize).saturating_sub(level));
    format!("{bar} {level}")
}

fn switch(on: bool) -> String {
    if on {
        tr("● on", "● sí").into()
    } else {
        tr("○ off", "○ no").into()
    }
}
