//! Pure-Rust 5-band graphic equalizer (`FrameProcessor`).
//!
//! Runs inside [`PcmSource`](super::pcm_source::PcmSource) before loudness
//! normalisation and volume control, so EQ boosts are safely caught by the
//! loudness limiter and work identically on every stream codec and container.
//!
//! Bands:
//! - 60 Hz  (low shelf)
//! - 250 Hz (peaking, Q = 1.0)
//! - 1 kHz  (peaking, Q = 1.0)
//! - 4 kHz  (peaking, Q = 1.0)
//! - 12 kHz (high shelf)
//!
//! Filter design follows Robert Bristow-Johnson's Audio EQ Cookbook using
//! Transposed Direct Form II biquads. Bands at or above 45% of the stream's
//! sample rate are bypassed so low-rate streams stay unconditionally stable.
//! Transitions between presets, stations, and bypass state are smoothed so
//! switching never produces audible clicks or pops.

use std::f64::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicI8, Ordering::Relaxed};

use super::pcm_source::{FrameProcessor, SignalInfo};

pub const EQ_BAND_COUNT: usize = 5;
pub const EQ_FREQS_HZ: [f64; EQ_BAND_COUNT] = [60.0, 250.0, 1_000.0, 4_000.0, 12_000.0];
pub const EQ_LABELS: [&str; EQ_BAND_COUNT] = ["60Hz", "250Hz", "1kHz", "4kHz", "12kHz"];
pub const MIN_EQ_DB: i8 = -12;
pub const MAX_EQ_DB: i8 = 12;
pub const MAX_CUSTOM_PRESETS: usize = 32;
pub const MAX_PRESET_NAME_LEN: usize = 24;

/// How PulseDeck chooses which equalizer profile is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EqMode {
    /// One global EQ profile for every station.
    #[default]
    Global,
    /// Remember a separate EQ profile per station, falling back to Global.
    PerStation,
    /// Automatically pick a genre-matched EQ profile, while still honoring
    /// explicit per-station overrides when present.
    SmartAuto,
}

impl EqMode {
    pub fn key(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::PerStation => "per_station",
            Self::SmartAuto => "smart_auto",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Global => "Global",
            Self::PerStation => "Per-Station",
            Self::SmartAuto => "Smart Auto",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim().to_ascii_lowercase().as_str() {
            "global" | "classic" | "manual" => Some(Self::Global),
            "per_station" | "per-station" | "station" => Some(Self::PerStation),
            "smart_auto" | "smart-auto" | "smart" | "auto" => Some(Self::SmartAuto),
            _ => None,
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            Self::Global => Self::PerStation,
            Self::PerStation => Self::SmartAuto,
            Self::SmartAuto => Self::Global,
        }
    }

    pub fn cycle_prev(self) -> Self {
        match self {
            Self::Global => Self::SmartAuto,
            Self::PerStation => Self::Global,
            Self::SmartAuto => Self::PerStation,
        }
    }
}

/// Built-in equalizer presets plus `Custom` for arbitrary band gains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqPreset {
    Flat,
    Warm,
    Vocal,
    BassBoost,
    LateNight,
    Rock,
    Jazz,
    Electronic,
    Acoustic,
    Talk,
    Custom,
}

