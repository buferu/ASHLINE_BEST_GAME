//! Radio system — the signature mechanic: an analog tuner and signal decoding.
//!
//! The player tunes across a frequency band to find signals (towers, NPCs,
//! SOS, static). Each found signal is a short decoding puzzle rendered as a
//! Braille oscilloscope pattern; decoding yields map data, lore, quests, or
//! tower coordinates. The radio is battery-gated and is the primary tool for
//! locating towers and receiving storyline transmissions.

use crate::engine::world::prng::Rng;

/// The kind of signal found on the radio.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SignalKind {
    /// Static / white noise (no signal).
    Static,
    /// A tower relay transmission.
    Tower,
    /// An NPC transmission.
    Npc,
    /// A distress (SOS) signal.
    Sos,
    /// A storyline transmission.
    Storyline,
}

/// A signal found at a frequency.
#[derive(Clone, Debug)]
pub struct RadioSignal {
    pub kind: SignalKind,
    pub frequency: u32,
    /// The decoding puzzle: a Braille pattern (8 bits) per row, 4 rows.
    pub pattern: [u8; 4],
    /// The decoded payload (text or coordinates).
    pub payload: String,
    /// Whether the signal has been decoded.
    pub decoded: bool,
}

impl RadioSignal {
    /// Generate a deterministic signal at `frequency`. The pattern and payload
    /// are derived from the frequency so they are reproducible.
    pub fn generate(frequency: u32, seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ (frequency as u64) * 0x5EEDA010);
        let kind = pick_signal_kind(&mut rng);
        let pattern = [
            (rng.next_u32() & 0xFF) as u8,
            (rng.next_u32() & 0xFF) as u8,
            (rng.next_u32() & 0xFF) as u8,
            (rng.next_u32() & 0xFF) as u8,
        ];
        let payload = make_payload(kind, frequency, &mut rng);
        RadioSignal {
            kind,
            frequency,
            pattern,
            payload,
            decoded: false,
        }
    }

    /// The signal's strength [0, 1] at a given offset from its center
    /// frequency. Falls off with distance (Gaussian-ish).
    pub fn strength_at(&self, tuned_frequency: u32) -> f32 {
        let diff = ((tuned_frequency as i32 - self.frequency as i32).abs()) as f32;
        let width = 8.0;
        (-(diff * diff) / (2.0 * width * width)).exp()
    }

    /// Whether the player is currently tuned close enough to receive the
    /// signal clearly.
    pub fn is_receiving(&self, tuned_frequency: u32) -> bool {
        self.strength_at(tuned_frequency) > 0.5
    }
}

/// The radio tuner: holds the current frequency, the band, and the signals.
pub struct RadioTuner {
    /// The frequency band start (kHz).
    pub band_start: u32,
    /// The frequency band end (kHz).
    pub band_end: u32,
    /// Current tuned frequency.
    pub frequency: u32,
    /// The signals found on the band.
    pub signals: Vec<RadioSignal>,
    /// Whether the radio is currently on.
    pub on: bool,
    /// Battery drain rate while on (per second).
    pub battery_drain: f32,
}

