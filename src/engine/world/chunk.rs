//! Chunk data model — Structure-of-Arrays terrain storage.
//!
//! Each chunk is a `CHUNK_SIZE × CHUNK_SIZE` grid of cells. Data is stored in
//! parallel arrays (SoA) rather than an array of structs so the hot render and
//! generation loops are cache-friendly and allocation-free. The arrays are
//! fixed-capacity (`CHUNK_SIZE * CHUNK_SIZE`), preallocated once.

use super::biome::Biome;
use super::biome::BiomeKind;
use super::CHUNK_SIZE;

/// The number of cells in a chunk.
pub const CHUNK_CELLS: usize = (CHUNK_SIZE * CHUNK_SIZE) as usize;

/// One terrain chunk. All arrays are length `CHUNK_CELLS`, indexed by
/// `y * CHUNK_SIZE + x`.
pub struct Chunk {
    /// Chunk coordinate in chunk space.
    pub coord: super::ChunkCoord,
    /// Height in [0, HEIGHT_MAX]. Below SEA_LEVEL is water.
    pub height: [i16; CHUNK_CELLS],
    /// Resolved biome per cell.
    pub biome: [Biome; CHUNK_CELLS],
    /// Surface type index (used to pick a glyph + detail).
    pub surface: [u8; CHUNK_CELLS],
    /// Micro-detail density in [0, 255] for half-block/Braille detail.
    pub detail: [u8; CHUNK_CELLS],
    /// Resource/feature id (0 = none). See `terrain::FEATURE_*`.
    pub feature: [u8; CHUNK_CELLS],
    /// Light value [0, 255] (computed per frame from sun/weather).
    pub light: [u8; CHUNK_CELLS],
    /// Whether this chunk has been generated.
    pub generated: bool,
}

impl Chunk {
    /// Create an ungenerated chunk at `coord`. Arrays are zeroed; call
    /// [`Chunk::generate`] to fill them.
    pub fn new(coord: super::ChunkCoord) -> Self {
        Chunk {
            coord,
            height: [0; CHUNK_CELLS],
            biome: [Biome { kind: BiomeKind::FogTaiga, moisture: 0.5, temperature: 0.5 }; CHUNK_CELLS],
            surface: [0; CHUNK_CELLS],
            detail: [0; CHUNK_CELLS],
            feature: [0; CHUNK_CELLS],
            light: [255; CHUNK_CELLS],
            generated: false,
        }
    }

    /// Index a cell within the chunk from local (x, y) in [0, CHUNK_SIZE).
    #[inline]
    #[allow(dead_code)]
    pub fn idx(x: u32, y: u32) -> usize {
        (y * CHUNK_SIZE + x) as usize
    }

    /// Get the height at local (x, y). Clamps out-of-range to the edge.
    #[inline]
    #[allow(dead_code)]
    pub fn height_at(&self, x: u32, y: u32) -> i16 {
        let x = x.min(CHUNK_SIZE - 1);
        let y = y.min(CHUNK_SIZE - 1);
        self.height[Self::idx(x, y)]
    }

    /// Get the biome at local (x, y).
    #[inline]
    pub fn biome_at(&self, x: u32, y: u32) -> Biome {
        let x = x.min(CHUNK_SIZE - 1);
        let y = y.min(CHUNK_SIZE - 1);
        self.biome[Self::idx(x, y)]
    }
}

/// Feature / resource ids placed in the world.
pub mod feature {
    /// No feature.
    pub const NONE: u8 = 0;
    /// Ore vein (prospecting / crafting).
    pub const ORE: u8 = 1;
    /// Salvage pile (scrap, tools).
    pub const SALVAGE: u8 = 2;
    /// Campfire remnant (explorable, gives lore / warmth clue).
    pub const CAMPFIRE: u8 = 3;
    /// Wreckage (vehicle / structure debris).
    pub const WRECKAGE: u8 = 4;
    /// Water source (drinkable).
    pub const WATER_SOURCE: u8 = 5;
    /// Forageable plant/food.
    pub const FORAGE: u8 = 6;
    /// A retransmitter tower base (narrative; one per tower region).
    pub const TOWER: u8 = 7;
    /// Rail dredge track segment.
    pub const RAIL: u8 = 8;
    /// Boat mooring.
    pub const MOORING: u8 = 9;
}

/// Surface type indices for glyph selection.
pub mod surface {
    pub const ROCK: u8 = 0;
    pub const GRASS: u8 = 1;
    pub const SAND: u8 = 2;
    pub const WATER: u8 = 3;
    pub const SNOW: u8 = 4;
    pub const RUBBLE: u8 = 5;
    pub const MUD: u8 = 6;
    pub const TREE: u8 = 7;
    pub const ROAD: u8 = 8;
}
