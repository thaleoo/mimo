//! The rows of text in each tab's panel, and how they are drawn.

use super::*;

/// One line of a tab: a label, its value, and maybe a bar.
pub(super) struct Line {
    pub(super) label: String,
    pub(super) value: String,
    /// How full, and whether full is good (battery, speed) or bad (load).
    pub(super) bar: Option<(f32, bool)>,
}

pub(super) fn line(label: &str, value: impl Into<String>) -> Line {
    Line {
        label: label.to_string(),
        value: value.into(),
        bar: None,
    }
}

/// A bar where full means busy (warm, then hot).
pub(super) fn gauge(label: &str, share: f32, value: impl Into<String>) -> Line {
    Line {
        bar: Some((share.clamp(0.0, 1.0), false)),
        ..line(label, value)
    }
}

/// A bar where full means good (and empty is the warning).
pub(super) fn meter(label: &str, share: f32, value: impl Into<String>) -> Line {
    Line {
        bar: Some((share.clamp(0.0, 1.0), true)),
        ..line(label, value)
    }
}

pub(super) fn blank() -> Line {
    line("", "")
}

pub(super) fn duration(seconds: u64) -> String {
    let (d, h, m) = (seconds / 86400, seconds / 3600 % 24, seconds / 60 % 60);
    match (d, h) {
        (0, 0) => format!("{m}m"),
        (0, _) => format!("{h}h {m:02}m"),
        _ => format!("{d}d {h}h"),
    }
}

pub(super) fn health_lines(h: &Health) -> Vec<Line> {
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

pub(super) fn weather_lines(service: &Service, today: NaiveDate) -> Vec<Line> {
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
                lines.push(line(tr("daylight", "sol"), format!("↑ {rise}  ↓ {set}")));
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

pub(super) fn clock(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 3600, seconds / 60 % 60)
}

pub(super) fn today_lines(f: &Focus, now: &chrono::DateTime<chrono::Local>) -> Vec<Line> {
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

pub(super) fn repo_lines(state: &crate::info::repo::State, now: i64) -> Vec<Line> {
    use crate::info::repo::{State as RepoState, ago};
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

pub(super) fn network_lines(check: &Check) -> Vec<Line> {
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

pub(super) fn draw_lines(buf: &mut Buffer, area: Rect, lines: &[Line]) {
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
