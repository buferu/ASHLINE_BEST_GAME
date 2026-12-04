//! World renderer — draws the terrain around the player to the framebuffer.
//!
//! A top-down (slightly oblique) view of the procedural world. Each visible
//! cell is rendered as a glyph chosen from the cell's surface type, with
//! micro-detail via half-block/Braille layers. The viewport is centred on the
//! player and covers a configurable radius of cells. Water, terrain, and
//! features each have a distinct glyph and color from the active theme.

use crate::engine::render::ascii::{CELL_H, CELL_W, Font, Rasterizer};
use crate::engine::render::glyph::{fill_braille, HalfBlock};
use crate::engine::render::palette::{Color, Theme};
use crate::engine::render::Framebuffer;
use crate::engine::world::chunk::{feature, surface};
use crate::engine::world::{ChunkCache, ChunkCoord, CHUNK_SIZE, SEA_LEVEL};

/// The world renderer: holds the font, rasterizer, and current theme.
pub struct WorldRenderer {
    pub font: &'static Font,
    pub raster: Rasterizer<'static>,
    pub theme: Theme,
    /// View radius in cells (the viewport shows a square of this radius
    /// centred on the player).
    pub view_radius: i32,
}

// The rasterizer borrows the font; we store the font separately and re-create
// the rasterizer per-frame from a reference. To keep it simple and allocation-
// free in the loop, we hold both and rebuild the rasterizer on resize.
impl WorldRenderer {
    pub fn new(theme: Theme, view_radius: i32) -> Self {
        let font = Font::generate();
        // Leak the font to give the rasterizer a 'static lifetime; the font is
        // generated once at startup and lives for the whole process. This is
        // intentional: one font for the process, no per-frame allocation.
        let font: &'static Font = Box::leak(Box::new(font));
        let raster = Rasterizer::new(font, 80, 50);
        WorldRenderer { font, raster, theme, view_radius }
    }

    /// Render the world centred on `player_cell` into `fb`. If `entities` is
    /// provided, they are drawn on top of the terrain.
    pub fn render(&mut self, fb: &mut Framebuffer, cache: &mut ChunkCache, player_cell: (i32, i32)) {
        fb.clear(self.theme.background.to_rgba32());

        let (px, py) = player_cell;
        let half = self.view_radius;

        // Iterate over the visible cell range.
        let mut dy = -half;
        while dy <= half {
            let mut dx = -half;
            while dx <= half {
                let wx = px + dx;
                let wy = py + dy;
                self.render_cell(fb, cache, wx, wy, px + half, py + half);
                dx += 1;
            }
            dy += 1;
        }
    }

    /// Draw entities on top of the world. `entities` are sorted so static
    /// objects draw first, then mobile entities. Each entity is rendered as a
    /// single glyph at its cell position.
    pub fn render_entities(&mut self, fb: &mut Framebuffer, entities: &[crate::engine::game::Entity], player_cell: (i32, i32)) {
        let (px, py) = player_cell;
        let half = self.view_radius;

        for e in entities {
            // Only draw entities within the viewport.
            let dx = e.x - px;
            let dy = e.y - py;
            if dx < -half || dy < -half || dx > half || dy > half {
                continue;
            }
            let screen_x = px + half + dx;
            let screen_y = py + half + dy;
            if screen_x < 0 || screen_y < 0
                || (screen_x as usize) >= self.raster.grid_w
                || (screen_y as usize) >= self.raster.grid_h
            {
                continue;
            }
            self.draw_entity(fb, e, screen_x, screen_y);
        }
    }

    /// Render a single entity glyph.
    fn draw_entity(&self, fb: &mut Framebuffer, e: &crate::engine::game::Entity, screen_x: i32, screen_y: i32) {
        use crate::engine::game::EntityKind;
        let (glyph, color) = match e.kind {
            EntityKind::Wolf => (b'w', self.theme.danger.lighten(0.2)),
            EntityKind::Bear => (b'B', self.theme.danger),
            EntityKind::Deer => (b'd', self.theme.terrain_low.lighten(0.4)),
            EntityKind::Bird => (b'v', self.theme.foreground_dim),
            EntityKind::Drifter => (b'o', self.theme.accent),
            EntityKind::Guard => (b'g', self.theme.danger.darken(0.3)),
            EntityKind::Cartographer => (b'C', self.theme.accent),
            EntityKind::Trader => (b't', self.theme.accent.lighten(0.3)),
            EntityKind::Campfire => (b'^', self.theme.warning),
            EntityKind::Salvage => (b'$', self.theme.accent),
        };
        // Alert entities glow brighter (drawn as upper-case / highlighted).
        let glyph = if e.alert && !e.kind.is_static() {
            match glyph {
                b'w' => b'W',
                b'B' => b'B',
                b'd' => b'D',
                b'v' => b'V',
                b'o' => b'O',
                b'g' => b'G',
                _ => glyph,
            }
        } else {
            glyph
        };
        self.raster.fill_cell(fb, screen_x, screen_y, self.theme.panel);
        self.raster.draw_char(fb, screen_x, screen_y, glyph, color);
    }

