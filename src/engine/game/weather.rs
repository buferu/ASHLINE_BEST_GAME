//! Weather, lighting & atmosphere — day/night cycle, weather system, and
//! per-cell lighting.
//!
//! The [`Weather`] system produces a current weather state from a deterministic
//! simulation driven by the world seed and time of day. Weather has a severity
//! that affects warmth drain, visibility, and radio interference. The
//! [`Lighting`] computes a per-cell light value from the sun, campfires,
//! flashlight, and lightning, modulating glyph brightness and the fog-of-war
//! radius at night.

/// The current weather state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WeatherKind {
    /// Clear skies.
    Clear,
    /// Light fog.
    Fog,
    /// Drizzle.
    Drizzle,
    /// Rain.
    Rain,
    /// Blizzard.
    Blizzard,
    /// Thunderstorm (with lightning).
    Thunderstorm,
}

impl WeatherKind {
    /// The severity in [0, 1]. Higher = more severe.
    pub fn severity(&self) -> f32 {
        match self {
            WeatherKind::Clear => 0.0,
            WeatherKind::Fog => 0.25,
            WeatherKind::Drizzle => 0.4,
            WeatherKind::Rain => 0.6,
            WeatherKind::Blizzard => 0.85,
            WeatherKind::Thunderstorm => 0.9,
        }
    }

    /// Whether this weather includes lightning.
    pub fn has_lightning(&self) -> bool {
        matches!(self, WeatherKind::Thunderstorm)
    }

    /// A short glyph hint for the weather (used in the HUD).
    pub fn glyph(&self) -> u8 {
        match self {
            WeatherKind::Clear => b'c',
            WeatherKind::Fog => b'f',
            WeatherKind::Drizzle => b'.',
            WeatherKind::Rain => b'\\',
            WeatherKind::Blizzard => b'*',
            WeatherKind::Thunderstorm => b'!',
        }
    }

    /// The ambient temperature modifier this weather applies to warmth.
    pub fn warmth_modifier(&self) -> f32 {
        match self {
            WeatherKind::Clear => 1.0,
            WeatherKind::Fog => 0.95,
            WeatherKind::Drizzle => 0.85,
            WeatherKind::Rain => 0.75,
            WeatherKind::Blizzard => 0.55,
            WeatherKind::Thunderstorm => 0.7,
        }
    }

    /// The visibility multiplier (0 = can't see, 1 = full).
    pub fn visibility(&self) -> f32 {
        match self {
            WeatherKind::Clear => 1.0,
            WeatherKind::Fog => 0.6,
            WeatherKind::Drizzle => 0.7,
            WeatherKind::Rain => 0.55,
            WeatherKind::Blizzard => 0.35,
            WeatherKind::Thunderstorm => 0.45,
        }
    }
}

/// The weather simulation. Driven by the world seed and time of day.
pub struct Weather {
    pub current: WeatherKind,
    /// The time-of-day when the current weather started.
    pub started_at: f32,
    /// Remaining duration of the current weather (seconds).
    pub remaining: f32,
    /// Deterministic RNG for weather transitions.
    rng_state: u64,
    /// Current weather severity (for the survival system).
    pub severity: f32,
    /// Lightning flash timer (0 = no flash, > 0 = flashing).
    pub lightning_flash: f32,
}

impl Weather {
    pub fn new(seed: u64) -> Self {
        Weather {
            current: WeatherKind::Clear,
            started_at: 0.0,
            remaining: 0.0,
            rng_state: seed ^ 0x5EEDD100,
            severity: 0.0,
            lightning_flash: 0.0,
        }
    }

