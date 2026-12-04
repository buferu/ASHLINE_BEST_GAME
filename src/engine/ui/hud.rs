//! HUD — heads-up display: vitals bars, coordinates, and a hint bar.
//!
//! Vitals are drawn as themed bars with a label and a numerical value. The
//! HUD is drawn over the world render into the same framebuffer. We use the
//! [`TextBuffer`] for text layout and the [`Rasterizer`] to paint cells.

use crate::engine::game::survival::Survival;
use crate::engine::render::ascii::Rasterizer;
use crate::engine::render::palette::{Color, Theme};
use crate::engine::render::text::{Align, Cell, TextBuffer};
use crate::engine::render::Framebuffer;

/// The HUD overlay. Owns a [`TextBuffer`] for its text and draws vitals bars.
pub struct Hud {
    text: TextBuffer,
    pub theme: Theme,
    pub time_of_day: f32,
}

impl Hud {
    pub fn new(theme: Theme, grid_w: usize, grid_h: usize) -> Self {
        Hud {
            text: TextBuffer::new(grid_w, grid_h),
            theme,
            time_of_day: 0.0,
        }
    }

    pub fn resize(&mut self, grid_w: usize, grid_h: usize) {
        self.text = TextBuffer::new(grid_w, grid_h);
    }

    pub fn grid_w(&self) -> usize {
        self.text.cols()
    }

    pub fn grid_h(&self) -> usize {
        self.text.rows()
    }

    /// Render the HUD into the framebuffer. `raster` paints the laid-out
    /// cells; we redraw the full overlay each frame (HUD is small).
    pub fn render(
        &mut self,
        fb: &mut Framebuffer,
        raster: &mut Rasterizer<'_>,
        survival: &Survival,
        player_x: i32,
        player_y: i32,
        hint: &str,
        radio_display: &str,
    ) {
        // Clear the overlay buffer to the panel background.
        self.text.clear(Cell::empty(self.theme.panel));

        // Vitals bars (top-left block).
        let x = 1usize;
        let mut y = 1usize;
        self.draw_bar(fb, raster, x, y, "WARMTH", survival.warmth.value, self.theme.accent);
        y += 3;
        self.draw_bar(fb, raster, x, y, "STAMINA", survival.stamina.value, self.theme.terrain_low);
        y += 3;
        self.draw_bar(fb, raster, x, y, "PROVISIONS", survival.provisions.value, self.theme.water.lighten(0.3));
        y += 3;
        self.draw_bar(fb, raster, x, y, "BATTERY", survival.battery.value, self.theme.terrain_high);
        y += 3;
        self.draw_bar(fb, raster, x, y, "HEALTH", survival.health.value, self.theme.danger);

        // Coordinates (top-right).
        let cw = self.text.cols();
        let coord_str = format_coords(player_x, player_y);
        self.text.write(cw.saturating_sub(coord_str.len()), 1, &coord_str, self.theme.foreground, self.theme.panel, Align::Left);
        // Time of day.
        let (phase, _) = time_phase(self.time_of_day);
        let time_str = format!("T={:.1} ({})", self.time_of_day, phase);
        self.text.write(cw.saturating_sub(time_str.len()), 2, &time_str, self.theme.foreground_dim, self.theme.panel, Align::Left);
        // Weather / biome hint.
        if survival.in_danger() {
            self.text.write(cw.saturating_sub(9), 3, "! DANGER", self.theme.danger, self.theme.panel, Align::Left);
        }
        if survival.threat_active {
            self.text.write(cw.saturating_sub(10), 4, "!! THREAT", self.theme.danger, self.theme.panel, Align::Left);
        }

        // Radio display (below threat, above hint bar).
        if !radio_display.is_empty() {
            self.text.write(1, self.text.rows().saturating_sub(3), radio_display, self.theme.accent, self.theme.panel, Align::Left);
        }

        // Hint bar (bottom).
        let hint_y = self.text.rows().saturating_sub(2);
        self.text.write(1, hint_y, hint, self.theme.foreground_dim, self.theme.panel, Align::Left);

        // Blit the laid-out cells into the framebuffer.
        self.blit(fb, raster);
    }

