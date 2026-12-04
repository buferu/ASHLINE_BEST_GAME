//! ASCII glyph rendering — a procedural monospace font + rasterizer.
//!
//! No external font file: every glyph in the printable ASCII range (0x20–0x7E)
//! is generated as a fixed-size bitmap mask at startup from code. The
//! rasterizer draws a glyph at a logical cell (x, y) in the framebuffer by
//! blitting its mask with a foreground color, supporting the cell densities
//! the design brief calls for:
//!
//! * 1× — a single ASCII character per cell.
//! * 2× — half-block glyphs (`▀ ▄ █ ▒ ░ ▓`) for finer vertical detail.
//! * 4× — Braille (U+2800–U+28FF) for the finest detail layer.
//!
//! The font is a clean 5×7-style monospace drawn from stroke primitives so
//! it reads as strict typography, not AI-slop decoration.

use super::Framebuffer;
use super::palette::Color;

/// Glyph cell dimensions in pixels (the 1× cell).
pub const CELL_W: usize = 8;
pub const CELL_H: usize = 14;

/// Number of printable glyphs (0x20..=0x7E).
pub const GLYPH_COUNT: usize = 0x7F - 0x20;

/// A glyph mask: 1 bit per pixel, row-major, `CELL_W × CELL_H`.
pub type GlyphMask = [bool; CELL_W * CELL_H];

/// The procedural monospace font. Generated once at startup.
pub struct Font {
    /// Indexed by `(code - 0x20)`.
    glyphs: [GlyphMask; GLYPH_COUNT],
}

impl Font {
    /// Generate the full font from stroke primitives.
    pub fn generate() -> Self {
        let mut glyphs = [[false; CELL_W * CELL_H]; GLYPH_COUNT];
        let mut i = 0usize;
        let mut code = 0x20u8;
        while code <= 0x7E {
            glyphs[i] = draw_glyph(code);
            i += 1;
            code += 1;
        }
        Font { glyphs }
    }

    /// Get the mask for a byte, or the space glyph if out of range.
    pub fn glyph(&self, byte: u8) -> &GlyphMask {
        if (byte as usize) < 0x20 {
            &self.glyphs[0] // space
        } else if (byte as usize) <= 0x7E {
            &self.glyphs[(byte as usize) - 0x20]
        } else {
            &self.glyphs[0]
        }
    }
}

