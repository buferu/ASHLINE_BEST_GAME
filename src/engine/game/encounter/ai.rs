//! Entity AI — update logic for movement, detection, and state transitions.
//!
//! Each entity updates against the player position and terrain. Mobile entities
//! patrol their route, flee when threatened, or hunt when they detect the
//! player. Detection uses a radius check plus a line-of-sight-style distance
//! factor. All updates are deterministic given the entity seed and run in the
//! fixed timestep with no hot-loop allocation.

use super::entity::{Entity, EntityKind, EntityState};
use crate::engine::world::prng::Rng;
use crate::engine::world::{ChunkCache, CHUNK_SIZE, SEA_LEVEL};

/// Update a single entity for `dt` seconds, given the player position and the
/// world (for terrain queries). Returns `true` if the entity is now alert to
/// the player.
pub fn update_entity(
    entity: &mut Entity,
    dt: f32,
    player_x: i32,
    player_y: i32,
    cache: &mut ChunkCache,
) -> bool {
    // Static entities don't move; only their state may change.
    if entity.kind.is_static() {
        return entity.alert;
    }

    let dx = player_x - entity.x;
    let dy = player_y - entity.y;
    let dist_sq = (dx * dx + dy * dy) as f32;
    let dist = dist_sq.sqrt();

    // --- Detection ---
    // Predators detect more aggressively; prey detect less.
    let detection_threshold = if entity.kind.hostile() {
        entity.detection_radius as f32 * 0.8
    } else if entity.kind == EntityKind::Deer {
        entity.detection_radius as f32 * 1.3
    } else {
        entity.detection_radius as f32
    };
    let player_detected = dist < detection_threshold;

    // Update alert: once alert, stays alert for a while (deterministic).
    if player_detected {
        entity.alert = true;
    } else if dist > entity.detection_radius as f32 * 2.0 {
        // Forget the player if far away for a while (simplified: clear here).
        entity.alert = false;
    }

    // --- State transitions ---
    let rng = Rng::new(entity.seed ^ ((entity.x as u64) << 32) ^ (entity.y as u64) ^ (dt as u64));
    match entity.state {
        EntityState::Idle | EntityState::Patrol => {
            if entity.alert && entity.kind.hostile() {
                entity.state = EntityState::Hunt;
            } else if player_detected && entity.kind == EntityKind::Deer {
                entity.state = EntityState::Flee;
            } else {
                entity.state = EntityState::Patrol;
                // Move toward current route target.
                move_toward_route(entity, dt, cache, rng);
            }
        }
        EntityState::Hunt => {
            // Move toward the player.
            move_toward(entity, dt, player_x, player_y, entity.speed, cache);
            // Give up if the player escaped.
            if !player_detected && !entity.alert {
                entity.state = EntityState::Patrol;
            }
        }
        EntityState::Flee => {
            // Move away from the player.
            let fx = (entity.x - player_x).signum();
            let fy = (entity.y - player_y).signum();
            move_toward(entity, dt, entity.x + fx * 20, entity.y + fy * 20, entity.speed * 1.2, cache);
            if !player_detected {
                entity.state = EntityState::Idle;
            }
        }
        EntityState::Encounter => {
            // Hold position.
        }
        EntityState::Depleted => {}
    }

    // Keep the entity on land (don't walk into water).
    let h = cache.height_at_world(entity.x, entity.y);
    if h < SEA_LEVEL {
        // Push back toward the last valid cell.
        entity.x += dx.signum().max(1) * 1;
        entity.y += dy.signum().max(1) * 1;
    }

    // Update facing toward movement direction.
    if entity.is_mobile() {
        let (mvx, mvy) = if entity.state == EntityState::Hunt {
            (player_x - entity.x, player_y - entity.y)
        } else {
            (0, 0)
        };
        if mvx != 0 || mvy != 0 {
            entity.facing = (mvy as f32).atan2(mvx as f32);
        }
    }

    entity.alert
}

