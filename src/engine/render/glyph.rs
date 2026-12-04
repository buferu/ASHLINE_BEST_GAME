//! Higher-density glyph helpers — half-blocks (2× vertical) and Braille
//! (4× area) for the fine-detail rendering layers.
//!
//! These supplement the base [`super::ascii::Font`] with combinatorial glyphs
//! so the world renderer can express fine texture (water ripples, wind, fire,
//! light falloff) without per-cell animation state.

use super::ascii::{CELL_H, CELL_W};
use super::palette::Color;

/// Half-block glyphs: each occupies the upper or lower half of a cell, or a
/// solid fill, combining two vertical "sub-rows" of ASCII detail.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HalfBlock {
    Upper,   // ▀
    Lower,   // ▄
    Full,    // █
    UpperQuarter, // ▒ (upper 3/4)
    LowerQuarter, // ░ (lower 3/4)
    Slash,   // ▓ (diagonal-ish fill)
}

impl HalfBlock {
    /// The ASCII glyph byte that renders this half-block with a foreground on
    /// a background color. We encode as the standard box-drawing-ish set.
    pub fn byte(self) -> u8 {
        match self {
            HalfBlock::Upper => 0xE2, // ▀ (multi-byte; handled by direct pixel in raster)
            HalfBlock::Lower => 0xE2,
            HalfBlock::Full => 0xE2,
            HalfBlock::UpperQuarter => 0xE2,
            HalfBlock::LowerQuarter => 0xE2,
            HalfBlock::Slash => 0xE2,
        }
    }

    /// Fill the appropriate sub-region of a cell in the framebuffer.
    pub fn fill(fb: &mut super::Framebuffer, cx: i32, cy: i32, block: HalfBlock, fg: Color, bg: Color) {
        let px = (cx as i32) * CELL_W as i32;
        let py = (cy as i32) * CELL_H as i32;
        let fg_rgba = fg.to_rgba32();
        let bg_rgba = bg.to_rgba32();
        let half = CELL_H / 2;
        for gy in 0..CELL_H {
            let is_fg = match block {
                HalfBlock::Full => true,
                HalfBlock::Upper => gy < half,
                HalfBlock::Lower => gy >= half,
                HalfBlock::UpperQuarter => gy < CELL_H - 2,
                HalfBlock::LowerQuarter => gy >= 2,
                HalfBlock::Slash => (gy as i32 + (gy as i32 % 3)) < (half * 2) as i32,
            };
            let rgba = if is_fg { fg_rgba } else { bg_rgba };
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

/// Braille unicode base (U+2800). The 8 dots map to bit positions:
/// 1 4
/// 2 5
/// 3 6
/// 7 8
/// Bit 0 = dot1, bit1 = dot2, bit2 = dot3, bit3 = dot4, bit4 = dot5,
/// bit5 = dot6, bit6 = dot7, bit7 = dot8.
pub const BRAILLE_BASE: u32 = 0x2800;

/// Build a Braille codepoint from an 8-bit dot mask.
pub fn braille(dot_mask: u8) -> u32 {
    BRAILLE_BASE | (dot_mask as u32)
}

/// The dot positions (in cell-relative pixels) for each Braille bit.
/// Braille cells are conventionally 2 wide × 4 tall sub-cells.
pub const BRAILLE_DOT_POS: [(usize, usize); 8] = [
    (0, 0), // 1
    (0, 1), // 2
    (0, 2), // 3
    (1, 0), // 4
    (1, 1), // 5
    (1, 2), // 6
    (0, 3), // 7
    (1, 3), // 8
];

/// Fill a Braille sub-cell region of a cell. `sub_w`×`sub_h` is the Braille
/// cell grid (2×4). Each dot fills a quadrant of the cell.
pub fn fill_braille(
    fb: &mut super::Framebuffer,
    cx: i32,
    cy: i32,
    dot_mask: u8,
    fg: Color,
    bg: Color,
) {
    let px = (cx as i32) * CELL_W as i32;
    let py = (cy as i32) * CELL_H as i32;
    let fg_rgba = fg.to_rgba32();
    let bg_rgba = bg.to_rgba32();
    let sub_w = 2;
    let sub_h = 4;
    let sw = CELL_W / sub_w;
    let sh = CELL_H / sub_h;
    for gy in 0..CELL_H {
        for gx in 0..CELL_W {
            let sx = gx / sw;
            let sy = gy / sh;
            // map (sx, sy) to a Braille dot index
            let idx = match (sx, sy) {
                (0, 0) => 0,
                (0, 1) => 1,
                (0, 2) => 2,
                (1, 0) => 3,
                (1, 1) => 4,
                (1, 2) => 5,
                (0, 3) => 6,
                (1, 3) => 7,
                _ => 0,
            };
            let is_fg = (dot_mask >> idx) & 1 == 1;
            let rgba = if is_fg { fg_rgba } else { bg_rgba };
            let x = px + gx as i32;
            let y = py + gy as i32;
            if x >= 0 && y >= 0 && (x as usize) < fb.width() && (y as usize) < fb.height() {
                fb.set_pixel(x as usize, y as usize, rgba);
            }
        }
    }
}
