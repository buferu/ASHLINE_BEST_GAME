//! Map & Cartography — the cartographer protagonist's core tool.
//!
//! A full-screen topographic map view: the explored world rendered as
//! contour-filled terrain with contour lines, plus markers for the player,
//! discovered towers, and player-placed waypoints. Fog-of-war reveals terrain
//! gradually: a cell is revealed when the player has visited it or a tower
//! relay covers it. Map tools include distance measurement, waypoint placement,
//! and expedition notes.

use crate::engine::render::ascii::Rasterizer;
use crate::engine::render::palette::{Color, Theme};
use crate::engine::render::text::{Align, TextBuffer};
use crate::engine::render::Framebuffer;
use crate::engine::world::biome::BiomeKind;
use crate::engine::world::CHUNK_SIZE;
use crate::engine::world::cache::ChunkCache;
use crate::engine::world::ChunkCoord;
use crate::engine::world::SEA_LEVEL;

/// A user-placed waypoint on the map.
#[derive(Clone, Debug)]
pub struct Waypoint {
    pub x: i32,
    pub y: i32,
    pub label: String,
}

/// An expedition note attached to the map.
#[derive(Clone, Debug)]
pub struct ExpeditionNote {
    pub x: i32,
    pub y: i32,
    pub text: String,
}

/// The cartographic map: owns the fog-of-war grid, waypoints, notes, and the
/// map rendering state.
pub struct Cartographer {
    /// Resolution of the fog grid in world cells. Each entry is a reveal
    /// counter (0 = unrevealed, higher = more recently revealed / seen).
    fog: Vec<u8>,
    /// The center world coordinate the map view is centered on.
    pub map_center_x: i32,
    pub map_center_y: i32,
    /// Map zoom: world cells per map cell (1 = full detail, higher = zoomed out).
    pub zoom: i32,
    /// Whether the map view is currently open.
    pub open: bool,
    /// Player-placed waypoints.
    pub waypoints: Vec<Waypoint>,
    /// Expedition notes.
    pub notes: Vec<ExpeditionNote>,
    /// The player's last known position (for drawing on the map).
    pub player_x: i32,
    pub player_y: i32,
    /// Whether to show contour lines.
    pub show_contours: bool,
    /// Map dimensions in grid cells (set per render).
    pub map_w: usize,
    pub map_h: usize,
    /// Coverage radius of a tower relay in world cells (for fog reveal).
    pub relay_radius: i32,
    /// Whether the map is in measurement mode.
    pub measure_mode: bool,
    /// Measurement start point (world coords) when measuring.
    pub measure_start: Option<(i32, i32)>,
}

impl Cartographer {
    pub fn new() -> Self {
        Cartographer {
            fog: Vec::new(),
            map_center_x: 0,
            map_center_y: 0,
            zoom: 4,
            open: false,
            waypoints: Vec::new(),
            notes: Vec::new(),
            player_x: 0,
            player_y: 0,
            show_contours: true,
            map_w: 80,
            map_h: 50,
            relay_radius: 80,
            measure_mode: false,
            measure_start: None,
        }
    }

    /// Initialize or resize the fog grid to cover a world region centered at
    /// `cx, cy` with the given half-extent in world cells.
    pub fn ensure_fog(&mut self, cx: i32, cy: i32, half_extent: i32) {
        let w = (half_extent * 2) as usize + 1;
        let h = (half_extent * 2) as usize + 1;
        let old_fog = self.fog.clone();
        let new_len = w * h;
        let mut fog = vec![0u8; new_len];
        // Copy old fog data if the region overlaps.
        let old_half = (self.map_w as i32 - 1) / 2;
        for gy in 0..h {
            for gx in 0..w {
                let wx = cx - half_extent + gx as i32;
                let wy = cy - half_extent + gy as i32;
                // Check if this world cell was in the old fog grid.
                if wx >= -old_half && wx <= old_half && wy >= -old_half && wy <= old_half {
                    let old_idx = ((wy + old_half) as usize) * self.map_w
                        + (wx + old_half) as usize;
                    if old_idx < old_fog.len() {
                        fog[gy * w + gx] = old_fog[old_idx];
                    }
                }
            }
        }
        self.fog = fog;
        self.map_w = w;
        self.map_h = h;
        self.map_center_x = cx;
        self.map_center_y = cy;
    }

