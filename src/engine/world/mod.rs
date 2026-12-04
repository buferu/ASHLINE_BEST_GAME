//! World generation — procedural, deterministic, seamless open world.
//!
//! The world is a chunked grid of terrain cells stored in Structure-of-Arrays
//! (SoA) for cache-friendly, allocation-free hot loops. Generation is fully
//! deterministic from a seed + `SCHEMA_VERSION`, so the same seed always
//! produces the identical world. Chunks are generated independently with
//! border sampling so seams are seamless.

pub mod biome;
pub mod cache;
pub mod chunk;
pub mod noise;
pub mod prng;
pub mod terrain;

pub use biome::{Biome, BiomeKind};
pub use cache::ChunkCache;
pub use chunk::Chunk;
pub use prng::Rng;

/// The root seed for a world. Stored in the save; regenerating from it yields
/// the exact same world.
pub type WorldSeed = u64;

/// World-wide sea level (in height units). Cells below this are water.
pub const SEA_LEVEL: i16 = 48;

/// Height range of the terrain (in cells/height-units).
pub const HEIGHT_MIN: i16 = 0;
pub const HEIGHT_MAX: i16 = 120;

/// Chunk size in cells (one chunk is `CHUNK_SIZE × CHUNK_SIZE` cells).
pub const CHUNK_SIZE: u32 = 16;

/// A coordinate in chunk space.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ChunkCoord {
    pub x: i32,
    pub y: i32,
}

impl ChunkCoord {
    pub fn new(x: i32, y: i32) -> Self {
        ChunkCoord { x, y }
    }

    /// Convert a world-cell coordinate to its chunk coordinate.
    pub fn from_cell(cell_x: i32, cell_y: i32) -> Self {
        ChunkCoord {
            x: cell_x.div_euclid(CHUNK_SIZE as i32),
            y: cell_y.div_euclid(CHUNK_SIZE as i32),
        }
    }
}