impl EqPreset {
    pub const BUILTINS: [Self; 10] = [
        Self::Flat,
        Self::Warm,
        Self::Vocal,
        Self::BassBoost,
        Self::LateNight,
        Self::Rock,
        Self::Jazz,
        Self::Electronic,
        Self::Acoustic,
        Self::Talk,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Warm => "warm",
            Self::Vocal => "vocal",
            Self::BassBoost => "bass_boost",
            Self::LateNight => "late_night",
            Self::Rock => "rock",
            Self::Jazz => "jazz",
            Self::Electronic => "electronic",
            Self::Acoustic => "acoustic",
            Self::Talk => "talk",
            Self::Custom => "custom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Flat => "Flat",
            Self::Warm => "Warm",
            Self::Vocal => "Vocal",
            Self::BassBoost => "Bass Boost",
            Self::LateNight => "Late Night",
            Self::Rock => "Rock",
            Self::Jazz => "Jazz",
            Self::Electronic => "Electronic",
            Self::Acoustic => "Acoustic",
            Self::Talk => "Talk / News",
            Self::Custom => "Custom",
        }
    }

    pub fn gains(self) -> [i8; EQ_BAND_COUNT] {
        match self {
            Self::Flat | Self::Custom => [0, 0, 0, 0, 0],
            Self::Warm => [3, 2, 0, -1, -2],
            Self::Vocal => [-2, 0, 3, 2, 0],
            Self::BassBoost => [5, 3, 0, 0, 0],
            Self::LateNight => [-3, 0, 2, 1, -2],
            Self::Rock => [3, 1, -1, 2, 3],
            Self::Jazz => [2, 1, 0, 1, 2],
            Self::Electronic => [4, 2, -1, 1, 3],
            Self::Acoustic => [1, 1, 1, 2, 1],
            Self::Talk => [-4, -1, 4, 3, -1],
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim().to_ascii_lowercase().as_str() {
            "flat" => Some(Self::Flat),
            "warm" => Some(Self::Warm),
            "vocal" => Some(Self::Vocal),
            "bass_boost" | "bass-boost" | "bassboost" => Some(Self::BassBoost),
            "late_night" | "late-night" | "latenight" => Some(Self::LateNight),
            "rock" => Some(Self::Rock),
            "jazz" => Some(Self::Jazz),
            "electronic" | "edm" => Some(Self::Electronic),
            "acoustic" | "classical" => Some(Self::Acoustic),
            "talk" | "news" | "speech" | "talk_news" => Some(Self::Talk),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    /// Match a gain array against the built-in presets, returning `Custom` if none matches.
    pub fn from_gains(gains: [i8; EQ_BAND_COUNT]) -> Self {
        let clamped = clamp_bands(gains);
        for preset in Self::BUILTINS {
            if preset.gains() == clamped {
                return preset;
            }
        }
        Self::Custom
    }

    #[cfg(test)]
    pub fn cycle_next(self) -> Self {
        match Self::BUILTINS.iter().position(|&p| p == self) {
            Some(idx) => Self::BUILTINS[(idx + 1) % Self::BUILTINS.len()],
            None => Self::Flat,
        }
    }
}

/// Sanitize a user-supplied custom preset name.
///
/// Allows ASCII letters, digits, spaces, `-`, and `_`, collapsing whitespace
/// and capping length at [`MAX_PRESET_NAME_LEN`]. Rejects empty names and
/// reserved built-in preset keys so user presets never shadow built-ins.
pub fn sanitize_custom_preset_name(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let truncated: String = collapsed.chars().take(MAX_PRESET_NAME_LEN).collect();
    let name = truncated.trim().to_string();
    if name.is_empty() {
        return None;
    }
    if EqPreset::from_key(&name).is_some() {
        return None;
    }
    Some(name)
}

/// Pick the best built-in preset for a station's genre and tags in Smart Auto mode.
pub fn smart_eq_preset_for_station(genre: &str, tags: &[String]) -> EqPreset {
    if let Some(preset) = classify_text_to_preset(genre) {
        return preset;
    }
    for tag in tags {
        if let Some(preset) = classify_text_to_preset(tag) {
            return preset;
        }
    }
    EqPreset::Flat
}

fn classify_text_to_preset(raw: &str) -> Option<EqPreset> {
    let text = raw.trim().to_ascii_lowercase();
    if text.is_empty() {
        return None;
    }
    let contains_any = |needles: &[&str]| needles.iter().any(|needle| text.contains(needle));

    if contains_any(&[
        "talk",
        "news",
        "speech",
        "spoken",
        "podcast",
        "sport",
        "public radio",
        "information",
        "audiobook",
        "drama",
        "comedy",
    ]) {
        return Some(EqPreset::Talk);
    }
    if contains_any(&[
        "electronic",
        "synthwave",
        "retrowave",
        "vaporwave",
        "cyberpunk",
        "edm",
        "techno",
        "house",
        "trance",
        "drum and bass",
        "drum & bass",
        "dnb",
        "dubstep",
        "electro",
        "dance",
        "club",
        "hip-hop",
        "hip hop",
        "hiphop",
        "rap",
        "trap",
        "bass",
    ]) {
        return Some(EqPreset::Electronic);
    }
    if contains_any(&[
        "rock",
        "metal",
        "punk",
        "grunge",
        "alternative",
        "indie",
        "hardcore",
    ]) {
        return Some(EqPreset::Rock);
    }
    if contains_any(&[
        "jazz", "blues", "soul", "funk", "r&b", "rnb", "swing", "bossa", "lounge", "motown",
    ]) {
        return Some(EqPreset::Jazz);
    }
    if contains_any(&[
        "classical",
        "classic",
        "acoustic",
        "folk",
        "instrumental",
        "piano",
        "guitar",
        "chamber",
        "opera",
        "orchestra",
        "symphon",
        "country",
    ]) {
        return Some(EqPreset::Acoustic);
    }
    if contains_any(&[
        "ambient",
        "chill",
        "downtempo",
        "lo-fi",
        "lofi",
        "study",
        "sleep",
        "meditation",
        "new age",
        "relax",
        "easy listening",
    ]) {
        return Some(EqPreset::Warm);
    }
    if contains_any(&["vocal", "pop", "hits", "top 40", "chanson", "ballad"]) {
        return Some(EqPreset::Vocal);
    }
    None
}

pub fn clamp_band_db(db: i8) -> i8 {
    db.clamp(MIN_EQ_DB, MAX_EQ_DB)
}

pub fn clamp_bands(gains: [i8; EQ_BAND_COUNT]) -> [i8; EQ_BAND_COUNT] {
    gains.map(clamp_band_db)
}

/// Linear headroom attenuation corresponding to the largest positive band boost.
///
/// Prevents boosted bands from clipping even when loudness normalisation is off.
pub fn auto_preamp_gain_linear(gains: [f64; EQ_BAND_COUNT]) -> f64 {
    let max_boost = gains.iter().copied().fold(0.0_f64, f64::max);
    if max_boost <= 1e-6 {
        1.0
    } else {
        10.0_f64.powf(-max_boost / 20.0)
    }
}

/// Lock-free equalizer settings shared between the engine and the live stream.
#[derive(Debug)]
pub struct EqControl {
    enabled: AtomicBool,
    auto_preamp: AtomicBool,
    bands: [AtomicI8; EQ_BAND_COUNT],
}

impl Default for EqControl {
    fn default() -> Self {
        Self::new(false, [0; EQ_BAND_COUNT], true)
    }
}

impl EqControl {
    pub fn new(enabled: bool, gains: [i8; EQ_BAND_COUNT], auto_preamp: bool) -> Self {
        let clamped = clamp_bands(gains);
        Self {
            enabled: AtomicBool::new(enabled),
            auto_preamp: AtomicBool::new(auto_preamp),
            bands: clamped.map(AtomicI8::new),
        }
    }

    pub fn set(&self, enabled: bool, gains: [i8; EQ_BAND_COUNT], auto_preamp: bool) {
        let clamped = clamp_bands(gains);
        for (slot, gain) in self.bands.iter().zip(clamped) {
            slot.store(gain, Relaxed);
        }
        self.auto_preamp.store(auto_preamp, Relaxed);
        self.enabled.store(enabled, Relaxed);
    }

    pub fn enabled(&self) -> bool {
        self.enabled.load(Relaxed)
    }

    pub fn auto_preamp(&self) -> bool {
        self.auto_preamp.load(Relaxed)
    }

    pub fn gains(&self) -> [i8; EQ_BAND_COUNT] {
        std::array::from_fn(|i| self.bands[i].load(Relaxed))
    }
}

#[derive(Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    bypass: bool,
}

impl BiquadCoeffs {
    const BYPASS: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
        bypass: true,
    };

    fn peaking(freq: f64, rate: f64, q: f64, gain_db: f64) -> Self {
        if gain_db.abs() < 1e-6 || freq <= 0.0 || freq >= rate * 0.45 {
            return Self::BYPASS;
        }
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            bypass: false,
        }
    }

    fn low_shelf(freq: f64, rate: f64, gain_db: f64) -> Self {
        if gain_db.abs() < 1e-6 || freq <= 0.0 || freq >= rate * 0.45 {
            return Self::BYPASS;
        }
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / rate;
        let cos_w0 = w0.cos();
        // Slope S = 1.0 => alpha = sin(w0)/2 * sqrt(2)
        let alpha = w0.sin() / 2.0 * std::f64::consts::SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            bypass: false,
        }
    }

    fn high_shelf(freq: f64, rate: f64, gain_db: f64) -> Self {
        if gain_db.abs() < 1e-6 || freq <= 0.0 || freq >= rate * 0.45 {
            return Self::BYPASS;
        }
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / 2.0 * std::f64::consts::SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            bypass: false,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, x: f64, c: &BiquadCoeffs) -> f64 {
        let x = if x.is_finite() { x } else { 0.0 };
        if c.bypass {
            return x;
        }
        let y = c.b0 * x + self.z1;
        let z1 = c.b1 * x - c.a1 * y + self.z2;
        let z2 = c.b2 * x - c.a2 * y;
        if y.is_finite() && z1.is_finite() && z2.is_finite() {
            self.z1 = z1;
            self.z2 = z2;
            y
        } else {
            self.z1 = 0.0;
            self.z2 = 0.0;
            0.0
        }
    }
}