    /// The fog index for a world coordinate (if in the grid).
    fn fog_idx(&self, wx: i32, wy: i32) -> Option<usize> {
        let ox = wx - self.map_center_x + self.map_w as i32 / 2;
        let oy = wy - self.map_center_y + self.map_h as i32 / 2;
        if ox >= 0 && oy >= 0 && (ox as usize) < self.map_w && (oy as usize) < self.map_h {
            Some(oy as usize * self.map_w + ox as usize)
        } else {
            None
        }
    }

    /// Whether a world cell has been revealed on the map.
    pub fn is_revealed(&self, wx: i32, wy: i32) -> bool {
        match self.fog_idx(wx, wy) {
            Some(i) => self.fog[i] > 0,
            None => false,
        }
    }

    /// Reveal a world cell (set its fog to the maximum reveal level).
    pub fn reveal(&mut self, wx: i32, wy: i32) {
        if let Some(i) = self.fog_idx(wx, wy) {
            self.fog[i] = 255;
        }
    }

    /// Reveal a world cell partially (lower level, for distant tower relay
    /// coverage — edges of the relay are hazy).
    pub fn reveal_partial(&mut self, wx: i32, wy: i32, level: u8) {
        if let Some(i) = self.fog_idx(wx, wy) {
            if self.fog[i] < level {
                self.fog[i] = level;
            }
        }
    }