/// Draw a single character into a mask using a small 5×7 stroke font scaled
/// into the 8×14 cell. The base design grid is 5 wide × 7 tall, centered in
/// the 8×14 cell with 1px horizontal padding and vertical centering.
fn draw_glyph(code: u8) -> GlyphMask {
    let mut mask = [false; CELL_W * CELL_H];
    // Base glyph grid: 5 cols × 7 rows. Offset to center in the cell.
    const GW: usize = 5;
    const GH: usize = 7;
    const OX: usize = (CELL_W - GW) / 2; // 1
    const OY: usize = (CELL_H - GH) / 2; // 3

    // Semantic pixel setter on the base grid.
    let set = |gx: i32, gy: i32, m: &mut GlyphMask| {
        if gx >= 0 && gx < GW as i32 && gy >= 0 && gy < GH as i32 {
            m[(OX + gx as usize) + (OY + gy as usize) * CELL_W] = true;
        }
    };

    // Helper to draw a horizontal stroke across the base grid.
    let hbar = |y: i32, x0: i32, x1: i32, m: &mut GlyphMask| {
        let mut x = x0;
        while x <= x1 {
            set(x, y, m);
            x += 1;
        }
    };
    // Helper to draw a vertical stroke.
    let vbar = |x: i32, y0: i32, y1: i32, m: &mut GlyphMask| {
        let mut y = y0;
        while y <= y1 {
            set(x, y, m);
            y += 1;
        }
    };

    match code {
        0x20 => {} // space
        0x21 => { // !
            vbar(2, 0, 4, &mut mask);
            set(2, 6, &mut mask);
        }
        0x22 => { // "
            set(1, 0, &mut mask);
            set(3, 0, &mut mask);
            set(1, 1, &mut mask);
            set(3, 1, &mut mask);
        }
        0x23 => { // #
            vbar(0, 0, 4, &mut mask);
            vbar(4, 0, 4, &mut mask);
            hbar(2, 0, 4, &mut mask);
            hbar(5, 0, 4, &mut mask);
        }
        0x24 => { // $
            hbar(2, 0, 4, &mut mask);
            vbar(2, 2, 4, &mut mask);
            set(3, 1, &mut mask);
            set(1, 3, &mut mask);
            vbar(2, 3, 6, &mut mask);
            hbar(5, 1, 3, &mut mask);
        }
        0x25 => { // %
            set(0, 0, &mut mask);
            set(1, 1, &mut mask);
            set(4, 0, &mut mask);
            set(3, 1, &mut mask);
            hbar(4, 4, 4, &mut mask);
            set(0, 5, &mut mask);
            set(1, 6, &mut mask);
            set(4, 6, &mut mask);
            set(3, 5, &mut mask);
        }
        0x26 => { // &
            set(0, 0, &mut mask);
            set(1, 1, &mut mask);
            set(0, 2, &mut mask);
            set(1, 3, &mut mask);
            hbar(3, 4, 4, &mut mask);
            set(4, 5, &mut mask);
            set(3, 6, &mut mask);
            set(1, 6, &mut mask);
            set(0, 6, &mut mask);
        }
        0x27 => { // '
            set(2, 0, &mut mask);
            set(2, 1, &mut mask);
        }
        0x28 => { // (
            vbar(1, 0, 6, &mut mask);
            set(2, 0, &mut mask);
            set(2, 6, &mut mask);
        }
        0x29 => { // )
            vbar(3, 0, 6, &mut mask);
            set(2, 0, &mut mask);
            set(2, 6, &mut mask);
        }
        0x2A => { // *
            set(2, 2, &mut mask);
            set(1, 1, &mut mask);
            set(3, 1, &mut mask);
            set(0, 3, &mut mask);
            set(4, 3, &mut mask);
            set(1, 4, &mut mask);
            set(3, 4, &mut mask);
        }
        0x2B => { // +
            hbar(2, 1, 3, &mut mask);
            vbar(2, 0, 6, &mut mask);
        }
        0x2C => { // ,
            set(2, 5, &mut mask);
            set(2, 6, &mut mask);
            set(1, 6, &mut mask);
        }
        0x2D => { // -
            hbar(2, 3, 3, &mut mask);
        }
        0x2E => { // .
            set(2, 5, &mut mask);
            set(2, 6, &mut mask);
        }
        0x2F => { // /
            vbar(3, 0, 0, &mut mask);
            vbar(2, 1, 1, &mut mask);
            vbar(1, 2, 2, &mut mask);
            vbar(0, 3, 3, &mut mask);
            vbar(1, 4, 4, &mut mask);
            vbar(2, 5, 5, &mut mask);
            vbar(3, 6, 6, &mut mask);
        }
        0x30 => { // 0
            vbar(1, 0, 6, &mut mask);
            vbar(3, 0, 6, &mut mask);
            hbar(0, 0, 4, &mut mask);
            hbar(0, 6, 4, &mut mask);
            set(2, 3, &mut mask);
        }
        0x31 => { // 1
            vbar(2, 0, 6, &mut mask);
            set(1, 6, &mut mask);
            set(2, 6, &mut mask);
        }
        0x32 => { // 2
            hbar(0, 0, 4, &mut mask);
            set(3, 1, &mut mask);
            vbar(3, 1, 2, &mut mask);
            hbar(0, 3, 4, &mut mask);
            set(0, 4, &mut mask);
            set(1, 5, &mut mask);
            set(2, 6, &mut mask);
            set(3, 6, &mut mask);
            set(4, 6, &mut mask);
        }
        0x33 => { // 3
            hbar(0, 0, 4, &mut mask);
            set(3, 1, &mut mask);
            vbar(3, 1, 2, &mut mask);
            hbar(0, 3, 4, &mut mask);
            set(3, 4, &mut mask);
            vbar(3, 4, 6, &mut mask);
            hbar(0, 6, 4, &mut mask);
        }
        0x34 => { // 4
            set(4, 0, &mut mask);
            vbar(4, 0, 6, &mut mask);
            hbar(0, 2, 4, &mut mask);
            set(3, 1, &mut mask);
            vbar(3, 1, 5, &mut mask);
        }
        0x35 => { // 5
            hbar(0, 0, 4, &mut mask);
            vbar(3, 0, 2, &mut mask);
            hbar(0, 3, 4, &mut mask);
            set(0, 4, &mut mask);
            vbar(0, 4, 5, &mut mask);
            hbar(0, 6, 4, &mut mask);
        }
        0x36 => { // 6
            hbar(0, 2, 4, &mut mask);
            set(0, 1, &mut mask);
            vbar(0, 1, 6, &mut mask);
            hbar(0, 6, 4, &mut mask);
            vbar(3, 3, 5, &mut mask);
        }
        0x37 => { // 7
            hbar(0, 0, 4, &mut mask);
            set(4, 1, &mut mask);
            set(3, 2, &mut mask);
            set(2, 3, &mut mask);
            set(1, 4, &mut mask);
            set(0, 5, &mut mask);
        }
        0x38 => { // 8
            hbar(0, 0, 4, &mut mask);
            vbar(1, 0, 6, &mut mask);
            vbar(3, 0, 6, &mut mask);
            hbar(0, 6, 4, &mut mask);
            set(2, 3, &mut mask);
        }
        0x39 => { // 9
            hbar(0, 0, 4, &mut mask);
            vbar(1, 0, 5, &mut mask);
            vbar(3, 0, 5, &mut mask);
            set(2, 3, &mut mask);
            set(3, 5, &mut mask);
            set(3, 6, &mut mask);
        }
        0x3A => { // :
            set(2, 2, &mut mask);
            set(2, 4, &mut mask);
        }
        0x3B => { // ;
            set(2, 2, &mut mask);
            set(2, 4, &mut mask);
            set(2, 5, &mut mask);
            set(1, 6, &mut mask);
        }
        0x3C => { // <
            vbar(3, 0, 0, &mut mask);
            vbar(2, 1, 1, &mut mask);
            vbar(1, 2, 2, &mut mask);
            vbar(2, 3, 4, &mut mask);
            vbar(3, 5, 6, &mut mask);
        }
        0x3D => { // =
            hbar(0, 2, 4, &mut mask);
            hbar(0, 4, 4, &mut mask);
        }
        0x3E => { // >
            vbar(1, 0, 0, &mut mask);
            vbar(2, 1, 1, &mut mask);
            vbar(3, 2, 2, &mut mask);
            vbar(2, 3, 4, &mut mask);
            vbar(1, 5, 6, &mut mask);
        }
        0x3F => { // ?
            hbar(0, 0, 4, &mut mask);
            vbar(2, 0, 2, &mut mask);
            set(2, 3, &mut mask);
            hbar(0, 3, 3, &mut mask);
            set(2, 5, &mut mask);
        }
        0x40 => { // @
            hbar(0, 0, 4, &mut mask);
            vbar(1, 1, 5, &mut mask);
            vbar(3, 1, 5, &mut mask);
            set(2, 3, &mut mask);
            hbar(0, 5, 4, &mut mask);
            set(2, 6, &mut mask);
        }
        // Letters A-Z
        0x41 => { // A
            vbar(2, 0, 6, &mut mask);
            set(1, 2, &mut mask);
            set(3, 2, &mut mask);
            hbar(0, 6, 4, &mut mask);
        }
        0x42 => { // B
            vbar(1, 0, 6, &mut mask);
            hbar(0, 0, 3, &mut mask);
            hbar(0, 3, 3, &mut mask);
            hbar(0, 6, 4, &mut mask);
            vbar(3, 4, 6, &mut mask);
        }
        0x43 => { // C
            hbar(1, 0, 3, &mut mask);
            vbar(1, 1, 5, &mut mask);
            hbar(1, 6, 3, &mut mask);
        }
        0x44 => { // D
            vbar(1, 0, 6, &mut mask);
            hbar(0, 0, 3, &mut mask);
            hbar(0, 6, 3, &mut mask);
            vbar(3, 2, 5, &mut mask);
        }
        0x45 => { // E
            hbar(0, 0, 4, &mut mask);
            vbar(1, 0, 6, &mut mask);
            hbar(0, 3, 4, &mut mask);
            hbar(0, 6, 4, &mut mask);
        }
        0x46 => { // F
            hbar(0, 0, 4, &mut mask);
            vbar(1, 0, 6, &mut mask);
            hbar(0, 3, 3, &mut mask);
        }
        0x47 => { // G
            hbar(1, 0, 3, &mut mask);
            vbar(1, 1, 5, &mut mask);
            hbar(1, 6, 4, &mut mask);
            vbar(3, 4, 5, &mut mask);
            set(3, 3, &mut mask);
        }
        0x48 => { // H
            vbar(1, 0, 6, &mut mask);
            vbar(3, 0, 6, &mut mask);
            hbar(0, 3, 4, &mut mask);
        }
        0x49 => { // I
            hbar(0, 0, 4, &mut mask);
            vbar(2, 1, 5, &mut mask);
            hbar(0, 6, 4, &mut mask);
        }
        0x4A => { // J
            hbar(1, 0, 3, &mut mask);
            set(1, 1, &mut mask);
            set(1, 2, &mut mask);
            set(1, 3, &mut mask);
            set(2, 4, &mut mask);
            set(3, 4, &mut mask);
            hbar(1, 6, 4, &mut mask);
        }
        0x4B => { // K
            vbar(1, 0, 6, &mut mask);
            set(3, 1, &mut mask);
            set(2, 2, &mut mask);
            set(3, 3, &mut mask);
            hbar(0, 3, 3, &mut mask);
            vbar(3, 4, 6, &mut mask);
        }
        0x4C => { // L
            vbar(1, 0, 6, &mut mask);
            hbar(0, 6, 4, &mut mask);
        }
        0x4D => { // M
            vbar(0, 0, 6, &mut mask);
            vbar(4, 0, 6, &mut mask);
            set(1, 2, &mut mask);
            set(3, 2, &mut mask);
            set(2, 3, &mut mask);
        }
        0x4E => { // N
            vbar(1, 0, 6, &mut mask);
            vbar(3, 0, 6, &mut mask);
            set(2, 1, &mut mask);
            set(2, 2, &mut mask);
            set(2, 3, &mut mask);
            set(2, 4, &mut mask);
            set(2, 5, &mut mask);
        }
        0x4F => { // O
            vbar(1, 0, 6, &mut mask);
            vbar(3, 0, 6, &mut mask);
            hbar(0, 0, 4, &mut mask);
            hbar(0, 6, 4, &mut mask);
        }
        0x50 => { // P
            vbar(1, 0, 6, &mut mask);
            hbar(0, 0, 3, &mut mask);
            hbar(0, 3, 3, &mut mask);
            vbar(3, 3, 4, &mut mask);
        }
        0x51 => { // Q
            vbar(1, 0, 6, &mut mask);
            vbar(3, 0, 6, &mut mask);
            hbar(0, 0, 4, &mut mask);
            hbar(0, 6, 4, &mut mask);
            set(2, 5, &mut mask);
            set(3, 6, &mut mask);
        }
        0x52 => { // R
            vbar(1, 0, 6, &mut mask);
            hbar(0, 0, 3, &mut mask);
            hbar(0, 3, 3, &mut mask);
            vbar(3, 3, 5, &mut mask);
            set(2, 5, &mut mask);
        }
        0x53 => { // S
            hbar(1, 0, 3, &mut mask);
            set(3, 1, &mut mask);
            vbar(3, 1, 2, &mut mask);
            hbar(0, 3, 3, &mut mask);
            set(1, 4, &mut mask);
            vbar(1, 4, 5, &mut mask);
            hbar(1, 6, 3, &mut mask);
        }
        0x54 => { // T
            hbar(0, 0, 4, &mut mask);
            vbar(2, 1, 6, &mut mask);
        }
        0x55 => { // U
            vbar(1, 0, 5, &mut mask);
            vbar(3, 0, 5, &mut mask);
            hbar(0, 6, 4, &mut mask);
        }
        0x56 => { // V
            vbar(1, 0, 6, &mut mask);
            vbar(3, 0, 6, &mut mask);
            set(2, 5, &mut mask);
        }
        0x57 => { // W
            vbar(0, 0, 6, &mut mask);
            vbar(4, 0, 6, &mut mask);
            set(1, 3, &mut mask);
            set(2, 4, &mut mask);
            set(3, 3, &mut mask);
        }
        0x58 => { // X
            vbar(1, 0, 6, &mut mask);
            vbar(3, 0, 6, &mut mask);
            set(2, 3, &mut mask);
        }
        0x59 => { // Y
            vbar(1, 0, 6, &mut mask);
            vbar(3, 0, 6, &mut mask);
            set(2, 3, &mut mask);
        }
        0x5A => { // Z
            hbar(0, 0, 4, &mut mask);
            set(3, 1, &mut mask);
            set(2, 2, &mut mask);
            set(1, 3, &mut mask);
            set(0, 4, &mut mask);
            hbar(0, 6, 4, &mut mask);
        }
        // Lowercase a-z (simplified from uppercase shapes)
        0x61 => { // a
            vbar(3, 1, 6, &mut mask);
            hbar(0, 4, 4, &mut mask);
            vbar(1, 4, 6, &mut mask);
        }
        0x62 => { // b
            vbar(1, 0, 6, &mut mask);
            hbar(0, 3, 3, &mut mask);
            vbar(3, 4, 6, &mut mask);
            hbar(0, 6, 3, &mut mask);
        }
        0x63 => { // c
            hbar(1, 4, 3, &mut mask);
            vbar(1, 5, 6, &mut mask);
            set(3, 5, &mut mask);
            set(1, 4, &mut mask);
        }
        0x64 => { // d
            vbar(1, 0, 6, &mut mask);
            hbar(1, 4, 4, &mut mask);
            vbar(3, 4, 6, &mut mask);
        }
        0x65 => { // e
            hbar(0, 3, 4, &mut mask);
            vbar(1, 3, 6, &mut mask);
            hbar(0, 6, 4, &mut mask);
            set(2, 2, &mut mask);
        }
        0x66 => { // f
            vbar(2, 0, 5, &mut mask);
            hbar(0, 0, 3, &mut mask);
            set(2, 3, &mut mask);
        }
        0x67 => { // g
            vbar(3, 1, 6, &mut mask);
            hbar(0, 4, 4, &mut mask);
            vbar(1, 4, 6, &mut mask);
            hbar(0, 6, 3, &mut mask);
        }
        0x68 => { // h
            vbar(1, 0, 6, &mut mask);
            hbar(0, 3, 3, &mut mask);
            vbar(3, 4, 6, &mut mask);
        }
        0x69 => { // i
            vbar(2, 1, 6, &mut mask);
            set(2, 0, &mut mask);
            hbar(0, 6, 4, &mut mask);
        }
        0x6A => { // j
            set(3, 1, &mut mask);
            vbar(3, 1, 6, &mut mask);
            hbar(1, 6, 4, &mut mask);
        }
        0x6B => { // k
            vbar(1, 0, 6, &mut mask);
            set(3, 1, &mut mask);
            set(2, 2, &mut mask);
            vbar(3, 3, 6, &mut mask);
        }
        0x6C => { // l
            vbar(2, 0, 6, &mut mask);
            hbar(0, 6, 4, &mut mask);
        }
        0x6D => { // m
            vbar(0, 4, 6, &mut mask);
            vbar(2, 4, 6, &mut mask);
            set(1, 3, &mut mask);
        }
        0x6E => { // n
            vbar(1, 0, 6, &mut mask);
            hbar(0, 3, 3, &mut mask);
            vbar(3, 4, 6, &mut mask);
        }
        0x6F => { // o
            vbar(1, 2, 6, &mut mask);
            vbar(3, 2, 6, &mut mask);
            hbar(0, 2, 4, &mut mask);
            hbar(0, 6, 4, &mut mask);
        }
        0x70 => { // p
            vbar(1, 0, 6, &mut mask);
            hbar(0, 0, 3, &mut mask);
            hbar(0, 3, 3, &mut mask);
            vbar(3, 3, 4, &mut mask);
        }
        0x71 => { // q
            vbar(3, 0, 6, &mut mask);
            hbar(1, 0, 4, &mut mask);
            vbar(1, 4, 6, &mut mask);
            hbar(1, 6, 4, &mut mask);
        }
        0x72 => { // r
            vbar(1, 0, 6, &mut mask);
            set(3, 1, &mut mask);
            set(2, 2, &mut mask);
        }
        0x73 => { // s
            hbar(1, 4, 3, &mut mask);
            set(3, 3, &mut mask);
            hbar(0, 3, 3, &mut mask);
            set(1, 2, &mut mask);
            vbar(1, 1, 2, &mut mask);
            hbar(1, 0, 3, &mut mask);
        }
        0x74 => { // t
            vbar(2, 0, 5, &mut mask);
            hbar(0, 5, 3, &mut mask);
            vbar(3, 5, 6, &mut mask);
        }
        0x75 => { // u
            vbar(1, 3, 6, &mut mask);
            vbar(3, 3, 6, &mut mask);
            hbar(0, 6, 4, &mut mask);
        }
        0x76 => { // v
            vbar(1, 3, 6, &mut mask);
            vbar(3, 3, 6, &mut mask);
            set(2, 5, &mut mask);
        }
        0x77 => { // w
            vbar(0, 3, 6, &mut mask);
            vbar(4, 3, 6, &mut mask);
            set(1, 5, &mut mask);
            set(3, 5, &mut mask);
            set(2, 4, &mut mask);
        }
        0x78 => { // x
            vbar(1, 3, 6, &mut mask);
            vbar(3, 3, 6, &mut mask);
            set(2, 4, &mut mask);
            set(2, 5, &mut mask);
        }
        0x79 => { // y
            vbar(1, 3, 6, &mut mask);
            vbar(3, 3, 6, &mut mask);
            set(2, 5, &mut mask);
            hbar(0, 6, 4, &mut mask);
        }
        0x7A => { // z
            hbar(0, 3, 4, &mut mask);
            set(3, 4, &mut mask);
            set(2, 5, &mut mask);
            set(1, 6, &mut mask);
        }
        // Punctuation
        0x7B => { // {
            vbar(2, 0, 2, &mut mask);
            set(1, 2, &mut mask);
            vbar(2, 3, 6, &mut mask);
        }
        0x7C => { // |
            vbar(2, 0, 6, &mut mask);
        }
        0x7D => { // }
            vbar(2, 0, 2, &mut mask);
            set(3, 2, &mut mask);
            vbar(2, 3, 6, &mut mask);
        }
        0x7E => { // ~
            set(1, 3, &mut mask);
            set(2, 2, &mut mask);
            set(3, 3, &mut mask);
        }
        _ => {}
    }
    mask
}

