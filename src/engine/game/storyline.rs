//! Storylines — the three narrative arcs that converge on the five towers.
//!
//! (a) the cartographer's atlas, (b) the radio operator's log, (c) the
//! valley's forgotten archive. Each storyline is a sequence of story beats
//! (keyed by tower/quest completion). The [`StorylineTracker`] tracks
//! progress per storyline and exposes the next available beat. Beats unlock
//! as the player completes towers and quests.

use crate::engine::game::progression::TowerNetwork;
use crate::engine::game::trader::QuestLog;

/// Which storyline a beat belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StorylineId {
    /// (a) the cartographer's atlas.
    Cartographer,
    /// (b) the radio operator's log.
    RadioOperator,
    /// (c) the valley's forgotten archive.
    ForgottenArchive,
}

impl StorylineId {
    pub fn name(&self) -> &'static str {
        match self {
            StorylineId::Cartographer => "the cartographer's atlas",
            StorylineId::RadioOperator => "the radio operator's log",
            StorylineId::ForgottenArchive => "the valley's forgotten archive",
        }
    }
}

/// A single story beat: a title, body text, and the trigger that unlocks it.
#[derive(Clone, Debug)]
pub struct StoryBeat {
    pub storyline: StorylineId,
    pub title: &'static str,
    pub body: &'static str,
    /// The trigger that unlocks this beat.
    pub trigger: BeatTrigger,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BeatTrigger {
    /// Unlocks when the specified tower becomes active.
    TowerActive(u8),
    /// Unlocks when the specified number of towers are active.
    TowerCount(u8),
    /// Unlocks when a quest with this id completes.
    QuestComplete(u32),
    /// Unlocks at the start (always available).
    Start,
}

/// The full story: a list of beats across all three storylines.
pub struct Story {
    pub beats: Vec<StoryBeat>,
}

impl Story {
    /// Construct the default story: three storylines, each with beats tied to
    /// tower progression.
    pub fn new() -> Self {
        let beats = vec![
            // --- Cartographer's atlas (storyline 1, towers 1 & 4) ---
            StoryBeat { storyline: StorylineId::Cartographer, title: "A map half-remembered", body: "You sketch the terrain from memory. The atlas is incomplete without the relays.", trigger: BeatTrigger::Start },
            StoryBeat { storyline: StorylineId::Cartographer, title: "The Northgate marker", body: "Northgate Relay rises on the horizon. Its beacon will let you map the north.", trigger: BeatTrigger::TowerActive(1) },
            StoryBeat { storyline: StorylineId::Cartographer, title: "The western chart", body: "Westmoor Transmitter hums to life. The atlas gains the western valley.", trigger: BeatTrigger::TowerActive(4) },
            StoryBeat { storyline: StorylineId::Cartographer, title: "A complete atlas", body: "With the relays lit, the atlas resolves. Every region is now charted.", trigger: BeatTrigger::TowerCount(5) },

            // --- Radio operator's log (storyline 2, towers 2 & 5) ---
            StoryBeat { storyline: StorylineId::RadioOperator, title: "Static on the air", body: "A half-heard transmission cuts through the static. Someone is calling.", trigger: BeatTrigger::Start },
            StoryBeat { storyline: StorylineId::RadioOperator, title: "Eastfen clears", body: "Eastfen Beacon relays a clean signal. The operator's log begins to decode.", trigger: BeatTrigger::TowerActive(2) },
            StoryBeat { storyline: StorylineId::RadioOperator, title: "The deepwater voice", body: "Deepwater Node answers. The operator's final log comes through, clear and calm.", trigger: BeatTrigger::TowerActive(5) },
            StoryBeat { storyline: StorylineId::RadioOperator, title: "The network speaks", body: "All relays online. The radio network links the whole meridian.", trigger: BeatTrigger::TowerCount(5) },

            // --- Forgotten archive (storyline 3, tower 3) ---
            StoryBeat { storyline: StorylineId::ForgottenArchive, title: "Rumors of a vault", body: "Drifters speak of a valley archive, sealed since the fall.", trigger: BeatTrigger::Start },
            StoryBeat { storyline: StorylineId::ForgottenArchive, title: "Highcrag opens", body: "Highcrag Repeater is energized. The archive's vault door, driven by its relay, creaks open.", trigger: BeatTrigger::TowerActive(3) },
            StoryBeat { storyline: StorylineId::ForgottenArchive, title: "The valley remembers", body: "The archive's records restore the valley's memory. The meridian is whole again.", trigger: BeatTrigger::TowerCount(5) },
        ];
        Story { beats }
    }
}

impl Default for Story {
    fn default() -> Self {
        Self::new()
    }
}

/// Tracks which story beats have been revealed.
pub struct StorylineTracker {
    story: Story,
    revealed: Vec<bool>,
}

impl StorylineTracker {
    pub fn new() -> Self {
        let story = Story::new();
        let revealed = vec![false; story.beats.len()];
        StorylineTracker { story, revealed }
    }

