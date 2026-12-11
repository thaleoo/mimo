//! Drawing a hall: MIMO on top, looking at the selected card, and the cards
//! below it.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, BorderType, Widget};

use super::canvas::PixelCanvas;
use super::eyes::{self, Face};
use super::palette::{EYE, FAINT, TEXT};
use crate::lang::tr;
use crate::menu::Menu;
use crate::mimo::Mimo;

const CARD_WIDTH: u16 = 26;
const GAP_X: u16 = 2;

pub struct MenuLayout {
    /// Where MIMO sits.
    pub face: Rect,
    /// One rectangle per card; cards that do not fit are left out.
    pub cards: Vec<Rect>,
}

impl MenuLayout {
    pub fn new(stage: Rect, count: usize) -> Self {
        let card_width = CARD_WIDTH.min(stage.width.saturating_sub(2)).max(1);
        let columns = ((stage.width + GAP_X) / (card_width + GAP_X)).clamp(1, count.max(1) as u16);
        let rows = (count as u16).div_ceil(columns);
        // Full cards have a description; tight stages get one-line cards.
        let card_height = if stage.height >= rows * 5 + 5 { 4 } else { 3 };
        let cards_height = rows * card_height + rows.saturating_sub(1);
        let face_height = stage
            .height
            .saturating_sub(cards_height + 1)
            .clamp(3, (stage.height / 2).max(3));
        let total = face_height + 1 + cards_height;
        let top = stage.y + stage.height.saturating_sub(total) / 2;
        let face = Rect::new(stage.x, top, stage.width, face_height.min(stage.height));

        let grid_width = columns * card_width + (columns - 1) * GAP_X;
        let left = stage.x + stage.width.saturating_sub(grid_width) / 2;
        let cards_top = top + face_height + 1;
        let cards = (0..count as u16)
            .map(|i| {
                let (column, row) = (i % columns, i / columns);
                Rect::new(
                    left + column * (card_width + GAP_X),
                    cards_top + row * (card_height + 1),
                    card_width,
                    card_height,
                )
            })
            .filter(|card| card.bottom() <= stage.bottom() && card.right() <= stage.right())
            .collect();
        MenuLayout { face, cards }
    }

    /// The card under a terminal cell.
    /// How many cards sit side by side.
    pub fn columns(&self) -> usize {
        let first = self.cards.first().map(|c| c.y);
        self.cards
            .iter()
            .filter(|c| Some(c.y) == first)
            .count()
            .max(1)
    }

    pub fn card_at(&self, column: u16, row: u16) -> Option<usize> {
        self.cards.iter().position(|card| {
            column >= card.x && column < card.right() && row >= card.y && row < card.bottom()
        })
    }

    /// The gaze from MIMO to a card.
    pub fn gaze_to(&self, card: usize) -> (f32, f32) {
        let Some(card) = self.cards.get(card) else {
            return (0.0, 0.6);
        };
        let face_x = self.face.x as f32 + self.face.width as f32 / 2.0;
        let card_x = card.x as f32 + card.width as f32 / 2.0;
        let x = (card_x - face_x) / (self.face.width as f32 / 2.0).max(1.0);
        (x.clamp(-1.0, 1.0) * 1.2, 0.9)
    }
}

pub fn draw(buf: &mut Buffer, stage: Rect, menu: &Menu, mimo: &Mimo) {
    let cards = menu.cards();
    let layout = MenuLayout::new(stage, cards.len());

    let mut canvas = PixelCanvas::new(layout.face.width, layout.face.height);
    let face = Face::fit(canvas.width(), canvas.height(), 0.3);
    eyes::draw_face(&mut canvas, &face, mimo, EYE);
    canvas.render(layout.face, buf);

    for (i, (rect, card)) in layout.cards.iter().zip(&cards).enumerate() {
        let selected = i == menu.selected;
        let border = if selected { EYE } else { FAINT };
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(border.color()));
        let inner = block.inner(*rect);
        block.render(*rect, buf);

        let (name, blurb) = match card {
            Some(kind) => (kind.name(), kind.blurb()),
            None => (
                tr("mimo picks", "mimo elige"),
                tr("let it choose for you", "que elija por ti"),
            ),
        };
        let name_style = if selected {
            Style::new().fg(EYE.color()).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(TEXT.color())
        };
        let width = inner.width as usize;
        buf.set_stringn(
            inner.x + 1,
            inner.y,
            name,
            width.saturating_sub(1),
            name_style,
        );
        if inner.height >= 2 {
            buf.set_stringn(
                inner.x + 1,
                inner.y + 1,
                blurb,
                width.saturating_sub(1),
                Style::new().fg(FAINT.color()),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_fit_inside_the_stage_at_any_size() {
        for (w, h) in [(24, 6), (40, 10), (80, 22), (200, 60), (30, 40)] {
            let stage = Rect::new(0, 1, w, h);
            let layout = MenuLayout::new(stage, 4);
            for card in &layout.cards {
                assert!(card.right() <= stage.right() && card.bottom() <= stage.bottom());
                assert!(card.y >= layout.face.bottom());
            }
        }
        let roomy = MenuLayout::new(Rect::new(0, 1, 80, 22), 4);
        assert_eq!(roomy.cards.len(), 4);
    }

    #[test]
    fn clicking_finds_the_card() {
        let layout = MenuLayout::new(Rect::new(0, 1, 80, 22), 4);
        let card = layout.cards[2];
        assert_eq!(layout.card_at(card.x + 1, card.y + 1), Some(2));
        assert_eq!(layout.card_at(0, 0), None);
    }
}