    /// Render one world cell to the logical grid position (screen_x, screen_y).
    fn render_cell(&mut self, fb: &mut Framebuffer, cache: &mut ChunkCache, wx: i32, wy: i32, screen_x: i32, screen_y: i32) {
        // Get the chunk containing this cell.
        let coord = ChunkCoord::from_cell(wx, wy);
        let chunk = match cache.get_or_generate(coord) {
            Some(c) => c,
            None => return,
        };
        let lx = (wx - coord.x * CHUNK_SIZE as i32) as u32;
        let ly = (wy - coord.y * CHUNK_SIZE as i32) as u32;
        if lx >= CHUNK_SIZE || ly >= CHUNK_SIZE {
            return;
        }
        let idx = crate::engine::world::chunk::Chunk::idx(lx, ly);

        let height = chunk.height[idx];
        let surf = chunk.surface[idx];
        let detail = chunk.detail[idx];
        let feat = chunk.feature[idx];

        // Background cell color from surface type.
        let bg = self.surface_color(surf, height);
        self.raster.fill_cell(fb, screen_x, screen_y, bg);

        // Surface glyph.
        let glyph = self.surface_glyph(surf, height, feat);
        if glyph != b' ' {
            self.raster.draw_char(fb, screen_x, screen_y, glyph, self.surface_fg(surf, height));
        }

        // Micro-detail: half-block for water ripples / wind on some cells.
        if surf == surface::WATER {
            // Animate water with a ripple based on detail + position.
            let ripple = (detail as i32 + wx + wy) % 4;
            let block = match ripple {
                0 => HalfBlock::Upper,
                1 => HalfBlock::Lower,
                2 => HalfBlock::Full,
                _ => HalfBlock::Lower,
            };
            HalfBlock::fill(fb, screen_x, screen_y, block, self.theme.water.lighten(0.2), bg);
        } else if detail > 180 {
            // Fine texture detail via Braille on dense cells.
            let mask = ((detail >> 3) & 0xFF) as u8;
            if mask != 0 {
                fill_braille(fb, screen_x, screen_y, mask, self.surface_fg(surf, height).darken(0.7), bg);
            }
        }

        // Feature glyph (drawn on top).
        let fg = self.feature_glyph(feat);
        if fg != b' ' {
            self.raster.draw_char(fb, screen_x, screen_y, fg, self.theme.accent);
        }
    }

    fn surface_color(&self, surf: u8, height: i16) -> Color {
        match surf {
            surface::WATER => {
                // Deeper water is darker.
                let depth = ((SEA_LEVEL - height) as u32).min(40) as f32;
                self.theme.water.darken(0.1 + depth * 0.01)
            }
            surface::ROCK => self.theme.terrain_high.darken(0.6 - (height.min(100) as f32 * 0.003)),
            surface::GRASS => self.theme.terrain_low,
            surface::SAND => self.theme.accent.darken(0.5),
            surface::SNOW => self.theme.terrain_high,
            surface::RUBBLE => self.theme.terrain_high.darken(0.4),
            surface::MUD => self.theme.terrain_low.darken(0.6),
            surface::TREE => self.theme.terrain_low.darken(0.7),
            surface::ROAD => self.theme.panel,
            _ => self.theme.terrain_low,
        }
    }

    fn surface_fg(&self, surf: u8, _height: i16) -> Color {
        match surf {
            surface::WATER => self.theme.water.lighten(0.3),
            surface::ROCK => self.theme.terrain_high,
            surface::GRASS => self.theme.terrain_low.lighten(0.3),
            surface::SAND => self.theme.accent,
            surface::SNOW => self.theme.terrain_high.lighten(0.2),
            surface::RUBBLE => self.theme.terrain_high.darken(0.2),
            surface::MUD => self.theme.terrain_low.lighten(0.2),
            _ => self.theme.foreground_dim,
        }
    }

    fn surface_glyph(&self, surf: u8, height: i16, feat: u8) -> u8 {
        // If a feature is present, its glyph overrides the surface glyph.
        if feat != feature::NONE {
            return self.feature_glyph(feat);
        }
        match surf {
            surface::WATER => {
                // Water: animate between ~ and ~ variants by height parity.
                if height % 2 == 0 { b'~' } else { b'~' }
            }
            surface::ROCK => b'#',
            surface::GRASS => b'.',
            surface::SAND => b',',
            surface::SNOW => b'*',
            surface::RUBBLE => b'+',
            surface::MUD => b'=',
            surface::TREE => b'T',
            surface::ROAD => b'-',
            _ => b'.',
        }
    }

    fn feature_glyph(&self, feat: u8) -> u8 {
        match feat {
            feature::ORE => b'%',
            feature::SALVAGE => b'o',
            feature::CAMPFIRE => b'^',
            feature::WRECKAGE => b'#',
            feature::WATER_SOURCE => b'~',
            feature::FORAGE => b'*',
            feature::TOWER => b'@',
            feature::RAIL => b'=',
            feature::MOORING => b'+',
            _ => b' ',
        }
    }

    /// Compute the screen grid dimensions for the current framebuffer.
    pub fn fit(&mut self, fb_w: usize, fb_h: usize) {
        self.raster.fit(fb_w, fb_h);
    }
}

/// The cell size is re-exported for the renderer's viewport math.
pub const CELL: (usize, usize) = (CELL_W, CELL_H);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_constructs() {
        let r = WorldRenderer::new(Theme::OBSIDIAN_SLATE, 10);
        assert_eq!(r.view_radius, 10);
    }

    #[test]
    fn surface_glyph_mapping() {
        let r = WorldRenderer::new(Theme::OBSIDIAN_SLATE, 10);
        assert_eq!(r.surface_glyph(surface::WATER, 50, feature::NONE), b'~');
        assert_eq!(r.surface_glyph(surface::ROCK, 60, feature::NONE), b'#');
        assert_eq!(r.surface_glyph(surface::GRASS, 50, feature::NONE), b'.');
    }

    #[test]
    fn feature_glyph_mapping() {
        let r = WorldRenderer::new(Theme::OBSIDIAN_SLATE, 10);
        assert_eq!(r.feature_glyph(feature::TOWER), b'@');
        assert_eq!(r.feature_glyph(feature::ORE), b'%');
        assert_eq!(r.feature_glyph(feature::NONE), b' ');
    }
}
