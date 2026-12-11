//! Snake, played by MIMO: its eyes are the head and it goes after the food
//! by itself. Touch an arrow and you steer; let go for a few seconds and
//! MIMO takes over again.

use std::collections::VecDeque;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use super::{World, centered_text};
use crate::lang::tr;
use crate::mimo::{Expression, LEFT, Mimo, RIGHT};
use crate::sound::{self, Sfx};
use crate::ui::canvas::PixelCanvas;
use crate::ui::eyes::{Eye, draw_eye};
use crate::ui::palette::{EYE, FAINT, NIGHT, Rgb};

/// Side of a grid cell, in pixels (pixels are square: half a terminal cell).
const CELL: i32 = 3;
/// Room around the board, in pixels: the walls, and a text row on top.
const MARGIN: (i32, i32, i32) = (3, 4, 2);
/// The smallest board worth playing on.
const MIN_GRID: (i32, i32) = (8, 5);
/// How long an arrow keeps you in charge.
const YOURS_FOR: f32 = 6.0;
/// Pause between a crash and the next snake.
const REST: f32 = 2.2;

const TAIL: Rgb = Rgb(44, 104, 98);
/// The body near the head: a step darker than the eyes, so they stand out.
const BODY: Rgb = Rgb(84, 178, 164);
const FOOD: Rgb = Rgb(255, 143, 177);
const FOOD_GLOW: Rgb = Rgb(255, 196, 214);

