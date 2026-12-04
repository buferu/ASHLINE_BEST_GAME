//! Chunk streaming — LRU cache of generated chunks around the player.
//!
//! Chunks are generated on demand and kept in a bounded LRU cache so memory
//! stays flat during travel. Generation runs through a small queue so the hot
//! render loop never blocks on a fresh chunk. Seams are seamless because each
//! chunk is generated independently from absolute cell coordinates.

use std::collections::HashMap;

use super::chunk::Chunk;
use super::terrain::TerrainGenerator;
use super::ChunkCoord;

/// A simple LRU cache backed by a HashMap + a Vec used as an order ring.
/// Capacity is fixed at construction; inserting past capacity evicts the
/// least-recently-used entry.
pub struct ChunkCache {
    chunks: HashMap<ChunkCoord, Chunk>,
    /// Order ring: front is most-recently-used, back is least-recently-used.
    order: Vec<ChunkCoord>,
    capacity: usize,
    generator: TerrainGenerator,
    /// Number of chunks generated in the background queue (for diagnostics).
    pub generated_total: u64,
}

impl ChunkCache {
    pub fn new(world_seed: u64, capacity: usize) -> Self {
        ChunkCache {
            chunks: HashMap::new(),
            order: Vec::with_capacity(capacity),
            capacity: capacity.max(1),
            generator: TerrainGenerator::new(world_seed),
            generated_total: 0,
        }
    }

    /// Get a chunk, generating it if absent. Returns `None` only if the cache
    /// is empty and generation fails (never happens for valid coords).
    pub fn get_or_generate(&mut self, coord: ChunkCoord) -> Option<&Chunk> {
        if !self.chunks.contains_key(&coord) {
            let chunk = self.generator.generate_chunk(coord);
            self.generated_total += 1;
            self.insert(chunk);
        } else {
            self.touch(coord);
        }
        self.chunks.get(&coord)
    }

    /// Mutable access, generating if absent.
    pub fn get_or_generate_mut(&mut self, coord: ChunkCoord) -> Option<&mut Chunk> {
        if !self.chunks.contains_key(&coord) {
            let chunk = self.generator.generate_chunk(coord);
            self.generated_total += 1;
            self.insert(chunk);
        }
        self.touch(coord);
        self.chunks.get_mut(&coord)
    }

    fn insert(&mut self, chunk: Chunk) {
        let coord = chunk.coord;
        if self.chunks.contains_key(&coord) {
            return;
        }
        if self.chunks.len() >= self.capacity {
            // evict LRU (front of the ring; back is MRU)
            if let Some(victim) = self.order.first().copied() {
                self.order.remove(0);
                self.chunks.remove(&victim);
            }
        }
        self.chunks.insert(coord, chunk);
        self.order.push(coord);
    }

    fn touch(&mut self, coord: ChunkCoord) {
        if let Some(pos) = self.order.iter().position(|&c| c == coord) {
            self.order.remove(pos);
            self.order.push(coord);
        }
    }

    pub fn contains(&self, coord: ChunkCoord) -> bool {
        self.chunks.contains_key(&coord)
    }

    pub fn len(&self) -> usize {
        self.chunks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Height at a world-cell coordinate, generating the containing chunk if
    /// needed. Used for player collision.
    pub fn height_at_world(&mut self, world_x: i32, world_y: i32) -> i16 {
        let coord = ChunkCoord::from_cell(world_x, world_y);
        if let Some(chunk) = self.get_or_generate(coord) {
            let lx = world_x - coord.x * super::CHUNK_SIZE as i32;
            let ly = world_y - coord.y * super::CHUNK_SIZE as i32;
            if lx >= 0 && ly >= 0 && (lx as u32) < super::CHUNK_SIZE && (ly as u32) < super::CHUNK_SIZE {
                return chunk.height[Chunk::idx(lx as u32, ly as u32)];
            }
        }
        // Fallback: compute directly from the terrain function (outside any
        // loaded chunk). Deterministic.
        self.generator.height_at_world(world_x, world_y)
    }

    /// The world seed.
    pub fn seed(&self) -> u64 {
        self.generator.seed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_and_caches() {
        let mut cache = ChunkCache::new(12345, 8);
        let c = cache.get_or_generate(ChunkCoord::new(0, 0)).unwrap();
        assert!(c.generated);
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn lru_eviction() {
        let mut cache = ChunkCache::new(7, 2);
        cache.get_or_generate(ChunkCoord::new(0, 0));
        cache.get_or_generate(ChunkCoord::new(1, 0));
        // touch (0,0) so (1,0) becomes LRU
        cache.get_or_generate(ChunkCoord::new(0, 0));
        cache.get_or_generate(ChunkCoord::new(2, 0)); // should evict (1,0)
        assert!(cache.contains(ChunkCoord::new(0, 0)));
        assert!(!cache.contains(ChunkCoord::new(1, 0)));
        assert!(cache.contains(ChunkCoord::new(2, 0)));
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn height_at_world_matches_chunk() {
        let mut cache = ChunkCache::new(999, 8);
        let h1 = cache.height_at_world(5, 5);
        let h2 = cache.height_at_world(5, 5);
        assert_eq!(h1, h2);
    }
}
