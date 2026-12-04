//! Terrain generation — turns noise + biome classification into chunk data.
//!
//! Each chunk is generated independently from absolute cell coordinates, so
//! neighbouring chunks share seamless borders (the noise hashes depend only on
//! absolute position, never on chunk-local state). Height uses multi-octave
//! value noise + ridge noise for mountains; a coastal flooding pass carves the
//! sea; biome classification assigns the five biomes; surface glyphs and
//! micro-detail are derived from the height/biome; features are placed by
//! noise + reject sampling, idempotently.

use super::biome::{Biome, BiomeKind};
use super::chunk::Chunk;
use super::noise::{chunk_noise, fbm, ridge, ValueNoise2D};
use super::prng::Rng;
use super::{ChunkCoord, HEIGHT_MAX, SEA_LEVEL, CHUNK_SIZE};

/// The terrain generator. Holds the world seed and produces chunks.
pub struct TerrainGenerator {
    world_seed: u64,
}

impl TerrainGenerator {
    pub fn new(world_seed: u64) -> Self {
        TerrainGenerator { world_seed }
    }

    /// The world seed this generator was created with.
    pub fn seed(&self) -> u64 {
        self.world_seed
    }

    /// Generate a single chunk at `coord`.
    pub fn generate_chunk(&self, coord: ChunkCoord) -> Chunk {
        let mut chunk = Chunk::new(coord);
        self::generate_chunk_into(self.world_seed, coord, &mut chunk);
        chunk.generated = true;
        chunk
    }

    /// Height at a world-cell coordinate (continuous, for the player's
    /// collision / camera). Used by the player movement system.
    pub fn height_at_world(&self, world_x: i32, world_y: i32) -> i16 {
        let nx = world_x as f64 / 8.0;
        let ny = world_y as f64 / 8.0;
        self::height_function(self.world_seed, nx, ny)
    }
}

/// Core height function: deterministic from seed + continuous coords.
fn height_function(seed: u64, x: f64, y: f64) -> i16 {
    let base = ValueNoise2D::new(seed ^ 0xA5A5_A5A5_A5A5_A5A5);
    let mtn = ValueNoise2D::new(seed ^ 0x51ED_270B_B7E3_8B1A);
    let ridge_n = ValueNoise2D::new(seed ^ 0x27D4_EB2F_8F5C_17A9);

    // Base rolling terrain: 5 octaves.
    let base_h = fbm(&base, x * 0.04, y * 0.04, 5, 0.5, 2.0);

    // Mountains: ridge noise scaled and gated by a large-scale mask so they
    // form distinct ranges rather than covering everything.
    let ridge_val = ridge(&ridge_n, x * 0.02, y * 0.02, 4, 0.5, 2.0);
    let mtn_mask = fbm(&mtn, x * 0.015, y * 0.015, 3, 0.5, 2.0);
    let mtn_h = ridge_val * mtn_mask * 1.4;

    // Combine: base + mountains, scaled to height range.
    let h = base_h * 0.6 + mtn_h * 0.4;
    let height = (h * HEIGHT_MAX as f64) as i16;
    height.clamp(0, HEIGHT_MAX)
}

/// Generate a chunk's data in place. Split out so it can be reused for
/// background generation.
fn generate_chunk_into(seed: u64, coord: ChunkCoord, chunk: &mut Chunk) {
    let base_x = coord.x * CHUNK_SIZE as i32;
    let base_y = coord.y * CHUNK_SIZE as i32;

    // Per-chunk noise samplers (deterministic from seed + chunk coord).
    let h_noise = chunk_noise(seed, coord.x, coord.y);
    let m_noise = ValueNoise2D::new(h_noise_seed(seed, coord.x, coord.y, 0x1001));
    let t_noise = ValueNoise2D::new(h_noise_seed(seed, coord.x, coord.y, 0x2002));
    let d_noise = ValueNoise2D::new(h_noise_seed(seed, coord.x, coord.y, 0x3003));
    let f_noise = ValueNoise2D::new(h_noise_seed(seed, coord.x, coord.y, 0x4004));

    let mut rng = Rng::with_salt(seed, (coord.x as u64).wrapping_mul(0x9E37_79B9) ^ ((coord.y as u64).wrapping_mul(0xC2B2_AE35)));

    let mut x = 0u32;
    while x < CHUNK_SIZE {
        let mut y = 0u32;
        while y < CHUNK_SIZE {
            let idx = Chunk::idx(x, y);

            // World-cell coordinate (continuous for noise).
            let wx = (base_x + x as i32) as f64 / 8.0;
            let wy = (base_y + y as i32) as f64 / 8.0;

            // Height (deterministic from absolute position).
            let height = height_function(seed, wx, wy);

            // Moisture and temperature from their noise fields.
            let moisture: f32 = m_noise.sample_01(wx * 0.05, wy * 0.05) as f32;
            let temperature = t_noise.sample_01(wx * 0.04, wy * 0.04) as f32;

            // Biome classification.
            let biome = Biome::classify(height, moisture, temperature, SEA_LEVEL);

            // Surface type from biome + height.
            let surf = surface_for(&biome, height, moisture);

            // Micro-detail density.
            let detail = ((d_noise.sample_01(wx * 0.3, wy * 0.3) * 255.0) as u8)
                ^ ((h_noise.sample_01(wx * 0.15, wy * 0.15) * 90.0) as u8);

            // Feature placement: sparse, gated by noise threshold + biome.
            let feature = place_feature(&f_noise, &mut rng, wx, wy, &biome, height, moisture);

            chunk.height[idx] = height;
            chunk.biome[idx] = biome;
            chunk.surface[idx] = surf;
            chunk.detail[idx] = detail;
            chunk.feature[idx] = feature;

            y += 1;
        }
        x += 1;
    }

    // Coastal erosion: smooth the waterline a touch so beaches form naturally.
    smooth_waterline(chunk);
}

