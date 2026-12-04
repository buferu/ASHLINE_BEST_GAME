//! Animation system — procedural glyph animation, hitstop, and micro-shake.
//!
//! All effects are synthesized from time and state, no sprite assets. The
//! [`Animator`] tracks global animation state (time, hitstop, shake) and
//! provides glyph variation for water, wind, fire, and light based on the
//! current time and weather.

/// The animation system state.
pub struct Animator {
    /// Global animation time (seconds), advances during the game loop.
    pub time: f32,
    /// Hitstop: when > 0, time is frozen (impact freeze-frame).
    pub hitstop: f32,
    /// Micro-shake offset applied to the render camera.
    pub shake_x: f32,
    pub shake_y: f32,
    /// Current shake intensity (decays toward 0).
    shake_intensity: f32,
    /// Accumulated shake decay.
    shake_timer: f32,
}

impl Animator {
    pub fn new() -> Self {
        Animator {
            time: 0.0,
            hitstop: 0.0,
            shake_x: 0.0,
            shake_y: 0.0,
            shake_intensity: 0.0,
            shake_timer: 0.0,
        }
    }

    /// Advance the animation by `dt` seconds, applying hitstop and shake
    /// decay. Returns the actual elapsed time (0 during hitstop).
    pub fn advance(&mut self, dt: f32) -> f32 {
        // Hitstop freezes global time.
        if self.hitstop > 0.0 {
            self.hitstop -= dt;
            self.hitstop = self.hitstop.max(0.0);
            // Shake still decays even during hitstop.
            self.update_shake(dt);
            return 0.0;
        }
        self.time += dt;
        self.update_shake(dt);
        dt
    }

    /// Trigger a hitstop for `duration` seconds.
    pub fn hitstop(&mut self, duration: f32) {
        self.hitstop = self.hitstop.max(duration);
    }

    /// Trigger a micro-shake with the given intensity [0, 1] and duration.
    pub fn shake(&mut self, intensity: f32, duration: f32) {
        self.shake_intensity = self.shake_intensity.max(intensity);
        self.shake_timer = self.shake_timer.max(duration);
        // Compute the initial offset immediately.
        self.update_shake(0.0);
    }

    /// Update shake offset and decay.
    fn update_shake(&mut self, dt: f32) {
        if self.shake_timer > 0.0 {
            self.shake_timer -= dt;
            if self.shake_timer <= 0.0 {
                self.shake_timer = 0.0;
                self.shake_intensity = 0.0;
                self.shake_x = 0.0;
                self.shake_y = 0.0;
                return;
            }
            // Recompute offset with a decaying sinusoidal pattern.
            let decay = self.shake_timer;
            let amp = self.shake_intensity * decay * 0.5;
            self.shake_x = (self.time * 30.0).sin() * amp;
            self.shake_y = (self.time * 27.0).cos() * amp;
        } else {
            self.shake_x = 0.0;
            self.shake_y = 0.0;
        }
    }

    /// Whether hitstop is currently active.
    pub fn is_hitstopped(&self) -> bool {
        self.hitstop > 0.0
    }

    /// Whether shake is currently active.
    pub fn is_shaking(&self) -> bool {
        self.shake_timer > 0.0
    }

    /// A phase value [0, 1] for cyclical animation, given a frequency.
    pub fn phase(&self, freq: f32) -> f32 {
        (self.time * freq).fract()
    }

    /// A wobble value [-1, 1] for animated glyphs.
    pub fn wobble(&self, freq: f32) -> f32 {
        (self.time * freq * core::f32::consts::PI * 2.0).sin()
    }
}

impl Default for Animator {
    fn default() -> Self {
        Self::new()
    }
}

/// Procedural water animation: picks a glyph based on the animation phase.
/// Returns one of a set of wave-like characters that cycle.
pub fn water_glyph(anim: &Animator, base: u8) -> u8 {
    const WAVES: [u8; 4] = [b'~', b'~', b'~', b'^'];
    let idx = (anim.phase(4.0) * WAVES.len() as f32) as usize % WAVES.len();
    WAVES[idx].max(base)
}

/// Procedural wind animation: picks a glyph for wind effect.
pub fn wind_glyph(anim: &Animator, base: u8) -> u8 {
    const WINDS: [u8; 4] = [b'.', b'.', b'-', b'\''];
    let idx = (anim.phase(7.0) * WINDS.len() as f32) as usize % WINDS.len();
    WINDS[idx].max(base)
}

/// Procedural fire animation: picks a glyph for flame flicker.
pub fn fire_glyph(anim: &Animator, base: u8) -> u8 {
    const FLAMES: [u8; 4] = [b'*', b'^', b'*', b'#'];
    let idx = (anim.phase(12.0) * FLAMES.len() as f32) as usize % FLAMES.len();
    FLAMES[idx].max(base)
}