/// Duration in seconds for smooth EQ transitions (bypass and preset glides).
const RAMP_DURATION_SECS: f64 = 0.020;
/// Maximum samples between biquad coefficient updates during a glide.
const GLIDE_BLOCK_FRAMES: usize = 128;

pub(super) struct Equalizer {
    control: std::sync::Arc<EqControl>,
    rate: u32,
    channels: u16,
    /// Smoothed per-band gains currently active in `coeffs`.
    current_gains: [f64; EQ_BAND_COUNT],
    /// Smoothed dry/wet mix (0.0 = bypassed, 1.0 = active).
    wet_mix: f64,
    /// Smoothed preamp linear gain (1.0 when auto_preamp is off or no boost).
    current_preamp: f64,
    coeffs: [BiquadCoeffs; EQ_BAND_COUNT],
    /// Per-channel filter state (supports mono and stereo).
    state: [[BiquadState; EQ_BAND_COUNT]; 2],
}

impl Equalizer {
    pub(super) fn new(control: std::sync::Arc<EqControl>) -> Self {
        Self {
            control,
            rate: 0,
            channels: 0,
            current_gains: [0.0; EQ_BAND_COUNT],
            wet_mix: 0.0,
            current_preamp: 1.0,
            coeffs: [BiquadCoeffs::BYPASS; EQ_BAND_COUNT],
            state: [[BiquadState::default(); EQ_BAND_COUNT]; 2],
        }
    }

