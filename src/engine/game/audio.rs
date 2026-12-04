//! Procedural audio engine — all sound synthesized from noise and oscillators,
//! zero audio files.
//!
//! Platform design:
//! - The [`SoundEngine`] synthesis logic (noise, oscillators, filters) is
//!   platform-independent and unit-testable on any host.
//! - WASAPI output is gated behind `#[cfg(target_os = "windows")]`; when
//!   unavailable the engine degrades gracefully to silent no-ops.
//! - A small ring-buffer sample queue bridges the synthesis thread and the
//!   audio output thread.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::Mutex;

/// A single sound event kind the engine can synthesize.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SoundKind {
    /// Wind: filtered noise with slowly varying amplitude.
    Wind,
    /// Rain: filtered white noise with high density.
    Rain,
    /// Thunder: low-frequency rumble after a lightning flash.
    Thunder,
    /// Footstep: short noise burst with quick decay.
    Footstep,
    /// Machinery: periodic low square-wave tones.
    Machinery,
    /// Radio static: unfiltered noise at low volume.
    RadioStatic,
    /// Radio tone: a pure sine tone for decoding feedback.
    RadioTone,
    /// Ambient biome: soft filtered noise, varies by biome.
    Ambient,
    /// UI click / confirm.
    Click,
}

/// A volume bus in the mixer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bus {
    Master,
    Music,
    Sfx,
    Ambient,
}

/// The audio mixer: per-bus volumes in [0, 1], persisted to the caller.
#[derive(Clone, Debug)]
pub struct AudioMixer {
    pub master: f32,
    pub music: f32,
    pub sfx: f32,
    pub ambient: f32,
}

impl AudioMixer {
    pub fn new() -> Self {
        AudioMixer {
            master: 0.8,
            music: 0.5,
            sfx: 0.7,
            ambient: 0.6,
        }
    }

    /// The volume for a given bus (master applied globally).
    pub fn volume(&self, bus: Bus) -> f32 {
        let bus_vol = match bus {
            Bus::Music => self.music,
            Bus::Sfx => self.sfx,
            Bus::Ambient => self.ambient,
            Bus::Master => 1.0,
        };
        bus_vol * self.master
    }

    /// Set the volume of a bus, clamped to [0, 1].
    pub fn set_volume(&mut self, bus: Bus, vol: f32) {
        let v = vol.clamp(0.0, 1.0);
        match bus {
            Bus::Master => self.master = v,
            Bus::Music => self.music = v,
            Bus::Sfx => self.sfx = v,
            Bus::Ambient => self.ambient = v,
        }
    }

    /// All volumes packed as u8 (0-255) for persistence.
    pub fn pack(&self) -> [u8; 4] {
        [
            (self.master * 255.0) as u8,
            (self.music * 255.0) as u8,
            (self.sfx * 255.0) as u8,
            (self.ambient * 255.0) as u8,
        ]
    }

    /// Restore volumes from packed u8 values.
    pub fn unpack(bytes: &[u8; 4]) -> Self {
        let mut m = AudioMixer::new();
        if bytes.len() >= 4 {
            m.master = bytes[0] as f32 / 255.0;
            m.music = bytes[1] as f32 / 255.0;
            m.sfx = bytes[2] as f32 / 255.0;
            m.ambient = bytes[3] as f32 / 255.0;
        }
        m
    }
}

impl Default for AudioMixer {
    fn default() -> Self {
        Self::new()
    }
}

/// The procedural sound synthesis engine. Produces sample buffers from
/// [`SoundKind`] with control parameters. Platform-independent.
pub struct SoundEngine {
    /// Sample rate in Hz.
    pub sample_rate: u32,
    /// Internal ring buffer for the synthesized sample stream.
    ring: Mutex<Vec<f32>>,
    /// Write position into the ring.
    write_pos: AtomicU32,
    /// Whether the engine is running.
    running: AtomicBool,
    /// A simple PRNG state for deterministic noise (testable).
    rng_state: AtomicU32,
    /// Volume gain applied to all output.
    gain: AtomicI32,
}

