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
use crate::health::{self, Health};
use crate::info::{self, Breath, Breathing, Tab};
use crate::lang::tr;
use crate::net::{self, Check};
use crate::weather::{self, Service, State};

/// The widest the panel gets.
const PANEL: u16 = 66;
/// MIMO's column, beside the panel, when there is room.
const SIDE: u16 = 24;
const WARM: Rgb = Rgb(232, 176, 74);
const HOT: Rgb = Rgb(226, 100, 96);
const BAR: usize = 12;

/// One line of a tab: a label, its value, and maybe a bar.
struct Line {
    label: String,
    value: String,
    /// How full, and whether full is good (battery, speed) or bad (load).
    bar: Option<(f32, bool)>,
}

fn line(label: &str, value: impl Into<String>) -> Line {
    Line {
        label: label.to_string(),
        value: value.into(),
        bar: None,
    }
}

/// A bar where full means busy (warm, then hot).
fn gauge(label: &str, share: f32, value: impl Into<String>) -> Line {
    Line {
        bar: Some((share.clamp(0.0, 1.0), false)),
        ..line(label, value)
    }
}

/// A bar where full means good (and empty is the warning).
fn meter(label: &str, share: f32, value: impl Into<String>) -> Line {
    Line {
        bar: Some((share.clamp(0.0, 1.0), true)),
        ..line(label, value)
    }
}

fn blank() -> Line {
    line("", "")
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
        // Fuller is better here: a low battery reads as a warning.
        lines.push(meter(
            tr("battery", "batería"),
            b.percent as f32 / 100.0,
            format!("{:>3}%{state}", b.percent),
        ));
    }
    if let Some(t) = h.temperature {
        lines.push(line(tr("temperature", "temperatura"), format!("{t:.0}°C")));
    }
    lines
}

fn weather_lines(service: &Service, today: NaiveDate) -> Vec<Line> {
    let mut lines = Vec::new();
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
    lines
}

fn clock(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 3600, seconds / 60 % 60)
}

