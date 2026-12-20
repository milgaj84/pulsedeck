use crate::app::PlaybackState;
use std::time::{Duration, Instant};

/// Background polling interval after fast reconnect attempts are exhausted so
/// playback resumes automatically when Wi-Fi or suspend/resume recovers.
const SLOW_POLL_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub struct Reconnect {
    attempts: u8,
    max_attempts: u8,
    backoff_seconds: Vec<u64>,
    next_attempt_at: Option<Instant>,
    armed_url: Option<String>,
    in_flight: bool,
    slow_poll_at: Option<Instant>,
    jitter_enabled: bool,
}

impl Reconnect {
    pub fn new(max_attempts: u8, backoff_seconds: Vec<u64>) -> Self {
        Self {
            attempts: 0,
            max_attempts,
            backoff_seconds,
            next_attempt_at: None,
            armed_url: None,
            in_flight: false,
            slow_poll_at: None,
            jitter_enabled: false,
        }
    }

    pub fn arm(&mut self, url: String, now: Instant) {
        if self.armed_url.as_deref() != Some(url.as_str()) {
            self.attempts = 0;
            self.slow_poll_at = None;
        }
        self.armed_url = Some(url);
        self.in_flight = false;
        let backoff = self
            .backoff_seconds
            .get(self.attempts as usize)
            .or_else(|| self.backoff_seconds.last())
            .copied()
            .unwrap_or(5);
        let delay = self.apply_jitter(Duration::from_secs(backoff), self.attempts);
        self.next_attempt_at = Some(now + delay);
        if self.attempts >= self.max_attempts {
            let slow_delay = self.apply_jitter(SLOW_POLL_INTERVAL, self.attempts.wrapping_add(17));
            self.slow_poll_at = Some(now + slow_delay);
        }
    }

    pub fn disarm(&mut self) {
        self.attempts = 0;
        self.next_attempt_at = None;
        self.armed_url = None;
        self.in_flight = false;
        self.slow_poll_at = None;
    }

    /// Returns the url to retry when it is time and fast attempts remain.
    pub fn take_due(&mut self, now: Instant) -> Option<String> {
        let due = self.next_attempt_at.is_some_and(|t| now >= t);
        if due && self.attempts < self.max_attempts {
            self.attempts += 1;
            self.next_attempt_at = None;
            self.in_flight = true;
            self.armed_url.clone()
        } else {
            None
        }
    }

    /// Returns the url for a quiet background slow-poll check after fast attempts
    /// have been exhausted, rescheduling the next check 30 seconds later.
    pub fn take_slow_poll(&mut self, now: Instant) -> Option<String> {
        if !self.is_exhausted_failure() {
            return None;
        }
        let due = self.slow_poll_at.is_some_and(|t| now >= t);
        if due {
            self.slow_poll_at = None;
            self.in_flight = true;
            self.armed_url.clone()
        } else {
            None
        }
    }

    pub fn schedule_slow_poll(&mut self, now: Instant) {
        if self.armed_url.is_some() && self.exhausted() {
            self.in_flight = false;
            let slow_delay = self.apply_jitter(SLOW_POLL_INTERVAL, self.attempts.wrapping_add(31));
            self.slow_poll_at = Some(now + slow_delay);
        }
    }

    /// Enable or disable bounded ±20% jitter on reconnect intervals.
    pub fn with_jitter(mut self, enabled: bool) -> Self {
        self.jitter_enabled = enabled;
        self
    }

    fn apply_jitter(&self, base: Duration, salt: u8) -> Duration {
        if !self.jitter_enabled {
            return base;
        }
        let seed = jitter_seed(self.armed_url.as_deref().unwrap_or(""), salt);
        jittered_delay(base, seed)
    }

    pub fn exhausted(&self) -> bool {
        self.attempts >= self.max_attempts
    }

    /// True only after all reconnect attempts have been tried AND the last
    /// attempt has already failed (not while the final attempt is still connecting).
    pub fn is_exhausted_failure(&self) -> bool {
        self.exhausted() && !self.in_flight && self.armed_url.is_some()
    }

