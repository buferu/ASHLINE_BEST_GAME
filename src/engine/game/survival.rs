//! Survival systems — warmth, stamina, provisions, battery, health.
//!
//! Soft survival: these are gated and earned, not a regenerating combat bar.
//! Recovery (health) only happens when threats are cleared. Each system has
//! tiers with mechanical and visual effects. All update in a fixed timestep
//! with no hot-loop allocation.

use crate::engine::world::biome::BiomeKind;

/// A scalar vital in [0, 100].
#[derive(Clone, Copy)]
pub struct Vital {
    pub value: i32,
    /// Current delta per second (drain or regen).
    pub rate: f32,
}

impl Vital {
    pub fn new(value: i32) -> Self {
        Vital { value: value.clamp(0, 100), rate: 0.0 }
    }

    pub fn set(&mut self, v: i32) {
        self.value = v.clamp(0, 100);
    }

    pub fn clamp(&mut self) {
        self.value = self.value.clamp(0, 100);
    }
}

/// The full survival state.
pub struct Survival {
    /// Warmth: drops in cold biomes, rises near campfires/in shelter.
    pub warmth: Vital,
    /// Stamina: gates sprint/climb; regenerates at rest.
    pub stamina: Vital,
    /// Provisions: consumed over time and activity; foraged/hunted.
    pub provisions: Vital,
    /// Battery: powers flashlight and radio.
    pub battery: Vital,
    /// Health: recovers only when threats are cleared.
    pub health: Vital,

    /// Current weather severity in [0, 1] (affects warmth drain, visibility).
    pub weather_severity: f32,
    /// Current biome temperature in [0, 1] (from the cell under the player).
    pub ambient_temp: f32,
    /// Whether a campfire is active nearby.
    pub near_campfire: bool,
    /// Whether the player is in a shelter.
    pub in_shelter: bool,
    /// Whether a threat is currently active (blocks health regen).
    pub threat_active: bool,
}

impl Survival {
    pub fn new() -> Self {
        Survival {
            warmth: Vital::new(80),
            stamina: Vital::new(100),
            provisions: Vital::new(70),
            battery: Vital::new(100),
            health: Vital::new(100),
            weather_severity: 0.0,
            ambient_temp: 0.5,
            near_campfire: false,
            in_shelter: false,
            threat_active: false,
        }
    }

    /// Update all vitals over `dt` seconds. `sprinting`/`climbing` increase
    /// stamina drain; `moving` increases provisions drain.
    pub fn update(&mut self, dt: f32, biome: BiomeKind, moving: bool, sprinting: bool, climbing: bool) {
        // --- Warmth ---
        // Base drain from ambient temperature + weather + biome harshness.
        let biome_harshness = match biome {
            BiomeKind::AlpineHighlands => 1.4,
            BiomeKind::FogTaiga => 1.2,
            BiomeKind::Coast => 1.1,
            BiomeKind::BogQuarry => 1.0,
            BiomeKind::IndustrialValley => 0.9,
            BiomeKind::DeepWater => 1.3,
        };
        let temp_factor = 1.0 - self.ambient_temp; // cold biomes => higher drain
        let warmth_drain = (0.8 + temp_factor * 2.0 + self.weather_severity * 1.5) * biome_harshness
            - if self.near_campfire { 4.0 } else { 0.0 }
            - if self.in_shelter { 1.5 } else { 0.0 };
        self.warmth.rate = -warmth_drain;
        self.warmth.set(self.warmth.value - (warmth_drain * dt) as i32);

        // --- Stamina ---
        let stamina_drain = if sprinting { 14.0 } else if climbing { 9.0 } else if moving { 1.5 } else { 0.0 };
        let stamina_regen = if !moving && !sprinting && !climbing { 6.0 } else { 0.0 };
        self.stamina.rate = stamina_regen - stamina_drain;
        self.stamina.set(self.stamina.value + ((stamina_regen - stamina_drain) * dt) as i32);

        // --- Provisions ---
        let provisions_drain = if moving { 1.2 } else { 0.4 } + if sprinting { 1.0 } else { 0.0 };
        self.provisions.rate = -provisions_drain;
        self.provisions.set(self.provisions.value - (provisions_drain * dt) as i32);

        // --- Battery ---
        // Drains slowly always; faster with flashlight/radio on (set by game).
        self.battery.rate = -0.6;
        self.battery.set(self.battery.value - (0.6 * dt) as i32);

        // --- Health ---
        // Regenerates only when no threat and warmth/provisions are not in
        // the danger zone. Starvation/hypothermia drain health.
        let mut health_rate = 0.0f32;
        if !self.threat_active {
            health_rate += 2.0; // base regen
        }
        if self.warmth.value < 20 {
            health_rate -= 4.0; // hypothermia
        }
        if self.provisions.value < 10 {
            health_rate -= 3.0; // starvation
        }
        self.health.rate = health_rate;
        self.health.set(self.health.value + (health_rate * dt) as i32);
    }

    /// Whether the player can sprint (stamina must be above threshold).
    pub fn can_sprint(&self) -> bool {
        self.stamina.value > 15
    }

    /// Whether the player can climb.
    pub fn can_climb(&self) -> bool {
        self.stamina.value > 10
    }

    /// Whether the player is in a danger state (any vital critical).
    pub fn in_danger(&self) -> bool {
        self.warmth.value < 20 || self.provisions.value < 10 || self.health.value < 25
    }
}

impl Default for Survival {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warmth_drains_in_cold() {
        let mut s = Survival::new();
        s.ambient_temp = 0.1; // cold
        s.update(1.0, BiomeKind::FogTaiga, false, false, false);
        assert!(s.warmth.value < 80);
    }

    #[test]
    fn warmth_rises_at_campfire() {
        let mut s = Survival::new();
        s.ambient_temp = 0.1;
        s.near_campfire = true;
        s.update(1.0, BiomeKind::FogTaiga, false, false, false);
        // campfire bonus should offset the cold drain
        assert!(s.warmth.value >= 75);
    }

    #[test]
    fn stamina_regen_at_rest() {
        let mut s = Survival::new();
        s.stamina.set(30);
        s.update(1.0, BiomeKind::FogTaiga, false, false, false);
        assert!(s.stamina.value > 30);
    }

    #[test]
    fn stamina_drain_on_sprint() {
        let mut s = Survival::new();
        s.update(1.0, BiomeKind::FogTaiga, true, true, false);
        assert!(s.stamina.value < 100);
    }

    #[test]
    fn health_blocked_by_threat() {
        let mut s = Survival::new();
        s.health.set(50);
        s.threat_active = true;
        s.update(1.0, BiomeKind::FogTaiga, false, false, false);
        assert!(s.health.value <= 50);
    }
}