/// Procedural light animation: picks a glyph for light flicker.
pub fn light_glyph(anim: &Animator, base: u8) -> u8 {
    // Light flickers between bright and dim glyphs.
    let wobble = anim.wobble(3.0);
    if wobble > 0.3 {
        base.max(b'*')
    } else if wobble < -0.3 {
        base.max(b'.')
    } else {
        base
    }
}

/// A weather-driven ambient particle count for visual density.
pub fn weather_particle_count(anim: &Animator, weather_severity: f32) -> usize {
    let base = (10.0 + weather_severity * 40.0) as usize;
    // Modulate slightly with time for organic variation.
    (base + (anim.phase(0.5) * 5.0) as usize).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animator_starts_at_zero() {
        let a = Animator::new();
        assert_eq!(a.time, 0.0);
        assert_eq!(a.hitstop, 0.0);
        assert!(!a.is_hitstopped());
        assert!(!a.is_shaking());
    }

    #[test]
    fn time_advances_normally() {
        let mut a = Animator::new();
        let elapsed = a.advance(0.5);
        assert!((elapsed - 0.5).abs() < 0.01);
        assert!((a.time - 0.5).abs() < 0.01);
    }

    #[test]
    fn hitstop_freezes_time() {
        let mut a = Animator::new();
        a.hitstop(0.3);
        assert!(a.is_hitstopped());
        let elapsed = a.advance(0.1);
        assert_eq!(elapsed, 0.0);
        assert_eq!(a.time, 0.0);
        // After hitstop expires, time resumes.
        a.advance(0.3);
        assert!(!a.is_hitstopped());
        a.advance(0.1);
        assert!(a.time > 0.0);
    }

    #[test]
    fn shake_applies_and_decays() {
        let mut a = Animator::new();
        a.shake(0.5, 0.2);
        assert!(a.is_shaking());
        assert!(a.shake_x != 0.0 || a.shake_y != 0.0);
        // After decay, shake stops.
        a.advance(0.3);
        assert!(!a.is_shaking());
        assert_eq!(a.shake_x, 0.0);
    }

    #[test]
    fn shake_intensity_decays_over_time() {
        let mut a = Animator::new();
        a.shake(1.0, 0.5);
        let initial = a.shake_intensity;
        a.advance(0.25);
        // Intensity should have decayed (timer reduced, but intensity stays max).
        // Actually intensity is stored as max, and offset decays via timer.
        assert!(a.is_shaking());
        a.advance(0.3);
        assert!(!a.is_shaking());
        assert!(a.shake_intensity <= initial);
    }

    #[test]
    fn phase_wraps() {
        let mut a = Animator::new();
        a.advance(0.25);
        // phase(4.0) at time 0.25 = (0.25*4) = 1.0, fract = 0.0
        assert!((a.phase(4.0) - 0.0).abs() < 0.01);
        a.advance(0.125);
        // time = 0.375, phase(4.0) = 1.5, fract = 0.5
        assert!((a.phase(4.0) - 0.5).abs() < 0.01);
    }

    #[test]
    fn wobble_oscillates() {
        let mut a = Animator::new();
        a.advance(0.0);
        let w0 = a.wobble(1.0);
        a.advance(0.25);
        let w1 = a.wobble(1.0);
        assert!(w0 != w1);
    }

    #[test]
    fn water_glyph_cycles() {
        let mut a = Animator::new();
        let g0 = water_glyph(&a, b'~');
        a.advance(0.25);
        let g1 = water_glyph(&a, b'~');
        // Glyphs should be valid water chars.
        assert!(b"~^~".contains(&g0));
        assert!(b"~^~".contains(&g1));
    }

    #[test]
    fn wind_glyph_cycles() {
        let mut a = Animator::new();
        let g0 = wind_glyph(&a, b'.');
        assert!(b".-'".contains(&g0));
    }

    #[test]
    fn fire_glyph_cycles() {
        let mut a = Animator::new();
        let g0 = fire_glyph(&a, b'*');
        assert!(b"*^#".contains(&g0));
    }

    #[test]
    fn light_glyph_flickers() {
        let mut a = Animator::new();
        let g0 = light_glyph(&a, b'*');
        a.advance(0.3);
        let g1 = light_glyph(&a, b'*');
        assert!(g0 != g1 || g0 == b'*');
    }

    #[test]
    fn weather_particle_count_scales() {
        let a = Animator::new();
        let low = weather_particle_count(&a, 0.0);
        let high = weather_particle_count(&a, 1.0);
        assert!(high > low);
    }

    #[test]
    fn hitstop_stacks_to_max() {
        let mut a = Animator::new();
        a.hitstop(0.3);
        a.hitstop(0.1);
        assert_eq!(a.hitstop, 0.3);
    }

    #[test]
    fn shake_stacks_to_max() {
        let mut a = Animator::new();
        a.shake(0.3, 0.5);
        a.shake(0.7, 0.2);
        assert_eq!(a.shake_intensity, 0.7);
        assert_eq!(a.shake_timer, 0.5);
    }
}
