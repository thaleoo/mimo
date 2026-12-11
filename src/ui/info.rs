//! Drawing the info room: MIMO on top with its take on things, the tabs,
//! and the tab's lines below.

use chrono::NaiveDate;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use super::canvas::PixelCanvas;
use super::eyes::{self, Face};
use super::palette::{DIM, EYE, FAINT, Rgb, TEXT};
use crate::health::{self, Health};
use crate::info::{self, Info, Tab};
use crate::lang::tr;
use crate::mimo::Mimo;
use crate::weather::{self, Service, State};

const WIDTH: u16 = 72;
const WARM: Rgb = Rgb(232, 176, 74);
const HOT: Rgb = Rgb(226, 100, 96);

/// One line of a tab: a label, its value, and how full its bar is.
struct Line {
    label: String,
    value: String,
    bar: Option<f32>,
}

fn line(label: &str, value: impl Into<String>) -> Line {
    Line {
        label: label.to_string(),
        value: value.into(),
        bar: None,
    }
}

fn gauge(label: &str, share: f32, value: impl Into<String>) -> Line {
    Line {
        label: label.to_string(),
        value: value.into(),
        bar: Some(share.clamp(0.0, 1.0)),
    }
}

fn duration(seconds: u64) -> String {
    let (d, h, m) = (seconds / 86400, seconds / 3600 % 24, seconds / 60 % 60);
    match (d, h) {
        (0, 0) => format!("{m}m"),
        (0, _) => format!("{h}h {m:02}m"),
        _ => format!("{d}d {h}h"),
    }
}

