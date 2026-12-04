//! Procedural noise — value noise, fBm, and ridge noise.
//!
//! All noise is deterministic from a seed. We use a hash-based value-noise
//! gradient approach with integer cell coordinates, so it is smooth,
//! seamless across chunk borders (it depends only on absolute cell coords),
//! and allocation-free in the hot path.

use crate::engine::world::prng::Rng;

/// A 2D value-noise sampler. Hashes integer cell coordinates to a pseudo-random
/// gradient and interpolates. Seamless because the hash depends only on the
/// absolute (x, y) cell coordinate — no per-chunk state.
#[derive(Clone)]
pub struct ValueNoise2D {
    seed: u64,
}

impl ValueNoise2D {
    pub fn new(seed: u64) -> Self {
        ValueNoise2D { seed }
    }

    /// Sample noise at continuous coordinates `(x, y)`, returning [-1, 1].
    pub fn sample(&self, x: f64, y: f64) -> f64 {
        let xi = x.floor() as i64;
        let yi = y.floor() as i64;
        let xf = x - xi as f64;
        let yf = y - yi as f64;

        // Smoothstep interpolation.
        let u = xf * xf * (3.0 - 2.0 * xf);
        let v = yf * yf * (3.0 - 2.0 * yf);

        let a = self.hash(xi, yi);
        let b = self.hash(xi + 1, yi);
        let c = self.hash(xi, yi + 1);
        let d = self.hash(xi + 1, yi + 1);

        let top = lerp(a, b, u);
        let bot = lerp(c, d, u);
        lerp(top, bot, v) * 2.0 - 1.0
    }

    /// Sample noise returning [0, 1].
    pub fn sample_01(&self, x: f64, y: f64) -> f64 {
        (self.sample(x, y) + 1.0) * 0.5
    }

    /// Hash a cell coordinate to a deterministic value in [0, 1).
    fn hash(&self, x: i64, y: i64) -> f64 {
        let mut h = self.seed;
        h = h.wrapping_add(x as u64).wrapping_mul(0x27D4_EB2F_8F5C_17A9);
        h = h.wrapping_add(y as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        // final mix
        h ^= h >> 33;
        h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
        h ^= h >> 29;
        h = h.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
        h ^= h >> 32;
        (h >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Fractal Brownian motion: sum of octaves of value noise. Returns [0, 1].
pub fn fbm(noise: &ValueNoise2D, x: f64, y: f64, octaves: u32, persistence: f64, lacunarity: f64) -> f64 {
    let mut total = 0.0f64;
    let mut amplitude = 1.0f64;
    let mut frequency = 1.0f64;
    let mut max = 0.0f64;
    let mut i = 0;
    while i < octaves {
        total += amplitude * noise.sample_01(x * frequency, y * frequency);
        max += amplitude;
        amplitude *= persistence;
        frequency *= lacunarity;
        i += 1;
    }
    if max > 0.0 {
        total / max
    } else {
        0.0
    }
}

/// Ridged noise: `1 - |noise|`, sharpened. Good for mountain ridges.
/// Returns [0, 1].
pub fn ridge(noise: &ValueNoise2D, x: f64, y: f64, octaves: u32, persistence: f64, lacunarity: f64) -> f64 {
    let mut total = 0.0f64;
    let mut amplitude = 1.0f64;
    let mut frequency = 1.0f64;
    let mut max = 0.0f64;
    let mut i = 0;
    while i < octaves {
        let n = noise.sample(x * frequency, y * frequency);
        let r = 1.0 - (n * n).abs();
        total += amplitude * r * r;
        max += amplitude;
        amplitude *= persistence;
        frequency *= lacunarity;
        i += 1;
    }
    if max > 0.0 {
        total / max
    } else {
        0.0
    }
}

/// Build a dedicated noise sampler for a chunk, derived from the world seed so
/// it is deterministic but distinct per chunk.
pub fn chunk_noise(world_seed: u64, cx: i32, cy: i32) -> ValueNoise2D {
    let mut rng = Rng::with_salt(world_seed, ((cx as u64).wrapping_mul(0x9E37_79B9)) ^ ((cy as u64).wrapping_mul(0xC2B2_AE35)));
    ValueNoise2D::new(rng.next_u64())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_deterministic() {
        let n = ValueNoise2D::new(123);
        assert_eq!(n.sample(1.5, 2.5), n.sample(1.5, 2.5));
    }

    #[test]
    fn noise_range() {
        let n = ValueNoise2D::new(1);
        for i in 0..1000 {
            let v = n.sample(i as f64 * 0.1, i as f64 * 0.07);
            assert!((-1.0..=1.0).contains(&v));
        }
    }

    #[test]
    fn fbm_in_range() {
        let n = ValueNoise2D::new(9);
        let v = fbm(&n, 3.3, 4.4, 5, 0.5, 2.0);
        assert!((0.0..=1.0).contains(&v));
    }
}