/// Move the entity toward its current route target.
fn move_toward_route(entity: &mut Entity, dt: f32, cache: &mut ChunkCache, mut rng: Rng) {
    let Some((tx, ty)) = entity.route_target() else {
        return;
    };
    move_toward(entity, dt, tx, ty, entity.speed * (0.8 + (rng.next_f64() * 0.4) as f32), cache);
    // Advance the route when close to the target.
    let dx = tx - entity.x;
    let dy = ty - entity.y;
    if (dx * dx + dy * dy) < 4 {
        entity.advance_route();
    }
}

/// Move an entity toward (tx, ty) by up to `speed*dt` cells, respecting
/// terrain (no walking into water).
fn move_toward(entity: &mut Entity, dt: f32, tx: i32, ty: i32, speed: f32, cache: &mut ChunkCache) {
    let dx = tx - entity.x;
    let dy = ty - entity.y;
    let len = ((dx * dx + dy * dy) as f32).sqrt();
    if len < 0.001 {
        return;
    }
    let step = (speed * dt).min(len);
    let nx = entity.x as f32 + (dx as f32 / len) * step;
    let ny = entity.y as f32 + (dy as f32 / len) * step;
    // Try X first, then Y, checking water.
    if can_stand(cache, nx.round() as i32, entity.y as i32) {
        entity.x = nx.round() as i32;
    }
    if can_stand(cache, entity.x as i32, ny.round() as i32) {
        entity.y = ny.round() as i32;
    }
}

/// Whether a cell is walkable (above water).
fn can_stand(cache: &mut ChunkCache, x: i32, y: i32) -> bool {
    cache.height_at_world(x, y) >= SEA_LEVEL
}

/// The chunk coordinate an entity currently sits in.
pub fn entity_chunk(entity: &Entity) -> (i32, i32) {
    (entity.x >> 4, entity.y >> 4) // CHUNK_SIZE=16
}

/// Ensure CHUNK_SIZE is used (kept for clarity in distance math).
pub const _CHUNK: usize = CHUNK_SIZE as usize;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predator_hunts_when_close() {
        let mut cache = ChunkCache::new(1, 64);
        let mut wolf = Entity::new(EntityKind::Wolf, 128, 128, 5)
            .with_route(128, 128, 8, 3);
        // Player right next to the wolf.
        update_entity(&mut wolf, 0.1, 129, 128, &mut cache);
        assert!(wolf.alert);
        assert_eq!(wolf.state, EntityState::Hunt);
    }

    #[test]
    fn prey_flees_from_player() {
        let mut cache = ChunkCache::new(1, 64);
        let mut deer = Entity::new(EntityKind::Deer, 128, 128, 7)
            .with_route(128, 128, 10, 3);
        update_entity(&mut deer, 0.1, 130, 128, &mut cache);
        assert!(deer.alert);
        assert_eq!(deer.state, EntityState::Flee);
    }

    #[test]
    fn far_predator_ignores() {
        let mut cache = ChunkCache::new(1, 64);
        let mut wolf = Entity::new(EntityKind::Wolf, 128, 128, 5)
            .with_route(128, 128, 8, 3);
        // Player far away (> detection radius 8).
        update_entity(&mut wolf, 0.1, 200, 200, &mut cache);
        assert!(!wolf.alert);
    }

    #[test]
    fn patrol_advances_route() {
        let mut cache = ChunkCache::new(1, 64);
        let mut drifter = Entity::new(EntityKind::Drifter, 128, 128, 9)
            .with_route(128, 128, 2, 3);
        // Move many steps; the route should advance.
        let before = drifter.route_idx;
        for _ in 0..100 {
            update_entity(&mut drifter, 0.1, 500, 500, &mut cache);
        }
        assert_ne!(drifter.route_idx, before);
    }

    #[test]
    fn entity_chunk_computes_coord() {
        let e = Entity::new(EntityKind::Wolf, 140, 150, 1);
        let (cx, cy) = entity_chunk(&e);
        assert_eq!(cx, 140 >> 4);
        assert_eq!(cy, 150 >> 4);
    }
}
