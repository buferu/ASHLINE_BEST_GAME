//! Progression & the main arc — the five retransmitter towers.
//!
//! The main arc: locate, repair, and re-energize each of five towers. Each
//! tower has a position, a state (damaged → repairing → active), a region
//! unlock, and a restoration puzzle. Completing a tower alters the world
//! (weather, NPC access, radio) and grants progression. The [`TowerNetwork`]
//! tracks all towers and exposes the active relay set for fast travel.

use crate::engine::world::prng::Rng;

/// A tower's restoration state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TowerState {
    /// Not yet discovered.
    Unknown,
    /// Found but damaged (needs repair).
    Damaged,
    /// Currently being repaired (puzzle in progress).
    Repairing,
    /// Fully repaired and energized — relaying.
    Active,
}

/// The five retransmitter towers of the main arc. Each is unique.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tower {
    pub id: u8,
    pub name: &'static str,
    pub x: i32,
    pub y: i32,
    pub state: TowerState,
    /// Repair progress [0, 100].
    pub progress: u8,
    /// The region this tower unlocks (biome id, 0-5).
    pub region: u8,
    /// Storyline id this tower belongs to (0 = none, 1-3 = storylines).
    pub storyline: u8,
    /// The puzzle type for restoration.
    pub puzzle: PuzzleKind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PuzzleKind {
    /// Align signal relays in a sequence.
    AlignRelay,
    /// Decode a Braille oscilloscope pattern.
    DecodeSignal,
    /// Route power through a breaker grid.
    RoutePower,
    /// Calibrate frequency harmonics.
    Calibrate,
    /// Relay handshake (unique per tower).
    Handshake,
}

/// The tower network: owns the five towers and tracks progress.
pub struct TowerNetwork {
    pub towers: [Tower; 5],
}

impl TowerNetwork {
    /// Construct the five main-arc towers at deterministic world positions
    /// around the map.
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0x5EEDD000);
        let towers = [
            Tower { id: 1, name: "Northgate Relay", x: 0, y: 0, state: TowerState::Unknown, progress: 0, region: 0, storyline: 1, puzzle: PuzzleKind::AlignRelay },
            Tower { id: 2, name: "Eastfen Beacon", x: 0, y: 0, state: TowerState::Unknown, progress: 0, region: 1, storyline: 2, puzzle: PuzzleKind::DecodeSignal },
            Tower { id: 3, name: "Highcrag Repeater", x: 0, y: 0, state: TowerState::Unknown, progress: 0, region: 2, storyline: 3, puzzle: PuzzleKind::RoutePower },
            Tower { id: 4, name: "Westmoor Transmitter", x: 0, y: 0, state: TowerState::Unknown, progress: 0, region: 3, storyline: 1, puzzle: PuzzleKind::Calibrate },
            Tower { id: 5, name: "Deepwater Node", x: 0, y: 0, state: TowerState::Unknown, progress: 0, region: 4, storyline: 2, puzzle: PuzzleKind::Handshake },
        ];
        // Place towers at deterministic spread positions around the world.
        let centers = [(-200, -200), (200, -150), (-150, 200), (250, 180), (0, -280)];
        let mut towers = towers;
        for (t, (cx, cy)) in towers.iter_mut().zip(centers.iter()) {
            let ox = (rng.next_f64() * 40.0 - 20.0) as i32;
            let oy = (rng.next_f64() * 40.0 - 20.0) as i32;
            t.x = cx + ox;
            t.y = cy + oy;
        }
        TowerNetwork { towers }
    }

    /// Get a tower by id (1-5).
    pub fn get(&self, id: u8) -> Option<&Tower> {
        self.towers.iter().find(|t| t.id == id)
    }

    /// Get a mutable tower by id.
    pub fn get_mut(&mut self, id: u8) -> Option<&mut Tower> {
        self.towers.iter_mut().find(|t| t.id == id)
    }

    /// Discover a tower (mark it as Damaged once found).
    pub fn discover(&mut self, id: u8) -> bool {
        if let Some(t) = self.get_mut(id) {
            if t.state == TowerState::Unknown {
                t.state = TowerState::Damaged;
                return true;
            }
        }
        false
    }

    /// Begin repairing a tower (Damaged → Repairing).
    pub fn begin_repair(&mut self, id: u8) -> bool {
        if let Some(t) = self.get_mut(id) {
            if t.state == TowerState::Damaged {
                t.state = TowerState::Repairing;
                return true;
            }
        }
        false
    }

    /// Advance a tower's repair by `amount` progress points. Returns `true`
    /// if the tower became Active (completed).
    pub fn advance_repair(&mut self, id: u8, amount: u8) -> bool {
        if let Some(t) = self.get_mut(id) {
            if t.state == TowerState::Repairing {
                t.progress = (t.progress + amount).min(100);
                if t.progress >= 100 {
                    t.state = TowerState::Active;
                    return true;
                }
            }
        }
        false
    }

    /// The number of active towers.
    pub fn active_count(&self) -> u8 {
        self.towers.iter().filter(|t| t.state == TowerState::Active).count() as u8
    }

    /// Whether all five towers are active (win condition).
    pub fn all_active(&self) -> bool {
        self.active_count() == 5
    }

    /// The set of active tower ids (for fast travel / radio network).
    pub fn active_ids(&self) -> Vec<u8> {
        self.towers.iter().filter(|t| t.state == TowerState::Active).map(|t| t.id).collect()
    }

    /// Whether fast travel between active towers is available.
    pub fn fast_travel_available(&self) -> bool {
        self.active_count() >= 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructs_five_towers() {
        let net = TowerNetwork::new(123);
        assert_eq!(net.towers.len(), 5);
        assert_eq!(net.active_count(), 0);
        assert!(!net.all_active());
    }

    #[test]
    fn discover_marks_damaged() {
        let mut net = TowerNetwork::new(1);
        assert!(net.discover(1));
        assert_eq!(net.get(1).unwrap().state, TowerState::Damaged);
        assert!(!net.discover(1)); // already discovered
    }

    #[test]
    fn repair_flow() {
        let mut net = TowerNetwork::new(1);
        net.discover(2);
        assert!(net.begin_repair(2));
        assert_eq!(net.get(2).unwrap().state, TowerState::Repairing);
        assert!(!net.advance_repair(2, 50)); // not complete yet
        assert_eq!(net.get(2).unwrap().progress, 50);
        assert!(net.advance_repair(2, 60)); // completes
        assert_eq!(net.get(2).unwrap().state, TowerState::Active);
        assert_eq!(net.active_count(), 1);
    }

    #[test]
    fn all_active_triggers_win() {
        let mut net = TowerNetwork::new(1);
        for id in 1..=5 {
            net.discover(id);
            net.begin_repair(id);
            net.advance_repair(id, 100);
        }
        assert!(net.all_active());
        assert_eq!(net.active_ids().len(), 5);
    }

    #[test]
    fn fast_travel_needs_two_towers() {
        let mut net = TowerNetwork::new(1);
        assert!(!net.fast_travel_available());
        net.discover(1);
        net.begin_repair(1);
        net.advance_repair(1, 100);
        assert!(!net.fast_travel_available()); // only one
        net.discover(2);
        net.begin_repair(2);
        net.advance_repair(2, 100);
        assert!(net.fast_travel_available());
    }

    #[test]
    fn tower_positions_are_spread() {
        let net = TowerNetwork::new(99);
        // All towers should have distinct positions.
        let mut seen = std::collections::HashSet::new();
        for t in &net.towers {
            assert!(seen.insert((t.x, t.y)));
        }
    }
}