    /// Update the weather over `dt` seconds at time-of-day `t`. Returns
    /// whether the weather changed this step.
    pub fn update(&mut self, dt: f32, t: f32) -> bool {
        use crate::engine::world::prng::Rng;
        // Decay the lightning flash.
        if self.lightning_flash > 0.0 {
            self.lightning_flash = (self.lightning_flash - dt * 4.0).max(0.0);
        }

        self.remaining -= dt;
        if self.remaining > 0.0 {
            return false;
        }

        // Pick a new weather state, biased by time of day.
        let mut rng = Rng::new(self.rng_state);
        let new_kind = pick_weather(&mut rng, t);
        let prev = self.current;
        self.current = new_kind;
        self.severity = new_kind.severity();
        self.started_at = t;
        // Weather duration: 60-180 seconds.
        self.remaining = 60.0 + (rng.next_f64() * 120.0) as f32;

        // Lightning flash on thunderstorm start.
        if new_kind.has_lightning() && rng.next_u32() % 3 == 0 {
            self.lightning_flash = 0.4;
        }

        // Advance the RNG state.
        self.rng_state = rng.next_u64();
        prev != new_kind
    }

    /// Whether a lightning flash is active right now.
    pub fn is_lightning(&self) -> bool {
        self.lightning_flash > 0.0
    }
}

/// Pick a weather kind biased by time of day. Nights are more likely to have
/// storms; days are more likely clear.
fn pick_weather(rng: &mut crate::engine::world::prng::Rng, t: f32) -> WeatherKind {
    let roll = rng.next_u32();
    let is_night = is_dark(t);
    // Base weights.
    let (clear_w, fog_w, rain_w, storm_w, bliz_w) = if is_night {
        (2, 2, 3, 3, 1)
    } else {
        (4, 2, 2, 1, 0)
    };
    let total = (clear_w + fog_w + rain_w + storm_w + bliz_w) as u32;
    let r = roll % total;
    let mut acc = 0;
    acc += clear_w; if r < acc { return WeatherKind::Clear; }
    acc += fog_w; if r < acc { return WeatherKind::Fog; }
    acc += rain_w; if r < acc { return WeatherKind::Drizzle; }
    // Rain and storm share the rain bucket; split it.
    acc += rain_w; if r < acc { return if is_night { WeatherKind::Thunderstorm } else { WeatherKind::Rain }; }
    acc += storm_w; if r < acc { return WeatherKind::Thunderstorm; }
    WeatherKind::Blizzard
}

/// Whether the time-of-day `t` is dark (night).
pub fn is_dark(t: f32) -> bool {
    let h = t.floor() as i32 % 24;
    matches!(h, 0 | 1 | 2 | 3 | 4 | 20 | 21 | 22 | 23)
}

