//! Progression gates — abilities unlocked by towers that open previously
//! inaccessible regions and enable the win condition.
//!
//! Each gate is tied to a tower (or set of towers). A gate is "unlocked" when
//! its required towers are active. Gates gate traversal, abilities, and the
//! ending. The [`GateSystem`] is queried by the game to determine whether the
//! player can enter a region, use an ability, or trigger the ending.

use crate::engine::game::progression::{TowerNetwork, TowerState};

/// An ability or region unlocked by progression.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gate {
    /// Long-range radio (needs 1 active tower).
    LongRangeRadio,
    /// Tower-to-tower fast travel (needs 2 active towers).
    FastTravel,
    /// Access to the Alpine Highlands region (needs tower 3).
    AlpineAccess,
    /// Access to the Deepwater region (needs tower 5).
    DeepwaterAccess,
    /// The ending sequence (needs all 5 towers).
    Ending,
}

impl Gate {
    /// The tower id(s) required to unlock this gate.
    pub fn required_towers(&self) -> &'static [u8] {
        match self {
            Gate::LongRangeRadio => &[1],
            Gate::FastTravel => &[1, 2],
            Gate::AlpineAccess => &[3],
            Gate::DeepwaterAccess => &[5],
            Gate::Ending => &[1, 2, 3, 4, 5],
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Gate::LongRangeRadio => "long-range radio",
            Gate::FastTravel => "tower fast-travel",
            Gate::AlpineAccess => "alpine highlands access",
            Gate::DeepwaterAccess => "deepwater access",
            Gate::Ending => "the ending",
        }
    }
}

/// The gate system: queries whether gates are unlocked given the tower network.
pub struct GateSystem;

impl GateSystem {
    /// Whether a gate is currently unlocked.
    pub fn is_unlocked(gate: Gate, towers: &TowerNetwork) -> bool {
        gate.required_towers().iter().all(|&id| {
            towers
                .get(id)
                .map(|t| t.state == TowerState::Active)
                .unwrap_or(false)
        })
    }

    /// The set of all gates currently unlocked.
    pub fn unlocked(towers: &TowerNetwork) -> Vec<Gate> {
        [
            Gate::LongRangeRadio,
            Gate::FastTravel,
            Gate::AlpineAccess,
            Gate::DeepwaterAccess,
            Gate::Ending,
        ]
        .into_iter()
        .filter(|&g| Self::is_unlocked(g, towers))
        .collect()
    }

    /// Whether the ending is available (win condition).
    pub fn ending_available(towers: &TowerNetwork) -> bool {
        Self::is_unlocked(Gate::Ending, towers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::game::progression::TowerNetwork;

    fn network_with_active(ids: &[u8]) -> TowerNetwork {
        let mut net = TowerNetwork::new(1);
        for id in ids {
            net.discover(*id);
            net.begin_repair(*id);
            net.advance_repair(*id, 100);
        }
        net
    }

    #[test]
    fn long_range_radio_needs_one_tower() {
        let net = network_with_active(&[1]);
        assert!(GateSystem::is_unlocked(Gate::LongRangeRadio, &net));
        assert!(!GateSystem::is_unlocked(Gate::FastTravel, &net));
    }

    #[test]
    fn fast_travel_needs_two_towers() {
        let net = network_with_active(&[1, 2]);
        assert!(GateSystem::is_unlocked(Gate::FastTravel, &net));
        let net1 = network_with_active(&[1]);
        assert!(!GateSystem::is_unlocked(Gate::FastTravel, &net1));
    }

    #[test]
    fn alpine_needs_tower_three() {
        let net = network_with_active(&[3]);
        assert!(GateSystem::is_unlocked(Gate::AlpineAccess, &net));
        let net_wrong = network_with_active(&[1]);
        assert!(!GateSystem::is_unlocked(Gate::AlpineAccess, &net_wrong));
    }

    #[test]
    fn deepwater_needs_tower_five() {
        let net = network_with_active(&[5]);
        assert!(GateSystem::is_unlocked(Gate::DeepwaterAccess, &net));
    }

    #[test]
    fn ending_needs_all_towers() {
        let net = network_with_active(&[1, 2, 3, 4, 5]);
        assert!(GateSystem::ending_available(&net));
        let net_partial = network_with_active(&[1, 2, 3, 4]);
        assert!(!GateSystem::ending_available(&net_partial));
    }

    #[test]
    fn unlocked_list_reflects_progress() {
        let net = network_with_active(&[1, 2, 3]);
        let unlocked = GateSystem::unlocked(&net);
        assert!(unlocked.contains(&Gate::LongRangeRadio));
        assert!(unlocked.contains(&Gate::FastTravel));
        assert!(unlocked.contains(&Gate::AlpineAccess));
        assert!(!unlocked.contains(&Gate::DeepwaterAccess));
        assert!(!unlocked.contains(&Gate::Ending));
    }
}
