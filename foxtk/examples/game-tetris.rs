//! A small Tetris game hosted by `foxtk::Game`.
//!
//! Move with the arrow keys or A/D, rotate with Up or W, drop with Space,
//! and restart after a game over with Enter. Escape closes the window.

use foxtk::{Game, Graphics, prelude::Color};

const COLS: usize = 10;
const ROWS: usize = 20;
const DROP_INTERVAL: f32 = 0.55;

#[derive(Clone, Copy)]
struct Piece {
    kind: usize,
    rotation: usize,
    x: i32,
    y: i32,
}

// Each rotation is expressed as four cells within a 4 by 4 box.
const SHAPES: [[[(i32, i32); 4]; 4]; 7] = [
    [[(1, 0), (2, 0), (1, 1), (2, 1)]; 4],
    [
        [(1, 0), (1, 1), (1, 2), (1, 3)],
        [(0, 1), (1, 1), (2, 1), (3, 1)],
        [(2, 0), (2, 1), (2, 2), (2, 3)],
        [(0, 2), (1, 2), (2, 2), (3, 2)],
    ],
    [
        [(1, 0), (2, 0), (0, 1), (1, 1)],
        [(1, 0), (1, 1), (2, 1), (2, 2)],
        [(1, 1), (2, 1), (0, 2), (1, 2)],
        [(0, 0), (0, 1), (1, 1), (1, 2)],
    ],
    [
        [(0, 0), (1, 0), (1, 1), (2, 1)],
        [(2, 0), (1, 1), (2, 1), (1, 2)],
        [(0, 1), (1, 1), (1, 2), (2, 2)],
        [(1, 0), (0, 1), (1, 1), (0, 2)],
    ],
    [
        [(1, 0), (0, 1), (1, 1), (2, 1)],
        [(1, 0), (1, 1), (2, 1), (1, 2)],
        [(0, 1), (1, 1), (2, 1), (1, 2)],
        [(1, 0), (0, 1), (1, 1), (1, 2)],
    ],
    [
        [(0, 0), (0, 1), (1, 1), (2, 1)],
        [(1, 0), (2, 0), (1, 1), (1, 2)],
        [(0, 1), (1, 1), (2, 1), (2, 2)],
        [(1, 0), (1, 1), (0, 2), (1, 2)],
    ],
    [
        [(2, 0), (0, 1), (1, 1), (2, 1)],
        [(1, 0), (1, 1), (1, 2), (2, 2)],
        [(0, 1), (1, 1), (2, 1), (0, 2)],
        [(0, 0), (1, 0), (1, 1), (1, 2)],
    ],
];

fn color(kind: usize) -> Color {
    match kind {
        0 => Color::solarized_yellow(),
        1 => Color::solarized_cyan(),
        2 => Color::solarized_green(),
        3 => Color::solarized_red(),
        4 => Color::solarized_magenta(),
        5 => Color::solarized_blue(),
        _ => Color::solarized_orange(),
    }
}

struct Tetris {
    board: [[Option<usize>; COLS]; ROWS],
    active: Piece,
    next_kind: usize,
    score: u32,
    lines: u32,
    level: u32,
    timer: f32,
    rng: u32,
    game_over: bool,
    quit: bool,
}

impl Default for Tetris {
    fn default() -> Self {
        let mut game = Self {
            board: [[None; COLS]; ROWS],
            active: Piece {
                kind: 0,
                rotation: 0,
                x: 3,
                y: 0,
            },
            next_kind: 0,
            score: 0,
            lines: 0,
            level: 1,
            timer: 0.0,
            rng: 0xC0FF_EE11,
            game_over: false,
            quit: false,
        };
        game.active = game.spawn_piece();
        game.next_kind = game.random_kind();
        game
    }
}

impl Tetris {
    fn random_kind(&mut self) -> usize {
        // A tiny local PRNG keeps the example dependency-free.
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng as usize) % SHAPES.len()
    }

    fn spawn_piece(&mut self) -> Piece {
        let piece = Piece {
            kind: self.next_kind,
            rotation: 0,
            x: 3,
            y: 0,
        };
        if !self.fits(piece) {
            self.game_over = true;
        }
        piece
    }

    fn cells(piece: Piece) -> [(i32, i32); 4] {
        SHAPES[piece.kind][piece.rotation].map(|(x, y)| (piece.x + x, piece.y + y))
    }

    fn fits(&self, piece: Piece) -> bool {
        Self::cells(piece).into_iter().all(|(x, y)| {
            x >= 0
                && x < COLS as i32
                && y >= 0
                && y < ROWS as i32
                && self.board[y as usize][x as usize].is_none()
        })
    }

    fn move_by(&mut self, dx: i32, dy: i32) -> bool {
        let candidate = Piece {
            x: self.active.x + dx,
            y: self.active.y + dy,
            ..self.active
        };
        if self.fits(candidate) {
            self.active = candidate;
            true
        } else {
            false
        }
    }

    fn rotate(&mut self) {
        let rotated = Piece {
            rotation: (self.active.rotation + 1) % 4,
            ..self.active
        };
        for kick in [0, -1, 1, -2, 2] {
            let candidate = Piece {
                x: rotated.x + kick,
                ..rotated
            };
            if self.fits(candidate) {
                self.active = candidate;
                break;
            }
        }
    }

    fn lock_piece(&mut self) {
        for (x, y) in Self::cells(self.active) {
            if (0..COLS as i32).contains(&x) && (0..ROWS as i32).contains(&y) {
                self.board[y as usize][x as usize] = Some(self.active.kind);
            }
        }
        self.clear_lines();
        self.active = self.spawn_piece();
        self.next_kind = self.random_kind();
    }

    fn clear_lines(&mut self) {
        let mut remaining = [[None; COLS]; ROWS];
        let mut write = ROWS;
        let mut cleared = 0;
        for row in (0..ROWS).rev() {
            if self.board[row].iter().all(Option::is_some) {
                cleared += 1;
            } else {
                write -= 1;
                remaining[write] = self.board[row];
            }
        }
        self.board = remaining;
        if cleared > 0 {
            self.lines += cleared;
            self.score += match cleared {
                1 => 100,
                2 => 300,
                3 => 500,
                _ => 800,
            } * self.level;
            self.level = 1 + self.lines / 10;
        }
    }

    fn hard_drop(&mut self) {
        while self.move_by(0, 1) {}
        self.lock_piece();
    }

    fn restart(&mut self) {
        let rng = self.rng.wrapping_add(0x9E37_79B9).max(1);
        *self = Self {
            rng,
            ..Self::default()
        };
    }
}

