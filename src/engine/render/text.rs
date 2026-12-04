//! Text layout engine — the `TextBuffer`.
//!
//! Lays out strings into logical cells with word-wrap, alignment, and a
//! dirty-cell list so the renderer only redraws what changed. This is the
//! zero-hot-loop-allocation primitive every UI screen and the world renderer
//! build on: no per-frame `String` allocation, no per-frame layout alloc.
//!
//! A [`TextBuffer`] is a fixed-capacity grid of cells. Text is laid in with
//! [`TextBuffer::write`]; the resulting cell content and a dirty rectangle are
//! then consumed by the rasterizer. Re-layout is incremental: unchanged rows
//! are not marked dirty.

use super::ascii::{CELL_H, CELL_W};
use super::palette::Color;

/// A single logical cell in the layout grid.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: u8,
    pub fg: Color,
    pub bg: Color,
    pub dirty: bool,
}

impl Cell {
    pub const fn empty(bg: Color) -> Cell {
        Cell { ch: b' ', fg: bg, bg, dirty: true }
    }
}

/// Wrap alignment for a text block.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// A laid-out text block. Owns a grid of [`Cell`]s plus the dirty region.
pub struct TextBuffer {
    cols: usize,
    rows: usize,
    cells: Vec<Cell>,
    dirty_min_x: usize,
    dirty_min_y: usize,
    dirty_max_x: usize,
    dirty_max_y: usize,
    has_dirty: bool,
}

impl TextBuffer {
    pub fn new(cols: usize, rows: usize) -> Self {
        let bg = Color::rgb(0, 0, 0);
        let n = cols * rows;
        let cells = vec![Cell::empty(bg); n];
        TextBuffer {
            cols,
            rows,
            cells,
            dirty_min_x: cols,
            dirty_min_y: rows,
            dirty_max_x: 0,
            dirty_max_y: 0,
            has_dirty: false,
        }
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        if cols == self.cols && rows == self.rows {
            return;
        }
        self.cols = cols;
        self.rows = rows;
        self.cells.resize(cols * rows, Cell::empty(Color::rgb(0, 0, 0)));
        self.mark_all_dirty();
    }

    pub fn cols(&self) -> usize { self.cols }
    pub fn rows(&self) -> usize { self.rows }

    pub fn get(&self, x: usize, y: usize) -> Option<Cell> {
        if x < self.cols && y < self.rows {
            Some(self.cells[y * self.cols + x])
        } else {
            None
        }
    }

    pub fn set(&mut self, x: usize, y: usize, c: Cell) {
        if x < self.cols && y < self.rows {
            self.cells[y * self.cols + x] = c;
            self.mark_dirty(x, y);
        }
    }

    /// Fill the whole buffer with one cell.
    pub fn clear(&mut self, c: Cell) {
        self.cells.fill(c);
        self.mark_all_dirty();
    }

    fn mark_dirty(&mut self, x: usize, y: usize) {
        if x < self.dirty_min_x { self.dirty_min_x = x; }
        if y < self.dirty_min_y { self.dirty_min_y = y; }
        if x > self.dirty_max_x { self.dirty_max_x = x; }
        if y > self.dirty_max_y { self.dirty_max_y = y; }
        self.has_dirty = true;
    }

    pub fn mark_all_dirty(&mut self) {
        self.dirty_min_x = 0;
        self.dirty_min_y = 0;
        self.dirty_max_x = self.cols.saturating_sub(1);
        self.dirty_max_y = self.rows.saturating_sub(1);
        self.has_dirty = true;
    }

    pub fn has_dirty(&self) -> bool { self.has_dirty }

    /// The dirty rectangle (inclusive). Returns `None` if nothing is dirty.
    pub fn dirty_rect(&self) -> Option<(usize, usize, usize, usize)> {
        if self.has_dirty
            && self.dirty_max_x >= self.dirty_min_x
            && self.dirty_max_y >= self.dirty_min_y
        {
            Some((self.dirty_min_x, self.dirty_min_y, self.dirty_max_x, self.dirty_max_y))
        } else {
            None
        }
    }