    /// Reveal a circular region around a center (for tower relays).
    pub fn reveal_radius(&mut self, cx: i32, cy: i32, radius: i32) {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let d = (dx * dx + dy * dy) as f32;
                let r2 = (radius * radius) as f32;
                if d <= r2 {
                    // Stronger near the center, weaker at the edge.
                    let level = ((1.0 - (d / r2).sqrt()) * 255.0) as u8;
                    self.reveal_partial(cx + dx, cy + dy, level);
                }
            }
        }
    }

    /// Reveal a rectangular region (for the player's current view).
    pub fn reveal_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        for wy in y0..=y1 {
            for wx in x0..=x1 {
                self.reveal(wx, wy);
            }
        }
    }

    /// The reveal level [0, 255] for a world cell (0 = unrevealed).
    pub fn reveal_level(&self, wx: i32, wy: i32) -> u8 {
        match self.fog_idx(wx, wy) {
            Some(i) => self.fog[i],
            None => 0,
        }
    }

    /// The count of revealed world cells.
    pub fn revealed_count(&self) -> usize {
        self.fog.iter().filter(|&&v| v > 0).count()
    }

    /// The total count of tracked world cells.
    pub fn total_cells(&self) -> usize {
        self.fog.len()
    }

    /// Place a waypoint at a world coordinate.
    pub fn place_waypoint(&mut self, x: i32, y: i32, label: &str) -> bool {
        // Remove any existing waypoint at the same location.
        self.waypoints.retain(|w| w.x != x || w.y != y);
        self.waypoints.push(Waypoint {
            x,
            y,
            label: label.to_string(),
        });
        true
    }

    /// Remove the waypoint closest to a world coordinate.
    pub fn remove_nearest_waypoint(&mut self, x: i32, y: i32) -> bool {
        if let Some(idx) = self
            .waypoints
            .iter()
            .enumerate()
            .map(|(i, w)| (i, (w.x - x).abs() + (w.y - y).abs()))
            .min_by(|a, b| a.1.cmp(&b.1))
            .map(|(i, _)| i)
        {
            self.waypoints.remove(idx);
            return true;
        }
        false
    }

    /// Add an expedition note at a world coordinate.
    pub fn add_note(&mut self, x: i32, y: i32, text: &str) {
        self.notes.push(ExpeditionNote {
            x,
            y,
            text: text.to_string(),
        });
    }

    /// Begin a distance measurement from a world coordinate.
    pub fn start_measure(&mut self, x: i32, y: i32) {
        self.measure_mode = true;
        self.measure_start = Some((x, y));
    }

    /// Complete a distance measurement, returning the Manhattan distance.
    pub fn finish_measure(&mut self, x: i32, y: i32) -> i32 {
        if let Some((sx, sy)) = self.measure_start.take() {
            self.measure_mode = false;
            (sx - x).abs() + (sy - y).abs()
        } else {
            0
        }
    }

    /// The fraction of the map area that is revealed [0, 1].
    pub fn revealed_fraction(&self) -> f32 {
        if self.fog.is_empty() {
            return 0.0;
        }
        self.revealed_count() as f32 / self.fog.len() as f32
    }

    /// Render the map view into the framebuffer. `raster` paints the laid-out
    /// cells; `text` lays out the map overlay. `towers` provides discovered
    /// tower positions for markers.
    pub fn render(
        &mut self,
        fb: &mut Framebuffer,
        raster: &mut Rasterizer<'_>,
        text: &mut TextBuffer,
        theme: &Theme,
        cache: &mut ChunkCache,
        towers: &[(u8, i32, i32)],
    ) {
        // Clear the map framebuffer to a dark background.
        fb.clear(theme.panel.to_rgba32());

        let mw = self.map_w as i32;
        let mh = self.map_h as i32;
        let half_w = mw / 2;
        let half_h = mh / 2;

        // Render terrain: for each map cell, sample the world terrain and draw
        // a topographic fill. Zoom maps multiple world cells into one map cell.
        for my in 0..mh {
            for mx in 0..mw {
                let wx = self.map_center_x - half_w + mx;
                let wy = self.map_center_y - half_h + my;

                // Check fog of war first.
                if !self.is_revealed(wx, wy) {
                    // Unrevealed: draw dark fog.
                    raster.fill_cell(fb, mx, my, theme.panel.darken(0.3));
                    continue;
                }

                // Sample terrain height from the chunk cache.
                let height = self.height_at(cache, wx, wy);
                let biome = self.biome_at(cache, wx, wy);
                let color = terrain_color(height, biome, theme);
                raster.fill_cell(fb, mx, my, color);

                // Contour lines: draw when the height crosses a contour
                // interval boundary.
                if self.show_contours {
                    let interval = 4i32;
                    if height % interval == 0 {
                        // Draw a darker line.
                        let line_color = theme.foreground_dim;
                        raster.fill_cell(fb, mx, my, line_color);
                    }
                }
            }
        }

        // Draw tower relay markers.
        for &(id, tx, ty) in towers {
            if self.is_revealed(tx, ty) {
                let map_x = self.map_to_screen_x(tx);
                let map_y = self.map_to_screen_y(ty);
                if map_x >= 0 && map_y >= 0 && map_x < mw && map_y < mh {
                    raster.fill_cell(fb, map_x, map_y, theme.accent);
                    raster.draw_char(fb, map_x, map_y, b'T', theme.accent);
                    // Draw tower id label.
                    let label = format!("T{}", id);
                    text.write(
                        (map_x + 1) as usize,
                        map_y as usize,
                        &label,
                        theme.accent,
                        theme.panel,
                        Align::Left,
                    );
                }
            }
        }

        // Draw waypoints.
        for wp in &self.waypoints {
            if self.is_revealed(wp.x, wp.y) {
                let map_x = self.map_to_screen_x(wp.x);
                let map_y = self.map_to_screen_y(wp.y);
                if map_x >= 0 && map_y >= 0 && map_x < mw && map_y < mh {
                    raster.fill_cell(fb, map_x, map_y, theme.water.lighten(0.4));
                    raster.draw_char(fb, map_x, map_y, b'@', theme.water.lighten(0.4));
                }
            }
        }

        // Draw expedition notes.
        for note in &self.notes {
            if self.is_revealed(note.x, note.y) {
                let map_x = self.map_to_screen_x(note.x);
                let map_y = self.map_to_screen_y(note.y);
                if map_x >= 0 && map_y >= 0 && map_x < mw && map_y < mh {
                    raster.fill_cell(fb, map_x, map_y, theme.foreground);
                    raster.draw_char(fb, map_x, map_y, b'*', theme.foreground);
                    if !note.text.is_empty() {
                        text.write(
                            (map_x + 1) as usize,
                            map_y as usize,
                            &note.text,
                            theme.foreground_dim,
                            theme.panel,
                            Align::Left,
                        );
                    }
                }
            }
        }

        // Draw the player marker.
        let px = self.map_to_screen_x(self.player_x);
        let py = self.map_to_screen_y(self.player_y);
        if px >= 0 && py >= 0 && px < mw && py < mh {
            raster.fill_cell(fb, px, py, theme.danger);
            raster.draw_char(fb, px, py, b'+', theme.danger);
        }

        // Draw the measurement line if in measure mode.
        if let Some((sx, sy)) = self.measure_start {
            let mx1 = self.map_to_screen_x(sx);
            let my1 = self.map_to_screen_y(sy);
            let mx2 = self.map_to_screen_x(self.player_x);
            let my2 = self.map_to_screen_y(self.player_y);
            if mx1 >= 0 && my1 >= 0 && mx2 >= 0 && my2 >= 0 {
                draw_line(fb, raster, mx1, my1, mx2, my2, theme.accent);
                let dist = (sx - self.player_x).abs() + (sy - self.player_y).abs();
                let label = format!("{} cells", dist);
                let lx = ((mx1 + mx2) / 2).max(0) as usize;
                let ly = ((my1 + my2) / 2).max(0) as usize;
                text.write(lx, ly, &label, theme.accent, theme.panel, Align::Left);
            }
        }

        // Blit the text overlay into the framebuffer.
        self.blit_text(fb, raster, text);

        // Draw the map frame border.
        let border = theme.accent;
        for x in 0..mw {
            raster.fill_cell(fb, x, 0, border);
            raster.fill_cell(fb, x, mh - 1, border);
        }
        for y in 0..mh {
            raster.fill_cell(fb, 0, y, border);
            raster.fill_cell(fb, mw - 1, y, border);
        }
    }

    /// Blit the text buffer cells into the framebuffer (after terrain).
    fn blit_text(
        &self,
        fb: &mut Framebuffer,
        raster: &mut Rasterizer<'_>,
        text: &TextBuffer,
    ) {
        let w = text.cols();
        let h = text.rows();
        for yy in 0..h {
            for xx in 0..w {
                if let Some(cell) = text.get(xx, yy) {
                    raster.fill_cell(fb, xx as i32, yy as i32, cell.bg);
                    if cell.ch != b' ' {
                        raster.draw_char(fb, xx as i32, yy as i32, cell.ch, cell.fg);
                    }
                }
            }
        }
    }

    /// Map a world x coordinate to a screen (map) x coordinate.
    fn map_to_screen_x(&self, wx: i32) -> i32 {
        wx - self.map_center_x + self.map_w as i32 / 2
    }

    /// Map a world y coordinate to a screen (map) y coordinate.
    fn map_to_screen_y(&self, wy: i32) -> i32 {
        wy - self.map_center_y + self.map_h as i32 / 2
    }

    /// Sample terrain height at a world coordinate from the cache.
    fn height_at(&self, cache: &mut ChunkCache, wx: i32, wy: i32) -> i32 {
        let chunk = cache.get_or_generate(ChunkCoord::new(wx >> 5, wy >> 5));
        match chunk {
            Some(c) => {
                let lx = (wx & 31).max(0) as usize;
                let ly = (wy & 31).max(0) as usize;
                c.height[ly * CHUNK_SIZE as usize + lx] as i32
            }
            None => SEA_LEVEL as i32,
        }
    }

    /// Sample biome at a world coordinate from the cache.
    fn biome_at(&self, cache: &mut ChunkCache, wx: i32, wy: i32) -> BiomeKind {
        let chunk = cache.get_or_generate(ChunkCoord::new(wx >> 5, wy >> 5));
        match chunk {
            Some(c) => {
                let lx = (wx & 31).max(0) as usize;
                let ly = (wy & 31).max(0) as usize;
                c.biome[ly * CHUNK_SIZE as usize + lx].kind
            }
            None => BiomeKind::DeepWater,
        }
    }
}

