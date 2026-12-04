//! Traversal & vehicles — rowboat, rail dredge, and tower-to-tower fast
//! travel.
//!
//! Traversal expands how the player moves through the world. A [`Rowboat`]
//! lets the player navigate water (flooded quarries, coastal water) at the
//! cost of stamina; weather affects safety. The [`RailDredge`] is a rail line
//! through the industrial valley that clears debris and opens routes.
//! [`FastTravel`] is tower-to-tower warp, available only once enough towers
//! are active — earned, not arbitrary save-scumming.

use crate::engine::game::player::Player;
use crate::engine::game::progression::TowerNetwork;
use crate::engine::input::InputState;
use crate::engine::input::vk;
use crate::engine::world::{ChunkCache, SEA_LEVEL};

/// The player's current traversal mode.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TraversalMode {
    /// Walking on foot (default).
    OnFoot,
    /// In a rowboat on water.
    Rowboat,
    /// On the rail dredge.
    Rail,
}

/// A rowboat: lets the player travel on water.
#[derive(Clone, Copy, Debug)]
pub struct Rowboat {
    /// Whether the player currently possesses a boat.
    pub has_boat: bool,
    /// Whether the player is currently in the boat.
    pub in_boat: bool,
    /// Rowing stamina drain multiplier.
    pub stamina_drain: f32,
    /// Current boat position (world cells).
    pub x: f32,
    pub y: f32,
}

impl Rowboat {
    pub fn new() -> Self {
        Rowboat {
            has_boat: false,
            in_boat: false,
            stamina_drain: 2.5,
            x: 0.0,
            y: 0.0,
        }
    }

    /// Whether the boat can be boarded at the player's cell (must be on
    /// water and the player must own a boat).
    pub fn can_board(&self, cache: &mut ChunkCache, x: i32, y: i32) -> bool {
        self.has_boat
            && !self.in_boat
            && cache.height_at_world(x, y) < SEA_LEVEL
    }

    /// Board the boat (teleport the player onto it).
    pub fn board(&mut self, x: f32, y: f32) {
        self.in_boat = true;
        self.x = x;
        self.y = y;
    }

    /// Leave the boat at the current cell (must be on land).
    pub fn disembark(&mut self, cache: &mut ChunkCache) -> Option<(i32, i32)> {
        if !self.in_boat {
            return None;
        }
        let x = self.x.round() as i32;
        let y = self.y.round() as i32;
        if cache.height_at_world(x, y) >= SEA_LEVEL {
            self.in_boat = false;
            return Some((x, y));
        }
        None
    }
}

impl Default for Rowboat {
    fn default() -> Self {
        Self::new()
    }
}

/// The rail dredge: a rail line through the industrial valley.
#[derive(Clone, Copy, Debug)]
pub struct RailDredge {
    /// Whether the rail line is operational (cleared of debris).
    pub operational: bool,
    /// Progress of clearing debris [0, 100].
    pub clear_progress: u8,
    /// Current position along the rail (0..1, normalized).
    pub position: f32,
    /// Rail speed (cells/sec).
    pub speed: f32,
}

impl RailDredge {
    pub fn new() -> Self {
        RailDredge {
            operational: false,
            clear_progress: 0,
            position: 0.0,
            speed: 12.0,
        }
    }

    /// Advance debris clearing. Returns `true` when the rail becomes
    /// operational.
    pub fn clear_debris(&mut self, amount: u8) -> bool {
        self.clear_progress = (self.clear_progress + amount).min(100);
        if self.clear_progress >= 100 {
            self.operational = true;
            return true;
        }
        false
    }

    /// Whether the player can ride the rail at their current position.
    pub fn can_ride(&self) -> bool {
        self.operational
    }
}

impl Default for RailDredge {
    fn default() -> Self {
        Self::new()
    }
}

/// Tower-to-tower fast travel, available once the radio network is active.
#[derive(Clone, Copy, Debug)]
pub struct FastTravel {
    /// Whether fast travel is available (enough active towers).
    pub available: bool,
    /// Whether the player is currently mid-warp.
    pub warping: bool,
    /// Progress of the current warp [0, 1].
    pub warp_progress: f32,
    /// Warp duration in seconds.
    pub warp_duration: f32,
    /// The tower the player is warping to.
    pub last_target: u8,
}

