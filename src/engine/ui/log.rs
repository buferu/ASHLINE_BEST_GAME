//! Message log — a fixed-capacity ring buffer of recent game messages.
//!
//! Messages are pushed by the game and drawn near the bottom of the screen.
//! The ring overwrites the oldest message when full; no allocation on push.

use crate::engine::render::ascii::Rasterizer;
use crate::engine::render::palette::Theme;
use crate::engine::render::text::{Align, Cell, TextBuffer};
use crate::engine::render::Framebuffer;

/// A fixed-capacity message log.
pub struct MessageLog {
    entries: Vec<String>,
    capacity: usize,
}

impl MessageLog {
    pub fn new(capacity: usize) -> Self {
        MessageLog {
            entries: Vec::with_capacity(capacity),
            capacity,
        }
    }

    /// Push a message. If full, the oldest is dropped.
    pub fn push(&mut self, msg: &str) {
        let msg = msg.to_string();
        if self.entries.len() >= self.capacity {
            self.entries.remove(0);
        }
        self.entries.push(msg);
    }

    /// The most recent message, if any.
    pub fn last(&self) -> Option<&str> {
        self.entries.last().map(|s| s.as_str())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Layout the recent messages into a [`TextBuffer`] (oldest at the top),
    /// prefilled with a panel background.
    pub fn layout(&self, text: &mut TextBuffer, theme: &Theme, max_rows: usize) {
        let bg = theme.panel;
        text.clear(Cell::empty(bg));
        let count = max_rows.min(text.rows()).min(self.entries.len());
        let start = self.entries.len().saturating_sub(count);
        let mut y = 1usize;
        for entry in &self.entries[start..] {
            let color = if y == 1 && self.entries.len() > 1 {
                theme.accent
            } else {
                theme.foreground_dim
            };
            text.write(1, y, entry, color, bg, Align::Left);
            y += 1;
        }
    }

    /// Draw the log as a bottom bar into the framebuffer.
    pub fn draw(
        &self,
        fb: &mut Framebuffer,
        raster: &mut Rasterizer<'_>,
        text: &mut TextBuffer,
        theme: &Theme,
        bottom_row: usize,
    ) {
        let max_rows = self.capacity.min(text.rows().saturating_sub(1));
        self.layout(text, theme, max_rows);
        // Blit the laid-out cells.
        let w = text.cols();
        let h = max_rows;
        let base_y = bottom_row.saturating_sub(h);
        for yy in 0..h {
            for xx in 0..w {
                if let Some(cell) = text.get(xx, yy) {
                    if cell.ch == b' ' {
                        raster.fill_cell(fb, xx as i32, (base_y + yy) as i32, cell.bg);
                    } else {
                        raster.fill_cell(fb, xx as i32, (base_y + yy) as i32, cell.bg);
                        raster.draw_char(fb, xx as i32, (base_y + yy) as i32, cell.ch, cell.fg);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_and_ring() {
        let mut log = MessageLog::new(3);
        log.push("a");
        log.push("b");
        log.push("c");
        assert_eq!(log.len(), 3);
        log.push("d");
        assert_eq!(log.len(), 3);
        assert_eq!(log.last(), Some("d"));
    }

    #[test]
    fn last_of_empty_is_none() {
        let log = MessageLog::new(5);
        assert!(log.last().is_none());
        assert!(log.is_empty());
    }

    #[test]
    fn layout_preserves_order() {
        let log = MessageLog::new(4);
        let mut log = log;
        log.push("one");
        log.push("two");
        let mut text = TextBuffer::new(40, 10);
        log.layout(&mut text, &Theme::OBSIDIAN_SLATE, 4);
        let c1 = text.get(1, 1).unwrap();
        let c2 = text.get(1, 2).unwrap();
        assert_eq!(c1.ch, b'o');
        assert_eq!(c2.ch, b't');
    }
}