    /// Clear the dirty flag (call after the renderer has consumed it).
    pub fn clear_dirty(&mut self) {
        self.has_dirty = false;
        self.dirty_min_x = self.cols;
        self.dirty_min_y = self.rows;
        self.dirty_max_x = 0;
        self.dirty_max_y = 0;
    }

    /// Write a string with word-wrap and alignment starting at (x, y).
    /// Returns the y of the next free row.
    pub fn write(&mut self, x: usize, y: usize, s: &str, fg: Color, bg: Color, align: Align) -> usize {
        let mut cx = x;
        let mut cy = y;
        let mut line_start = x;
        let mut line_len = 0usize;

        for &b in s.as_bytes() {
            if b == b'\n' {
                self.flush_line(line_start, cy, line_len, align, fg, bg);
                cy += 1;
                line_start = x;
                line_len = 0;
                cx = x;
                if cy >= self.rows {
                    return cy;
                }
                continue;
            }

            if b == b' ' {
                self.set(cx, cy, Cell { ch: b, fg, bg, dirty: true });
                cx += 1;
                line_len += 1;
                if cx >= self.cols {
                    self.flush_line(line_start, cy, line_len, align, fg, bg);
                    cy += 1;
                    line_start = x;
                    line_len = 0;
                    cx = x;
                    if cy >= self.rows {
                        return cy;
                    }
                }
                continue;
            }

            // Non-space char: if the line is full, wrap first.
            if cx >= self.cols {
                self.flush_line(line_start, cy, line_len, align, fg, bg);
                cy += 1;
                line_start = x;
                line_len = 0;
                cx = x;
                if cy >= self.rows {
                    return cy;
                }
            }
            self.set(cx, cy, Cell { ch: b, fg, bg, dirty: true });
            cx += 1;
            line_len += 1;
        }

        // flush the final line
        self.flush_line(line_start, cy, line_len, align, fg, bg);
        cy + 1
    }

    /// Apply alignment to the last-written line by shifting its content within
    /// [`line_start` .. `line_start + line_len`].
    fn flush_line(&mut self, line_start: usize, y: usize, line_len: usize, align: Align, fg: Color, bg: Color) {
        if y >= self.rows || line_len == 0 {
            return;
        }
        if align == Align::Left {
            return;
        }
        let region_end = line_start + line_len;
        let region_end = region_end.min(self.cols);
        let shift = match align {
            Align::Center => (line_len / 2).min(line_start),
            Align::Right => line_len.saturating_sub(1).min(line_start),
            _ => 0,
        };
        if shift == 0 {
            return;
        }
        let dst = line_start - shift;
        if dst >= self.cols {
            return;
        }
        // Copy the line content left by `shift` cells.
        let mut i = 0;
        while i < line_len && line_start + i < region_end && dst + i < self.cols {
            if let Some(c) = self.get(line_start + i, y) {
                self.set(dst + i, y, c);
            }
            i += 1;
        }
        // Fill the vacated right region with background spaces.
        while dst + i < region_end && dst + i < self.cols {
            self.set(dst + i, y, Cell { ch: b' ', fg, bg, dirty: true });
            i += 1;
        }
    }

    /// Write a centered string on a given row across the full width.
    pub fn write_centered(&mut self, y: usize, s: &str, fg: Color, bg: Color) {
        let len = s.len();
        let x = if len >= self.cols { 0 } else { (self.cols - len) / 2 };
        self.write(x, y, s, fg, bg, Align::Left);
    }

    /// Write a right-aligned string ending at column `right`.
    pub fn write_right(&mut self, y: usize, right: usize, s: &str, fg: Color, bg: Color) {
        let len = s.len();
        let x = right.saturating_sub(len);
        self.write(x, y, s, fg, bg, Align::Left);
    }
}

/// The cell size in physical pixels (exposed for the renderer).
pub const CELL_SIZE: (usize, usize) = (CELL_W, CELL_H);