    /// Reveal all beats whose triggers are currently satisfied by the tower
    /// network and quest log. Returns the titles of newly revealed beats.
    pub fn reveal(&mut self, towers: &TowerNetwork, quests: &QuestLog) -> Vec<&'static str> {
        let mut newly = Vec::new();
        for (i, beat) in self.story.beats.iter().enumerate() {
            if self.revealed[i] {
                continue;
            }
            if self.trigger_satisfied(beat.trigger, towers, quests) {
                self.revealed[i] = true;
                newly.push(beat.title);
            }
        }
        newly
    }

    fn trigger_satisfied(&self, trigger: BeatTrigger, towers: &TowerNetwork, quests: &QuestLog) -> bool {
        match trigger {
            BeatTrigger::Start => true,
            BeatTrigger::TowerActive(id) => towers.get(id).map(|t| t.state == crate::engine::game::progression::TowerState::Active).unwrap_or(false),
            BeatTrigger::TowerCount(n) => towers.active_count() >= n,
            BeatTrigger::QuestComplete(id) => quests.quests.iter().any(|q| q.id == id && q.completed),
        }
    }

    /// The beats revealed for a given storyline (in order).
    pub fn revealed_for(&self, storyline: StorylineId) -> Vec<&StoryBeat> {
        self.story
            .beats
            .iter()
            .zip(&self.revealed)
            .filter(|(b, r)| **r && b.storyline == storyline)
            .map(|(b, _)| b)
            .collect()
    }

    /// The most recently revealed beat for a storyline.
    pub fn latest(&self, storyline: StorylineId) -> Option<&StoryBeat> {
        self.revealed_for(storyline).last().copied()
    }

    /// Whether a storyline is complete (its final beat revealed).
    pub fn storyline_complete(&self, storyline: StorylineId) -> bool {
        self.story
            .beats
            .iter()
            .filter(|b| b.storyline == storyline)
            .all(|b| {
                let idx = self.story.beats.iter().position(|x| x.title == b.title).unwrap();
                self.revealed[idx]
            })
    }

    pub fn total_revealed(&self) -> usize {
        self.revealed.iter().filter(|&&r| r).count()
    }
}

impl Default for StorylineTracker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::game::progression::{PuzzleKind, TowerNetwork};

    fn active_network(seed: u64) -> TowerNetwork {
        let mut net = TowerNetwork::new(seed);
        for id in 1..=5 {
            net.discover(id);
            net.begin_repair(id);
            net.advance_repair(id, 100);
        }
        net
    }

    #[test]
    fn start_beats_revealed_immediately() {
        let mut t = StorylineTracker::new();
        let net = TowerNetwork::new(1);
        let newly = t.reveal(&net, &QuestLog::new());
        // Three Start beats (one per storyline).
        assert_eq!(newly.len(), 3);
    }

    #[test]
    fn tower_beats_reveal_on_activation() {
        let mut t = StorylineTracker::new();
        let mut net = TowerNetwork::new(1);
        net.discover(1);
        net.begin_repair(1);
        net.advance_repair(1, 100);
        let newly = t.reveal(&net, &QuestLog::new());
        assert!(newly.iter().any(|&n| n == "The Northgate marker"));
        assert!(!newly.iter().any(|&n| n == "The western chart")); // tower 4 not active
    }

    #[test]
    fn all_beats_reveal_when_all_towers_active() {
        let mut t = StorylineTracker::new();
        let net = active_network(1);
        t.reveal(&net, &QuestLog::new());
        assert_eq!(t.total_revealed(), t.story.beats.len());
        // All three storylines complete.
        assert!(t.storyline_complete(StorylineId::Cartographer));
        assert!(t.storyline_complete(StorylineId::RadioOperator));
        assert!(t.storyline_complete(StorylineId::ForgottenArchive));
    }

    #[test]
    fn latest_beat_per_storyline() {
        let mut t = StorylineTracker::new();
        let net = active_network(1);
        t.reveal(&net, &QuestLog::new());
        let latest = t.latest(StorylineId::Cartographer).unwrap();
        assert_eq!(latest.title, "A complete atlas");
    }

    #[test]
    fn storyline_names() {
        assert_eq!(StorylineId::Cartographer.name(), "the cartographer's atlas");
        assert_eq!(StorylineId::RadioOperator.name(), "the radio operator's log");
        assert_eq!(StorylineId::ForgottenArchive.name(), "the valley's forgotten archive");
    }
}