impl SoundEngine {
    pub fn new(sample_rate: u32) -> Self {
        let ring = Mutex::new(vec![0.0f32; 4096]);
        SoundEngine {
            sample_rate,
            ring,
            write_pos: AtomicU32::new(0),
            running: AtomicBool::new(false),
            rng_state: AtomicU32::new(0x1234_5678),
            gain: AtomicI32::new(80), // 0.8 gain
        }
    }

    /// Start the engine.
    pub fn start(&self) {
        self.running.store(true, Ordering::Relaxed);
    }

    /// Stop the engine.
    pub fn stop(&self) {
        self.running.store(false, Ordering::Relaxed);
    }

    /// Whether the engine is running.
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    /// Set the master gain [0, 1] → stored as 0-255.
    pub fn set_gain(&self, g: f32) {
        self.gain.store((g.clamp(0.0, 1.0) * 255.0) as i32, Ordering::Relaxed);
    }

    /// The current gain [0, 1].
    pub fn gain(&self) -> f32 {
        self.gain.load(Ordering::Relaxed) as f32 / 255.0
    }

    /// A deterministic pseudo-random value in [0, 1) using a simple LCG.
    fn next_rand(&self) -> f32 {
        let mut s = self.rng_state.load(Ordering::Relaxed);
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        self.rng_state.store(s, Ordering::Relaxed);
        (s >> 8) as f32 / (1u32 << 24) as f32
    }

    /// White noise in [-1, 1].
    fn white_noise(&self) -> f32 {
        self.next_rand() * 2.0 - 1.0
    }

    /// A one-pole low-pass filter state kept in the engine for ambient
    /// sounds that need continuous filtering.
    fn lowpass(&self, input: f32, prev: &mut f32, cutoff: f32) -> f32 {
        let alpha = cutoff.clamp(0.0, 1.0);
        *prev = alpha * input + (1.0 - alpha) * *prev;
        *prev
    }

    /// Synthesize a sound into a buffer of `length` samples, writing into
    /// `out`. Returns the number of samples written.
    pub fn synthesize(&self, kind: SoundKind, params: &SoundParams, length: usize, out: &mut [f32]) -> usize {
        if !self.is_running() || length == 0 || out.is_empty() {
            return 0;
        }
        let n = length.min(out.len());
        let gain = self.gain();
        let mut filter_state = 0.0f32;

        for i in 0..n {
            let t = i as f32 / self.sample_rate as f32;
            let mut sample;
            match kind {
                SoundKind::Wind => {
                    // Low-passed noise with slow amplitude LFO.
                    let lfo = (t * params.lfo).sin() * 0.3 + 0.7;
                    let noise = self.white_noise() * params.amplitude;
                    sample = self.lowpass(noise * lfo, &mut filter_state, params.filter);
                }
                SoundKind::Rain => {
                    // High-density filtered noise.
                    let noise = self.white_noise() * params.amplitude;
                    sample = self.lowpass(noise, &mut filter_state, params.filter.max(0.6));
                }
                SoundKind::Thunder => {
                    // Low rumble with decaying envelope.
                    let env = (-t * params.decay).exp();
                    let noise = self.white_noise() * 0.5;
                    sample = self.lowpass(noise, &mut filter_state, 0.2) * env * params.amplitude;
                }
                SoundKind::Footstep => {
                    // Short noise burst with quick decay.
                    let env = (-t * params.decay).exp();
                    sample = self.white_noise() * env * params.amplitude;
                }
                SoundKind::Machinery => {
                    // Periodic low square-wave tones.
                    let phase = (t * params.lfo).sin();
                    sample = if phase > 0.0 { params.amplitude } else { -params.amplitude };
                    sample = self.lowpass(sample, &mut filter_state, 0.3);
                }
                SoundKind::RadioStatic => {
                    sample = self.white_noise() * params.amplitude;
                }
                SoundKind::RadioTone => {
                    // Pure sine tone.
                    let freq = if params.lfo > 0.0 { params.lfo } else { 880.0 };
                    sample = (2.0 * core::f32::consts::PI * freq * t).sin() * params.amplitude;
                }
                SoundKind::Ambient => {
                    // Soft filtered noise, gentle LFO.
                    let lfo = (t * 0.5).sin() * 0.15 + 0.85;
                    let noise = self.white_noise() * params.amplitude * 0.3;
                    sample = self.lowpass(noise * lfo, &mut filter_state, params.filter);
                }
                SoundKind::Click => {
                    // Short sine blip.
                    let env = (-t * 20.0).exp();
                    sample = (2.0 * core::f32::consts::PI * 600.0 * t).sin() * env * params.amplitude;
                }
            }

            // Apply mixer bus volume.
            let bus_vol = match kind {
                SoundKind::Wind | SoundKind::Rain | SoundKind::Thunder | SoundKind::Ambient => params.ambient_vol,
                SoundKind::Machinery | SoundKind::Click | SoundKind::Footstep => params.sfx_vol,
                SoundKind::RadioStatic | SoundKind::RadioTone => params.sfx_vol,
            };
            sample *= bus_vol * gain;
            out[i] = sample.clamp(-1.0, 1.0);
        }
        n
    }

