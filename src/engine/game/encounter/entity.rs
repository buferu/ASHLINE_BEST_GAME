//! Entity — a single encounter object (NPC, animal, hazard, or resource).
//!
//! Each entity has a kind, position, state machine, and update behaviour.
//! Entity state is plain data (no `dyn` trait objects) so the update loop is
//! branchy but allocation-free and cache-friendly.

use crate::engine::world::biome::BiomeKind;

/// What an entity is. The kind drives its behaviour, AI, and rendering.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntityKind {
    /// A drifter / traveler NPC (patrols, can trade).
    Drifter,
    /// A guard NPC (patrols an area, hostile on sight at night).
    Guard,
    /// A cartographer NPC (stationary at a waypoint, sells maps).
    Cartographer,
    /// A trader NPC (travels a route, sells supplies).
    Trader,
    /// A wolf (predator: hunts, flees from larger threats).
    Wolf,
    /// A bear (apex predator: aggressive, slow).
    Bear,
    /// A deer (herbivore: flees from predators, grazes).
    Deer,
    /// A bird (ambient, flies away when approached).
    Bird,
    /// A campfire (static: warmth, light, safe zone, fuel).
    Campfire,
    /// A wreckage/salvage point (static resource: loot).
    Salvage,
}

impl EntityKind {
    /// Whether the entity is hostile toward the player by default.
    pub fn hostile(&self) -> bool {
        matches!(self, EntityKind::Wolf | EntityKind::Bear)
    }

    /// Whether the entity is an animal.
    pub fn is_animal(&self) -> bool {
        matches!(self, EntityKind::Wolf | EntityKind::Bear | EntityKind::Deer | EntityKind::Bird)
    }

    /// Whether the entity is a static world object (not mobile).
    pub fn is_static(&self) -> bool {
        matches!(self, EntityKind::Campfire | EntityKind::Salvage)
    }

    /// Whether the entity is mobile (has a patrol route and movement speed).
    pub fn is_mobile(&self) -> bool {
        !self.is_static() && !matches!(self, EntityKind::Cartographer)
    }
}

/// The behavioural state of an entity.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntityState {
    /// Idle: staying put, grazing, or observing.
    Idle,
    /// Moving along a patrol route or travel path.
    Patrol,
    /// Actively pursuing the player (predator hunt).
    Hunt,
    /// Fleeing from a threat (prey running from a predator/player).
    Flee,
    /// Engaging in an encounter (combat/stealth standoff).
    Encounter,
    /// Consumed / spent (e.g. a campfire with no fuel, salvage looted).
    Depleted,
}

/// A single encounter entity.
#[derive(Clone, Debug)]
pub struct Entity {
    pub kind: EntityKind,
    pub x: i32,
    pub y: i32,
    /// Facing angle (radians).
    pub facing: f32,
    pub state: EntityState,
    /// Patrol route: a ring of waypoints in world cells.
    pub route: Vec<(i32, i32)>,
    /// Index into the route for the current target.
    pub route_idx: usize,
    /// Health (for combat-capable entities; 0 = harmless/depleted).
    pub hp: i32,
    /// Whether the entity has noticed the player.
    pub alert: bool,
    /// The chunk this entity was spawned in.
    pub chunk: crate::engine::world::ChunkCoord,
    /// A deterministic per-entity seed (drives AI randomness).
    pub seed: u64,
    /// Aggro/detection radius in cells.
    pub detection_radius: i32,
    /// Movement speed in cells/sec.
    pub speed: f32,
}

impl Entity {
    pub fn new(kind: EntityKind, x: i32, y: i32, seed: u64) -> Self {
        let (speed, detection) = match kind {
            EntityKind::Wolf => (5.0, 8),
            EntityKind::Bear => (3.2, 10),
            EntityKind::Deer => (7.0, 12),
            EntityKind::Bird => (9.0, 14),
            EntityKind::Drifter => (3.0, 6),
            EntityKind::Guard => (3.5, 9),
            EntityKind::Cartographer => (0.0, 0),
            EntityKind::Trader => (2.5, 5),
            EntityKind::Campfire | EntityKind::Salvage => (0.0, 0),
        };
        Entity {
            kind,
            x,
            y,
            facing: 0.0,
            state: EntityState::Idle,
            route: Vec::new(),
            route_idx: 0,
            hp: 100,
            alert: false,
            chunk: crate::engine::world::ChunkCoord::new(x >> 4, y >> 4),
            seed,
            detection_radius: detection,
            speed,
        }
    }