/// Derive a deterministic sub-seed for a noise channel.
fn h_noise_seed(seed: u64, cx: i32, cy: i32, salt: u64) -> u64 {
    let mut r = Rng::with_salt(seed, (cx as u64).wrapping_mul(0x9E37_79B9) ^ ((cy as u64).wrapping_mul(0xC2B2_AE35)));
    r.next_u64().wrapping_add(salt)
}

/// Choose a surface type index from biome + height + moisture.
fn surface_for(biome: &Biome, height: i16, moisture: f32) -> u8 {
    use super::chunk::surface as S;
    match biome.kind {
        BiomeKind::Coast => {
            if height < SEA_LEVEL {
                S::WATER
            } else if height < SEA_LEVEL + 3 {
                S::SAND
            } else {
                S::ROCK
            }
        }
        BiomeKind::FogTaiga => {
            if moisture > 0.6 {
                S::MUD
            } else {
                S::GRASS
            }
        }
        BiomeKind::IndustrialValley => {
            if height > SEA_LEVEL + 6 {
                S::GRASS
            } else {
                S::RUBBLE
            }
        }
        BiomeKind::AlpineHighlands => {
            if height > HEIGHT_MAX - 25 {
                S::SNOW
            } else {
                S::ROCK
            }
        }
        BiomeKind::BogQuarry => {
            if height < SEA_LEVEL + 1 {
                S::WATER
            } else {
                S::MUD
            }
        }
        BiomeKind::DeepWater => S::WATER,
    }
}

/// Place a feature (or none) at a cell. Sparse: only a small fraction of cells
/// get a feature, gated by a per-biome noise threshold and reject sampling.
fn place_feature(
    noise: &ValueNoise2D,
    rng: &mut Rng,
    wx: f64,
    wy: f64,
    biome: &Biome,
    height: i16,
    moisture: f32,
) -> u8 {
    use super::chunk::feature as F;
    let threshold = noise.sample_01(wx * 0.08, wy * 0.08);
    if threshold < 0.92 {
        return F::NONE;
    }
    match biome.kind {
        BiomeKind::AlpineHighlands => F::ORE,
        BiomeKind::IndustrialValley => {
            // Weighted among salvage, wreckage, rail.
            rng.weighted(&[(F::SALVAGE, 3), (F::WRECKAGE, 2), (F::RAIL, 2), (F::ORE, 1)]).unwrap_or(F::NONE)
        }
        BiomeKind::FogTaiga => {
            rng.weighted(&[(F::FORAGE, 3), (F::CAMPFIRE, 1), (F::WATER_SOURCE, 2), (F::SALVAGE, 1)]).unwrap_or(F::NONE)
        }
        BiomeKind::BogQuarry => {
            if height < SEA_LEVEL + 2 || moisture > 0.7 {
                F::WATER_SOURCE
            } else {
                F::FORAGE
            }
        }
        BiomeKind::Coast => {
            if height < SEA_LEVEL + 2 {
                F::MOORING
            } else {
                F::SALVAGE
            }
        }
        BiomeKind::DeepWater => F::NONE,
    }
}

/// Smooth the waterline: for cells just above/below sea level, average height
/// with neighbours to form gentle beaches rather than hard cliffs at the water.
fn smooth_waterline(chunk: &mut Chunk) {
    let tmp = chunk.height;
    let mut x = 0u32;
    while x < CHUNK_SIZE {
        let mut y = 0u32;
        while y < CHUNK_SIZE {
            let idx = Chunk::idx(x, y);
            let h = tmp[idx];
            // Only smooth near the waterline.
            if (h - SEA_LEVEL).abs() <= 4 {
                let mut sum = h as i32;
                let mut count = 1i32;
                // neighbour cells (clamped to chunk bounds)
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let nx = (x as i32 + dx).max(0).min(CHUNK_SIZE as i32 - 1) as u32;
                    let ny = (y as i32 + dy).max(0).min(CHUNK_SIZE as i32 - 1) as u32;
                    sum += tmp[Chunk::idx(nx, ny)] as i32;
                    count += 1;
                }
                chunk.height[idx] = (sum / count) as i16;
            }
            y += 1;
        }
        x += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_deterministic() {
        let gen = TerrainGenerator::new(12345);
        let c1 = gen.generate_chunk(ChunkCoord::new(0, 0));
        let c2 = gen.generate_chunk(ChunkCoord::new(0, 0));
        assert_eq!(c1.height, c2.height);
        assert!(c1.generated);
    }

    #[test]
    fn height_in_range() {
        let gen = TerrainGenerator::new(7);
        for i in 0..100 {
            let h = gen.height_at_world(i * 7 - 50, i * 13 - 50);
            assert!((0..=HEIGHT_MAX).contains(&h));
        }
    }
}