/// The sun's elevation angle (radians) at time-of-day `t`. 0 = below horizon,
/// PI/2 = directly overhead. Negative = night.
pub fn sun_elevation(t: f32) -> f32 {
    let phase = (t / 24.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
    phase.sin()
}

/// The ambient light level [0.0 dark, 1.0 bright] from the sun at time `t`.
pub fn ambient_light(t: f32) -> f32 {
    let elev = sun_elevation(t);
    // Map elevation [-1, 1] to light [0, 1].
    ((elev + 1.0) * 0.5).clamp(0.0, 1.0)
}

/// Per-cell lighting: combines sun, campfires, flashlight, and lightning into
/// a brightness value [0, 1] and a fog-of-war radius.
pub struct Lighting {
    /// Base ambient light (from the sun).
    pub ambient: f32,
    /// Campfire light contribution (0 or >0 if near a campfire).
    pub campfire: f32,
    /// Flashlight contribution (0 or >0 if flashlight on).
    pub flashlight: f32,
    /// Lightning flash contribution (0 or >0 during a flash).
    pub lightning: f32,
    /// Combined light at the player's cell [0, 1].
    pub combined: f32,
    /// Fog-of-war radius in cells (larger in the dark, smaller in light).
    pub fog_radius: i32,
}

impl Lighting {
    pub fn new() -> Self {
        Lighting {
            ambient: 0.5,
            campfire: 0.0,
            flashlight: 0.0,
            lightning: 0.0,
            combined: 0.5,
            fog_radius: 6,
        }
    }

    /// Compute the lighting for the player given the time of day, weather,
    /// campfire proximity, flashlight state, and lightning.
    pub fn compute(
        &mut self,
        time_of_day: f32,
        weather: &Weather,
        near_campfire: bool,
        flashlight_on: bool,
    ) {
        self.ambient = ambient_light(time_of_day);
        self.campfire = if near_campfire { 0.7 } else { 0.0 };
        self.flashlight = if flashlight_on { 0.5 } else { 0.0 };
        self.lightning = weather.lightning_flash;

        // Combine: ambient + additive sources, clamped.
        self.combined = (self.ambient + self.campfire + self.flashlight + self.lightning).min(1.0);

        // Fog radius: bigger in the dark.
        let darkness = 1.0 - self.combined;
        self.fog_radius = (3 + (darkness * 12.0) as i32).max(2);
    }
}

impl Default for Lighting {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_severity_ordering() {
        assert!(WeatherKind::Clear.severity() < WeatherKind::Fog.severity());
        assert!(WeatherKind::Rain.severity() < WeatherKind::Blizzard.severity());
        assert!(WeatherKind::Thunderstorm.severity() > WeatherKind::Rain.severity());
    }

    #[test]
    fn lightning_only_in_storm() {
        assert!(WeatherKind::Thunderstorm.has_lightning());
        assert!(!WeatherKind::Clear.has_lightning());
        assert!(!WeatherKind::Rain.has_lightning());
    }

    #[test]
    fn warmth_modifier_reduces_in_severe() {
        assert_eq!(WeatherKind::Clear.warmth_modifier(), 1.0);
        assert!(WeatherKind::Blizzard.warmth_modifier() < WeatherKind::Rain.warmth_modifier());
    }

    #[test]
    fn visibility_reduces_in_fog() {
        assert_eq!(WeatherKind::Clear.visibility(), 1.0);
        assert!(WeatherKind::Blizzard.visibility() < WeatherKind::Fog.visibility());
    }

    #[test]
    fn is_dark_at_night() {
        assert!(is_dark(2.0));
        assert!(is_dark(22.0));
        assert!(!is_dark(12.0));
        assert!(!is_dark(6.0));
    }

    #[test]
    fn sun_elevation_peaks_at_midday() {
        assert!(sun_elevation(12.0) > 0.9);
        assert!(sun_elevation(0.0) < -0.9);
    }

    #[test]
    fn ambient_light_cycles() {
        assert!(ambient_light(12.0) > 0.9);
        assert!(ambient_light(2.0) < 0.1);
    }

    #[test]
    fn weather_update_transitions() {
        let mut w = Weather::new(42);
        // Force a transition by exhausting the duration.
        w.remaining = 0.0;
        let changed = w.update(0.1, 12.0);
        // Either it stays Clear (rolled) or changes; just ensure no panic and
        // the duration is reset.
        assert!(w.remaining > 0.0);
        let _ = changed;
    }

    #[test]
    fn lightning_flash_decays() {
        let mut w = Weather::new(1);
        w.lightning_flash = 0.5;
        assert!(w.is_lightning());
        w.update(0.2, 12.0);
        // After enough time, no flash.
        let mut w2 = Weather::new(1);
        w2.lightning_flash = 0.1;
        w2.update(0.1, 12.0);
        assert!(!w2.is_lightning());
    }

    #[test]
    fn lighting_combines_sources() {
        let mut weather = Weather::new(1);
        weather.lightning_flash = 0.3;
        let mut light = Lighting::new();
        light.compute(2.0, &weather, true, true); // night, campfire, flashlight
        assert!(light.combined > 0.5);
        assert!(light.fog_radius >= 2);
    }

    #[test]
    fn lighting_day_is_bright() {
        let weather = Weather::new(1);
        let mut light = Lighting::new();
        light.compute(12.0, &weather, false, false);
        assert!(light.combined > 0.8);
        assert!(light.fog_radius <= 4);
    }

    #[test]
    fn lighting_dark_night_is_dim() {
        let weather = Weather::new(1);
        let mut light = Lighting::new();
        light.compute(2.0, &weather, false, false);
        assert!(light.combined < 0.2);
        assert!(light.fog_radius >= 8);
    }
}