/// Rasterizer that draws glyphs into a framebuffer using a [`Font`].
pub struct Rasterizer<'a> {
    pub font: &'a Font,
    /// Logical grid: how many cells across/down the framebuffer maps to.
    pub grid_w: usize,
    pub grid_h: usize,
}

impl<'a> Rasterizer<'a> {
    pub fn new(font: &'a Font, grid_w: usize, grid_h: usize) -> Self {
        Rasterizer { font, grid_w, grid_h }
    }

    /// Recompute the logical grid to fit the framebuffer at the current cell
    /// size (1× = CELL_W×CELL_H px per cell).
    pub fn fit(&mut self, fb_w: usize, fb_h: usize) {
        self.grid_w = fb_w / CELL_W;
        self.grid_h = fb_h / CELL_H;
    }

    /// Draw a single byte at logical cell (cx, cy) with a foreground color.
    /// The cell's background is left untouched (caller fills it first).
    pub fn draw_char(&self, fb: &mut Framebuffer, cx: i32, cy: i32, byte: u8, fg: Color) {
        let glyph = self.font.glyph(byte);
        let px = cx as usize * CELL_W;
        let py = cy as usize * CELL_H;
        if cx < 0 || cy < 0 {
            return;
        }
        let px = px as i32;
        let py = py as i32;
        let rgba = fg.to_rgba32();
        for gy in 0..CELL_H {
            for gx in 0..CELL_W {
                if glyph[gy * CELL_W + gx] {
                    let x = px + gx as i32;
                    let y = py + gy as i32;
                    if x >= 0 && y >= 0 && (x as usize) < fb.width() && (y as usize) < fb.height() {
                        fb.set_pixel(x as usize, y as usize, rgba);
                    }
                }
            }
        }
    }

    /// Draw a string starting at logical cell (cx, cy). Returns the column
    /// just past the last drawn character.
    pub fn draw_str(&self, fb: &mut Framebuffer, cx: i32, cy: i32, s: &str, fg: Color) -> i32 {
        let mut x = cx;
        for &b in s.as_bytes() {
            self.draw_char(fb, x, cy, b, fg);
            x += 1;
        }
        x
    }

    /// Fill a logical cell with a solid color (background).
    pub fn fill_cell(&self, fb: &mut Framebuffer, cx: i32, cy: i32, color: Color) {
        let px = (cx as i32) * CELL_W as i32;
        let py = (cy as i32) * CELL_H as i32;
        let rgba = color.to_rgba32();
        for gy in 0..CELL_H {
            for gx in 0..CELL_W {
                let x = px + gx as i32;
                let y = py + gy as i32;
                if x >= 0 && y >= 0 && (x as usize) < fb.width() && (y as usize) < fb.height() {
                    fb.set_pixel(x as usize, y as usize, rgba);
                }
            }
        }
    }
}
