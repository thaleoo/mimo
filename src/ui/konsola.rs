//! The games hall as a konsola: a screen with the focused game playing
//! itself, its card beside it, and a shelf of cartridges below.

use chrono::Datelike;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, BorderType, Widget};

use super::canvas::PixelCanvas;
use super::eyes::{self, Face};
use super::palette::{DIM, EYE, FAINT, NIGHT, Rgb, TEXT};
use crate::activities::{Activity, Kind};
use crate::demo::Demo;
use crate::lang::{self, Lang, tr};
use crate::menu::Menu;
use crate::mimo::Mimo;
use crate::records::Records;

/// A cartridge: its width, and the rows it takes with the lift and shelf.
const CART_WIDTH: u16 = 6;
const CART_GAP: u16 = 1;
const SHELF_ROWS: u16 = 5;
/// Room for MIMO peeking in beside the shelf.
const PEEK_WIDTH: u16 = 12;
/// The card beside (or under) the screen.
const CARD_WIDTH: u16 = 32;
const CARD_ROWS: u16 = 7;
/// Below this, the screen goes.
const MIN_SCREEN_ROWS: u16 = 6;

const SCREEN_BACK: Rgb = Rgb(12, 16, 20);
const BEZEL: Rgb = Rgb(92, 84, 110);
const POWER: Rgb = Rgb(255, 120, 120);

/// Each cartridge's color, in the order of the hall, and "mimo picks" last.
const CART_COLORS: [Rgb; 8] = [
    Rgb(126, 231, 214),
    Rgb(245, 196, 110),
    Rgb(150, 210, 120),
    Rgb(138, 180, 255),
    Rgb(255, 143, 177),
    Rgb(245, 224, 138),
    Rgb(185, 166, 255),
    Rgb(170, 170, 180),
];

pub struct KonsolaLayout {
    pub screen: Option<Rect>,
    pub card: Rect,
    pub peek: Rect,
    /// Each cartridge where it rests (the selected one draws a row higher).
    pub carts: Vec<Rect>,
    pub shelf: Rect,
}

impl KonsolaLayout {
    pub fn new(stage: Rect, count: usize) -> Self {
        let count = count.max(1) as u16;
        // The shelf along the bottom, MIMO peeking in at its left.
        let shelf_top = stage.bottom().saturating_sub(SHELF_ROWS).max(stage.y);
        let room = stage.width.saturating_sub(PEEK_WIDTH);
        let cart_width = ((room + CART_GAP) / count)
            .saturating_sub(CART_GAP)
            .clamp(3, CART_WIDTH);
        let row_width = count * (cart_width + CART_GAP) - CART_GAP;
        let total = (PEEK_WIDTH + row_width).min(stage.width);
        let left = stage.x + stage.width.saturating_sub(total) / 2;
        let peek = Rect::new(
            left,
            shelf_top,
            PEEK_WIDTH.min(stage.width),
            SHELF_ROWS.min(stage.height),
        );
        let carts_left = left + PEEK_WIDTH.min(stage.width);
        let cart_top = shelf_top + 1;
        let carts = (0..count)
            .map(|i| {
                Rect::new(
                    carts_left + i * (cart_width + CART_GAP),
                    cart_top,
                    cart_width,
                    3,
                )
            })
            .map(|r| r.intersection(stage))
            .collect();
        let shelf = Rect::new(
            stage.x,
            (shelf_top + 4).min(stage.bottom().saturating_sub(1)),
            stage.width,
            1,
        )
        .intersection(stage);

        // Above the shelf: the screen and its card.
        let top = Rect::new(
            stage.x,
            stage.y,
            stage.width,
            shelf_top.saturating_sub(stage.y),
        );
        let wide = stage.width >= 72 && top.height >= MIN_SCREEN_ROWS;
        let (screen, card) = if wide {
            let card_width = CARD_WIDTH.min(stage.width / 3);
            let screen = Rect::new(top.x + 1, top.y, top.width - card_width - 3, top.height);
            let card = Rect::new(
                screen.right() + 2,
                top.y + 1,
                card_width,
                top.height.saturating_sub(1),
            );
            (Some(screen), card)
        } else {
            let card_rows = CARD_ROWS.min(top.height);
            let screen_rows = top.height.saturating_sub(card_rows);
            let card = Rect::new(
                top.x + 1,
                top.y + screen_rows,
                top.width.saturating_sub(2),
                card_rows,
            );
            let screen = (screen_rows >= MIN_SCREEN_ROWS)
                .then(|| Rect::new(top.x + 1, top.y, top.width.saturating_sub(2), screen_rows));
            (screen, card)
        };
        KonsolaLayout {
            screen,
            card,
            peek,
            carts,
            shelf,
        }
    }

    /// The cartridge under a terminal cell (counting the row it lifts to).
    pub fn cart_at(&self, column: u16, row: u16) -> Option<usize> {
        self.carts
            .iter()
            .position(|c| column >= c.x && column < c.right() && row + 1 >= c.y && row < c.bottom())
    }