fn today_lines(f: &Focus, now: &chrono::DateTime<chrono::Local>) -> Vec<Line> {
    let mut lines = Vec::new();
    let done = f.today(now);
    match f.goal {
        Some(goal) => lines.push(meter(
            tr("focus", "enfoque"),
            done as f32 / goal.max(1) as f32,
            format!("{} / {}", focus::short(done), focus::short(goal)),
        )),
        None => lines.push(line(
            tr("focus", "enfoque"),
            format!(
                "{}  · {}",
                focus::short(done),
                tr(":goal 4h sets a goal", ":meta 4h pone una meta")
            ),
        )),
    }
    let state = match &f.active {
        Some((start, label)) if label.is_empty() => {
            format!(
                "{} {}",
                tr("focusing since", "enfocado desde"),
                clock(*start)
            )
        }
        Some((start, label)) => format!(
            "{} · {label} · {} {}",
            tr("focusing", "enfocado"),
            tr("since", "desde"),
            clock(*start)
        ),
        None if done > 0 => tr("paused · f to carry on", "en pausa · f para seguir").to_string(),
        None => tr("not yet · f to start", "aún no · f para empezar").to_string(),
    };
    lines.push(line(tr("now", "ahora"), state));
    let labels = f.by_label(now);
    if !labels.is_empty() {
        lines.push(blank());
        // Under a minute isn't worth a line.
        for (label, seconds) in labels.into_iter().filter(|(_, s)| *s >= 60).take(5) {
            let label = if label.is_empty() {
                tr("(no label)", "(sin etiqueta)").to_string()
            } else {
                label
            };
            let share = seconds as f32 / done.max(1) as f32;
            lines.push(meter(&label, share, focus::short(seconds)));
        }
    }
    lines.push(blank());
    const BARS: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
    let week = f.week(now);
    let most = week.iter().map(|(_, s)| *s).max().unwrap_or(0).max(1);
    let total: u32 = week.iter().map(|(_, s)| s).sum();
    let spark: String = week
        .iter()
        .map(|&(_, s)| {
            if s == 0 {
                "·"
            } else {
                BARS[((s * 7) / most) as usize]
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let first = week
        .first()
        .map_or(0, |(d, _)| d.weekday().num_days_from_monday() as usize);
    let initials: String = (0..7)
        .map(|i| {
            tr("mtwtfss", "lmmjvsd")
                .chars()
                .nth((first + i) % 7)
                .unwrap_or(' ')
        })
        .map(String::from)
        .collect::<Vec<_>>()
        .join(" ");
    lines.push(line(
        tr("week", "semana"),
        format!("{spark}   {}", focus::short(total)),
    ));
    lines.push(line("", initials));
    lines
}

fn repo_lines(state: &crate::repo::State, now: i64) -> Vec<Line> {
    use crate::repo::{State as RepoState, ago};
    let repo = match state {
        RepoState::Unknown => return vec![line("", tr("asking git…", "preguntando a git…"))],
        RepoState::None => {
            return vec![
                line(
                    "",
                    tr(
                        "this folder isn't a git repository",
                        "esta carpeta no es un repositorio git",
                    ),
                ),
                blank(),
                line(
                    "",
                    tr(
                        "open mimo inside a project to see it here",
                        "abre mimo dentro de un proyecto para verlo aquí",
                    ),
                ),
            ];
        }
        RepoState::Ready(repo) => repo,
    };
    let mut lines = vec![line("repo", format!("{} · ⎇ {}", repo.name, repo.branch))];
    if let Some((up, ahead, behind)) = &repo.upstream {
        let state = if *ahead == 0 && *behind == 0 {
            tr("up to date", "al día").to_string()
        } else {
            format!("↑{ahead} ↓{behind}")
        };
        lines.push(line(tr("remote", "remoto"), format!("{state} · {up}")));
    }
    let c = &repo.changes;
    let changes = if c.total() == 0 {
        tr("nothing to commit", "nada por confirmar").to_string()
    } else {
        let mut parts = Vec::new();
        // Spanish words agree in number: «1 nuevo», «2 nuevos».
        let count = |n: usize, en: &str, one: &str, many: &str| match crate::lang::current() {
            crate::lang::Lang::En => format!("{n} {en}"),
            crate::lang::Lang::Es => format!("{n} {}", if n == 1 { one } else { many }),
        };
        if c.staged > 0 {
            parts.push(count(c.staged, "staged", "preparado", "preparados"));
        }
        if c.unstaged > 0 {
            parts.push(count(c.unstaged, "modified", "modificado", "modificados"));
        }
        if c.untracked > 0 {
            parts.push(count(c.untracked, "new", "nuevo", "nuevos"));
        }
        if c.conflicts > 0 {
            parts.push(format!(
                "{} {}",
                c.conflicts,
                tr("in conflict", "en conflicto")
            ));
        }
        parts.join(" · ")
    };
    lines.push(line(tr("changes", "cambios"), changes));
    if repo.lines != (0, 0) {
        lines.push(line(
            tr("lines", "líneas"),
            format!("+{} −{}", repo.lines.0, repo.lines.1),
        ));
    }
    if let Some(last) = &repo.last {
        lines.push(line(
            tr("last", "último"),
            format!(
                "{} · {} {} · {}",
                last.hash,
                tr("ago", "hace"),
                ago(now - last.time),
                last.subject
            ),
        ));
    }
    if repo.stashes > 0 {
        lines.push(line("stash", repo.stashes.to_string()));
    }
    lines.push(blank());
    const BARS: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
    let most = repo.week.iter().map(|d| d.1).max().unwrap_or(0).max(1);
    let spark: Vec<&str> = repo
        .week
        .iter()
        .map(|&(_, n)| {
            if n == 0 {
                "·"
            } else {
                BARS[(n * 7 / most) as usize]
            }
        })
        .collect();
    let total: u32 = repo.week.iter().map(|d| d.1).sum();
    lines.push(line(
        tr("your week", "tu semana"),
        format!(
            "{}   {total} commits · {} {}",
            spark.join(" "),
            repo.today(),
            tr("today", "hoy")
        ),
    ));
    let first = repo
        .week
        .first()
        .map_or(0, |(d, _)| d.weekday().num_days_from_monday() as usize);
    let initials: Vec<String> = (0..7)
        .map(|i| {
            tr("mtwtfss", "lmmjvsd")
                .chars()
                .nth((first + i) % 7)
                .unwrap_or(' ')
                .to_string()
        })
        .collect();
    lines.push(line("", initials.join(" ")));
    lines
}

fn network_lines(check: &Check) -> Vec<Line> {
    let mut lines = Vec::new();
    let report = match &check.state {
        net::State::Done(report) => Some(report),
        _ => None,
    };
    if let net::State::Running(step) = &check.state {
        let steps = [
            (net::Step::Latency, tr("latency", "latencia")),
            (net::Step::Dns, "dns"),
            (net::Step::Download, tr("download", "descarga")),
        ];
        let at = steps.iter().position(|(s, _)| s == step).unwrap_or(0);
        for (i, (_, name)) in steps.iter().enumerate() {
            let mark = match i.cmp(&at) {
                std::cmp::Ordering::Less => "✓",
                std::cmp::Ordering::Equal => tr("measuring…", "midiendo…"),
                std::cmp::Ordering::Greater => "·",
            };
            lines.push(line(name, mark));
        }
        return lines;
    }
    match report {
        None => {
            lines.push(line(
                "",
                tr(
                    "space to test the connection",
                    "espacio para medir la conexión",
                ),
            ));
            lines.push(blank());
            lines.push(line(
                "",
                tr(
                    "connects to Cloudflare, Google and Quad9,",
                    "se conecta a Cloudflare, Google y Quad9,",
                ),
            ));
            lines.push(line(
                "",
                tr(
                    "looks up a name and downloads 10 MB",
                    "resuelve un nombre y descarga 10 MB",
                ),
            ));
            lines.push(line(
                "",
                tr("from speed.cloudflare.com", "de speed.cloudflare.com"),
            ));
        }
        Some(report) => {
            for (name, ms) in &report.latency {
                lines.push(match ms {
                    // Slower fills the bar: 200 ms and more is all of it.
                    Some(ms) => gauge(name, ms / 200.0, format!("{ms:>4.0} ms")),
                    None => line(name, tr("no answer", "sin respuesta")),
                });
            }
            lines.push(match report.dns {
                Some(ms) => gauge("dns", ms / 200.0, format!("{ms:>4.0} ms")),
                None => line("dns", tr("failed", "falló")),
            });
            lines.push(match report.download {
                Some(mbps) => meter(
                    tr("download", "descarga"),
                    mbps / 100.0,
                    format!("{mbps:>4.0} Mb/s"),
                ),
                None => line(tr("download", "descarga"), tr("failed", "falló")),
            });
        }
    }
    lines
}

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

fn draw_lines(buf: &mut Buffer, area: Rect, lines: &[Line]) {
    // Vertically centered when there is room to spare, but never cramped.
    let spare = area.height.saturating_sub(lines.len() as u16);
    let top = area.y + (spare / 2).min(1);
    let label_width = lines
        .iter()
        .map(|l| l.label.chars().count())
        .max()
        .unwrap_or(0) as u16;
    let label_width = if label_width == 0 { 0 } else { label_width + 2 };
    for (i, l) in lines.iter().enumerate() {
        let y = top + i as u16;
        if y >= area.bottom() {
            break;
        }
        put(
            buf,
            area.x,
            y,
            &l.label,
            area.right(),
            Style::new().fg(DIM.color()),
        );
        let mut x = area.x + label_width;
        if let Some((share, full_is_good)) = l.bar {
            let filled = (share * BAR as f32).round() as usize;
            let color = match (full_is_good, share) {
                (true, s) if s <= 0.15 => HOT,
                (true, s) if s <= 0.35 => WARM,
                (false, s) if s >= 0.9 => HOT,
                (false, s) if s >= 0.7 => WARM,
                _ => EYE,
            };
            put(
                buf,
                x,
                y,
                &"▮".repeat(filled),
                area.right(),
                Style::new().fg(color.color()),
            );
            put(
                buf,
                x + filled as u16,
                y,
                &"▯".repeat(BAR - filled),
                area.right(),
                Style::new().fg(FAINT.color()),
            );
            x += BAR as u16 + 2;
        }
        put(
            buf,
            x,
            y,
            &l.value,
            area.right(),
            Style::new().fg(TEXT.color()),
        );
    }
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

/// The breathing break: MIMO big in the middle, swelling and shrinking.
fn draw_breathing(buf: &mut Buffer, area: Rect, app: &App, breathing: &Breathing) {
    let text_rows = 4.min(area.height);
    let face_area = Rect::new(area.x, area.y, area.width, area.height - text_rows);
    let scale = breathing.t.map_or(0.7, Breathing::scale);
    draw_face(buf, face_area, app, 0.4, scale);
    let y = face_area.bottom();
    let text = Style::new().fg(TEXT.color());
    let dim = Style::new().fg(DIM.color());
    match breathing.t {
        Some(t) => {
            let (phase, _, left) = Breathing::phase(t);
            let word = match phase {
                Breath::In => tr("breathe in", "inhala"),
                Breath::Hold => tr("hold", "sostén"),
                Breath::Out => tr("breathe out", "exhala"),
            };
            centered(
                buf,
                area,
                y,
                &format!("{word} · {left}"),
                text.add_modifier(Modifier::BOLD),
            );
            let cycle = (t / (info::IN + info::HOLD + info::OUT)) as u32;
            let dots: Vec<&str> = (0..info::CYCLES)
                .map(|i| if i <= cycle { "●" } else { "○" })
                .collect();
            centered(
                buf,
                area,
                y + 1,
                &dots.join(" "),
                Style::new().fg(EYE.color()),
            );
        }
        None => {
            let first = match breathing.finished {
                Some(_) => tr("well done", "bien hecho"),
                None => tr(
                    "a minute to breathe with mimo",
                    "un minuto para respirar con mimo",
                ),
            };
            centered(buf, area, y, first, text.add_modifier(Modifier::BOLD));
            let second = match breathing.finished {
                Some(tip) => info::tip(tip).to_string(),
                None => format!(
                    "{} {:.0} · {} {:.0} · {} {:.0}",
                    tr("in", "inhala"),
                    info::IN,
                    tr("hold", "sostén"),
                    info::HOLD,
                    tr("out", "exhala"),
                    info::OUT
                ),
            };
            centered(buf, area, y + 1, &second, dim);
        }
    }
}

/// The colours of the session's states (always shown with words too).
const REST: Rgb = Rgb(124, 164, 232);

fn state_color(state: FocusState) -> Rgb {
    match state {
        FocusState::Focus => EYE,
        FocusState::Rest => REST,
        FocusState::Away => WARM,
        FocusState::Idle => FAINT,
    }
}

/// Digits 3 pixels wide and 5 tall, one row per string, `#` lit.
fn glyph(c: char) -> [&'static str; 5] {
    match c {
        '0' => ["###", "#.#", "#.#", "#.#", "###"],
        '1' => [".#.", "##.", ".#.", ".#.", "###"],
        '2' => ["###", "..#", "###", "#..", "###"],
        '3' => ["###", "..#", ".##", "..#", "###"],
        '4' => ["#.#", "#.#", "###", "..#", "..#"],
        '5' => ["###", "#..", "###", "..#", "###"],
        '6' => ["###", "#..", "###", "#.#", "###"],
        '7' => ["###", "..#", ".#.", ".#.", ".#."],
        '8' => ["###", "#.#", "###", "#.#", "###"],
        '9' => ["###", "#.#", "###", "..#", "###"],
        ':' => ["...", ".#.", "...", ".#.", "..."],
        _ => ["...", "...", "...", "...", "..."],
    }
}

/// `text` in big digits, centered in `area`, each pixel `scale` cells
/// wide (and half as many tall, as half blocks). Returns rows used.
fn big_text(buf: &mut Buffer, area: Rect, text: &str, scale: u16, color: Rgb) -> u16 {
    let chars: Vec<char> = text.chars().collect();
    // Each glyph is 3 pixels and a pixel of space.
    let width = (chars.len() as u16 * 4).saturating_sub(1) * scale;
    let height = (5 * scale).div_ceil(2);
    if width > area.width || height > area.height {
        return 0;
    }
    let mut canvas = PixelCanvas::new(width, height);
    for (i, c) in chars.iter().enumerate() {
        for (y, row) in glyph(*c).iter().enumerate() {
            for (x, lit) in row.chars().enumerate() {
                if lit != '#' {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        let px = (i as u16 * 4 + x as u16) * scale + dx;
                        let py = y as u16 * scale + dy;
                        canvas.set(px as i32, py as i32, color);
                    }
                }
            }
        }
    }
    let x = area.x + (area.width - width) / 2;
    canvas.render(Rect::new(x, area.y, width, height), buf);
    height
}

/// Rows the focus panel would like (without its frame).
fn focus_rows(inner_height: u16) -> u16 {
    if inner_height >= 17 { 17 } else { 12 }
}

/// The session now: its state, today's effective time in big digits, the
/// day as a strip of states, and the energy check-ins.
fn draw_focus(buf: &mut Buffer, area: Rect, f: &Focus, now: &chrono::DateTime<chrono::Local>) {
    if area.width < 10 || area.height < 4 {
        return;
    }
    let secs = now.time().num_seconds_from_midnight();
    let state = f.state();
    let text = Style::new().fg(TEXT.color());
    let dim = Style::new().fg(DIM.color());
    let mut y = area.y + u16::from(area.height > 12);

    // The three states, the one now lit, and since when.
    let chips = [
        (FocusState::Focus, tr("focus", "enfoque")),
        (FocusState::Rest, tr("rest", "descanso")),
        (FocusState::Away, tr("away", "interrupción")),
    ];
    let mut x = area.x;
    for (s, name) in chips {
        let on = s == state;
        let style = if on {
            Style::new()
                .fg(state_color(s).color())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(FAINT.color())
        };
        let chip = format!("{} {name}", if on { "●" } else { "○" });
        put(buf, x, y, &chip, area.right(), style);
        x += chip.chars().count() as u16 + 3;
    }
    if let Some(since) = f.since() {
        let lasted = focus::short(secs.saturating_sub(since));
        let right = format!("{} {} · {lasted}", tr("since", "desde"), clock(since));
        let w = right.chars().count() as u16;
        if x + w <= area.right() {
            put(buf, area.right() - w, y, &right, area.right(), dim);
        }
    }
    y += 2;

    // Today's effective time, big.
    let done = f.today(now);
    let big = format!("{}:{:02}", done / 3600, done / 60 % 60);
    let scale = if area.height >= 17 { 2 } else { 1 };
    let color = if state == FocusState::Focus { EYE } else { DIM };
    let used = big_text(
        buf,
        Rect::new(area.x, y, area.width, area.bottom().saturating_sub(y)),
        &big,
        scale,
        color,
    );
    y += used + u16::from(used > 0);
    let under = match f.goal {
        Some(goal) => format!(
            "{} · {} {} · {:.0}%",
            tr("effective today", "efectivo hoy"),
            tr("goal", "meta"),
            focus::short(goal),
            (done as f32 / goal.max(1) as f32 * 100.0).min(999.0)
        ),
        None => tr("effective today", "efectivo hoy").to_string(),
    };
    centered(buf, area, y, &under, dim);
    y += 2;

    // The day as a strip: each cell a slice of time, coloured by state.
    let timeline = f.timeline(now);
    if let Some(first) = timeline.first().map(|s| s.0) {
        let span = secs.saturating_sub(first).max(3600);
        let width = area.width;
        for cell in 0..width {
            let at = first + (span as u64 * cell as u64 / width as u64) as u32;
            let state = timeline
                .iter()
                .find(|(start, end, _)| at >= *start && at < (*end).max(start + 1))
                .map_or(FocusState::Idle, |s| s.2);
            let symbol = if state == FocusState::Idle {
                "·"
            } else {
                "▬"
            };
            put(
                buf,
                area.x + cell,
                y,
                symbol,
                area.right(),
                Style::new().fg(state_color(state).color()),
            );
        }
        put(buf, area.x, y + 1, &clock(first), area.right(), dim);
        let now_word = tr("now", "ahora");
        let w = now_word.chars().count() as u16;
        put(
            buf,
            area.right().saturating_sub(w),
            y + 1,
            now_word,
            area.right(),
            dim,
        );
        y += 3;
    } else {
        centered(
            buf,
            area,
            y,
            tr(
                "nothing yet today · space to start",
                "nada aún hoy · espacio para empezar",
            ),
            dim,
        );
        y += 2;
    }
    if y >= area.bottom() {
        return;
    }

    // What on, the pauses, and the energy.
    let label = f.label();
    let on = if label.is_empty() {
        tr(
            "(no label) · :focus <label>",
            "(sin etiqueta) · :enfoque <etiqueta>",
        )
        .to_string()
    } else {
        label.to_string()
    };
    put(buf, area.x, y, tr("on", "en"), area.right(), dim);
    put(buf, area.x + 10, y, &on, area.right(), text);
    y += 1;
    let pauses = format!(
        "{} {} · {} {}",
        tr("rests", "descansos"),
        focus::short(f.paused_for(Gap::Rest, now)),
        tr("away", "interrupciones"),
        focus::short(f.paused_for(Gap::Away, now))
    );
    put(buf, area.x, y, tr("pauses", "pausas"), area.right(), dim);
    put(buf, area.x + 10, y, &pauses, area.right(), text);
    y += 1;
    const BARS: [&str; 5] = ["▁", "▃", "▄", "▆", "█"];
    let energy = if f.energy.is_empty() {
        tr("c to check in, 1-5", "c para registrar, 1-5").to_string()
    } else {
        let spark: String = f
            .energy
            .iter()
            .rev()
            .take(16)
            .rev()
            .map(|(_, l)| BARS[(*l as usize).clamp(1, 5) - 1])
            .collect();
        let (at, last) = f.energy[f.energy.len() - 1];
        format!("{spark}  {} {last}/5 · {}", tr("last", "última"), clock(at))
    };
    put(buf, area.x, y, tr("energy", "energía"), area.right(), dim);
    put(buf, area.x + 10, y, &energy, area.right(), text);
}

pub fn draw(buf: &mut Buffer, stage: Rect, app: &App, tab: Tab, breathing: &Breathing) {
    let layout = InfoLayout::new(stage);
    draw_tabs(buf, layout.tabs, tab);

    let note = match tab {
        Tab::Focus => tr(
            "time from what you say, no countdowns",
            "el tiempo sale de lo que dices, sin cuentas atrás",
        ),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breathing_changes_the_eyes_even_in_a_tall_terminal() {
        let app = App::default();
        let area = Rect::new(0, 0, 100, 50);
        let lit = |t: f32| {
            let mut buf = Buffer::empty(area);
            draw_breathing(
                &mut buf,
                area,
                &app,
                &Breathing {
                    t: Some(t),
                    finished: None,
                },
            );
            buf.content().iter().filter(|c| c.symbol() == "█").count()
        };
        let (start, full) = (lit(0.01), lit(info::IN + 1.0));
        assert!(full > start * 2, "in {start} → held {full}");
    }

    #[test]
    fn wraps_at_spaces() {
        assert_eq!(
            wrap("todo tranquilo por aquí", 10),
            vec!["todo", "tranquilo", "por aquí"]
        );
    }

    #[test]
    fn every_tab_draws_at_any_size_without_panicking() {
        let app = App::default();
        for (w, h) in [(120, 40), (80, 22), (60, 16), (30, 8), (12, 4), (1, 1)] {
            let stage = Rect::new(0, 1, w, h);
            let mut buf = Buffer::empty(Rect::new(0, 0, w, h + 2));
            for tab in Tab::ALL {
                for t in [None, Some(5.0)] {
                    let breathing = Breathing {
                        t,
                        finished: Some(1),
                    };
                    draw(&mut buf, stage, &app, tab, &breathing);
                }
            }
        }
    }

    #[test]
    fn tabs_are_clickable_where_they_are_drawn() {
        let layout = InfoLayout::new(Rect::new(0, 1, 90, 24));
        let mut buf = Buffer::empty(Rect::new(0, 0, 90, 26));
        draw_tabs(&mut buf, layout.tabs, Tab::Today);
        for (tab, x, _) in tab_positions(layout.tabs) {
            assert_eq!(layout.tab_at(x + 1, layout.tabs.y), Some(tab));
        }
        assert_eq!(layout.tab_at(0, layout.tabs.y), None);
    }
}
