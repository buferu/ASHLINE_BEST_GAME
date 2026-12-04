//! Game systems — player state, survival mechanics, and the game state that
//! ties world + renderer + input together.
//!
//! The player is a point with facing/velocity that moves over the generated
//! world. Survival systems (warmth, stamina, provisions, battery, health) are
//! soft and earned — recovery is gated on clearing threats, not a regenerating
//! health bar in combat. All update in a fixed timestep with zero hot-loop
//! allocations.

pub mod app;
pub mod dialogue;
pub mod encounter;
pub mod gates;
pub mod progression;
pub mod player;
pub mod stealth;
pub mod survival;
pub mod storyline;
pub mod tower_puzzle;
pub mod trader;
pub mod traversal;
pub mod weather;
pub mod radio;
pub mod map;
pub mod audio;
pub mod save;
pub mod anim;
pub mod codex;

pub use app::GameApp;
pub use dialogue::{DialogueSession, DialogueTree};
pub use encounter::{EncounterManager, Entity, EntityKind, EntityState};
pub use gates::{Gate, GateSystem};
pub use player::Player;
pub use progression::{Tower, TowerNetwork, TowerState};
pub use stealth::{StealthPosture, StealthState};
pub use storyline::{StoryBeat, StorylineId, StorylineTracker};
pub use survival::Survival;
pub use tower_puzzle::TowerPuzzle;
pub use trader::{Quest, QuestLog, Trader};
pub use traversal::{FastTravel, RailDredge, Rowboat, Traversal, TraversalMode};
pub use weather::{Lighting, Weather, WeatherKind};
pub use radio::{RadioSignal, RadioTuner, SignalKind};
pub use map::{Cartographer, ExpeditionNote, Waypoint};
pub use audio::{AudioMixer, Bus, MusicEngine, SoundEngine, SoundKind, SoundParams};
pub use save::{SaveError, SaveMeta, SavePayload, SaveStore, SlotId};
pub use anim::{Animator, fire_glyph, light_glyph, water_glyph, weather_particle_count, wind_glyph};
pub use codex::{Codex, CodexEntry};

/// The top-level game state, owned by the main loop.
pub struct GameState {
    pub player: Player,
    pub survival: Survival,
    pub world_seed: u64,
}

impl GameState {
    pub fn new(world_seed: u64, start_x: i32, start_y: i32) -> Self {
        GameState {
            player: Player::new(start_x, start_y),
            survival: Survival::new(),
            world_seed,
        }
    }
}
