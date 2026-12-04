//! Spawning — per-biome entity spawn tables and chunk-level spawn routines.
//!
//! Spawning is deterministic: given a chunk coordinate and the world seed, the
//! same entities are produced every time. The spawn routine samples biome
//! distributions per-cell within the chunk and rolls weighted entity spawns,
//! placing entities at valid land cells (above water).

use super::entity::{spawn_weight, Entity, EntityKind};
use crate::engine::world::biome::BiomeKind;
use crate::engine::world::prng::Rng;
use crate::engine::world::{ChunkCoord, CHUNK_SIZE, SEA_LEVEL};

/// Configuration controlling how many entities spawn per chunk and the
/// density multipliers per biome.
#[derive(Clone, Copy, Debug)]
pub struct EncounterConfig {
    /// Base number of entity rolls per chunk.
    pub base_rolls: u32,
    /// Maximum entities per chunk (hard cap).
    pub max_per_chunk: usize,
}

impl Default for EncounterConfig {
    fn default() -> Self {
        EncounterConfig {
            base_rolls: 6,
            max_per_chunk: 8,
        }
    }
}

/// All entity kinds that can spawn (used for iteration in spawn rolls).
const SPAWNABLE: [EntityKind; 9] = [
    EntityKind::Wolf,
    EntityKind::Bear,
    EntityKind::Deer,
    EntityKind::Bird,
    EntityKind::Drifter,
    EntityKind::Guard,
    EntityKind::Cartographer,
    EntityKind::Trader,
    EntityKind::Campfire,
];

/// Spawn entities for a chunk. Returns a deterministic list of entities placed
/// at valid land cells within the chunk.
pub fn spawn_chunk(coord: ChunkCoord, seed: u64, config: &EncounterConfig) -> Vec<Entity> {
    // The chunk's RNG is derived from the world seed + chunk coord.
    let mut rng = Rng::new(seed ^ ((coord.x as u64) << 32) ^ (coord.y as u64));
    let mut out = Vec::new();

    // Determine the dominant biome for the chunk from a sample of cells.
    let biome = dominant_biome(coord, seed);

    // Roll spawn attempts. Each roll picks a random cell in the chunk and
    // attempts to spawn an entity whose spawn weight in this biome is high.
    for _ in 0..config.base_rolls {
        if out.len() >= config.max_per_chunk {
            break;
        }
        // Pick a random land cell within the chunk.
        let lx = rng.next_u32() % CHUNK_SIZE;
        let ly = rng.next_u32() % CHUNK_SIZE;
        let wx = coord.x * CHUNK_SIZE as i32 + lx as i32;
        let wy = coord.y * CHUNK_SIZE as i32 + ly as i32;

        // Only spawn on land (above water).
        if wy < SEA_LEVEL as i32 {
            continue;
        }

        // Weighted pick among spawnable kinds for this biome.
        let kind = pick_spawn_kind(biome, &mut rng);
        let kind = match kind {
            Some(k) => k,
            None => continue,
        };

        // Deterministic per-entity seed.
        let e_seed = rng.next_u64();
        let mut e = Entity::new(kind, wx, wy, e_seed);

        // Mobile entities get a patrol route.
        if kind.is_mobile() {
            let r = match kind {
                EntityKind::Wolf | EntityKind::Bear => 8,
                EntityKind::Deer | EntityKind::Bird => 10,
                _ => 6,
            };
            let n = 3.max((r / 3) as usize);
            e = e.with_route(wx, wy, r, n);
        }

        out.push(e);
    }

    // Static objects (campfires, salvage) are placed deterministically too.
    place_static(coord, seed, biome, &mut out, config);

    out
}

/// Pick a spawnable entity kind weighted by biome, using the RNG. Returns
/// `None` if no kind has a non-zero weight in this biome.
fn pick_spawn_kind(biome: BiomeKind, rng: &mut Rng) -> Option<EntityKind> {
    let mut total: u32 = 0;
    let mut weights = [0u32; SPAWNABLE.len()];
    for (i, kind) in SPAWNABLE.iter().enumerate() {
        weights[i] = spawn_weight(*kind, biome);
        total += weights[i];
    }
    if total == 0 {
        return None;
    }
    let roll = rng.range_i32(0, total as i32) as u32;
    let mut acc = 0;
    for (i, w) in weights.iter().enumerate() {
        acc += w;
        if roll < acc {
            return Some(SPAWNABLE[i]);
        }
    }
    None
}