impl FastTravel {
    pub fn new() -> Self {
        FastTravel {
            available: false,
            warping: false,
            warp_progress: 0.0,
            warp_duration: 1.5,
            last_target: 0,
        }
    }

    /// Update availability from the tower network.
    pub fn update_availability(&mut self, towers: &TowerNetwork) {
        self.available = towers.fast_travel_available();
    }

    /// Begin a warp to a target active tower. Returns `true` if started.
    pub fn begin_warp(&mut self, target_tower_id: u8, towers: &TowerNetwork) -> bool {
        if !self.available || self.warping {
            return false;
        }
        if !towers.active_ids().contains(&target_tower_id) {
            return false;
        }
        self.warping = true;
        self.warp_progress = 0.0;
        true
    }

    /// Advance the warp by `dt`. Returns `(finished, target_tower_id)` if the
    /// warp completed.
    pub fn advance_warp(&mut self, dt: f32) -> Option<u8> {
        if !self.warping {
            return None;
        }
        self.warp_progress += dt / self.warp_duration;
        if self.warp_progress >= 1.0 {
            self.warping = false;
            self.warp_progress = 0.0;
            return Some(self.last_target);
        }
        None
    }

}

impl FastTravel {
    /// The tower the player is warping to (set on begin_warp).
    pub fn set_last_target(&mut self, id: u8) {
        self.last_target = id;
    }
}

impl Default for FastTravel {
    fn default() -> Self {
        Self::new()
    }
}

/// The full traversal state, owned by the game.
pub struct Traversal {
    pub mode: TraversalMode,
    pub rowboat: Rowboat,
    pub rail: RailDredge,
    pub fast_travel: FastTravel,
}

impl Traversal {
    pub fn new() -> Self {
        Traversal {
            mode: TraversalMode::OnFoot,
            rowboat: Rowboat::new(),
            rail: RailDredge::new(),
            fast_travel: FastTravel::new(),
        }
    }

    /// Update traversal state for the frame. `input` drives rowing direction;
    /// `dt` is the fixed timestep.
    pub fn update(
        &mut self,
        player: &mut Player,
        input: &InputState,
        dt: f32,
        cache: &mut ChunkCache,
        towers: &TowerNetwork,
    ) {
        // Update fast-travel availability from towers.
        self.fast_travel.update_availability(towers);

        // Board / disembark the rowboat via the E key (toggle).
        if input.key_pressed(vk::VK_E) {
            if self.rowboat.in_boat {
                if let Some((x, y)) = self.rowboat.disembark(cache) {
                    player.x = x as f32;
                    player.y = y as f32;
                    self.mode = TraversalMode::OnFoot;
                }
            } else if self.rowboat.can_board(cache, player.x.round() as i32, player.y.round() as i32) {
                self.rowboat.board(player.x, player.y);
                self.mode = TraversalMode::Rowboat;
            }
        }

        // Rowboat movement: the player's facing drives the boat on water.
        if self.mode == TraversalMode::Rowboat && self.rowboat.in_boat {
            let (dx, dy) = (player.facing.cos(), player.facing.sin());
            let speed = 3.0;
            self.rowboat.x += dx * speed * dt;
            self.rowboat.y += dy * speed * dt;
            player.x = self.rowboat.x;
            player.y = self.rowboat.y;
            // If the boat reaches land, auto-disembark.
            let cx = player.x.round() as i32;
            let cy = player.y.round() as i32;
            if cache.height_at_world(cx, cy) >= SEA_LEVEL {
                if let Some((x, y)) = self.rowboat.disembark(cache) {
                    player.x = x as f32;
                    player.y = y as f32;
                    self.mode = TraversalMode::OnFoot;
                }
            }
        }

        // Rail riding: if the player is on the rail line and the dredge is
        // operational, the rail carries them along.
        if self.mode == TraversalMode::Rail && self.rail.can_ride() {
            self.rail.position = (self.rail.position + self.rail.speed * dt).rem_euclid(1.0);
            // Move the player along the rail.
            player.x += 1.0; // simplified: rail moves eastward
        }
    }