impl Default for Cartographer {
    fn default() -> Self {
        Self::new()
    }
}

/// Convert terrain height + biome into a map color.
fn terrain_color(height: i32, biome: BiomeKind, theme: &Theme) -> Color {
    if height < SEA_LEVEL as i32 {
        // Water: darker blue with depth variation.
        let depth = (SEA_LEVEL as i32 - height) as f32;
        let factor = (1.0 - (depth / 30.0).min(1.0)).max(0.3);
        theme.water.darken(1.0 - factor * 0.4)
    } else {
        // Interpolate between terrain_low and terrain_high by height for a
        // topographic shading effect, then tint by biome.
        let t = ((height - SEA_LEVEL as i32) as f32 / 40.0).clamp(0.0, 1.0);
        let base = theme.terrain_low.blend(theme.terrain_high, t);
        match biome {
            BiomeKind::DeepWater => theme.water.darken(0.5),
            BiomeKind::Coast => theme.terrain_high.lighten(0.1),
            BiomeKind::FogTaiga => base.darken(0.1),
            BiomeKind::IndustrialValley => theme.terrain_low.lighten(0.05),
            BiomeKind::AlpineHighlands => theme.terrain_high.lighten(0.05),
            BiomeKind::BogQuarry => theme.water.lighten(0.1),
        }
    }
}