    pub fn is_slow_polling(&self) -> bool {
        self.is_exhausted_failure() && self.slow_poll_at.is_some()
    }

    /// Seconds remaining until the next fast or slow-poll reconnect attempt.
    pub fn next_retry_in_secs(&self, now: Instant) -> Option<u64> {
        if self.in_flight || self.armed_url.is_none() {
            return None;
        }
        let target = if self.attempts < self.max_attempts {
            self.next_attempt_at?
        } else {
            self.slow_poll_at?
        };
        let remaining = target.saturating_duration_since(now);
        Some(
            remaining
                .as_secs()
                .max(usize::from(!remaining.is_zero()) as u64),
        )
    }

    pub fn attempt(&self) -> u8 {
        self.attempts
    }

    pub fn max(&self) -> u8 {
        self.max_attempts
    }

    /// Update max_attempts and backoff_seconds without resetting in-flight state.
    /// Preserves `armed_url`, `attempts`, and `next_attempt_at`.
    pub fn update_params(&mut self, max_attempts: u8, backoff_seconds: Vec<u64>) {
        self.max_attempts = max_attempts;
        self.backoff_seconds = backoff_seconds;
    }
}

/// Deterministic lightweight hash for per-stream, per-attempt jitter spreading.
fn jitter_seed(url: &str, salt: u8) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325 ^ u64::from(salt).wrapping_mul(0x9e3779b97f4a7c15);
    for &b in url.as_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Applies bounded ±20% jitter to `base` (minimum 1s when `base >= 1s`).
pub(super) fn jittered_delay(base: Duration, seed: u64) -> Duration {
    let base_ms = base.as_millis() as u64;
    if base_ms == 0 {
        return Duration::ZERO;
    }
    // Map seed uniformly into [800, 1200] permille (0.80x .. 1.20x).
    let factor_permille = 800 + (seed % 401);
    let jittered_ms = ((base_ms as u128 * factor_permille as u128) / 1000) as u64;
    Duration::from_millis(jittered_ms.max(1000.min(base_ms)))
}

impl Default for Reconnect {
    fn default() -> Self {
        Self::new(3, vec![3, 6, 12])
    }
}

impl super::App {
    fn next_backup_stream_url(&self) -> Option<(String, usize, usize)> {
        let station = self.now_playing()?;
        let urls = station.stream_urls();
        let next_idx = self.playback.active_stream_url_index.saturating_add(1);
        let url = urls.get(next_idx)?;
        Some(((*url).to_string(), next_idx, urls.len()))
    }

    pub fn reconnect_countdown_label(&self, now: Instant) -> Option<String> {
        let secs = self.playback.reconnect.next_retry_in_secs(now)?;
        if self.playback.reconnect.is_slow_polling() {
            Some(format!("Waiting for network (retry in {secs}s)"))
        } else {
            let next_n = self.playback.reconnect.attempt().saturating_add(1);
            let max = self.playback.reconnect.max();
            Some(format!("Reconnecting in {secs}s ({next_n}/{max})"))
        }
    }