impl RadioTuner {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0x5EEDD000);
        let band_start = 7600;
        let band_end = 10800;
        let mut signals = Vec::new();
        // Spawn 4-7 signals across the band.
        let count = rng.range_i32(4, 7);
        let mut used: Vec<u32> = Vec::new();
        for _ in 0..count {
            let mut f = rng.range_i32(band_start as i32, band_end as i32) as u32;
            // Avoid overlapping frequencies.
            let mut tries = 0;
            while used.contains(&f) && tries < 10 {
                f = rng.range_i32(band_start as i32, band_end as i32) as u32;
                tries += 1;
            }
            used.push(f);
            signals.push(RadioSignal::generate(f, seed));
        }
        RadioTuner {
            band_start,
            band_end,
            frequency: band_start,
            signals,
            on: false,
            battery_drain: 1.5,
        }
    }

    /// Tune to a new frequency, clamped to the band.
    pub fn tune(&mut self, frequency: u32) {
        self.frequency = frequency.clamp(self.band_start, self.band_end);
    }

    /// Nudge the frequency by `delta` kHz.
    pub fn tune_by(&mut self, delta: i32) {
        let new = self.frequency as i32 + delta;
        self.tune(new as u32);
    }

    /// The signal currently being received (closest to the tuned frequency),
    /// if any.
    pub fn current_signal(&self) -> Option<&RadioSignal> {
        self.signals
            .iter()
            .filter(|s| s.is_receiving(self.frequency))
            .max_by(|a, b| {
                a.strength_at(self.frequency)
                    .partial_cmp(&b.strength_at(self.frequency))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    }

    /// Try to decode the current signal. Returns `true` if a signal was
    /// present and decoded.
    pub fn try_decode(&mut self) -> bool {
        // Capture the target frequency from the current signal (immutable
        // borrow ends here), then mutate.
        let target = match self.current_signal() {
            Some(sig) if !sig.decoded => Some(sig.frequency),
            _ => None,
        };
        if let Some(freq) = target {
            if let Some(sig) = self.signals.iter_mut().find(|s| s.frequency == freq) {
                sig.decoded = true;
                return true;
            }
        }
        false
    }

    /// The number of decoded signals.
    pub fn decoded_count(&self) -> usize {
        self.signals.iter().filter(|s| s.decoded).count()
    }
}

fn pick_signal_kind(rng: &mut Rng) -> SignalKind {
    // Weighted: static is common, towers less so.
    let roll = rng.next_u32() % 10;
    match roll {
        0..=3 => SignalKind::Static,
        4..=5 => SignalKind::Tower,
        6..=7 => SignalKind::Npc,
        8 => SignalKind::Sos,
        _ => SignalKind::Storyline,
    }
}

fn make_payload(kind: SignalKind, freq: u32, rng: &mut Rng) -> String {
    match kind {
        SignalKind::Static => "...".into(),
        SignalKind::Tower => {
            let x = rng.range_i32(-300, 300);
            let y = rng.range_i32(-300, 300);
            format!("TOWER {}:{}", x, y)
        }
        SignalKind::Npc => format!("NPC message @ {}kHz", freq),
        SignalKind::Sos => "SOS — distress call, coordinates follow".into(),
        SignalKind::Storyline => format!("Storyline transmission @ {}kHz", freq),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tuner_spawns_signals() {
        let tuner = RadioTuner::new(42);
        assert!(!tuner.signals.is_empty());
        assert!(tuner.signals.len() >= 4);
    }

    #[test]
    fn signal_strength_peaks_at_center() {
        let sig = RadioSignal::generate(9000, 1);
        let peak = sig.strength_at(9000);
        let far = sig.strength_at(9500);
        assert!(peak > 0.9);
        assert!(far < 0.1);
    }

    #[test]
    fn is_receiving_when_tuned_close() {
        let sig = RadioSignal::generate(9000, 1);
        assert!(sig.is_receiving(9000));
        assert!(!sig.is_receiving(10000));
    }

    #[test]
    fn tuning_clamps_to_band() {
        let mut tuner = RadioTuner::new(1);
        tuner.tune(5000); // below band
        assert_eq!(tuner.frequency, tuner.band_start);
        tuner.tune(20000); // above band
        assert_eq!(tuner.frequency, tuner.band_end);
        tuner.tune(9000);
        assert_eq!(tuner.frequency, 9000);
    }

    #[test]
    fn tune_by_moves_frequency() {
        let mut tuner = RadioTuner::new(1);
        let start = tuner.frequency;
        tuner.tune_by(100);
        assert!(tuner.frequency >= start);
    }

    #[test]
    fn decode_marks_signal() {
        let mut tuner = RadioTuner::new(1);
        // Tune to the first signal's frequency.
        let target = tuner.signals[0].frequency;
        tuner.tune(target);
        assert!(tuner.current_signal().is_some());
        assert!(tuner.try_decode());
        assert!(tuner.decoded_count() >= 1);
    }

    #[test]
    fn decode_no_signal_fails() {
        let mut tuner = RadioTuner::new(1);
        // Tune to a frequency with no signal (between signals).
        tuner.tune(tuner.band_start);
        // If there's a signal at the band start, decode; otherwise skip.
        if tuner.current_signal().is_none() {
            assert!(!tuner.try_decode());
        }
    }

    #[test]
    fn signals_are_deterministic() {
        let a = RadioTuner::new(99);
        let b = RadioTuner::new(99);
        assert_eq!(a.signals.len(), b.signals.len());
        assert_eq!(a.signals[0].frequency, b.signals[0].frequency);
        assert_eq!(a.signals[0].pattern, b.signals[0].pattern);
    }

    #[test]
    fn tower_signal_has_coordinates() {
        let mut found_tower = None;
        for _ in 0..50 {
            let sig = RadioSignal::generate(9000, 7);
            if sig.kind == SignalKind::Tower {
                found_tower = Some(sig);
                break;
            }
        }
        if let Some(sig) = found_tower {
            assert!(sig.payload.contains("TOWER"));
        }
    }
}