    /// Build a patrol route around a center point with `n` waypoints.
    pub fn with_route(mut self, center_x: i32, center_y: i32, radius: i32, n: usize) -> Self {
        let mut rng = crate::engine::world::prng::Rng::new(self.seed ^ 0x5EED);
        self.route.reserve(n);
        for i in 0..n {
            let angle = (i as f64) * std::f64::consts::TAU / (n as f64) + rng.next_f64() * 0.3;
            let r = (radius as f64) * (0.6 + rng.next_f64() * 0.4);
            self.route.push((
                center_x + ((angle.cos() * r) as i32),
                center_y + ((angle.sin() * r) as i32),
            ));
        }
        if !self.route.is_empty() {
            self.route_idx = 0;
            self.state = EntityState::Patrol;
        }
        self
    }

    /// The current patrol target (if any).
    pub fn route_target(&self) -> Option<(i32, i32)> {
        self.route.get(self.route_idx).copied()
    }

    /// Advance the route index (called when the entity reaches its target).
    pub fn advance_route(&mut self) {
        if self.route.is_empty() {
            return;
        }
        self.route_idx = (self.route_idx + 1) % self.route.len();
    }

    /// Whether the entity is currently mobile.
    pub fn is_mobile(&self) -> bool {
        !self.kind.is_static() && self.speed > 0.0
    }
}

/// The biome-appropriate spawn weight for each entity kind. A weight of 0
/// means the entity does not spawn in that biome.
pub fn spawn_weight(kind: EntityKind, biome: BiomeKind) -> u32 {
    match (kind, biome) {
        (EntityKind::Wolf, BiomeKind::FogTaiga) => 3,
        (EntityKind::Wolf, BiomeKind::AlpineHighlands) => 2,
        (EntityKind::Bear, BiomeKind::FogTaiga) => 1,
        (EntityKind::Bear, BiomeKind::AlpineHighlands) => 2,
        (EntityKind::Deer, BiomeKind::FogTaiga) => 3,
        (EntityKind::Deer, BiomeKind::IndustrialValley) => 2,
        (EntityKind::Deer, BiomeKind::BogQuarry) => 2,
        (EntityKind::Bird, BiomeKind::Coast) => 2,
        (EntityKind::Bird, BiomeKind::FogTaiga) => 2,
        (EntityKind::Bird, BiomeKind::AlpineHighlands) => 1,
        (EntityKind::Drifter, BiomeKind::IndustrialValley) => 2,
        (EntityKind::Drifter, BiomeKind::FogTaiga) => 1,
        (EntityKind::Guard, BiomeKind::IndustrialValley) => 2,
        (EntityKind::Cartographer, BiomeKind::AlpineHighlands) => 1,
        (EntityKind::Cartographer, BiomeKind::IndustrialValley) => 1,
        (EntityKind::Trader, BiomeKind::Coast) => 1,
        (EntityKind::Trader, BiomeKind::FogTaiga) => 1,
        (EntityKind::Campfire, BiomeKind::FogTaiga) => 2,
        (EntityKind::Campfire, BiomeKind::IndustrialValley) => 2,
        (EntityKind::Campfire, BiomeKind::BogQuarry) => 1,
        (EntityKind::Salvage, BiomeKind::IndustrialValley) => 3,
        (EntityKind::Salvage, BiomeKind::BogQuarry) => 2,
        (EntityKind::Salvage, BiomeKind::Coast) => 2,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_properties() {
        assert!(EntityKind::Wolf.hostile());
        assert!(!EntityKind::Deer.hostile());
        assert!(EntityKind::Bear.is_animal());
        assert!(!EntityKind::Drifter.is_animal());
        assert!(EntityKind::Campfire.is_static());
        assert!(!EntityKind::Wolf.is_static());
    }

    #[test]
    fn route_builds_waypoints() {
        let e = Entity::new(EntityKind::Drifter, 0, 0, 5)
            .with_route(50, 50, 10, 4);
        assert_eq!(e.route.len(), 4);
        assert_eq!(e.state, EntityState::Patrol);
        assert!(e.route_target().is_some());
    }

    #[test]
    fn advance_wraps_route() {
        let mut e = Entity::new(EntityKind::Guard, 0, 0, 9)
            .with_route(10, 10, 5, 3);
        let t0 = e.route_target();
        e.advance_route();
        e.advance_route();
        e.advance_route();
        assert_eq!(e.route_target(), t0);
    }

    #[test]
    fn spawn_weights_are_zero_for_wrong_biome() {
        // Wolves don't spawn on the coast.
        assert_eq!(spawn_weight(EntityKind::Wolf, BiomeKind::Coast), 0);
        // Deer don't spawn in alpine highlands (too high).
        assert_eq!(spawn_weight(EntityKind::Deer, BiomeKind::AlpineHighlands), 0);
    }
}