    /// Draw a single labeled bar directly into the framebuffer.
    fn draw_bar(&self, fb: &mut Framebuffer, raster: &mut Rasterizer<'_>, x: usize, y: usize, label: &str, value: i32, color: Color) {
        // Label above the bar.
        raster.draw_str(fb, x as i32, y as i32, label, self.theme.foreground);
        let bar_x = x as i32;
        let bar_y = (y + 1) as i32;
        let bar_w = 18i32;
        for i in 0..bar_w {
            raster.fill_cell(fb, bar_x + i, bar_y, self.theme.panel);
        }
        // Bar fill.
        let filled = ((value as f32 / 100.0) * bar_w as f32) as i32;
        let fill_color = if value < 20 {
            self.theme.danger
        } else if value < 50 {
            color.darken(0.3)
        } else {
            color
        };
        for i in 0..filled.max(0) {
            raster.fill_cell(fb, bar_x + i, bar_y, fill_color);
        }
        // Bar top edge.
        raster.fill_cell(fb, bar_x, bar_y, self.theme.accent);
        raster.fill_cell(fb, bar_x + bar_w - 1, bar_y, self.theme.accent);
    }

    /// Blit the laid-out text buffer cells into the framebuffer.
    fn blit(&self, fb: &mut Framebuffer, raster: &mut Rasterizer<'_>) {
        let w = self.text.cols();
        let h = self.text.rows();
        for yy in 0..h {
            for xx in 0..w {
                if let Some(cell) = self.text.get(xx, yy) {
                    if cell.ch == b' ' {
                        // Background-only cell: fill with the cell bg.
                        raster.fill_cell(fb, xx as i32, yy as i32, cell.bg);
                    } else {
                        raster.fill_cell(fb, xx as i32, yy as i32, cell.bg);
                        raster.draw_char(fb, xx as i32, yy as i32, cell.ch, cell.fg);
                    }
                }
            }
        }
    }

    pub fn set_time(&mut self, t: f32) {
        self.time_of_day = t.clamp(0.0, 24.0);
    }
}

/// Format world coordinates for the HUD.
fn format_coords(x: i32, y: i32) -> String {
    let (sx, ax) = sign(x);
    let (sy, ay) = sign(y);
    format!("{}{},{}{}", sx, ax, sy, ay)
}

fn sign(v: i32) -> (char, i32) {
    if v >= 0 {
        ('+', v)
    } else {
        ('-', -v)
    }
}

/// Split the time-of-day into a phase name and whether it's dark.
pub fn time_phase(t: f32) -> (&'static str, bool) {
    match t.floor() as i32 % 24 {
        0 | 1 | 2 | 3 | 4 => ("night", true),
        5 | 6 => ("dawn", false),
        7 | 8 | 9 | 10 | 11 => ("morning", false),
        12 | 13 | 14 => ("midday", false),
        15 | 16 | 17 => ("afternoon", false),
        18 | 19 => ("dusk", false),
        20 | 21 | 22 | 23 => ("night", true),
        _ => ("night", true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::render::ascii::Font;

    #[test]
    fn format_coords_handles_sign() {
        assert_eq!(format_coords(5, 3), "+5,+3");
        assert_eq!(format_coords(-5, -3), "-5,-3");
        assert_eq!(format_coords(0, 7), "+0,+7");
    }

    #[test]
    fn time_phases() {
        let (phase, dark) = time_phase(2.0);
        assert_eq!(phase, "night");
        assert!(dark);
        let (phase, dark) = time_phase(13.0);
        assert_eq!(phase, "midday");
        assert!(!dark);
    }

    #[test]
    fn hud_renders_without_panicking() {
        let font: &'static Font = Box::leak(Box::new(Font::generate()));
        let mut hud = Hud::new(Theme::OBSIDIAN_SLATE, 80, 50);
        let s = Survival::new();
        let mut fb = Framebuffer::new(160, 100);
        let mut raster = Rasterizer::new(font, 80, 50);
        hud.render(&mut fb, &mut raster, &s, 0, 0, "WASD to move", "");
        hud.set_time(14.0);
        assert!((hud.time_of_day - 14.0).abs() < 0.01);
    }
}