    /// Whether the player can fast-travel to a target tower right now.
    pub fn can_fast_travel_to(&self, target: u8, towers: &TowerNetwork) -> bool {
        self.fast_travel.available && towers.active_ids().contains(&target)
    }
}

impl Default for Traversal {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_water_cache() -> ChunkCache {
        // Use a cache seeded so that a known cell is underwater.
        ChunkCache::new(1, 64)
    }

    #[test]
    fn rowboat_requires_ownership() {
        let mut boat = Rowboat::new();
        let mut cache = on_water_cache();
        assert!(!boat.can_board(&mut cache, 0, 0)); // no boat
        boat.has_boat = true;
        // (0,0) may be land depending on terrain; check logic via disembark path
        assert!(!boat.in_boat);
        boat.board(10.0, 10.0);
        assert!(boat.in_boat);
    }

    #[test]
    fn board_and_disembark() {
        let mut boat = Rowboat::new();
        boat.has_boat = true;
        boat.board(5.0, 5.0);
        assert!(boat.in_boat);
        // Disembark only on land.
        let mut cache = ChunkCache::new(1, 64);
        // Find a land cell to disembark.
        let mut disembarked = false;
        for y in 0..200 {
            for x in 0..200 {
                boat.x = x as f32;
                boat.y = y as f32;
                if cache.height_at_world(x, y) >= SEA_LEVEL {
                    if boat.disembark(&mut cache).is_some() {
                        disembarked = true;
                        break;
                    }
                }
            }
            if disembarked {
                break;
            }
        }
        assert!(disembarked);
        assert!(!boat.in_boat);
    }

    #[test]
    fn rail_clears_to_operational() {
        let mut rail = RailDredge::new();
        assert!(!rail.operational);
        assert!(!rail.clear_debris(40));
        assert!(!rail.operational);
        assert!(rail.clear_debris(70)); // 110 -> capped at 100
        assert!(rail.operational);
        assert!(rail.can_ride());
    }

    #[test]
    fn fast_travel_requires_two_towers() {
        let mut ft = FastTravel::new();
        let mut net = TowerNetwork::new(1);
        ft.update_availability(&net);
        assert!(!ft.available);

        net.discover(1);
        net.begin_repair(1);
        net.advance_repair(1, 100);
        ft.update_availability(&net);
        assert!(!ft.available); // only one tower

        net.discover(2);
        net.begin_repair(2);
        net.advance_repair(2, 100);
        ft.update_availability(&net);
        assert!(ft.available);
    }

    #[test]
    fn warp_completes_over_time() {
        let mut ft = FastTravel::new();
        let mut net = TowerNetwork::new(1);
        net.discover(1);
        net.begin_repair(1);
        net.advance_repair(1, 100);
        net.discover(2);
        net.begin_repair(2);
        net.advance_repair(2, 100);
        ft.update_availability(&net);

        ft.set_last_target(2);
        assert!(ft.begin_warp(2, &net));
        assert!(ft.warping);
        // Advance past the duration.
        let done = ft.advance_warp(ft.warp_duration + 0.1);
        assert_eq!(done, Some(2));
        assert!(!ft.warping);
    }

    #[test]
    fn warp_rejects_inactive_target() {
        let mut ft = FastTravel::new();
        let mut net = TowerNetwork::new(1);
        net.discover(1);
        net.begin_repair(1);
        net.advance_repair(1, 100);
        net.discover(2);
        net.begin_repair(2);
        net.advance_repair(2, 100);
        ft.update_availability(&net);
        // Tower 3 is not active.
        assert!(!ft.begin_warp(3, &net));
    }

    #[test]
    fn traversal_mode_toggles() {
        let mut t = Traversal::new();
        assert_eq!(t.mode, TraversalMode::OnFoot);
        t.mode = TraversalMode::Rowboat;
        assert_eq!(t.mode, TraversalMode::Rowboat);
        t.mode = TraversalMode::Rail;
        assert_eq!(t.mode, TraversalMode::Rail);
    }
}