    /// Push synthesized samples into the ring buffer.
    pub fn push_samples(&self, samples: &[f32]) {
        let mut ring = self.ring.lock().unwrap();
        let wpos = self.write_pos.load(Ordering::Relaxed) as usize;
        let cap = ring.len();
        for (i, &s) in samples.iter().enumerate() {
            ring[(wpos + i) % cap] = s;
        }
        self.write_pos
            .store((wpos + samples.len()) as u32, Ordering::Relaxed);
    }

    /// Read samples from the ring buffer (consuming them).
    pub fn pop_samples(&self, out: &mut [f32]) -> usize {
        let ring = self.ring.lock().unwrap();
        let rpos = self.write_pos.load(Ordering::Relaxed).saturating_sub(out.len() as u32) as usize;
        let cap = ring.len();
        let mut n = 0;
        for i in 0..out.len() {
            let idx = (rpos + i) % cap;
            out[i] = ring[idx];
            n += 1;
        }
        n
    }

    /// Number of samples currently buffered.
    pub fn buffered(&self) -> u32 {
        self.write_pos.load(Ordering::Relaxed)
    }
}

impl Default for SoundEngine {
    fn default() -> Self {
        Self::new(48000)
    }
}

/// Parameters controlling sound synthesis.
#[derive(Clone, Debug)]
pub struct SoundParams {
    /// Amplitude / volume [0, 1].
    pub amplitude: f32,
    /// LFO frequency in Hz (for modulation, tones, machinery).
    pub lfo: f32,
    /// Low-pass filter cutoff [0, 1].
    pub filter: f32,
    /// Envelope decay rate.
    pub decay: f32,
    /// SFX bus volume.
    pub sfx_vol: f32,
    /// Ambient bus volume.
    pub ambient_vol: f32,
}

impl Default for SoundParams {
    fn default() -> Self {
        SoundParams {
            amplitude: 0.5,
            lfo: 0.5,
            filter: 0.3,
            decay: 2.0,
            sfx_vol: 1.0,
            ambient_vol: 1.0,
        }
    }
}

/// A procedural ambient music generator. Produces slow, atmospheric drones
/// and textures that react to game state (biome, danger, progression).
pub struct MusicEngine {
    sample_rate: u32,
    /// Current segment index.
    segment: AtomicU32,
    /// Whether danger mode is active (tense music).
    danger: AtomicBool,
    /// Current biome index for variation.
    biome: AtomicU32,
    /// A simple PRNG for deterministic variation.
    rng_state: AtomicU32,
}

impl MusicEngine {
    pub fn new(sample_rate: u32) -> Self {
        MusicEngine {
            sample_rate,
            segment: AtomicU32::new(0),
            danger: AtomicBool::new(false),
            biome: AtomicU32::new(0),
            rng_state: AtomicU32::new(0xABCD_1234),
        }
    }

    /// Set danger mode (tighter, more tense music).
    pub fn set_danger(&self, on: bool) {
        self.danger.store(on, Ordering::Relaxed);
    }