impl Game for Tetris {
    fn update(&mut self, dt: f32) {
        if self.game_over {
            return;
        }
        self.timer += dt;
        let interval = (DROP_INTERVAL - (self.level.saturating_sub(1) as f32 * 0.035)).max(0.08);
        if self.timer >= interval {
            self.timer = 0.0;
            if !self.move_by(0, 1) {
                self.lock_piece();
            }
        }
    }

    fn draw(&self, graphics: &mut Graphics<'_>) {
        let width = graphics.width();
        let height = graphics.height();
        graphics.set_color(Color::solarized_background());
        graphics.rectangle("fill", 0.0, 0.0, width, height);

        let cell = (height / ROWS as f32).min(width / 17.0).max(1.0);
        let board_w = cell * COLS as f32;
        let board_h = cell * ROWS as f32;
        let left = (width - board_w - cell * 5.0) / 2.0;
        let top = (height - board_h) / 2.0;
        graphics.set_color(Color::solarized_foreground());
        graphics.rectangle("fill", left - 2.0, top - 2.0, board_w + 4.0, board_h + 4.0);
        graphics.set_color(Color::solarized_background2());
        graphics.rectangle("fill", left, top, board_w, board_h);

        for (y, row) in self.board.iter().enumerate() {
            for (x, kind) in row.iter().enumerate() {
                if let Some(kind) = kind {
                    draw_cell(graphics, *kind, left, top, cell, x as i32, y as i32);
                }
            }
        }
        if !self.game_over {
            for (x, y) in Self::cells(self.active) {
                draw_cell(graphics, self.active.kind, left, top, cell, x, y);
            }
        }

        let panel_x = left + board_w + cell;
        graphics.set_color(Color::solarized_foreground());
        graphics.print("SCORE", panel_x, top + cell);
        graphics.print(&self.score.to_string(), panel_x, top + cell * 2.0);
        graphics.print("LINES", panel_x, top + cell * 4.0);
        graphics.print(&self.lines.to_string(), panel_x, top + cell * 5.0);
        graphics.print("LEVEL", panel_x, top + cell * 7.0);
        graphics.print(&self.level.to_string(), panel_x, top + cell * 8.0);
        graphics.print("NEXT", panel_x, top + cell * 10.0);
        for (x, y) in SHAPES[self.next_kind][0] {
            draw_cell(
                graphics,
                self.next_kind,
                panel_x,
                top + cell * 12.0,
                cell,
                x,
                y,
            );
        }
        if self.game_over {
            graphics.set_color(Color::solarized_red());
            graphics.print("GAME OVER", left + cell, top + board_h / 2.0 - 8.0);
            graphics.set_color(Color::solarized_foreground());
            graphics.print("ENTER TO RESTART", left + cell, top + board_h / 2.0 + 8.0);
        }
    }

    fn keypressed(&mut self, key: &str) {
        match key {
            "escape" => self.quit = true,
            "return" if self.game_over => self.restart(),
            _ if self.game_over => {}
            "left" | "a" => {
                self.move_by(-1, 0);
            }
            "right" | "d" => {
                self.move_by(1, 0);
            }
            "up" | "w" => self.rotate(),
            "down" | "s" => {
                if !self.move_by(0, 1) {
                    self.lock_piece();
                }
            }
            "space" => self.hard_drop(),
            _ => {}
        }
    }

    fn quit(&self) -> bool {
        self.quit
    }
}

fn draw_cell(
    graphics: &mut Graphics<'_>,
    kind: usize,
    left: f32,
    top: f32,
    cell: f32,
    x: i32,
    y: i32,
) {
    graphics.set_color(color(kind));
    let gap = (cell * 0.06).max(1.0);
    graphics.rectangle(
        "fill",
        left + x as f32 * cell + gap,
        top + y as f32 * cell + gap,
        cell - gap * 2.0,
        cell - gap * 2.0,
    );
}

fn main() {
    Tetris::run("Tetris", "Tetris", 640, 520);
}