fn health_lines(h: &Health) -> Vec<Line> {
    let mut lines = Vec::new();
    let about: Vec<&str> = [h.host.as_deref(), h.os.as_deref(), h.kernel.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    if !about.is_empty() {
        lines.push(line(tr("system", "sistema"), about.join(" · ")));
    }
    if let Some(up) = h.uptime {
        lines.push(line(tr("up for", "encendido"), duration(up)));
    }
    match h.cpu {
        Some(cpu) => {
            let mut value = format!(
                "{:>3.0}%  · {} {}",
                cpu * 100.0,
                h.cores,
                tr("cores", "núcleos")
            );
            if let Some(load) = h.load {
                value.push_str(&format!(" · {} {load:.1}", tr("load", "carga")));
            }
            lines.push(gauge("cpu", cpu, value));
        }
        None => lines.push(line("cpu", "…")),
    }
    if let Some((used, total)) = h.memory {
        let share = used as f32 / total.max(1) as f32;
        let value = format!("{} / {}", health::bytes(used), health::bytes(total));
        lines.push(gauge(tr("memory", "memoria"), share, value));
    }
    if let Some((used, total)) = h.disk {
        let share = used as f32 / total.max(1) as f32;
        let value = format!("{} / {}", health::bytes(used), health::bytes(total));
        lines.push(gauge(tr("disk /", "disco /"), share, value));
    }
    if let Some(b) = h.battery {
        let state = if b.charging {
            tr(" · charging", " · cargando")
        } else {
            ""
        };
        // Shown as how empty it is, so a low battery reads as a warning.
        let mut l = gauge(
            tr("battery", "batería"),
            b.percent as f32 / 100.0,
            format!("{:>3}%{state}", b.percent),
        );
        l.bar = Some(b.percent as f32 / 100.0);
        lines.push(l);
    }
    if let Some(t) = h.temperature {
        lines.push(line(tr("temperature", "temperatura"), format!("{t:.0}°C")));
    }
    lines
}

fn weather_lines(service: &Service, today: NaiveDate) -> (Vec<Line>, Option<&'static str>) {
    let mut lines = Vec::new();
    let mut take = None;
    match &service.state {
        State::Off => {
            lines.push(line(
                "",
                tr(
                    "no city yet · type :city Bogotá",
                    "sin ciudad · escribe :ciudad Bogotá",
                ),
            ));
            lines.push(line(
                "",
                tr(
                    "only the city's name is sent, to open-meteo.com",
                    "solo se envía el nombre de la ciudad, a open-meteo.com",
                ),
            ));
        }
        State::Loading => {
            lines.push(line(
                "",
                format!(
                    "{} {}…",
                    tr("asking about", "preguntando por"),
                    service.city()
                ),
            ));
        }
        State::Failed(error) => {
            lines.push(line(
                "",
                format!(
                    "{} · {error}",
                    tr("couldn't get the weather", "no pude traer el clima")
                ),
            ));
        }
        State::Ready(w) => {
            take = Some(info::weather_take(w).0);
            let sky = weather::sky(w.now.code);
            lines.push(line("", w.place.clone()));
            lines.push(line(
                tr("now", "ahora"),
                format!(
                    "{} {:.0}°  {}",
                    info::icon(sky),
                    w.now.temperature,
                    weather::describe(w.now.code)
                ),
            ));
            let mut extra = Vec::new();
            if let Some(h) = w.now.humidity {
                extra.push(format!("{} {h:.0}%", tr("humidity", "humedad")));
            }
            if let Some(wind) = w.now.wind {
                extra.push(format!("{} {wind:.0} km/h", tr("wind", "viento")));
            }
            if !extra.is_empty() {
                lines.push(line("", extra.join(" · ")));
            }
            for (i, day) in w.days.iter().enumerate() {
                let name = match i {
                    0 => tr("today", "hoy"),
                    1 => tr("tomorrow", "mañana"),
                    _ => weather::weekday(day.date),
                };
                let rain = day
                    .rain_chance
                    .filter(|&r| r >= 10.0)
                    .map(|r| format!("  ☂ {r:.0}%"))
                    .unwrap_or_default();
                lines.push(line(
                    name,
                    format!(
                        "{} {:.0}°–{:.0}°  {}{rain}",
                        info::icon(weather::sky(day.code)),
                        day.min,
                        day.max,
                        weather::describe(day.code)
                    ),
                ));
            }
            if let (Some(rise), Some(set)) = (&w.sunrise, &w.sunset) {
                lines.push(line(tr("sun", "sol"), format!("↑ {rise}  ↓ {set}")));
            }
        }
    }
    let (moon, lit) = weather::moon(today);
    lines.push(line(
        tr("moon", "luna"),
        format!("{moon} · {:.0}%", lit * 100.0),
    ));
    (lines, take)
}

pub struct InfoLayout {
    pub face: Rect,
    pub tabs: Rect,
    pub body: Rect,
}

impl InfoLayout {
    pub fn new(stage: Rect) -> InfoLayout {
        let face_height = (stage.height / 4).clamp(2, 6);
        let face = Rect::new(stage.x, stage.y, stage.width, face_height.min(stage.height));
        let tabs_y = (stage.y + face_height + 1).min(stage.bottom().saturating_sub(1));
        let width = WIDTH.min(stage.width);
        let left = stage.x + stage.width.saturating_sub(width) / 2;
        let tabs = Rect::new(stage.x, tabs_y, stage.width, 1);
        let body_y = (tabs_y + 2).min(stage.bottom());
        let body = Rect::new(left, body_y, width, stage.bottom().saturating_sub(body_y));
        InfoLayout { face, tabs, body }
    }

    /// Which tab, if any, is under a click.
    pub fn tab_at(&self, column: u16, row: u16) -> Option<Tab> {
        if row != self.tabs.y {
            return None;
        }
        let (positions, _) = tab_positions(self.tabs);
        positions
            .into_iter()
            .find(|&(_, x, w)| column >= x && column < x + w)
            .map(|(t, _, _)| t)
    }
}

/// Each tab's x and width, centered in the row.
fn tab_positions(row: Rect) -> (Vec<(Tab, u16, u16)>, u16) {
    const GAP: u16 = 5;
    let widths: Vec<u16> = Tab::ALL
        .iter()
        .map(|t| t.label().chars().count() as u16 + 2)
        .collect();
    let total: u16 = widths.iter().sum::<u16>() + GAP * (widths.len() as u16 - 1);
    let mut x = row.x + row.width.saturating_sub(total) / 2;
    let mut out = Vec::new();
    for (tab, w) in Tab::ALL.iter().zip(widths) {
        out.push((*tab, x, w));
        x += w + GAP;
    }
    (out, total)
}

pub fn draw(
    buf: &mut Buffer,
    stage: Rect,
    info: &Info,
    health: &Health,
    weather: &Service,
    today: NaiveDate,
    mimo: &Mimo,
) {
    let layout = InfoLayout::new(stage);
    let mut canvas = PixelCanvas::new(layout.face.width, layout.face.height);
    let face = Face::fit(canvas.width(), canvas.height(), 0.3);
    eyes::draw_face(&mut canvas, &face, mimo, EYE);
    canvas.render(layout.face, buf);

    // The tabs.
    let (positions, _) = tab_positions(layout.tabs);
    for (tab, x, _) in positions {
        let selected = tab == info.tab;
        let text = if selected {
            format!("‹{}›", tab.label())
        } else {
            format!(" {} ", tab.label())
        };
        let mut style = Style::new().fg(if selected { EYE } else { DIM }.color());
        if selected {
            style = style.add_modifier(Modifier::BOLD);
        }
        if x < stage.right() {
            buf.set_stringn(
                x,
                layout.tabs.y,
                text,
                stage.right().saturating_sub(x) as usize,
                style,
            );
        }
    }

    let (lines, take) = match info.tab {
        Tab::Health => (health_lines(health), Some(info::health_take(health).0)),
        Tab::Weather => weather_lines(weather, today),
    };

    // MIMO's take, between the face and the tabs.
    if let Some(take) = take {
        let y = layout.face.bottom();
        if y < layout.tabs.y {
            let width = (take.chars().count() as u16).min(stage.width);
            let x = stage.x + stage.width.saturating_sub(width) / 2;
            buf.set_stringn(x, y, take, width as usize, Style::new().fg(TEXT.color()));
        }
    }

    let body = layout.body;
    let label_width = lines
        .iter()
        .map(|l| l.label.chars().count())
        .max()
        .unwrap_or(0) as u16
        + 2;
    for (i, l) in lines.iter().enumerate() {
        let y = body.y + i as u16;
        if y >= body.bottom() {
            break;
        }
        buf.set_stringn(
            body.x,
            y,
            &l.label,
            body.width as usize,
            Style::new().fg(DIM.color()),
        );
        let mut x = body.x + label_width;
        if let Some(share) = l.bar {
            const CELLS: usize = 12;
            let filled = (share * CELLS as f32).round() as usize;
            let color = if l.label == tr("battery", "batería") {
                match share {
                    s if s <= 0.15 => HOT,
                    s if s <= 0.35 => WARM,
                    _ => EYE,
                }
            } else {
                match share {
                    s if s >= 0.9 => HOT,
                    s if s >= 0.7 => WARM,
                    _ => EYE,
                }
            };
            let bar = "▮".repeat(filled);
            let rest = "▯".repeat(CELLS - filled);
            if x < body.right() {
                buf.set_stringn(
                    x,
                    y,
                    &bar,
                    body.right().saturating_sub(x) as usize,
                    Style::new().fg(color.color()),
                );
                let rx = x + filled as u16;
                if rx < body.right() {
                    buf.set_stringn(
                        rx,
                        y,
                        &rest,
                        body.right().saturating_sub(rx) as usize,
                        Style::new().fg(FAINT.color()),
                    );
                }
            }
            x += CELLS as u16 + 2;
        }
        if x < body.right() {
            buf.set_stringn(
                x,
                y,
                &l.value,
                body.right().saturating_sub(x) as usize,
                Style::new().fg(TEXT.color()),
            );
        }
    }

    if info.tab == Tab::Weather && !matches!(weather.state, State::Off) {
        let note = tr(
            "data: open-meteo.com · :city <name> to change",
            "datos: open-meteo.com · :ciudad <nombre> para cambiar",
        );
        let y = stage.bottom().saturating_sub(1);
        if y > body.y + lines.len() as u16 {
            let width = (note.chars().count() as u16).min(stage.width);
            let x = stage.x + stage.width.saturating_sub(width) / 2;
            buf.set_stringn(x, y, note, width as usize, Style::new().fg(FAINT.color()));
        }
    }
}