    pub(super) fn drive_reconnect(&mut self, now: Instant) {
        if let Some(url) = self.playback.reconnect.take_due(now) {
            self.playback.elapsed_timer.reset();
            let (n, max) = (
                self.playback.reconnect.attempt(),
                self.playback.reconnect.max(),
            );
            self.playback.diagnostics.reconnect_attempts = n;
            self.set_info_notice(format!("Reconnecting ({n}/{max})"));
            self.playback.view.state = PlaybackState::Connecting;
            if self.send_audio_command(crate::audio::AudioCommand::Play(url)) {
                self.sync_volume();
                self.sync_equalizer();
            }
        } else if self.playback.reconnect.is_exhausted_failure()
            && matches!(self.playback.view.state, PlaybackState::Connecting)
        {
            if let Some((backup_url, idx, total)) = self.next_backup_stream_url() {
                self.playback.active_stream_url_index = idx;
                self.playback.reconnect.disarm();
                self.playback.elapsed_timer.reset();
                let mirror_num = idx + 1;
                self.playback.diagnostics.last_recovery =
                    Some(format!("Failover to backup stream ({mirror_num}/{total})"));
                self.set_info_notice(format!(
                    "Switching to backup stream ({mirror_num}/{total})..."
                ));
                self.playback.view.state = PlaybackState::Connecting;
                if self.send_audio_command(crate::audio::AudioCommand::Play(backup_url)) {
                    self.sync_volume();
                    self.sync_equalizer();
                }
            } else {
                self.playback.active_stream_url_index = 0;
                self.playback.view.state = PlaybackState::Error("Reconnect failed".into());
                self.playback.reconnect.schedule_slow_poll(now);
                self.playback.diagnostics.last_recovery =
                    Some("Waiting for network (background retry every 30s)".to_string());
            }
        } else if matches!(self.playback.view.state, PlaybackState::Error(_)) {
            if let Some(url) = self.playback.reconnect.take_slow_poll(now) {
                self.playback.elapsed_timer.reset();
                self.playback.diagnostics.last_recovery =
                    Some("Background network check...".to_string());
                self.playback.view.state = PlaybackState::Connecting;
                if self.send_audio_command(crate::audio::AudioCommand::Play(url)) {
                    self.sync_volume();
                    self.sync_equalizer();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exhausted_fast_retries_fail_over_to_station_backup_url() {
        let mut st = crate::radio::Station::basic(
            "Mirror FM",
            "http://primary.example/live",
            "Jazz",
            "US",
            128,
        );
        st.backup_urls = vec!["http://backup.example/live".to_string()];
        let mut app = crate::app::App::new(crate::favorites::Library::in_memory(vec![st]));
        app.ui.nav.selected = 0;
        app.play_selected();

        let mut t = Instant::now();
        app.playback.view.state = PlaybackState::Connecting;
        for _ in 0..3 {
            app.playback
                .reconnect
                .arm("http://primary.example/live".to_string(), t);
            t += Duration::from_secs(20);
            assert!(app.playback.reconnect.take_due(t).is_some());
        }
        app.playback
            .reconnect
            .arm("http://primary.example/live".to_string(), t);
        assert!(app.playback.reconnect.is_exhausted_failure());

        app.drive_reconnect(t + Duration::from_secs(1));
        assert_eq!(app.playback.active_stream_url_index, 1);
        assert_eq!(app.playback.view.state, PlaybackState::Connecting);
        assert!(app
            .playback
            .diagnostics
            .last_recovery
            .as_deref()
            .is_some_and(|s| s.contains("backup stream (2/2)")));
    }

    #[test]
    fn test_reconnect_backoff_and_attempts() {
        let mut rec = Reconnect::default();
        let now = Instant::now();
        let url = "http://radio".to_string();

        // Initial arm
        rec.arm(url.clone(), now);
        assert_eq!(rec.attempts, 0);
        assert_eq!(rec.armed_url.as_ref().unwrap(), &url);
        assert!(!rec.exhausted());

        // Not due yet
        assert!(rec.take_due(now).is_none());

        // Due after 3s (first backoff)
        let due_time = now + Duration::from_secs(3);
        assert_eq!(rec.take_due(due_time), Some(url.clone()));
        assert_eq!(rec.attempts, 1);

        // Arm again (represents attempt failure)
        rec.arm(url.clone(), due_time);
        assert_eq!(rec.attempts, 1); // persists attempt count for same url

        // Due after 6s (second backoff)
        let due_time_2 = due_time + Duration::from_secs(6);
        assert_eq!(rec.take_due(due_time_2), Some(url.clone()));
        assert_eq!(rec.attempts, 2);

        // Arm again
        rec.arm(url.clone(), due_time_2);

        // Due after 12s (third backoff)
        let due_time_3 = due_time_2 + Duration::from_secs(12);
        assert_eq!(rec.take_due(due_time_3), Some(url.clone()));
        assert_eq!(rec.attempts, 3);
        assert!(rec.exhausted());

        // Arm again - should be exhausted
        rec.arm(url.clone(), due_time_3);
        assert!(rec.exhausted());
        assert!(rec.take_due(due_time_3 + Duration::from_secs(12)).is_none());

        // Disarm resets everything
        rec.disarm();
        assert_eq!(rec.attempts, 0);
        assert!(rec.armed_url.is_none());
        assert!(!rec.exhausted());
    }

    #[test]
    fn test_reconnect_different_url_resets() {
        let mut rec = Reconnect::default();
        let now = Instant::now();

        rec.arm("http://a".to_string(), now);
        rec.take_due(now + Duration::from_secs(3));
        assert_eq!(rec.attempts, 1);

        // Arming a different URL resets attempts to 0
        rec.arm("http://b".to_string(), now);
        assert_eq!(rec.attempts, 0);
    }

    #[test]
    fn test_take_due_at_exact_deadline_returns_url() {
        let mut rec = Reconnect::default();
        let now = Instant::now();
        let url = "http://exact-boundary".to_string();

        rec.arm(url.clone(), now);

        // First backoff is 3 seconds; calling at exactly now + 3s should return the URL.
        let deadline = now + Duration::from_secs(3);
        assert_eq!(rec.take_due(deadline), Some(url));
    }

    #[test]
    fn test_take_due_one_nanosecond_before_deadline_returns_none() {
        let mut rec = Reconnect::default();
        let now = Instant::now();
        let url = "http://one-ns-early".to_string();

        rec.arm(url, now);

        // 1 nanosecond before the 3-second deadline
        let before_deadline = now + Duration::from_secs(3) - Duration::from_nanos(1);
        assert_eq!(rec.take_due(before_deadline), None);
    }

    #[test]
    fn test_exhaustion_persists_until_disarm() {
        let mut rec = Reconnect::default();
        let now = Instant::now();
        let url = "http://exhaust-me".to_string();

        // Consume all 3 attempts
        rec.arm(url.clone(), now);
        let t1 = now + Duration::from_secs(3);
        assert!(rec.take_due(t1).is_some());

        rec.arm(url.clone(), t1);
        let t2 = t1 + Duration::from_secs(6);
        assert!(rec.take_due(t2).is_some());

        rec.arm(url.clone(), t2);
        let t3 = t2 + Duration::from_secs(12);
        assert!(rec.take_due(t3).is_some());
        assert!(rec.exhausted());

        // Re-arm same URL after exhaustion — take_due must return None
        rec.arm(url.clone(), t3);
        let t4 = t3 + Duration::from_secs(100);
        assert_eq!(rec.take_due(t4), None);

        // Disarm clears exhaustion, allowing re-use
        rec.disarm();
        assert!(!rec.exhausted());
        rec.arm(url.clone(), t4);
        let t5 = t4 + Duration::from_secs(3);
        assert_eq!(rec.take_due(t5), Some(url));
    }

    #[test]
    fn test_different_url_after_exhaustion_resets_and_fires() {
        let mut rec = Reconnect::default();
        let now = Instant::now();
        let url_a = "http://old-url".to_string();
        let url_b = "http://new-url".to_string();

        // Exhaust attempts on url_a
        rec.arm(url_a.clone(), now);
        let t1 = now + Duration::from_secs(3);
        assert!(rec.take_due(t1).is_some());

        rec.arm(url_a.clone(), t1);
        let t2 = t1 + Duration::from_secs(6);
        assert!(rec.take_due(t2).is_some());

        rec.arm(url_a.clone(), t2);
        let t3 = t2 + Duration::from_secs(12);
        assert!(rec.take_due(t3).is_some());
        assert!(rec.exhausted());

        // Arm a different URL — attempts reset to 0
        rec.arm(url_b.clone(), t3);
        assert_eq!(rec.attempts, 0);
        assert!(!rec.exhausted());

        // After the new backoff (3s), the new URL is returned
        let t4 = t3 + Duration::from_secs(3);
        assert_eq!(rec.take_due(t4), Some(url_b));
    }

    #[test]
    fn test_custom_max_attempts_respected() {
        let mut rec = Reconnect::new(5, vec![1, 2, 4]);
        let now = Instant::now();
        let url = "http://custom".to_string();

        assert_eq!(rec.max(), 5);

        let mut t = now;
        for i in 0..5 {
            rec.arm(url.clone(), t);
            let backoff = [1, 2, 4][i.min(2)];
            t += Duration::from_secs(backoff);
            assert_eq!(rec.take_due(t), Some(url.clone()));
        }
        assert!(rec.exhausted());
        assert_eq!(rec.attempts, 5);
    }

    #[test]
    fn test_custom_backoff_list_used() {
        let mut rec = Reconnect::new(3, vec![1, 2, 4]);
        let now = Instant::now();
        let url = "http://backoff-test".to_string();

        // Attempt 0 → backoff 1s
        rec.arm(url.clone(), now);
        assert!(rec.take_due(now + Duration::from_secs(1)).is_some());

        // Attempt 1 → backoff 2s
        let t1 = now + Duration::from_secs(1);
        rec.arm(url.clone(), t1);
        assert!(rec.take_due(t1 + Duration::from_secs(2)).is_some());

        // Attempt 2 → backoff 4s
        let t2 = t1 + Duration::from_secs(2);
        rec.arm(url.clone(), t2);
        assert!(rec.take_due(t2 + Duration::from_secs(4)).is_some());
        assert!(rec.exhausted());
    }

    #[test]
    fn test_backoff_last_element_repeats_for_overflow() {
        let mut rec = Reconnect::new(5, vec![2, 5]);
        let now = Instant::now();
        let url = "http://overflow".to_string();

        // Attempt 0 → backoff[0] = 2s
        rec.arm(url.clone(), now);
        let t1 = now + Duration::from_secs(2);
        assert_eq!(rec.take_due(t1), Some(url.clone()));

        // Attempt 1 → backoff[1] = 5s
        rec.arm(url.clone(), t1);
        let t2 = t1 + Duration::from_secs(5);
        assert_eq!(rec.take_due(t2), Some(url.clone()));

        // Attempt 2 → backoff[min(2, 1)] = backoff[1] = 5s (last repeats)
        rec.arm(url.clone(), t2);
        let t3 = t2 + Duration::from_secs(5);
        assert_eq!(rec.take_due(t3), Some(url.clone()));

        // Attempt 3 → also 5s (still overflow)
        rec.arm(url.clone(), t3);
        let t4 = t3 + Duration::from_secs(5);
        assert_eq!(rec.take_due(t4), Some(url.clone()));

        // Attempt 4 → also 5s
        rec.arm(url.clone(), t4);
        let t5 = t4 + Duration::from_secs(5);
        assert_eq!(rec.take_due(t5), Some(url.clone()));

        assert!(rec.exhausted());
        assert_eq!(rec.attempts, 5);
    }

    /// **Validates: Requirements 2.4**
    #[test]
    fn test_update_params_changes_max_and_backoff() {
        let mut rec = Reconnect::new(3, vec![3, 6, 12]);
        assert_eq!(rec.max(), 3);

        rec.update_params(5, vec![1, 2, 4]);

        assert_eq!(rec.max(), 5);

        // Verify new backoff is used: first backoff should be 1s
        let now = Instant::now();
        rec.arm("http://test".to_string(), now);
        let t1 = now + Duration::from_secs(1);
        assert_eq!(rec.take_due(t1), Some("http://test".to_string()));
    }

    /// **Validates: Requirements 2.4**
    #[test]
    fn test_update_params_preserves_armed_url_and_attempts() {
        let mut rec = Reconnect::new(3, vec![3, 6, 12]);
        let now = Instant::now();
        let url = "http://armed".to_string();

        // Arm a URL and make one attempt
        rec.arm(url.clone(), now);
        let t1 = now + Duration::from_secs(3);
        assert_eq!(rec.take_due(t1), Some(url.clone()));
        assert_eq!(rec.attempt(), 1);

        // Update params
        rec.update_params(5, vec![1, 2, 4]);

        // armed_url and attempts should be preserved
        assert_eq!(rec.attempt(), 1);
        // Re-arm same URL to verify armed_url was preserved (attempts won't reset)
        rec.arm(url.clone(), t1);
        assert_eq!(rec.attempt(), 1); // still 1, same URL means no reset
    }

    /// **Validates: Requirements 3.1, 3.2**
    #[test]
    fn test_drive_reconnect_resets_elapsed_timer() {
        use super::super::startup::AppParts;
        use super::super::ui_state::UiState;
        use super::super::{App, DisplayMode, LayoutMode, VisualizerMode};
        use crate::audio::MockAudioSink;
        use crate::favorites::Library;
        use crate::radio::Station;
        use std::collections::VecDeque;
        use std::sync::{Arc, Mutex};

        let library = Library::in_memory(vec![Station::basic(
            "Test",
            "http://test-stream",
            "Radio",
            "US",
            128,
        )]);
        let parts = AppParts {
            library,
            ui_state: UiState::from_app_values(
                50,
                false,
                LayoutMode::Split,
                VisualizerMode::RealOscilloscope,
                DisplayMode::Normal,
                None,
            ),
            ui_state_warning: None,
            history: crate::history::History::default(),
            history_warning: None,
            audio: Box::new(MockAudioSink::disconnected()),
            sample_buffer: Arc::new(Mutex::new(VecDeque::new())),
            config: crate::config_toml::AppConfig::default(),
            config_preserved: toml::Value::Table(toml::map::Map::new()),
            config_warnings: Vec::new(),
            config_loaded_from_file: false,
        };
        let mut app = App::from_parts(parts);

        // Simulate accumulated elapsed time
        app.playback.elapsed_timer.start();
        app.playback.elapsed_timer.tick(Duration::from_secs(120));
        assert_eq!(
            app.playback.elapsed_timer.elapsed(),
            Duration::from_secs(120)
        );
        assert!(app.playback.elapsed_timer.is_running());

        // Arm a reconnect
        let now = Instant::now();
        app.playback
            .reconnect
            .arm("http://test-stream".to_string(), now);

        // Drive reconnect after backoff elapses
        let after_backoff = now + Duration::from_secs(3);
        app.drive_reconnect(after_backoff);

        // Timer should be reset to zero and not running
        assert_eq!(
            app.playback.elapsed_timer.elapsed(),
            Duration::ZERO,
            "elapsed_timer should be zero after drive_reconnect fires"
        );
        assert!(
            !app.playback.elapsed_timer.is_running(),
            "elapsed_timer should not be running after drive_reconnect fires"
        );
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        // Feature: v090-features, Property 3: Backoff index selection
        /// For any valid backoff list of length L and any attempt index I (zero-based),
        /// the selected backoff duration SHALL equal `backoff_seconds[min(I, L-1)]`.
        ///
        /// **Validates: Requirements 1.7**
        #[test]
        fn backoff_index_selection(
            backoff_list in proptest::collection::vec(1u64..=60, 1..=10),
            attempt_index in 0u8..=20,
        ) {
            let max_attempts = 21u8; // high max so we don't exhaust
            let mut rec = Reconnect::new(max_attempts, backoff_list.clone());
            let url = "http://test".to_string();
            let mut now = Instant::now();

            for i in 0..=attempt_index {
                rec.arm(url.clone(), now);

                let expected_backoff = backoff_list[(i as usize).min(backoff_list.len() - 1)];
                let expected_delay = Duration::from_secs(expected_backoff);

                // 1 nanosecond before expected delay → not due yet
                let before = now + expected_delay - Duration::from_nanos(1);
                prop_assert_eq!(
                    rec.take_due(before),
                    None,
                    "attempt {} should NOT be due 1ns before expected backoff of {}s",
                    i,
                    expected_backoff,
                );

                // At exactly the expected delay → due
                let at_deadline = now + expected_delay;
                prop_assert_eq!(
                    rec.take_due(at_deadline),
                    Some(url.clone()),
                    "attempt {} should be due at expected backoff of {}s",
                    i,
                    expected_backoff,
                );

                now = at_deadline;
            }
        }
    }

    #[test]
    fn test_arm_with_empty_backoff_does_not_panic() {
        let mut rec = Reconnect::new(3, vec![]);
        let now = Instant::now();
        rec.arm("http://radio".to_string(), now);
        assert!(rec.take_due(now + Duration::from_secs(4)).is_none());
        assert_eq!(
            rec.take_due(now + Duration::from_secs(5)),
            Some("http://radio".to_string())
        );
    }

    #[test]
    fn test_final_reconnect_attempt_is_not_killed_while_in_flight() {
        let mut app = crate::app::App::new(crate::favorites::Library::in_memory(vec![]));
        app.playback.reconnect = Reconnect::new(1, vec![3]);
        let url = "https://radio.example/live.mp3".to_string();
        app.playback.view.playing_url = Some(url.clone());

        let t0 = Instant::now();
        app.playback.reconnect.arm(url.clone(), t0);
        // Attempt 1/1 fires at t0 + 3s
        app.drive_reconnect(t0 + Duration::from_secs(3));
        assert_eq!(app.playback.view.state, PlaybackState::Connecting);
        assert!(app.playback.reconnect.exhausted());
        assert!(!app.playback.reconnect.is_exhausted_failure());

        // Subsequent UI ticks while attempt 1/1 is still connecting must NOT abort it
        app.drive_reconnect(t0 + Duration::from_secs(3) + Duration::from_millis(66));
        assert_eq!(app.playback.view.state, PlaybackState::Connecting);

        // Only after the final attempt actually fails (re-arming while exhausted) does it report failure
        app.playback.reconnect.arm(url, t0 + Duration::from_secs(5));
        assert!(app.playback.reconnect.is_exhausted_failure());
        app.drive_reconnect(t0 + Duration::from_secs(6));
        assert_eq!(
            app.playback.view.state,
            PlaybackState::Error("Reconnect failed".into())
        );
    }

    #[test]
    fn test_slow_poll_recovers_silently_after_fast_attempts_exhaust() {
        let mut app = crate::app::App::new(crate::favorites::Library::in_memory(vec![]));
        app.playback.reconnect = Reconnect::new(1, vec![3]);
        let url = "https://radio.example/live.mp3".to_string();
        app.playback.view.playing_url = Some(url.clone());

        let t0 = Instant::now();
        app.playback.reconnect.arm(url.clone(), t0);
        assert_eq!(
            app.reconnect_countdown_label(t0),
            Some("Reconnecting in 3s (1/1)".to_string())
        );

        // Fast attempt 1/1 fires
        app.drive_reconnect(t0 + Duration::from_secs(3));
        assert_eq!(app.playback.view.state, PlaybackState::Connecting);

        // Fast attempt fails -> enters Error state and schedules 30s slow-poll
        let t_fail = t0 + Duration::from_secs(5);
        app.playback.reconnect.arm(url, t_fail);
        app.drive_reconnect(t_fail);
        assert_eq!(
            app.playback.view.state,
            PlaybackState::Error("Reconnect failed".into())
        );
        assert!(app.playback.reconnect.is_slow_polling());
        let label = app
            .reconnect_countdown_label(t_fail + Duration::from_secs(10))
            .expect("slow poll countdown should be visible");
        assert!(label.contains("Waiting for network"));

        // 30s later -> slow-poll fires silently and transitions back to Connecting
        app.drive_reconnect(t_fail + Duration::from_secs(30));
        assert_eq!(app.playback.view.state, PlaybackState::Connecting);
    }

    #[test]
    fn jittered_delay_stays_within_plus_minus_twenty_percent() {
        let base = Duration::from_secs(10);
        for seed in 0..500u64 {
            let d = jittered_delay(base, seed);
            assert!(
                d >= Duration::from_secs(8) && d <= Duration::from_secs(12),
                "expected 8s..=12s, got {d:?} for seed {seed}"
            );
        }

        let mut rec = Reconnect::new(3, vec![10]).with_jitter(true);
        let now = Instant::now();
        rec.arm("https://jitter.example/live.mp3".to_string(), now);
        let secs = rec.next_retry_in_secs(now).expect("scheduled");
        assert!((8..=12).contains(&secs), "expected 8..=12s, got {secs}s");
    }
}
