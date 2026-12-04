//! Biome classification — the five biomes of the Pale Meridian.
//!
//! A biome is derived from height, moisture, and temperature noise. Each biome
//! has a distinct visual character (surface glyphs, palette, features) and
//! mechanical character (weather, resources, NPCs). No zombies, no magic, no
//! cyberpunk — a realistic post-geomagnetic-shift world.

/// The five biome kinds of the world.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BiomeKind {
    /// Coastal rocks and the lighthouse. Cliffs, sand, surf.
    Coast,
    /// Fog-bound taiga. Dense forest, bogs, cold.
    FogTaiga,
    /// Rust industrial valleys. Wreckage, rail, machinery.
    IndustrialValley,
    /// Alpine highlands. Steep peaks, snow, thin air.
    AlpineHighlands,
    /// Bogs and flooded quarries. Wet, low, muddy.
    BogQuarry,
    /// Deep water (not a surface biome, but a valid classification for cells
    /// below sea level far from coast).
    DeepWater,
}

impl BiomeKind {
    pub fn all() -> [BiomeKind; 6] {
        [
            BiomeKind::Coast,
            BiomeKind::FogTaiga,
            BiomeKind::IndustrialValley,
            BiomeKind::AlpineHighlands,
            BiomeKind::BogQuarry,
            BiomeKind::DeepWater,
        ]
    }

    pub fn name(&self) -> &'static str {
        match self {
            BiomeKind::Coast => "Coast",
            BiomeKind::FogTaiga => "Fog Taiga",
            BiomeKind::IndustrialValley => "Industrial Valley",
            BiomeKind::AlpineHighlands => "Alpine Highlands",
            BiomeKind::BogQuarry => "Bog / Quarry",
            BiomeKind::DeepWater => "Deep Water",
        }
    }

    /// The surface ASCII glyph for this biome's dominant terrain.
    pub fn base_glyph(&self) -> u8 {
        match self {
            BiomeKind::Coast => b'#',   // rock
            BiomeKind::FogTaiga => b'.', // grass
            BiomeKind::IndustrialValley => b'+', // rubble
            BiomeKind::AlpineHighlands => b'*', // snow
            BiomeKind::BogQuarry => b'=', // mud
            BiomeKind::DeepWater => b'~', // water
        }
    }
}

/// A resolved biome for a cell: the kind plus a moisture/temperature sample
/// used for surface detail and feature placement.
#[derive(Clone, Copy)]
pub struct Biome {
    pub kind: BiomeKind,
    /// Normalized moisture in [0, 1].
    pub moisture: f32,
    /// Normalized temperature in [0, 1].
    pub temperature: f32,
}

impl Biome {
    /// Classify a cell from its height, moisture, and temperature.
    pub fn classify(height: i16, moisture: f32, temperature: f32, sea_level: i16) -> Biome {
        // Normalize height to [0, 1].
        let h = (height as f32 / 120.0).clamp(0.0, 1.0);

        let kind = if height < sea_level - 8 {
            // Deep water.
            BiomeKind::DeepWater
        } else if height < sea_level + 3 {
            // Coastal band (near sea level).
            BiomeKind::Coast
        } else if h > 0.72 {
            // High altitude -> alpine.
            BiomeKind::AlpineHighlands
        } else if moisture > 0.62 && h < 0.45 {
            // Wet, low -> bog/quarry.
            BiomeKind::BogQuarry
        } else if h < 0.5 && temperature > 0.45 {
            // Low, moderately warm -> industrial valley (the valleys sit in
            // sheltered, warmer basins).
            BiomeKind::IndustrialValley
        } else {
            // Otherwise the broad fog taiga.
            BiomeKind::FogTaiga
        };

        Biome { kind, moisture, temperature }
    }

    /// Whether this biome spawns the retransmitter towers (none do directly;
    /// towers are placed by the world generator at fixed narrative locations).
    pub fn is_water(&self) -> bool {
        matches!(self.kind, BiomeKind::DeepWater)
    }

    /// Whether the player can walk on this cell (water is not walkable).
    pub fn walkable(&self) -> bool {
        !self.is_water()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_water_below_sea() {
        let b = Biome::classify(20, 0.5, 0.5, 48);
        assert_eq!(b.kind, BiomeKind::DeepWater);
        assert!(!b.walkable());
    }

    #[test]
    fn coast_near_sea() {
        let b = Biome::classify(49, 0.5, 0.5, 48);
        assert_eq!(b.kind, BiomeKind::Coast);
        assert!(b.walkable());
    }

    #[test]
    fn alpine_at_height() {
        let b = Biome::classify(100, 0.4, 0.3, 48);
        assert_eq!(b.kind, BiomeKind::AlpineHighlands);
    }
}
