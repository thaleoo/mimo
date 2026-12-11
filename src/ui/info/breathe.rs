//! The breathing tab: MIMO's eyes swell and ease with you.

use super::*;

/// The breathing break: MIMO big in the middle, swelling and shrinking.
pub(super) fn draw_breathing(buf: &mut Buffer, area: Rect, app: &App, breathing: &Breathing) {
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