type Cell = (i32, i32);
const DIRS: [Cell; 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

#[derive(Debug, PartialEq)]
enum Step {
    Moved,
    Ate,
    Crashed,
}

pub struct Snake {
    size: (f32, f32),
    grid: (i32, i32),
    /// Top-left of the board, in pixels.
    origin: (i32, i32),
    /// The head first.
    body: VecDeque<Cell>,
    dir: Cell,
    /// Turns you asked for, applied one per step.
    turns: VecDeque<Cell>,
    food: Cell,
    grow: u32,
    clock: f32,
    /// Seconds you are still steering; `0` means MIMO is.
    yours: f32,
    /// Seconds left before a new snake, after a crash.
    resting: f32,
    /// Whether the last crash was yours.
    your_crash: bool,
    best: usize,
    age: f32,
}

impl Default for Snake {
    fn default() -> Self {
        Self {
            size: (0.0, 0.0),
            grid: (0, 0),
            origin: (0, 0),
            body: VecDeque::new(),
            dir: (1, 0),
            turns: VecDeque::new(),
            food: (0, 0),
            grow: 0,
            clock: 0.0,
            yours: 0.0,
            resting: 0.0,
            your_crash: false,
            best: 0,
            age: 0.0,
        }
    }
}

impl Snake {
    pub fn status(&self) -> String {
        let name = tr("snake", "serpiente");
        if self.body.is_empty() {
            name.to_string()
        } else {
            format!("{name} · {}", self.body.len())
        }
    }

    pub fn yours(&self) -> bool {
        self.yours > 0.0
    }

    fn resize(&mut self, size: (f32, f32)) {
        self.size = size;
        let (side, top, bottom) = MARGIN;
        let room = (size.0 as i32 - 2 * side, size.1 as i32 - top - bottom);
        let grid = ((room.0 / CELL).max(0), (room.1 / CELL).max(0));
        if grid != self.grid {
            self.grid = grid;
            self.origin = (
                side + (room.0 - grid.0 * CELL) / 2,
                top + (room.1 - grid.1 * CELL) / 2,
            );
            self.start();
        }
    }

    fn playable(&self) -> bool {
        self.grid.0 >= MIN_GRID.0 && self.grid.1 >= MIN_GRID.1
    }

    /// A new snake of three, in the middle, heading right.
    fn start(&mut self) {
        self.body.clear();
        self.turns.clear();
        self.grow = 0;
        self.dir = (1, 0);
        if !self.playable() {
            return;
        }
        let (cx, cy) = (self.grid.0 / 2, self.grid.1 / 2);
        for i in 0..3 {
            self.body.push_back((cx - i, cy));
        }
        self.place_food();
    }

    fn place_food(&mut self) {
        let free: Vec<Cell> = (0..self.grid.1)
            .flat_map(|y| (0..self.grid.0).map(move |x| (x, y)))
            .filter(|c| !self.body.contains(c))
            .collect();
        if let Some(&cell) = free.get(fastrand::usize(..free.len().max(1))) {
            self.food = cell;
        }
    }

    fn inside(&self, (x, y): Cell) -> bool {
        x >= 0 && y >= 0 && x < self.grid.0 && y < self.grid.1
    }

    /// Cells taken right now, leaving out the tail when it is about to move.
    fn blocked(&self) -> Vec<bool> {
        let mut blocked = vec![false; (self.grid.0 * self.grid.1) as usize];
        let moving_tail = usize::from(self.grow == 0);
        for &c in self.body.iter().take(self.body.len() - moving_tail) {
            blocked[self.index(c)] = true;
        }
        blocked
    }

    fn index(&self, (x, y): Cell) -> usize {
        (y * self.grid.0 + x) as usize
    }

    /// Breadth-first search from `from` to `to`; returns the first step.
    fn path(&self, blocked: &[bool], from: Cell, to: Cell) -> Option<Cell> {
        let mut first = vec![None; blocked.len()];
        let mut queue = VecDeque::new();
        for d in DIRS {
            let next = (from.0 + d.0, from.1 + d.1);
            if self.inside(next) && !blocked[self.index(next)] && first[self.index(next)].is_none()
            {
                first[self.index(next)] = Some(d);
                queue.push_back(next);
            }
        }
        while let Some(cell) = queue.pop_front() {
            if cell == to {
                return first[self.index(cell)];
            }
            for d in DIRS {
                let next = (cell.0 + d.0, cell.1 + d.1);
                if self.inside(next)
                    && !blocked[self.index(next)]
                    && first[self.index(next)].is_none()
                {
                    first[self.index(next)] = first[self.index(cell)];
                    queue.push_back(next);
                }
            }
        }
        None
    }

    /// How many cells can be reached from `from`.
    fn room(&self, blocked: &[bool], from: Cell) -> usize {
        let mut seen = blocked.to_vec();
        let mut stack = vec![from];
        let mut count = 0;
        while let Some(cell) = stack.pop() {
            if !self.inside(cell) || seen[self.index(cell)] {
                continue;
            }
            seen[self.index(cell)] = true;
            count += 1;
            for d in DIRS {
                stack.push((cell.0 + d.0, cell.1 + d.1));
            }
        }
        count
    }

    /// Where MIMO turns: towards the food if, once there, it could still
    /// reach its own tail; otherwise wherever leaves the most room.
    fn think(&self) -> Cell {
        let head = self.body[0];
        let blocked = self.blocked();
        if let Some(step) = self.path(&blocked, head, self.food)
            && self.safe_after(step)
        {
            return step;
        }
        let tail = *self.body.back().unwrap_or(&head);
        let mut best = (self.dir, 0usize, false);
        for d in DIRS {
            let next = (head.0 + d.0, head.1 + d.1);
            if !self.inside(next) || blocked[self.index(next)] {
                continue;
            }
            let mut after = blocked.clone();
            after[self.index(next)] = true;
            let room = self.room(&after, next) + 1;
            // Following the tail around buys time until the food is safe.
            let to_tail = self.path(&after, next, tail).is_some() || next == tail;
            if (to_tail, room) > (best.2, best.1) {
                best = (d, room, to_tail);
            }
        }
        best.0
    }

    /// Whether, after taking `step` and then the shortest way to the food,
    /// the head could still find the tail.
    fn safe_after(&self, step: Cell) -> bool {
        let mut ghost = Snake {
            size: self.size,
            grid: self.grid,
            origin: self.origin,
            body: self.body.clone(),
            dir: self.dir,
            turns: VecDeque::new(),
            food: self.food,
            grow: self.grow,
            ..Snake::default()
        };
        let mut next = step;
        for _ in 0..(self.grid.0 * self.grid.1) {
            ghost.dir = next;
            match ghost.advance() {
                Step::Crashed => return false,
                Step::Ate => break,
                Step::Moved => {}
            }
            let blocked = ghost.blocked();
            match ghost.path(&blocked, ghost.body[0], ghost.food) {
                Some(d) => next = d,
                None => return false,
            }
        }
        // Room to breathe: the tail is reachable from the head.
        let head = ghost.body[0];
        let tail = *ghost.body.back().unwrap_or(&head);
        let mut blocked = ghost.blocked();
        blocked[ghost.index(tail)] = false;
        ghost.body.len() < 4 || ghost.path(&blocked, head, tail).is_some()
    }

    /// One move in the current direction.
    fn advance(&mut self) -> Step {
        let head = self.body[0];
        let next = (head.0 + self.dir.0, head.1 + self.dir.1);
        let blocked = self.blocked();
        if !self.inside(next) || blocked[self.index(next)] {
            return Step::Crashed;
        }
        self.body.push_front(next);
        if self.grow > 0 {
            self.grow -= 1;
        } else {
            self.body.pop_back();
        }
        if next == self.food {
            self.grow += 1;
            if self.body.len() + 1 >= (self.grid.0 * self.grid.1) as usize {
                // The board is full: nothing left to eat.
                return Step::Crashed;
            }
            self.place_food();
            return Step::Ate;
        }
        Step::Moved
    }

    /// Steps per second: a little quicker as it grows.
    fn pace(&self) -> f32 {
        (7.0 + self.body.len() as f32 / 6.0).min(13.0)
    }

    pub fn update(&mut self, dt: f32, world: World) {
        if world.size != self.size {
            self.resize(world.size);
        }
        self.age += dt;
        if !self.playable() {
            return;
        }
        if self.resting > 0.0 {
            self.resting -= dt;
            if self.resting <= 0.0 {
                self.start();
                sound::cue(Sfx::Go);
            }
            return;
        }
        self.yours = (self.yours - dt).max(0.0);
        self.clock += dt;
        let interval = 1.0 / self.pace();
        while self.clock >= interval {
            self.clock -= interval;
            self.dir = self.next_dir();
            match self.advance() {
                Step::Moved => {}
                Step::Ate => {
                    sound::cue(Sfx::Point);
                    world.mimo.squash(0.5);
                    world.personality.feel(Expression::Happy, 0.8);
                }
                Step::Crashed => {
                    self.best = self.best.max(self.body.len());
                    self.your_crash = self.yours();
                    self.resting = REST;
                    sound::cue(Sfx::Crash);
                    world.mimo.squash(0.9);
                    world.personality.feel(Expression::Confused, REST);
                    break;
                }
            }
        }
        // MIMO keeps an eye on the food.
        if let Some(&head) = self.body.front() {
            let (dx, dy) = ((self.food.0 - head.0) as f32, (self.food.1 - head.1) as f32);
            let far = dx.abs().max(dy.abs()).max(1.0);
            world.mimo.look(dx / far * 0.9, dy / far * 0.9);
        }
    }

    fn next_dir(&mut self) -> Cell {
        if self.yours() {
            while let Some(turn) = self.turns.pop_front() {
                if turn != self.dir && turn != (-self.dir.0, -self.dir.1) {
                    return turn;
                }
            }
            self.dir
        } else {
            self.turns.clear();
            self.think()
        }
    }

    /// Arrows steer (and put you in charge for a while).
    pub fn on_key(&mut self, key: KeyCode) -> bool {
        let turn = match key {
            KeyCode::Left => (-1, 0),
            KeyCode::Right => (1, 0),
            KeyCode::Up => (0, -1),
            KeyCode::Down => (0, 1),
            _ => return false,
        };
        if !self.yours() {
            sound::cue(Sfx::Choose);
        }
        self.yours = YOURS_FOR;
        if self.turns.len() < 2 {
            self.turns.push_back(turn);
        }
        true
    }

    fn pixel(&self, (x, y): Cell) -> (i32, i32) {
        (self.origin.0 + x * CELL, self.origin.1 + y * CELL)
    }

    /// Fills one cell; `round` leaves out its corners (for the food).
    fn blob(&self, canvas: &mut PixelCanvas, cell: Cell, color: Rgb, round: bool) {
        let (px, py) = self.pixel(cell);
        for dy in 0..CELL {
            for dx in 0..CELL {
                let corner = (dx == 0 || dx == CELL - 1) && (dy == 0 || dy == CELL - 1);
                if !(round && corner) {
                    canvas.set(px + dx, py + dy, color);
                }
            }
        }
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, mimo: &Mimo) -> (f32, f32) {
        if !self.playable() || self.body.is_empty() {
            return (self.size.0 / 2.0, self.size.1 / 3.0);
        }
        // The walls, faintly.
        let (x0, y0) = (self.origin.0 - 1, self.origin.1 - 1);
        let (x1, y1) = (
            self.origin.0 + self.grid.0 * CELL,
            self.origin.1 + self.grid.1 * CELL,
        );
        for x in (x0..=x1).step_by(2) {
            canvas.set(x, y0, FAINT);
            canvas.set(x, y1, FAINT);
        }
        for y in (y0..=y1).step_by(2) {
            canvas.set(x0, y, FAINT);
            canvas.set(x1, y, FAINT);
        }

        let glow = (self.age * 4.0).sin() > 0.3;
        self.blob(canvas, self.food, if glow { FOOD_GLOW } else { FOOD }, true);

        // After a crash the body blinks out.
        let visible = self.resting <= 0.0 || (self.resting * 5.0) as i32 % 2 == 0;
        let n = self.body.len().max(2) - 1;
        if visible {
            for (i, &cell) in self.body.iter().enumerate().skip(1).rev() {
                let t = 1.0 - i as f32 / n as f32;
                // Every other segment a shade darker, so it reads as a body.
                let shade = if i % 2 == 0 { 1.0 } else { 0.86 };
                let color = TAIL.mix(BODY, 0.25 + 0.75 * t).mix(NIGHT, 1.0 - shade);
                self.blob(canvas, cell, color, false);
            }
        }
        // The head, and on either side of it MIMO's own eyes, seen from
        // above: they blink and squint like the big ones.
        let head = self.body[0];
        self.blob(canvas, head, BODY, false);
        let (hx, hy) = self.pixel(head);
        let mid = CELL as f32 / 2.0;
        let (dx, dy) = (self.dir.0 as f32, self.dir.1 as f32);
        let center = (hx as f32 + mid + dx * 0.5, hy as f32 + mid + dy * 0.5);
        // Across the way it's heading.
        let across = (-dy, dx);
        let half = if dx != 0.0 { (1.3, 1.6) } else { (1.1, 1.5) };
        // Far enough out that each eye just touches the head.
        let out = mid + if dx != 0.0 { half.1 } else { half.0 };
        let gaze = mimo.gaze();
        let color = mimo.tint(EYE);
        let mut anchor = center;
        for (side, sign) in [(LEFT, -1.0), (RIGHT, 1.0)] {
            let at = (
                center.0 + across.0 * out * sign,
                center.1 + across.1 * out * sign,
            );
            draw_eye(
                canvas,
                &Eye {
                    center: at,
                    half,
                    shape: mimo.shape(side),
                    closure: mimo.closure(side),
                    inner: -sign,
                    color,
                    glint: Some(gaze),
                },
            );
            if at.1 < anchor.1 || (at.1 == anchor.1 && at.0 > anchor.0) {
                anchor = (at.0 + half.0, at.1 - half.1);
            }
        }
        anchor
    }

    pub fn draw_text(&self, buf: &mut Buffer, stage: Rect) {
        if !self.playable() {
            return;
        }
        let dim = ratatui::style::Color::Rgb(112, 118, 130);
        if self.resting > 0.0 {
            let line = if self.your_crash {
                format!(
                    "{} {}",
                    tr("ouch · length", "auch · largo"),
                    self.body.len()
                )
            } else {
                format!("{} {}", tr("oops · length", "uy · largo"), self.body.len())
            };
            centered_text(buf, stage, stage.y + stage.height / 2, &line, dim);
        }
        let top = if self.yours() {
            tr("you're steering", "tú manejas").to_string()
        } else if self.best > 0 {
            format!("{} {}", tr("best", "récord"), self.best)
        } else {
            return;
        };
        centered_text(buf, stage, stage.y, &top, dim);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(grid: (i32, i32)) -> Snake {
        let mut s = Snake::default();
        let (side, top, bottom) = MARGIN;
        s.resize((
            (grid.0 * CELL + 2 * side) as f32,
            (grid.1 * CELL + top + bottom) as f32,
        ));
        assert_eq!(s.grid, grid);
        s
    }

    #[test]
    fn mimo_plays_well_on_its_own() {
        let mut total = 0;
        for seed in 0..5 {
            fastrand::seed(seed);
            let mut s = board((20, 10));
            let mut eaten = 0;
            for _ in 0..3000 {
                s.dir = s.think();
                match s.advance() {
                    Step::Ate => eaten += 1,
                    Step::Crashed => break,
                    Step::Moved => {}
                }
            }
            total += eaten;
            assert!(eaten >= 15, "seed {seed}: only {eaten}");
        }
        assert!(total >= 100, "{total}");
    }

    #[test]
    fn it_never_turns_back_on_itself() {
        let mut s = board((20, 10));
        for _ in 0..500 {
            let before = s.dir;
            s.dir = s.think();
            assert_ne!(s.dir, (-before.0, -before.1));
            if s.advance() == Step::Crashed {
                s.start();
            }
        }
    }

    #[test]
    fn food_never_lands_on_the_snake() {
        let mut s = board((10, 6));
        for _ in 0..200 {
            s.place_food();
            assert!(!s.body.contains(&s.food));
        }
    }

    #[test]
    fn a_wall_ends_the_run() {
        let mut s = board((10, 6));
        s.dir = (1, 0);
        // From the middle (x = 5): four moves to the edge, the fifth hits it.
        let steps = (0..20).position(|_| s.advance() == Step::Crashed);
        assert_eq!(steps, Some(4));
    }

    #[test]
    fn your_turns_win_and_backwards_is_ignored() {
        let mut s = board((20, 10));
        s.dir = (1, 0);
        s.on_key(KeyCode::Left);
        assert!(s.yours());
        assert_eq!(s.next_dir(), (1, 0), "no turning back");
        s.on_key(KeyCode::Up);
        assert_eq!(s.next_dir(), (0, -1));
    }

    #[test]
    fn tiny_stages_do_nothing() {
        let s = board((4, 3));
        assert!(!s.playable());
        assert!(s.body.is_empty());
        let mut canvas = PixelCanvas::new(6, 3);
        let mimo = Mimo::default();
        s.draw(&mut canvas, &mimo);
    }
}
