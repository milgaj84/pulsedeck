use super::*;

mod fft;
pub mod gradient;
mod spectrum;

use fft::*;
use spectrum::*;

impl App {
    /// Run Fast Fourier Transform (FFT) on the audio samples and update the spectrum peaks with gravity decay.
    pub fn update_visualizer(&mut self) {
        if self.playback.view.state == PlaybackState::Connecting
            && self.ui.visualizer_mode == VisualizerMode::Spectrum
        {
            update_connecting_spectrum_peaks(&mut self.ui.visualizer_peaks, self.ui.tick_count);
            self.ui.visualizer_peak_holds.clear();
            return;
        }

        if !playback_drives_sample_visualizer(&self.playback.view.state) {
            // Gradually decay peaks and peak-hold caps when stopped/paused.
            for peak in &mut self.ui.visualizer_peaks {
                *peak = (*peak * 0.82).max(0.0);
                if *peak < 0.005 {
                    *peak = 0.0;
                }
            }
            for hold in &mut self.ui.visualizer_peak_holds {
                *hold = (*hold - 0.03).max(0.0);
            }
            self.ui.visualizer_agc_gain =
                self.ui.visualizer_agc_gain + (1.0 - self.ui.visualizer_agc_gain) * 0.05;
            return;
        }

        // Extract raw samples from the circular buffer.
        let mut samples = Vec::new();
        if let Ok(buf) = self.playback.sample_buffer.lock() {
            let n = buf.len();
            let window_size = 512;
            if n >= window_size {
                let start_idx = n - window_size;
                samples.extend(buf.iter().skip(start_idx).take(window_size).copied());
            } else {
                samples.extend(buf.iter().copied());
                while samples.len() < window_size {
                    samples.push(0.0);
                }
            }
        }

        if samples.is_empty() {
            return;
        }

        let n = samples.len();
        // 1. Apply Hanning window to minimize spectral leakage.
        let mut windowed = vec![0.0; n];
        for i in 0..n {
            let w = 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (n - 1) as f32).cos());
            let sample = if samples[i].is_finite() {
                samples[i].clamp(-4.0, 4.0)
            } else {
                0.0
            };
            windowed[i] = sample * w;
        }

        // 2. Perform Radix-2 Cooley-Tukey FFT.
        let fft_input: Vec<Complex> = windowed.into_iter().map(Complex::from_real).collect();
        let mut fft_output = vec![Complex::zero(); n];
        fft_rec(&fft_input, &mut fft_output);

        // 3. Map bins logarithmically to equal-width frequency bands.
        let bins_count = n / 2;

        if self.ui.visualizer_peaks.len() != SPECTRUM_ANALYSIS_BANDS {
            self.ui.visualizer_peaks = vec![0.0; SPECTRUM_ANALYSIS_BANDS];
        }
        if self.ui.visualizer_peak_holds.len() != SPECTRUM_ANALYSIS_BANDS {
            self.ui.visualizer_peak_holds = vec![0.0; SPECTRUM_ANALYSIS_BANDS];
        }

        let mut raw_targets = Vec::with_capacity(SPECTRUM_ANALYSIS_BANDS);
        for band in 0..SPECTRUM_ANALYSIS_BANDS {
            let avg =
                average_log_band_energy(&fft_output, band, SPECTRUM_ANALYSIS_BANDS, bins_count, n);
            let target = spectrum_target(avg, band, SPECTRUM_ANALYSIS_BANDS);
            raw_targets.push(target);
        }

        // Smooth adaptive auto-gain (AGC) keeps quiet and loud stations equally readable.
        let frame_peak = raw_targets.iter().copied().fold(0.0_f32, f32::max);
        self.ui.visualizer_agc_gain = step_visualizer_agc(self.ui.visualizer_agc_gain, frame_peak);
        let agc = self.ui.visualizer_agc_gain;
        let targets: Vec<f32> = raw_targets
            .into_iter()
            .map(|t| (t * agc).clamp(0.0, 0.94))
            .collect();

        let targets = smooth_spectrum_targets(&targets);
        let treble_variance =
            treble_delta_variance(&targets, &self.ui.visualizer_peaks, SPECTRUM_ANALYSIS_BANDS);

        for (band, target) in targets.iter().copied().enumerate() {
            let target =
                preserve_treble_variance(target, band, SPECTRUM_ANALYSIS_BANDS, treble_variance);
            let current = self.ui.visualizer_peaks[band];
            let next_peak = if target > current {
                target // Fast rise.
            } else {
                let release = spectrum_release_curve(band, SPECTRUM_ANALYSIS_BANDS);
                (current - release).max(target).max(0.0)
            };
            self.ui.visualizer_peaks[band] = next_peak;

            // Studio peak-hold cap: latches immediately to new peaks, drifts down slowly.
            let prev_hold = self.ui.visualizer_peak_holds[band];
            self.ui.visualizer_peak_holds[band] = if next_peak >= prev_hold {
                next_peak
            } else {
                (prev_hold - 0.014).max(next_peak).max(0.0)
            };
        }
    }
}