    fn reset_state(&mut self) {
        self.state = [[BiquadState::default(); EQ_BAND_COUNT]; 2];
        self.current_gains = [0.0; EQ_BAND_COUNT];
        self.wet_mix = 0.0;
        self.current_preamp = 1.0;
        self.coeffs = [BiquadCoeffs::BYPASS; EQ_BAND_COUNT];
    }

    fn recompute_coeffs(&mut self, rate: u32) {
        let rate_f = f64::from(rate);
        self.coeffs = [
            BiquadCoeffs::low_shelf(EQ_FREQS_HZ[0], rate_f, self.current_gains[0]),
            BiquadCoeffs::peaking(EQ_FREQS_HZ[1], rate_f, 1.0, self.current_gains[1]),
            BiquadCoeffs::peaking(EQ_FREQS_HZ[2], rate_f, 1.0, self.current_gains[2]),
            BiquadCoeffs::peaking(EQ_FREQS_HZ[3], rate_f, 1.0, self.current_gains[3]),
            BiquadCoeffs::high_shelf(EQ_FREQS_HZ[4], rate_f, self.current_gains[4]),
        ];
    }
}

impl FrameProcessor for Equalizer {
    fn process(&mut self, frame: &mut [f32], info: SignalInfo) {
        let channels = usize::from(info.channels);
        let usable = (1..=2).contains(&channels)
            && info.rate >= 8_000
            && !frame.is_empty()
            && frame.len().is_multiple_of(channels);
        if !usable {
            if self.rate != 0 {
                self.reset_state();
                self.rate = 0;
            }
            return;
        }

        let enabled = self.control.enabled();
        let raw_gains = self.control.gains();
        let target_gains = raw_gains.map(f64::from);
        let auto_preamp = self.control.auto_preamp();
        let effectively_flat = !enabled || raw_gains == [0; EQ_BAND_COUNT];

        // True zero-cost passthrough once fully settled at bypass.
        if effectively_flat && self.wet_mix <= 1e-6 {
            if self.rate != 0 {
                self.reset_state();
                self.rate = 0;
            }
            return;
        }

        let format_changed = info.rate != self.rate || info.channels != self.channels;
        if format_changed {
            self.reset_state();
            self.channels = info.channels;
            self.rate = info.rate;
            if !effectively_flat {
                // Start cleanly at the target profile on stream open / format change.
                self.current_gains = target_gains;
                self.wet_mix = 1.0;
                self.current_preamp = if auto_preamp {
                    auto_preamp_gain_linear(target_gains)
                } else {
                    1.0
                };
                self.recompute_coeffs(info.rate);
            }
        }

        let target_wet = if effectively_flat { 0.0 } else { 1.0 };
        let ramp_frames = (f64::from(info.rate) * RAMP_DURATION_SECS).max(1.0);
        let wet_step = 1.0 / ramp_frames;

        // Process in short sub-blocks so band-gain glides update coefficients
        // smoothly without per-sample trig overhead.
        let block_samples = GLIDE_BLOCK_FRAMES * channels;
        for chunk in frame.chunks_mut(block_samples) {
            let frames_in_chunk = (chunk.len() / channels) as f64;
            let max_gain_step = (f64::from(MAX_EQ_DB) * 2.0) * (frames_in_chunk / ramp_frames);
            let mut gains_moved = false;
            if !effectively_flat {
                for (cur, tgt) in self.current_gains.iter_mut().zip(target_gains) {
                    let diff = tgt - *cur;
                    if diff.abs() > 1e-4 {
                        *cur += diff.clamp(-max_gain_step, max_gain_step);
                        gains_moved = true;
                    } else if (*cur - tgt).abs() > 0.0 {
                        *cur = tgt;
                        gains_moved = true;
                    }
                }
            }
            if gains_moved {
                self.recompute_coeffs(info.rate);
            }

            let target_preamp = if auto_preamp && !effectively_flat {
                auto_preamp_gain_linear(self.current_gains)
            } else {
                1.0
            };
            let preamp_step = 1.0 / ramp_frames;

            for sample_frame in chunk.chunks_exact_mut(channels) {
                let wet_diff = target_wet - self.wet_mix;
                if wet_diff.abs() > 1e-6 {
                    self.wet_mix =
                        (self.wet_mix + wet_diff.clamp(-wet_step, wet_step)).clamp(0.0, 1.0);
                } else {
                    self.wet_mix = target_wet;
                }

                let preamp_diff = target_preamp - self.current_preamp;
                if preamp_diff.abs() > 1e-6 {
                    self.current_preamp = (self.current_preamp
                        + preamp_diff.clamp(-preamp_step, preamp_step))
                    .clamp(0.1, 1.0);
                } else {
                    self.current_preamp = target_preamp;
                }

                let wet = self.wet_mix;
                let dry = 1.0 - wet;
                let preamp = self.current_preamp;

                for (ch, sample) in sample_frame.iter_mut().enumerate() {
                    let input = if sample.is_finite() {
                        f64::from(*sample)
                    } else {
                        0.0
                    };
                    let mut processed = input * preamp;
                    for band in 0..EQ_BAND_COUNT {
                        processed = self.state[ch][band].process(processed, &self.coeffs[band]);
                    }
                    let mixed = dry * input + wet * processed;
                    *sample = (mixed as f32).clamp(-1.0, 1.0);
                }
            }
        }

        if effectively_flat && self.wet_mix <= 1e-6 {
            self.reset_state();
            self.rate = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::sync::Arc;

    const RATE: u32 = 48_000;

    fn sine(freq: f64, amp: f32, rate: u32, secs: f32) -> Vec<f32> {
        let count = (secs * rate as f32) as usize;
        let mut out = Vec::with_capacity(count * 2);
        for i in 0..count {
            let v = amp * (2.0 * PI * freq * i as f64 / f64::from(rate)).sin() as f32;
            out.push(v);
            out.push(v);
        }
        out
    }

    fn rms_tail(samples: &[f32]) -> f32 {
        let tail = &samples[samples.len() / 2..];
        let sum: f64 = tail.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
        (sum / tail.len() as f64).sqrt() as f32
    }

    #[test]
    fn disabled_or_flat_eq_is_bit_for_bit_passthrough() {
        let control = Arc::new(EqControl::new(false, [6, 4, 2, -2, -4], true));
        let mut eq = Equalizer::new(Arc::clone(&control));
        let input = sine(1_000.0, 0.25, RATE, 0.2);
        let mut out = input.clone();
        eq.process(
            &mut out,
            SignalInfo {
                channels: 2,
                rate: RATE,
            },
        );
        assert_eq!(out, input);

        control.set(true, [0, 0, 0, 0, 0], true);
        eq.process(
            &mut out,
            SignalInfo {
                channels: 2,
                rate: RATE,
            },
        );
        assert_eq!(out, input);
    }

    #[test]
    fn low_shelf_boost_raises_bass_and_leaves_highs_alone() {
        let control = Arc::new(EqControl::new(true, [6, 0, 0, 0, 0], false));
        let mut eq = Equalizer::new(control);

        let bass_in = sine(50.0, 0.2, RATE, 0.5);
        let mut bass_out = bass_in.clone();
        eq.process(
            &mut bass_out,
            SignalInfo {
                channels: 2,
                rate: RATE,
            },
        );
        let bass_gain_db = 20.0 * (rms_tail(&bass_out) / rms_tail(&bass_in)).log10();
        assert!(
            bass_gain_db > 3.5 && bass_gain_db < 6.5,
            "expected ~+4..+6 dB at 50 Hz, got {bass_gain_db:.2} dB"
        );

        let high_in = sine(4_000.0, 0.2, RATE, 0.5);
        let mut high_out = high_in.clone();
        eq.process(
            &mut high_out,
            SignalInfo {
                channels: 2,
                rate: RATE,
            },
        );
        let high_gain_db = 20.0 * (rms_tail(&high_out) / rms_tail(&high_in)).log10();
        assert!(
            high_gain_db.abs() < 0.3,
            "expected ~0 dB at 4 kHz, got {high_gain_db:.2} dB"
        );
    }

    #[test]
    fn auto_preamp_attenuates_headroom_for_boosted_bands() {
        let control = Arc::new(EqControl::new(true, [6, 0, 0, 0, 0], true));
        let mut eq = Equalizer::new(control);

        // At 4 kHz (unboosted band), +6 dB bass boost with auto-preamp should
        // apply ~-6 dB headroom attenuation so boosted bass cannot clip.
        let high_in = sine(4_000.0, 0.4, RATE, 0.4);
        let mut high_out = high_in.clone();
        eq.process(
            &mut high_out,
            SignalInfo {
                channels: 2,
                rate: RATE,
            },
        );
        let high_gain_db = 20.0 * (rms_tail(&high_out) / rms_tail(&high_in)).log10();
        assert!(
            (high_gain_db + 6.0).abs() < 0.5,
            "expected ~-6 dB preamp headroom at 4 kHz, got {high_gain_db:.2} dB"
        );
    }

    #[test]
    fn bypass_transition_ramps_smoothly_without_step_jump() {
        let control = Arc::new(EqControl::new(true, [0, 0, -12, 0, 0], false));
        let mut eq = Equalizer::new(Arc::clone(&control));
        let info = SignalInfo {
            channels: 2,
            rate: RATE,
        };

        let mut warm = sine(1_000.0, 0.5, RATE, 0.1);
        eq.process(&mut warm, info);
        let last_active = *warm.last().unwrap();

        // Turn EQ off mid-stream: first sample must not jump abruptly to raw dry.
        control.set(false, [0, 0, -12, 0, 0], false);
        let mut tail = sine(1_000.0, 0.5, RATE, 0.05);
        eq.process(&mut tail, info);
        let step = (tail[0] - last_active).abs();
        assert!(
            step < 0.25,
            "expected smooth bypass transition, got step {step:.3}"
        );
        // After the 20 ms ramp, wet_mix reaches 0 and resets to bypass.
        assert!(eq.wet_mix <= 1e-6);
    }

    #[test]
    fn peaking_cut_attenuates_target_band_only() {
        let control = Arc::new(EqControl::new(true, [0, 0, 0, -6, 0], true));
        let mut eq = Equalizer::new(control);

        let target_in = sine(4_000.0, 0.3, RATE, 0.4);
        let mut target_out = target_in.clone();
        eq.process(
            &mut target_out,
            SignalInfo {
                channels: 2,
                rate: RATE,
            },
        );
        let target_db = 20.0 * (rms_tail(&target_out) / rms_tail(&target_in)).log10();
        assert!(
            (target_db + 6.0).abs() < 0.5,
            "expected ~-6 dB at 4 kHz, got {target_db:.2} dB"
        );

        let other_in = sine(250.0, 0.3, RATE, 0.4);
        let mut other_out = other_in.clone();
        eq.process(
            &mut other_out,
            SignalInfo {
                channels: 2,
                rate: RATE,
            },
        );
        let other_db = 20.0 * (rms_tail(&other_out) / rms_tail(&other_in)).log10();
        assert!(
            other_db.abs() < 0.3,
            "expected ~0 dB at 250 Hz, got {other_db:.2} dB"
        );
    }

    #[test]
    fn low_sample_rate_bypasses_bands_above_nyquist_without_instability() {
        let control = Arc::new(EqControl::new(true, [12, 12, 12, 12, 12], true));
        let mut eq = Equalizer::new(control);
        let mut samples = sine(1_000.0, 0.2, 8_000, 0.5);
        eq.process(
            &mut samples,
            SignalInfo {
                channels: 2,
                rate: 8_000,
            },
        );
        assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }

    #[test]
    fn preset_roundtrip_and_cycling() {
        for preset in EqPreset::BUILTINS {
            assert_eq!(EqPreset::from_key(preset.key()), Some(preset));
            assert_eq!(EqPreset::from_gains(preset.gains()), preset);
        }
        assert_eq!(EqPreset::from_gains([1, 2, 3, 4, 5]), EqPreset::Custom);
        assert_eq!(EqPreset::Flat.cycle_next(), EqPreset::Warm);
    }

    #[test]
    fn smart_eq_classifier_maps_genres_and_tags() {
        assert_eq!(
            smart_eq_preset_for_station("News & Talk", &[]),
            EqPreset::Talk
        );
        assert_eq!(
            smart_eq_preset_for_station("Synthwave", &[]),
            EqPreset::Electronic
        );
        assert_eq!(
            smart_eq_preset_for_station("Classic Rock", &[]),
            EqPreset::Rock
        );
        assert_eq!(
            smart_eq_preset_for_station("Smooth Jazz", &[]),
            EqPreset::Jazz
        );
        assert_eq!(
            smart_eq_preset_for_station("Classical", &[]),
            EqPreset::Acoustic
        );
        assert_eq!(
            smart_eq_preset_for_station("Custom", &["lofi".into(), "chill".into()]),
            EqPreset::Warm
        );
        assert_eq!(smart_eq_preset_for_station("Unknown", &[]), EqPreset::Flat);
    }

    #[test]
    fn sanitize_custom_preset_name_enforces_rules() {
        assert_eq!(
            sanitize_custom_preset_name("  My  Studio_1 "),
            Some("My Studio_1".to_string())
        );
        assert_eq!(sanitize_custom_preset_name("flat"), None);
        assert_eq!(sanitize_custom_preset_name("Custom"), None);
        assert_eq!(sanitize_custom_preset_name("   !!!  "), None);
        let long = "a".repeat(40);
        assert_eq!(
            sanitize_custom_preset_name(&long).map(|s| s.len()),
            Some(MAX_PRESET_NAME_LEN)
        );
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(24))]

        #[test]
        fn equalizer_output_is_always_finite_and_bounded(
            gains in prop::array::uniform5(-15i8..=15i8),
            auto_preamp in any::<bool>(),
            rate in prop_oneof![Just(8_000u32), Just(22_050), Just(44_100), Just(48_000)],
            channels in 1u16..=2u16,
            mut samples in proptest::collection::vec(-2.0f32..2.0, 20..1_000),
        ) {
            let usable = samples.len() - samples.len() % usize::from(channels);
            samples.truncate(usable);
            if let Some(first) = samples.first_mut() {
                *first = f32::NAN;
            }
            let control = Arc::new(EqControl::new(true, gains, auto_preamp));
            let mut eq = Equalizer::new(control);
            eq.process(&mut samples, SignalInfo { channels, rate });
            prop_assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        }
    }