/// Place deterministic static world objects (salvage points, campfires) that
/// are independent of the random rolls.
fn place_static(
    coord: ChunkCoord,
    seed: u64,
    biome: BiomeKind,
    out: &mut Vec<Entity>,
    config: &EncounterConfig,
) {
    let mut rng = Rng::new(seed ^ ((coord.x as u64) << 16) ^ 0x5EED0000);
    // Salvage points: industrial/bog/coast.
    if matches!(biome, BiomeKind::IndustrialValley | BiomeKind::BogQuarry | BiomeKind::Coast) {
        let n = rng.range_i32(1, 3);
        for _ in 0..n {
            let lx = rng.next_u32() % CHUNK_SIZE;
            let ly = rng.next_u32() % CHUNK_SIZE;
            let wx = coord.x * CHUNK_SIZE as i32 + lx as i32;
            let wy = coord.y * CHUNK_SIZE as i32 + ly as i32;
            if wy < SEA_LEVEL as i32 || out.len() >= config.max_per_chunk {
                continue;
            }
            out.push(Entity::new(EntityKind::Salvage, wx, wy, rng.next_u64()));
        }
    }
    // Campfires: taiga/valley/bog.
    if matches!(biome, BiomeKind::FogTaiga | BiomeKind::IndustrialValley | BiomeKind::BogQuarry) {
        let n = rng.range_i32(0, 2);
        for _ in 0..n {
            let lx = rng.next_u32() % CHUNK_SIZE;
            let ly = rng.next_u32() % CHUNK_SIZE;
            let wx = coord.x * CHUNK_SIZE as i32 + lx as i32;
            let wy = coord.y * CHUNK_SIZE as i32 + ly as i32;
            if wy < SEA_LEVEL as i32 || out.len() >= config.max_per_chunk {
                continue;
            }
            out.push(Entity::new(EntityKind::Campfire, wx, wy, rng.next_u64()));
        }
    }
}

/// Determine the dominant biome of a chunk by sampling its cells via the
/// terrain generator. Falls back to FogTaiga if sampling is unavailable.
fn dominant_biome(coord: ChunkCoord, seed: u64) -> BiomeKind {
    let gen = crate::engine::world::terrain::TerrainGenerator::new(seed);
    let chunk = gen.generate_chunk(coord);
    let mut counts = [0u32; 6];
    let sample = 4;
    for i in 0..sample {
        for j in 0..sample {
            let lx = (i * CHUNK_SIZE / sample) as u32;
            let ly = (j * CHUNK_SIZE / sample) as u32;
            let b = chunk.biome_at(lx, ly).kind;
            counts[biome_index(b)] += 1;
        }
    }
    // Pick the most common.
    let mut best = 0;
    let mut best_n = 0;
    for (i, &n) in counts.iter().enumerate() {
        if n > best_n {
            best_n = n;
            best = i;
        }
    }
    all_biomes()[best]
}

fn biome_index(b: BiomeKind) -> usize {
    all_biomes().iter().position(|&x| x == b).unwrap_or(1)
}

fn all_biomes() -> [BiomeKind; 6] {
    [
        BiomeKind::Coast,
        BiomeKind::FogTaiga,
        BiomeKind::IndustrialValley,
        BiomeKind::AlpineHighlands,
        BiomeKind::BogQuarry,
        BiomeKind::DeepWater,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::game::encounter::entity::EntityState;

    #[test]
    fn spawns_deterministically() {
        let cfg = EncounterConfig::default();
        let a = spawn_chunk(ChunkCoord::new(8, 8), 100, &cfg);
        let b = spawn_chunk(ChunkCoord::new(8, 8), 100, &cfg);
        assert_eq!(a.len(), b.len());
        assert_eq!(a[0].kind, b[0].kind);
        assert_eq!(a[0].x, b[0].x);
    }

    #[test]
    fn respects_max_per_chunk() {
        let cfg = EncounterConfig { base_rolls: 50, max_per_chunk: 3 };
        let out = spawn_chunk(ChunkCoord::new(8, 8), 1, &cfg);
        assert!(out.len() <= 3);
    }

    #[test]
    fn no_entities_below_water() {
        let out = spawn_chunk(ChunkCoord::new(8, 8), 9, &EncounterConfig::default());
        for e in out {
            assert!(e.y >= SEA_LEVEL as i32, "entity at y={} is underwater", e.y);
        }
    }

    #[test]
    fn mobile_entities_have_routes() {
        let out = spawn_chunk(ChunkCoord::new(8, 8), 33, &EncounterConfig::default());
        for e in out {
            if e.is_mobile() {
                assert!(!e.route.is_empty());
                assert!(matches!(e.state, EntityState::Patrol));
            }
        }
    }
}