    pub fn screen_at(&self, column: u16, row: u16) -> bool {
        self.screen
            .is_some_and(|s| column >= s.x && column < s.right() && row >= s.y && row < s.bottom())
    }

    /// The gaze from the peeking MIMO to a cartridge.
    pub fn gaze_to(&self, cart: usize) -> (f32, f32) {
        let Some(c) = self.carts.get(cart) else {
            return (0.6, 0.2);
        };
        let from = self.peek.x as f32 + self.peek.width as f32 / 2.0;
        let to = c.x as f32 + c.width as f32 / 2.0;
        (((to - from) / 30.0).clamp(0.2, 1.0), 0.3)
    }

    /// The screen's inside, in pixels, for the demo.
    pub fn screen_pixels(&self) -> Option<(f32, f32)> {
        let inner = Block::bordered().inner(self.screen?);
        Some((inner.width as f32, inner.height as f32 * 2.0))
    }
}

fn style(color: Rgb) -> Style {
    Style::new().fg(color.color())
}

fn fill(buf: &mut Buffer, area: Rect, color: Rgb) {
    let area = area.intersection(buf.area);
    for y in area.y..area.bottom() {
        for x in area.x..area.right() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_char(' ').set_bg(color.color());
            }
        }
    }
}

fn put(buf: &mut Buffer, x: u16, y: u16, text: &str, width: u16, style: Style) {
    if y < buf.area.bottom() && x < buf.area.right() && width > 0 {
        buf.set_stringn(x, y, text, width as usize, style);
    }
}

/// Splits `text` into lines of at most `width` letters, at spaces.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// "Dec 11" or "11 dic".
fn short_date(date: chrono::NaiveDate) -> String {
    const EN: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const ES: [&str; 12] = [
        "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
    ];
    let m = date.month0() as usize;
    match lang::current() {
        Lang::En => format!("{} {}", EN[m], date.day()),
        Lang::Es => format!("{} {}", date.day(), ES[m]),
    }
}

fn draw_screen(buf: &mut Buffer, area: Rect, focused: Option<Kind>, demo: Option<&Demo>) {
    let block = Block::bordered()
        .border_type(BorderType::Thick)
        .border_style(style(BEZEL))
        .title_bottom(ratatui::text::Line::styled(" ● konsola ", style(POWER)).right_aligned());
    let inner = block.inner(area);
    block.render(area, buf);
    fill(buf, inner, SCREEN_BACK);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let mut canvas = PixelCanvas::new(inner.width, inner.height);
    match (focused, demo) {
        (Some(kind), Some(demo)) if demo.kind() == kind => demo.draw(&mut canvas),
        _ => {
            // No game in: static.
            for y in 0..inner.height as i32 * 2 {
                for x in 0..inner.width as i32 {
                    if fastrand::u8(..) < 40 {
                        let v = fastrand::u8(40..110);
                        canvas.set(x, y, Rgb(v, v, v + 8));
                    }
                }
            }
        }
    }
    canvas.render(inner, buf);
}

fn draw_card(buf: &mut Buffer, area: Rect, focused: Option<Kind>, records: &Records) {
    if area.width < 4 || area.height == 0 {
        return;
    }
    let width = area.width;
    let (name, blurb, about, controls) = match focused {
        Some(kind) => {
            let hints = Activity::new(kind).hints();
            let controls: Vec<String> = hints.iter().map(|(k, v)| format!("{k} {v}")).collect();
            (
                kind.name(),
                kind.blurb(),
                kind.about(),
                controls.join(" · "),
            )
        }
        None => (
            tr("mimo picks", "mimo elige"),
            tr("let it choose for you", "que elija por ti"),
            tr(
                "Mimo picks a game and puts it in.",
                "Mimo escoge un juego y lo pone.",
            ),
            String::new(),
        ),
    };
    let mut y = area.y;
    let bottom = area.bottom();
    let mut line = |text: &str, st: Style, y: &mut u16| {
        if *y < bottom {
            put(buf, area.x, *y, text, width, st);
            *y += 1;
        }
    };
    line(
        &name.to_uppercase(),
        style(EYE).add_modifier(Modifier::BOLD),
        &mut y,
    );
    line(blurb, style(TEXT), &mut y);
    y += 1;
    for l in wrap(about, width as usize).iter().take(2) {
        line(l, style(DIM), &mut y);
    }
    if !controls.is_empty() {
        line(&controls, style(FAINT), &mut y);
    }
    if let Some(record) = focused.and_then(|k| records.get(k)) {
        let plays = match (lang::current(), record.plays) {
            (Lang::En, 1) => "1 play".to_string(),
            (Lang::En, n) => format!("{n} plays"),
            (Lang::Es, 1) => "1 partida".to_string(),
            (Lang::Es, n) => format!("{n} partidas"),
        };
        let text = format!(
            "{} {} · {} · {plays}",
            tr("record", "récord"),
            record.best,
            short_date(record.date)
        );
        line(&text, style(EYE), &mut y);
    }
}