/// Draw a line between two points using Bresenham's algorithm into the
/// framebuffer via the rasterizer.
fn draw_line(
    fb: &mut Framebuffer,
    raster: &mut Rasterizer<'_>,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: Color,
) {
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let (mut x, mut y) = (x0, y0);
    loop {
        raster.fill_cell(fb, x.max(0), y.max(0), color);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_map_is_closed_and_unrevealed() {
        let m = Cartographer::new();
        assert!(!m.open);
        assert_eq!(m.revealed_count(), 0);
        assert_eq!(m.revealed_fraction(), 0.0);
    }

    #[test]
    fn reveal_marks_cells() {
        let mut m = Cartographer::new();
        m.ensure_fog(0, 0, 10);
        assert!(!m.is_revealed(0, 0));
        m.reveal(0, 0);
        assert!(m.is_revealed(0, 0));
        assert!(m.revealed_count() >= 1);
    }

    #[test]
    fn reveal_radius_reveals_disc() {
        let mut m = Cartographer::new();
        m.ensure_fog(0, 0, 50);
        m.reveal_radius(0, 0, 10);
        // Center should be fully revealed.
        assert_eq!(m.reveal_level(0, 0), 255);
        // Just inside the radius should be partially revealed.
        assert!(m.reveal_level(9, 0) > 0);
        // Outside the radius should be unrevealed.
        assert_eq!(m.reveal_level(20, 0), 0);
    }

    #[test]
    fn reveal_rect_reveals_area() {
        let mut m = Cartographer::new();
        m.ensure_fog(0, 0, 50);
        m.reveal_rect(-5, -5, 5, 5);
        for x in -5..=5 {
            for y in -5..=5 {
                assert!(m.is_revealed(x, y), "({} {}) should be revealed", x, y);
            }
        }
        assert!(!m.is_revealed(10, 10));
    }

    #[test]
    fn reveal_partial_does_not_overwrite_stronger() {
        let mut m = Cartographer::new();
        m.ensure_fog(0, 0, 10);
        m.reveal(0, 0); // full reveal
        m.reveal_partial(0, 0, 50); // weaker
        assert_eq!(m.reveal_level(0, 0), 255);
    }

    #[test]
    fn waypoint_placement_and_removal() {
        let mut m = Cartographer::new();
        m.ensure_fog(0, 0, 10);
        m.place_waypoint(5, 5, "Camp");
        assert_eq!(m.waypoints.len(), 1);
        assert_eq!(m.waypoints[0].label, "Camp");
        // Place another at the same spot replaces.
        m.place_waypoint(5, 5, "Base");
        assert_eq!(m.waypoints.len(), 1);
        assert_eq!(m.waypoints[0].label, "Base");
        // Remove.
        assert!(m.remove_nearest_waypoint(5, 5));
        assert_eq!(m.waypoints.len(), 0);
    }

    #[test]
    fn expedition_note_added() {
        let mut m = Cartographer::new();
        m.ensure_fog(0, 0, 10);
        m.add_note(3, 3, "River crossing");
        assert_eq!(m.notes.len(), 1);
        assert_eq!(m.notes[0].text, "River crossing");
    }

    #[test]
    fn distance_measurement() {
        let mut m = Cartographer::new();
        m.ensure_fog(0, 0, 10);
        m.start_measure(0, 0);
        assert!(m.measure_mode);
        let d = m.finish_measure(3, 4);
        assert_eq!(d, 7); // Manhattan
        assert!(!m.measure_mode);
    }

    #[test]
    fn fog_grid_recenters_preserving_data() {
        let mut m = Cartographer::new();
        m.ensure_fog(0, 0, 10);
        m.reveal(0, 0);
        // Move center; the old revealed cell should still be revealed if it's
        // still in the new grid.
        m.ensure_fog(5, 5, 10);
        assert!(m.is_revealed(0, 0));
    }

    #[test]
    fn revealed_fraction_increases() {
        let mut m = Cartographer::new();
        m.ensure_fog(0, 0, 5);
        let before = m.revealed_fraction();
        m.reveal_rect(-2, -2, 2, 2);
        let after = m.revealed_fraction();
        assert!(after > before);
    }
}