/// Smoothly adapts spectrum display gain toward a comfortable visual envelope
/// (`~0.72` peak) so quiet stations stay lively and loud stations avoid ceiling pin.
fn step_visualizer_agc(current_gain: f32, frame_peak: f32) -> f32 {
    const TARGET_PEAK: f32 = 0.72;
    const MIN_GAIN: f32 = 0.75;
    const MAX_GAIN: f32 = 1.85;
    const ACTIVE_FLOOR: f32 = 0.04;

    if !current_gain.is_finite() || current_gain <= 0.0 {
        return 1.0;
    }
    if frame_peak < ACTIVE_FLOOR {
        // Slowly relax back toward unity during silence.
        return (current_gain + (1.0 - current_gain) * 0.02).clamp(MIN_GAIN, MAX_GAIN);
    }
    let desired = (TARGET_PEAK / frame_peak).clamp(MIN_GAIN, MAX_GAIN);
    // Faster attenuation on loud transients, gentle boost on quiet passages.
    let alpha = if desired < current_gain { 0.12 } else { 0.03 };
    (current_gain + (desired - current_gain) * alpha).clamp(MIN_GAIN, MAX_GAIN)
}

fn playback_drives_sample_visualizer(playback: &PlaybackState) -> bool {
    matches!(
        playback,
        PlaybackState::Playing | PlaybackState::FadingOut { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fading_out_drives_sample_visualizer() {
        assert!(playback_drives_sample_visualizer(&PlaybackState::Playing));
        assert!(playback_drives_sample_visualizer(
            &PlaybackState::FadingOut {
                current_volume: 0.4,
            }
        ));
        assert!(!playback_drives_sample_visualizer(&PlaybackState::Stopped));
        assert!(!playback_drives_sample_visualizer(&PlaybackState::Paused));
    }

    #[test]
    fn visualizer_agc_boosts_quiet_signals_and_tames_loud_peaks_within_bounds() {
        let mut gain = 1.0;
        for _ in 0..80 {
            gain = step_visualizer_agc(gain, 0.25);
        }
        assert!(
            gain > 1.3 && gain <= 1.85,
            "expected gentle boost, got {gain}"
        );

        for _ in 0..40 {
            gain = step_visualizer_agc(gain, 0.92);
        }
        assert!(
            (0.75..0.95).contains(&gain),
            "expected attenuation, got {gain}"
        );
    }

    #[test]
    fn update_visualizer_sanitizes_non_finite_samples_without_poisoning_peaks() {
        let mut app = App::new(crate::favorites::Library::in_memory(vec![]));
        app.playback.view.state = PlaybackState::Playing;
        {
            let mut buf = app.playback.sample_buffer.lock().unwrap();
            for i in 0..512 {
                buf.push_back(if i % 7 == 0 {
                    f32::NAN
                } else if i % 11 == 0 {
                    f32::INFINITY
                } else {
                    0.25
                });
            }
        }
        app.update_visualizer();
        assert!(app.ui.visualizer_peaks.iter().all(|v| v.is_finite()));
        assert!(app.ui.visualizer_peak_holds.iter().all(|v| v.is_finite()));
        assert!(app.ui.visualizer_agc_gain.is_finite());
    }
}
