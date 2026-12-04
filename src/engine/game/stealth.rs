//! Stealth system — detection, cover, noise, and distraction.
//!
//! Detection is computed per hostile entity against the player. The player has
//! a stealth state (crouching, holding breath, moving, in cover) that modulates
//! a detection score. When the score exceeds an entity's threshold, the entity
//! notices the player. Noise (movement, throwing stones, radio) raises the
//! score; cover and crouching lower it. All compute is deterministic and
//! allocation-free.

/// The player's stealth posture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StealthPosture {
    /// Standing and moving normally (highest detectability).
    Standing,
    /// Walking normally but not crouched.
    Walking,
    /// Crouching (lower detectability, slower movement).
    Crouching,
    /// Holding breath while crouched (lowest detectability, stamina cost).
    HoldingBreath,
}

/// The player's stealth state.
pub struct StealthState {
    pub posture: StealthPosture,
    /// Current accumulated detection score [0.0, 100.0].
    pub detection: f32,
    /// Whether the player is currently in cover (adjacent to a solid feature).
    pub in_cover: bool,
    /// Whether the player is making noise this frame (movement, action).
    pub making_noise: bool,
    /// Noise level [0.0, 1.0] from the current action.
    pub noise_level: f32,
    /// Light level at the player's cell [0.0 dark, 1.0 bright].
    pub light_level: f32,
    /// Time-of-day darkness [0.0 day, 1.0 deep night].
    pub darkness: f32,
}

impl StealthState {
    pub fn new() -> Self {
        StealthState {
            posture: StealthPosture::Standing,
            detection: 0.0,
            in_cover: false,
            making_noise: false,
            noise_level: 0.0,
            light_level: 0.5,
            darkness: 0.0,
        }
    }

    /// Set the posture and recompute the base detectability multiplier.
    pub fn set_posture(&mut self, posture: StealthPosture) {
        self.posture = posture;
    }

    /// Base detectability multiplier from posture.
    pub fn posture_multiplier(&self) -> f32 {
        match self.posture {
            StealthPosture::Standing => 1.0,
            StealthPosture::Walking => 0.7,
            StealthPosture::Crouching => 0.4,
            StealthPosture::HoldingBreath => 0.2,
        }
    }

    /// Update the detection score over `dt` seconds for a hostile entity at
    /// `distance` cells away. Returns whether the player is detected.
    pub fn update(&mut self, dt: f32, distance: f32, entity_aggression: f32) -> bool {
        // Base detection from distance: closer = more detectable. Squared
        // falloff so far entities contribute almost nothing.
        let dist_factor = (1.0 / (distance + 1.0)) * 160.0;
        // Posture lowers detectability.
        let posture_mod = self.posture_multiplier();
        // Cover halves detectability.
        let cover_mod = if self.in_cover { 0.5 } else { 1.0 };
        // Light: brighter = easier to detect.
        let light_mod = 0.3 + self.light_level * 0.7;
        // Darkness helps the player hide (lowers detection in dark).
        let darkness_mod = 1.0 - self.darkness * 0.4;
        // Noise raises detection.
        let noise_bonus = if self.making_noise { self.noise_level * 40.0 } else { 0.0 };

        // Accumulate the detection score.
        let rate = dist_factor * posture_mod * cover_mod * light_mod * darkness_mod
            + noise_bonus;
        self.detection = (self.detection + rate * dt).min(100.0);

        // Passive decay when the player is still and quiet: detection bleeds
        // off so a far, still player becomes unseen.
        if !self.making_noise {
            self.detection = (self.detection - 10.0 * dt).max(0.0);
        }

        // Threshold scales with entity aggression.
        let threshold = 25.0 + entity_aggression * 8.0;
        self.detection >= threshold
    }

    /// Reset transient noise flags (called after the frame's consumption).
    pub fn end_frame(&mut self) {
        self.making_noise = false;
        self.noise_level = 0.0;
    }

    pub fn set_noise(&mut self, level: f32) {
        self.making_noise = true;
        self.noise_level = level.clamp(0.0, 1.0);
    }
}

impl Default for StealthState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posture_multipliers() {
        let mut s = StealthState::new();
        assert!((s.posture_multiplier() - 1.0).abs() < 0.01);
        s.set_posture(StealthPosture::Crouching);
        assert!((s.posture_multiplier() - 0.4).abs() < 0.01);
        s.set_posture(StealthPosture::HoldingBreath);
        assert!((s.posture_multiplier() - 0.2).abs() < 0.01);
    }

    #[test]
    fn close_standing_is_detected() {
        let mut s = StealthState::new();
        s.light_level = 0.8;
        let detected = s.update(1.0, 2.0, 1.0); // close, bright, standing
        assert!(detected);
    }

    #[test]
    fn far_crouching_not_detected() {
        let mut s = StealthState::new();
        s.set_posture(StealthPosture::Crouching);
        s.light_level = 0.3;
        let detected = s.update(1.0, 20.0, 0.5); // far, dim, crouching
        assert!(!detected);
    }

    #[test]
    fn noise_raises_detection() {
        let mut s = StealthState::new();
        s.light_level = 0.5;
        s.set_noise(0.8);
        let d1 = s.update(1.0, 8.0, 0.5);
        // Without noise, same setup would be lower.
        let mut s2 = StealthState::new();
        s2.light_level = 0.5;
        s2.update(1.0, 8.0, 0.5);
        assert!(s.detection > s2.detection);
        assert!(d1); // noise pushes over threshold
    }

    #[test]
    fn cover_reduces_detection() {
        let mut s1 = StealthState::new();
        s1.light_level = 0.6;
        s1.update(1.0, 5.0, 1.0);
        let d1 = s1.detection;

        let mut s2 = StealthState::new();
        s2.light_level = 0.6;
        s2.in_cover = true;
        s2.update(1.0, 5.0, 1.0);
        let d2 = s2.detection;
        assert!(d2 < d1);
    }

    #[test]
    fn passive_decay_when_still() {
        let mut s = StealthState::new();
        s.light_level = 0.5;
        s.update(1.0, 3.0, 1.0);
        let high = s.detection;
        // Several still frames with no noise.
        for _ in 0..5 {
            s.update(1.0, 10.0, 0.5); // far now
        }
        assert!(s.detection < high);
    }
}