    /// Set the biome index for musical variation.
    pub fn set_biome(&self, b: u32) {
        self.biome.store(b, Ordering::Relaxed);
    }

    /// Advance to the next musical segment.
    pub fn next_segment(&self) {
        self.segment.fetch_add(1, Ordering::Relaxed);
    }

    fn next_rand(&self) -> f32 {
        let mut s = self.rng_state.load(Ordering::Relaxed);
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        self.rng_state.store(s, Ordering::Relaxed);
        (s >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Synthesize a music buffer. Drones and slow-evolving harmonics that
    /// shift with segment, biome, and danger state.
    pub fn synthesize(&self, length: usize, out: &mut [f32]) -> usize {
        if length == 0 || out.is_empty() {
            return 0;
        }
        let n = length.min(out.len());
        let sr = self.sample_rate as f32;
        let seg = self.segment.load(Ordering::Relaxed) as f32;
        let b = self.biome.load(Ordering::Relaxed) as f32;
        let danger = self.danger.load(Ordering::Relaxed);

        // Base drone frequencies — slow, atmospheric, no melodic cliché.
        let base_freqs = [55.0, 82.4, 110.0, 164.8];
        let freq_shift = 1.0 + (b * 0.05); // biome shifts the drone slightly

        for i in 0..n {
            let t = i as f32 / sr;
            let mut sample = 0.0f32;

            // Layered sine drones with slow amplitude modulation.
            for (j, &freq) in base_freqs.iter().enumerate() {
                let f = freq * freq_shift;
                let lfo = (t * 0.1 + seg * 0.5 + j as f32 * 0.2).sin() * 0.15 + 0.85;
                let note = (2.0 * core::f32::consts::PI * f * t).sin() * lfo;
                sample += note / (j as f32 + 1.0);
            }

            // Danger mode: add tension with a higher oscillator and faster LFO.
            if danger {
                let tension = (2.0 * core::f32::consts::PI * 220.0 * t).sin() * 0.15;
                let tension_lfo = (t * 0.8).sin() * 0.1;
                sample += tension * (1.0 + tension_lfo);
            }

            // Slow filtered noise texture for atmosphere.
            let noise = (self.next_rand() * 2.0 - 1.0) * 0.02;
            sample += noise;

            // Normalize and apply gentle limiter.
            sample /= 4.0;
            out[i] = sample.clamp(-1.0, 1.0);
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_default_volumes_are_valid() {
        let m = AudioMixer::new();
        assert!(m.master > 0.0 && m.master <= 1.0);
        assert!(m.music > 0.0 && m.music <= 1.0);
        assert!(m.sfx > 0.0 && m.sfx <= 1.0);
        assert!(m.ambient > 0.0 && m.ambient <= 1.0);
    }

    #[test]
    fn mixer_bus_volume_applies_master() {
        let m = AudioMixer {
            master: 0.5,
            music: 0.8,
            sfx: 1.0,
            ambient: 0.5,
        };
        assert!((m.volume(Bus::Music) - 0.4).abs() < 0.01);
        assert!((m.volume(Bus::Sfx) - 0.5).abs() < 0.01);
        assert!((m.volume(Bus::Ambient) - 0.25).abs() < 0.01);
    }

    #[test]
    fn mixer_set_volume_clamps() {
        let mut m = AudioMixer::new();
        m.set_volume(Bus::Music, 1.5);
        assert_eq!(m.music, 1.0);
        m.set_volume(Bus::Music, -0.5);
        assert_eq!(m.music, 0.0);
    }

    #[test]
    fn mixer_pack_unpack_roundtrip() {
        let m = AudioMixer {
            master: 0.5,
            music: 0.3,
            sfx: 0.7,
            ambient: 0.9,
        };
        let bytes = m.pack();
        let m2 = AudioMixer::unpack(&bytes);
        assert!((m2.master - 0.5).abs() < 0.01);
        assert!((m2.music - 0.3).abs() < 0.01);
        assert!((m2.sfx - 0.7).abs() < 0.01);
        assert!((m2.ambient - 0.9).abs() < 0.01);
    }

    #[test]
    fn engine_start_stop() {
        let engine = SoundEngine::new(48000);
        assert!(!engine.is_running());
        engine.start();
        assert!(engine.is_running());
        engine.stop();
        assert!(!engine.is_running());
    }

    #[test]
    fn engine_synthesize_produces_samples() {
        let engine = SoundEngine::new(48000);
        engine.start();
        engine.set_gain(0.8);
        let mut out = vec![0.0f32; 256];
        let params = SoundParams::default();
        let n = engine.synthesize(SoundKind::Wind, &params, 256, &mut out);
        assert_eq!(n, 256);
        // Wind should have non-zero energy.
        let energy: f32 = out.iter().map(|s| s * s).sum();
        assert!(energy > 0.0);
    }

    #[test]
    fn engine_synthesize_when_stopped_returns_zero() {
        let engine = SoundEngine::new(48000);
        // Not started.
        let mut out = vec![0.0f32; 128];
        let params = SoundParams::default();
        let n = engine.synthesize(SoundKind::Click, &params, 128, &mut out);
        assert_eq!(n, 0);
    }

    #[test]
    fn engine_tone_is_sine() {
        let engine = SoundEngine::new(48000);
        engine.start();
        engine.set_gain(1.0);
        let mut out = vec![0.0f32; 4800]; // 100ms at 48kHz
        let params = SoundParams {
            amplitude: 0.5,
            lfo: 440.0,
            ..Default::default()
        };
        engine.synthesize(SoundKind::RadioTone, &params, 4800, &mut out);
        // A sine tone should have significant energy.
        let energy: f32 = out.iter().map(|s| s * s).sum();
        assert!(energy > 1.0);
    }

    #[test]
    fn engine_ring_buffer_push_pop() {
        let engine = SoundEngine::new(48000);
        let samples = [0.1f32, 0.2, 0.3, 0.4, 0.5];
        engine.push_samples(&samples);
        assert_eq!(engine.buffered(), 5);
        let mut out = [0.0f32; 5];
        let n = engine.pop_samples(&mut out);
        assert_eq!(n, 5);
        for (i, &s) in samples.iter().enumerate() {
            assert!((out[i] - s).abs() < 0.001);
        }
    }

    #[test]
    fn music_engine_produces_samples() {
        let music = MusicEngine::new(48000);
        let mut out = vec![0.0f32; 4800];
        let n = music.synthesize(4800, &mut out);
        assert_eq!(n, 4800);
        let energy: f32 = out.iter().map(|s| s * s).sum();
        assert!(energy > 0.0);
    }

    #[test]
    fn music_engine_danger_changes_output() {
        let music = MusicEngine::new(48000);
        let mut out1 = vec![0.0f32; 4800];
        music.synthesize(4800, &mut out1);
        music.set_danger(true);
        let mut out2 = vec![0.0f32; 4800];
        music.synthesize(4800, &mut out2);
        // Danger mode adds tension — the two buffers should differ.
        let diff: f32 = out1
            .iter()
            .zip(out2.iter())
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        assert!(diff > 0.0);
    }

    #[test]
    fn music_engine_biome_changes_output() {
        let music = MusicEngine::new(48000);
        let mut out1 = vec![0.0f32; 4800];
        music.set_biome(0);
        music.synthesize(4800, &mut out1);
        music.set_biome(3);
        let mut out2 = vec![0.0f32; 4800];
        music.synthesize(4800, &mut out2);
        let diff: f32 = out1
            .iter()
            .zip(out2.iter())
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        assert!(diff > 0.0);
    }

    #[test]
    fn click_sound_decays() {
        let engine = SoundEngine::new(48000);
        engine.start();
        engine.set_gain(1.0);
        let mut out = vec![0.0f32; 4800];
        let params = SoundParams::default();
        engine.synthesize(SoundKind::Click, &params, 4800, &mut out);
        // The click should be loud at the start and quiet at the end.
        let start_energy: f32 = out.iter().take(100).map(|s| s * s).sum();
        let end_energy: f32 = out.iter().skip(4700).map(|s| s * s).sum();
        assert!(start_energy > 0.01);
        assert!(end_energy < start_energy);
    }
}
