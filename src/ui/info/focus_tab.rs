//! The focus tab: state, a big clock, the day's timeline.

use super::*;

/// The colours of the session's states (always shown with words too).
pub(super) const REST: Rgb = Rgb(124, 164, 232);

pub(super) fn state_color(state: FocusState) -> Rgb {
    match state {
        FocusState::Focus => EYE,
        FocusState::Rest => REST,
        FocusState::Away => WARM,
        FocusState::Idle => FAINT,
    }
}

/// Digits 3 pixels wide and 5 tall, one row per string, `#` lit.
pub(super) fn glyph(c: char) -> [&'static str; 5] {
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
pub(super) fn big_text(buf: &mut Buffer, area: Rect, text: &str, scale: u16, color: Rgb) -> u16 {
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
pub(super) fn focus_rows(inner_height: u16) -> u16 {
    if inner_height >= 17 { 17 } else { 12 }
}

/// The session now: its state, today's effective time in big digits, the
/// day as a strip of states, and the energy check-ins.
pub(super) fn draw_focus(
    buf: &mut Buffer,
    area: Rect,
    f: &Focus,
    now: &chrono::DateTime<chrono::Local>,
) {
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
