//! Encounter system — entities (NPCs, animals, hazards) and their spawning
//! and update logic.
//!
//! Entities live in the world and are spawned per-chunk based on biome spawn
//! tables. Each entity has a kind, a state machine, and an update driven by
//! the fixed timestep. The encounter manager keeps a bounded pool of entities
//! around the player; entities outside the view radius are culled. All update
//! is allocation-free in the hot path.

pub mod ai;
pub mod entity;
pub mod spawn;

pub use entity::{Entity, EntityKind, EntityState};
pub use spawn::{spawn_chunk, EncounterConfig};

/// The encounter manager: owns the active entity set and drives spawn/cull
/// around the player.
pub struct EncounterManager {
    pub entities: Vec<Entity>,
    pub config: EncounterConfig,
    /// Chunks that have already been spawned (to avoid double-spawning).
    pub spawned_chunks: Vec<crate::engine::world::ChunkCoord>,
}

impl EncounterManager {
    pub fn new(config: EncounterConfig) -> Self {
        EncounterManager {
            entities: Vec::with_capacity(64),
            config,
            spawned_chunks: Vec::with_capacity(64),
        }
    }

    /// Ensure entities exist for the chunk at `coord` (spawn if not already
    /// spawned). Deterministic: spawning is driven by the world seed + chunk
    /// coord so it is reproducible.
    pub fn ensure_chunk(&mut self, coord: crate::engine::world::ChunkCoord, seed: u64) {
        if self.spawned_chunks.contains(&coord) {
            return;
        }
        self.spawned_chunks.push(coord);
        let spawned = spawn_chunk(coord, seed, &self.config);
        for mut e in spawned {
            e.chunk = coord;
            self.entities.push(e);
        }
    }

    /// Cull entities whose chunk is far from the player's chunk. Returns the
    /// number removed.
    pub fn cull_around(&mut self, player_chunk: crate::engine::world::ChunkCoord, radius: i32) -> usize {
        let before = self.entities.len();
        self.entities.retain(|e| {
            let dx = (e.x / 16) - player_chunk.x;
            let dy = (e.y / 16) - player_chunk.y;
            (dx * dx + dy * dy) <= (radius * radius)
        });
        before - self.entities.len()
    }

    /// Count entities of a given kind.
    pub fn count_kind(&self, kind: EntityKind) -> usize {
        self.entities.iter().filter(|e| e.kind == kind).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::world::ChunkCoord;

    #[test]
    fn spawns_once_per_chunk() {
        let mut mgr = EncounterManager::new(EncounterConfig::default());
        // Chunk (8,8) covers world cells (128..143, 128..143) — above water.
        let c = ChunkCoord::new(8, 8);
        mgr.ensure_chunk(c, 42);
        assert!(!mgr.entities.is_empty());
        let n = mgr.entities.len();
        mgr.ensure_chunk(c, 42);
        assert_eq!(mgr.entities.len(), n); // no double spawn
    }

    #[test]
    fn deterministic_spawn() {
        let mut a = EncounterManager::new(EncounterConfig::default());
        let mut b = EncounterManager::new(EncounterConfig::default());
        let c = ChunkCoord::new(8, 8);
        a.ensure_chunk(c, 7);
        b.ensure_chunk(c, 7);
        assert_eq!(a.entities.len(), b.entities.len());
    }

    #[test]
    fn culls_far_entities() {
        let mut mgr = EncounterManager::new(EncounterConfig::default());
        mgr.ensure_chunk(ChunkCoord::new(8, 8), 1);
        mgr.ensure_chunk(ChunkCoord::new(18, 8), 1);
        let total = mgr.entities.len();
        // Player at chunk (8,8), radius 2 → chunk (18,8) is far.
        let removed = mgr.cull_around(ChunkCoord::new(8, 8), 2);
        assert!(removed > 0);
        assert!(mgr.entities.len() < total);
    }
}