fn draw_cart(buf: &mut Buffer, rect: Rect, label: &str, color: Rgb, lift: i32) {
    let y = rect.y as i32 - lift;
    if rect.width < 3 || y < buf.area.y as i32 {
        return;
    }
    let y = y as u16;
    let w = rect.width;
    // A grip on top, the label, and the body.
    let grip: String = std::iter::once(' ')
        .chain(std::iter::repeat_n('▄', (w - 2) as usize))
        .chain(std::iter::once(' '))
        .collect();
    put(buf, rect.x, y, &grip, w, style(color));
    let label: String = label.chars().take(w as usize).collect();
    let pad = (w as usize - label.chars().count()) / 2;
    let text = format!(
        "{}{label}{}",
        " ".repeat(pad),
        " ".repeat(w as usize - pad - label.chars().count())
    );
    let on = Style::new()
        .fg(NIGHT.color())
        .bg(color.color())
        .add_modifier(Modifier::BOLD);
    put(buf, rect.x, y + 1, &text, w, on);
    let body: String = std::iter::repeat_n('▀', w as usize).collect();
    put(buf, rect.x, y + 2, &body, w, style(color.mix(NIGHT, 0.25)));
}

pub fn draw(
    buf: &mut Buffer,
    stage: Rect,
    menu: &Menu,
    demo: Option<&Demo>,
    records: &Records,
    mimo: &Mimo,
) {
    let cards = menu.cards();
    let layout = KonsolaLayout::new(stage, cards.len());
    let focused = cards.get(menu.selected).copied().flatten();

    if let Some(screen) = layout.screen {
        draw_screen(buf, screen, focused, demo);
    }
    draw_card(buf, layout.card, focused, records);

    // MIMO, peeking in beside the shelf.
    if layout.peek.width > 2 && layout.peek.height > 1 {
        let mut canvas = PixelCanvas::new(layout.peek.width, layout.peek.height);
        let face = Face::fit(canvas.width(), canvas.height(), 0.28);
        eyes::draw_face(&mut canvas, &face, mimo, EYE);
        canvas.render(layout.peek, buf);
    }

    let inserting = menu.inserting();
    for (i, (rect, cart)) in layout.carts.iter().zip(&cards).enumerate() {
        let selected = i == menu.selected;
        let base = CART_COLORS[i.min(CART_COLORS.len() - 1)];
        let color = if selected {
            base
        } else {
            base.mix(NIGHT, 0.45)
        };
        let label = cart.map_or("?", |k| k.label());
        let lift = match (selected, inserting) {
            // Going in: down through the shelf.
            (true, Some(t)) => 1 - (t * 4.0) as i32,
            (true, None) => 1,
            _ => 0,
        };
        if lift > -3 {
            draw_cart(buf, *rect, label, color, lift);
        }
    }
    let shelf: String = std::iter::repeat_n('━', layout.shelf.width as usize).collect();
    put(
        buf,
        layout.shelf.x,
        layout.shelf.y,
        &shelf,
        layout.shelf.width,
        style(FAINT),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activities::Hall;
    use crate::demo::Demo;
    use crate::records::Records;

    fn count() -> usize {
        Hall::Games.kinds().len() + 1
    }

    #[test]
    fn draws_at_any_size_without_panicking() {
        let mimo = Mimo::default();
        let records = Records::parse("pong 7 2026-12-11 23\n");
        for (w, h) in [
            (10, 4),
            (24, 6),
            (40, 10),
            (60, 20),
            (90, 22),
            (200, 60),
            (30, 40),
        ] {
            let stage = Rect::new(0, 1, w, h);
            let mut buf = Buffer::empty(Rect::new(0, 0, w, h + 2));
            let mut menu = Menu::new(Hall::Games);
            let mut demo = Demo::new(Hall::Games.kinds()[0]);
            demo.update(1.0 / 30.0, (w as f32, h as f32));
            draw(&mut buf, stage, &menu, Some(&demo), &records, &mimo);
            menu.selected = count() - 1;
            draw(&mut buf, stage, &menu, None, &records, &mimo);
        }
    }

    #[test]
    fn every_cart_is_clickable() {
        let layout = KonsolaLayout::new(Rect::new(0, 1, 100, 30), count());
        for i in 0..count() {
            let cart = layout.carts[i];
            assert_eq!(layout.cart_at(cart.x + cart.width / 2, cart.y + 1), Some(i));
        }
        assert_eq!(layout.cart_at(0, 0), None);
    }

    #[test]
    fn small_stages_drop_the_screen() {
        assert!(
            KonsolaLayout::new(Rect::new(0, 1, 40, 10), count())
                .screen
                .is_none()
        );
        assert!(
            KonsolaLayout::new(Rect::new(0, 1, 90, 22), count())
                .screen
                .is_some()
        );
    }

    #[test]
    fn the_screen_is_clickable() {
        let layout = KonsolaLayout::new(Rect::new(0, 1, 90, 22), count());
        let screen = layout.screen.unwrap();
        assert!(layout.screen_at(screen.x + 2, screen.y + 2));
        assert!(!layout.screen_at(0, 0));
    }
}