    #[test]
    fn nan_and_inf_samples_do_not_poison_biquad_state() {
        let ctrl = std::sync::Arc::new(EqControl::new(false, [0; EQ_BAND_COUNT], true));
        ctrl.set(true, [12, -12, 12, -12, 12], true);
        let mut eq = Equalizer::new(ctrl);
        let info = SignalInfo {
            rate: 48_000,
            channels: 2,
        };

        let mut bad = vec![
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            0.5,
            f32::NAN,
            -0.5,
        ];
        eq.process(&mut bad, info);
        assert!(bad.iter().all(|s| s.is_finite()));

        // Subsequent clean audio must stay finite and non-zero.
        let mut clean: Vec<f32> = (0..1024)
            .flat_map(|i| {
                let s = (2.0 * PI * 440.0 * i as f64 / 48_000.0).sin() as f32 * 0.25;
                [s, s]
            })
            .collect();
        eq.process(&mut clean, info);
        assert!(clean.iter().all(|s| s.is_finite()));
        assert!(clean.iter().any(|s| s.abs() > 0.01));
    }

    #[test]
    fn rapid_sample_rate_and_channel_switches_stay_finite_and_stable() {
        let ctrl = std::sync::Arc::new(EqControl::new(false, [0; EQ_BAND_COUNT], true));
        ctrl.set(true, [9, 4, -6, 6, 9], true);
        let mut eq = Equalizer::new(ctrl);
        let formats = [
            SignalInfo {
                rate: 8_000,
                channels: 1,
            },
            SignalInfo {
                rate: 44_100,
                channels: 2,
            },
            SignalInfo {
                rate: 96_000,
                channels: 2,
            },
            SignalInfo {
                rate: 192_000,
                channels: 1,
            },
            SignalInfo {
                rate: 22_050,
                channels: 2,
            },
            SignalInfo {
                rate: 48_000,
                channels: 2,
            },
        ];
        for info in formats {
            let mut buf: Vec<f32> = (0..256 * usize::from(info.channels))
                .map(|i| ((i as f32 * 0.13).sin()) * 0.4)
                .collect();
            eq.process(&mut buf, info);
            assert!(
                buf.iter().all(|s| s.is_finite()),
                "non-finite output at {info:?}"
            );
        }
    }

    proptest::proptest! {
        #[test]
        fn proptest_equalizer_never_emits_non_finite_for_arbitrary_gains_and_rates(
            gains in proptest::array::uniform5(-12i8..=12i8),
            rate in 8_000u32..=192_000u32,
            channels in 1u16..=2u16,
            auto_preamp in proptest::prelude::any::<bool>(),
        ) {
            let ctrl = std::sync::Arc::new(EqControl::new(false, [0; EQ_BAND_COUNT], true));
            ctrl.set(true, gains, auto_preamp);
            let mut eq = Equalizer::new(ctrl);
            let info = SignalInfo { rate, channels };
            let mut buf: Vec<f32> = (0..128 * usize::from(channels))
                .map(|i| ((i as f32 * 0.21).sin()) * 0.5)
                .collect();
            eq.process(&mut buf, info);
            proptest::prop_assert!(buf.iter().all(|s| s.is_finite()));
        }
    }
}
