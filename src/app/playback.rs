use super::*;
use crate::audio::AudioCommand;

pub struct PlaybackView {
    pub state: PlaybackState,
    pub playing_url: Option<String>,
    pub current_track: Option<String>,
    pub buffer_percent: u8,
    pub buffer_seconds: u32,
    pub intentional_stop: bool,
}

impl Default for PlaybackView {
    fn default() -> Self {
        Self {
            state: PlaybackState::Stopped,
            playing_url: None,
            current_track: None,
            buffer_percent: 0,
            buffer_seconds: 0,
            intentional_stop: false,
        }
    }
}

impl PlaybackView {
    /// Reset transient buffer/track status without changing playback state or URL.
    pub fn reset_transient_status(&mut self) {
        self.current_track = None;
        self.buffer_percent = 0;
        self.buffer_seconds = 0;
    }
}

impl App {
    pub(super) fn send_audio_command(&mut self, command: AudioCommand) -> bool {
        if matches!(command, AudioCommand::Play(_)) {
            self.playback.view.intentional_stop = false;
            self.ui.visualizer_peak_holds.clear();
            self.ui.visualizer_agc_gain = 1.0;
        }
        if self.playback.audio.send(command) {
            true
        } else {
            self.playback.view.reset_transient_status();
            self.playback.view.state = PlaybackState::Error("Audio engine stopped".to_string());
            self.playback.diagnostics.decoder_state = DecoderState::Failed;
            self.playback.diagnostics.last_error =
                Some("Audio engine command channel closed".to_string());
            self.set_error_notice("Audio engine is not available");
            false
        }
    }

    pub(super) fn play_selected(&mut self) {
        let station = self
            .visible_stations()
            .get(self.ui.nav.selected)
            .copied()
            .cloned();
        if let Some(station) = station {
            if !self.validate_station_playback_capability(&station) {
                return;
            }

            self.flush_listening_time();
            self.playback.reconnect.disarm();
            self.playback.active_stream_url_index = 0;
            self.playback.sleep_fade_factor = 1.0;
            let next_playback = self.playback_after_play_command();
            self.playback.view.playing_url = Some(station.url.clone());
            self.playback.view.state = next_playback;

            // Reset and start the elapsed timer for new playback.
            self.playback.elapsed_timer.reset();
            self.playback.elapsed_timer.start();

            // Increment play count for listening statistics and persist last played URL.
            if let Some(lib_station) = self
                .library
                .stations
                .iter_mut()
                .find(|s| crate::radio::station_url_matches(&s.url, &station.url))
            {
                lib_station.play_count = lib_station.play_count.saturating_add(1);
            }
            self.library.settings.last_played_url = Some(station.url.clone());
            self.mark_library_dirty();

            if self.send_audio_command(AudioCommand::Play(station.url)) {
                self.sync_volume();
                self.sync_equalizer();
            }
        }
    }

    /// Returns `true` when the station codec is safe to attempt playback.
    /// For `Unsupported` codecs, sets an error state and notice before returning `false`.
    pub(super) fn validate_station_playback_capability(
        &mut self,
        station: &crate::radio::Station,
    ) -> bool {
        use crate::audio::PlaybackCapability;

        let capability = crate::audio::codec_capability(&station.codec);

        match capability.capability {
            PlaybackCapability::Supported | PlaybackCapability::Unknown => true,
            PlaybackCapability::Unsupported => {
                self.playback.view.reset_transient_status();
                self.playback.view.state = PlaybackState::Error(format!(
                    "Unsupported codec: {}",
                    capability.normalized_codec
                ));
                self.playback.view.playing_url = None;
                self.playback.reconnect.disarm();
                self.playback.diagnostics.decoder_state = DecoderState::Failed;
                self.playback.diagnostics.last_error = Some(format!(
                    "{}: {}",
                    capability.normalized_codec, capability.reason
                ));
                self.set_error_notice(format!(
                    "{} is not playable yet ({})",
                    display_station_codec(&station.codec),
                    capability.reason
                ));
                false
            }
        }
    }

    /// Thin wrapper used by lifecycle autoplay so the codec gate is in one place.
    pub(super) fn can_attempt_station_playback(&mut self, station: &crate::radio::Station) -> bool {
        self.validate_station_playback_capability(station)
    }

    pub(super) fn retry_stream(&mut self) {
        let Some(url) = self.playback.view.playing_url.clone() else {
            self.set_error_notice("No stream to retry");
            return;
        };

        self.playback.reconnect.disarm();
        self.playback.active_stream_url_index = 0;
        self.playback.sleep_fade_factor = 1.0;
        self.playback.view.reset_transient_status();
        self.playback.view.state = PlaybackState::Connecting;
        self.playback.elapsed_timer.reset();
        self.playback.elapsed_timer.start();
        if self.send_audio_command(AudioCommand::Play(url)) {
            self.sync_volume();
            self.sync_equalizer();
            self.set_info_notice("Retrying stream");
        }
    }

    pub(super) fn toggle_pause(&mut self) {
        match self.playback.view.state.clone() {
            PlaybackState::Playing => {
                self.playback.elapsed_timer.pause();
                self.send_audio_command(AudioCommand::Pause);
            }
            PlaybackState::Paused => {
                self.playback.elapsed_timer.start();
                self.send_audio_command(AudioCommand::Resume);
            }
            PlaybackState::Stopped | PlaybackState::Error(_) => {
                self.play_selected();
            }
            PlaybackState::Connecting | PlaybackState::FadingOut { .. } => {
                self.stop_playback();
            }
        }
    }

    pub(super) fn stop_playback(&mut self) {
        self.flush_listening_time();
        self.playback.sleep_fade_factor = 1.0;
        self.playback.view.intentional_stop = true;
        self.playback.elapsed_timer.reset();
        if !self.send_audio_command(AudioCommand::Stop) {
            self.playback.view.playing_url = None;
            return;
        }

        if matches!(
            &self.playback.view.state,
            PlaybackState::Playing | PlaybackState::Paused | PlaybackState::FadingOut { .. }
        ) {
            self.playback.view.state = PlaybackState::FadingOut {
                current_volume: self.current_output_volume_fraction(),
            };
        } else {
            self.playback.view.playing_url = None;
            self.playback.view.state = PlaybackState::Stopped;
        }
    }

    pub(super) fn stop_audio_before_quit(&mut self) {
        self.playback.view.intentional_stop = true;
        self.playback.elapsed_timer.reset();
        self.force_flush_persistence();
        self.playback.audio.send(AudioCommand::Stop);
    }

    pub(super) fn volume_up(&mut self) {
        let step = progressive_volume_step(self.playback.volume);
        self.playback.volume = self.playback.volume.saturating_add(step).min(100);
        self.playback.muted = false;
        if self.ui.display_mode == DisplayMode::Mini {
            self.ui.volume_flash_remaining = std::time::Duration::from_millis(1500);
        }
        self.sync_volume();
        self.mark_ui_state_dirty();
    }

    pub(super) fn volume_down(&mut self) {
        let step = progressive_volume_step(self.playback.volume);
        self.playback.volume = self.playback.volume.saturating_sub(step);
        if self.ui.display_mode == DisplayMode::Mini {
            self.ui.volume_flash_remaining = std::time::Duration::from_millis(1500);
        }
        self.sync_volume();
        self.mark_ui_state_dirty();
    }

    pub(super) fn toggle_mute(&mut self) {
        self.playback.muted = !self.playback.muted;
        self.sync_volume();
        self.mark_ui_state_dirty();
    }

    fn playback_after_play_command(&self) -> PlaybackState {
        if matches!(
            &self.playback.view.state,
            PlaybackState::Playing | PlaybackState::Paused | PlaybackState::FadingOut { .. }
        ) {
            PlaybackState::FadingOut {
                current_volume: self.current_output_volume_fraction(),
            }
        } else {
            PlaybackState::Connecting
        }
    }

    fn current_output_volume_fraction(&self) -> f32 {
        self.playback.output_volume_fraction()
    }

    /// Sync volume to audio engine, respecting mute state.
    pub(super) fn sync_volume(&self) -> bool {
        self.playback.audio.send(AudioCommand::SetVolume(
            self.current_output_volume_fraction(),
        ))
    }

    pub(super) fn accumulate_listening_time(&mut self, delta: std::time::Duration) {
        if self.playback.view.state != PlaybackState::Playing {
            return;
        }
        let Some(url) = self.playback.view.playing_url.clone() else {
            return;
        };
        self.playback.listen_time_acc_ms = self
            .playback
            .listen_time_acc_ms
            .saturating_add(delta.as_millis() as u64);
        let whole_secs = self.playback.listen_time_acc_ms / 1000;
        if whole_secs == 0 {
            return;
        }
        self.playback.listen_time_acc_ms %= 1000;
        if let Some(station) = self
            .library
            .stations
            .iter_mut()
            .find(|s| crate::radio::station_url_matches(&s.url, &url))
        {
            station.listen_seconds = station.listen_seconds.saturating_add(whole_secs);
            self.playback.unsaved_listen_seconds = self
                .playback
                .unsaved_listen_seconds
                .saturating_add(whole_secs);
            if self.playback.unsaved_listen_seconds >= 30 {
                self.playback.unsaved_listen_seconds = 0;
                self.mark_library_dirty();
            }
        }
    }

    pub(super) fn flush_listening_time(&mut self) {
        if self.playback.unsaved_listen_seconds > 0 {
            self.playback.unsaved_listen_seconds = 0;
            self.mark_library_dirty();
        }
    }

    /// Returns the currently active stream URL (primary or selected backup mirror).
    pub(super) fn active_stream_url(&self) -> Option<String> {
        if let Some(station) = self.now_playing() {
            let urls = station.stream_urls();
            if let Some(url) = urls.get(self.playback.active_stream_url_index) {
                return Some((*url).to_string());
            }
        }
        self.playback.view.playing_url.clone()
    }

    pub(super) fn bookmark_current_track(&mut self) {
        let Some(title) = self
            .playback
            .view
            .current_track
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
        else {
            self.set_error_notice("No active track title to bookmark");
            return;
        };
        let Some(station) = self.now_playing() else {
            self.set_error_notice("No active station");
            return;
        };
        let Some(path) = crate::saved_tracks::default_saved_tracks_path() else {
            self.set_error_notice("Could not resolve saved tracks path");
            return;
        };
        let track = crate::saved_tracks::SavedTrack {
            title: title.clone(),
            station: station.name.clone(),
            station_url: station.url.clone(),
            saved_at_unix: current_unix_time(),
        };
        match crate::saved_tracks::append_saved_track(&path, track) {
            Ok(true) => self.set_info_notice(format!("Bookmarked: {title}")),
            Ok(false) => self.set_info_notice(format!("Already bookmarked: {title}")),
            Err(err) => self.set_error_notice(format!("Bookmark failed: {err}")),
        }
    }

    pub(super) fn copy_current_track_to_clipboard(&mut self) {
        let Some(title) = self
            .playback
            .view
            .current_track
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
        else {
            self.set_error_notice("No active track title to copy");
            return;
        };
        match crate::saved_tracks::copy_to_clipboard_osc52(&title) {
            Ok(()) => self.set_info_notice(format!("Copied track: {title}")),
            Err(err) => self.set_error_notice(format!("Clipboard copy failed: {err}")),
        }
    }

    pub(super) fn copy_station_url_to_clipboard(&mut self) {
        let url = self
            .visible_stations()
            .get(self.ui.nav.selected)
            .map(|s| s.url.clone())
            .or_else(|| self.playback.view.playing_url.clone());
        let Some(url) = url else {
            self.set_error_notice("No station URL to copy");
            return;
        };
        match crate::saved_tracks::copy_to_clipboard_osc52(&url) {
            Ok(()) => self.set_info_notice("Copied station URL to clipboard"),
            Err(err) => self.set_error_notice(format!("Clipboard copy failed: {err}")),
        }
    }

    pub(super) fn run_library_health_check(&mut self) {
        if self.library.stations.is_empty() {
            self.set_info_notice("Library is empty");
            return;
        }
        if self.playback.library_check_in_progress {
            self.set_info_notice("Library health check already running...");
            return;
        }
        let count = self.library.stations.len();
        self.playback.pending_library_check = Some(self.library.stations.clone());
        self.playback.library_check_in_progress = true;
        self.set_info_notice(format!("Checking {count} stations in background..."));
    }

    /// Consume a queued library health check request for the background runtime.
    pub fn take_library_health_check_request(&mut self) -> Option<Vec<crate::radio::Station>> {
        self.playback.pending_library_check.take()
    }

    /// Apply completed background library health check results without blocking the TUI.
    pub fn apply_library_health_check_result(
        &mut self,
        summary: crate::radio::library_check::LibraryCheckSummary,
    ) {
        self.playback.library_check_in_progress = false;
        for res in &summary.results {
            if let Some(st) = self
                .library
                .stations
                .iter_mut()
                .find(|s| crate::radio::station_url_matches(&s.url, &res.url))
            {
                st.last_check_ok = Some(res.status.is_ok());
            }
        }
        self.mark_library_dirty();
        self.set_info_notice(summary.short_notice());
    }

    pub(super) fn export_library(&mut self) {
        let Some(dir) = self.export_directory() else {
            self.set_error_notice("Could not resolve config directory for export");
            return;
        };

        match crate::playlist_export::export_library_m3u(
            &self.library.stations,
            &dir,
            current_unix_time(),
        ) {
            Ok(filepath) => {
                self.set_info_notice(format!("Library exported to {}", filepath.display()))
            }
            Err(err) => self.set_error_notice(format!("Export failed: {err}")),
        }
    }

    fn export_directory(&self) -> Option<std::path::PathBuf> {
        self.library
            .path
            .as_ref()
            .and_then(|path| path.parent().map(|dir| dir.to_path_buf()))
            .or_else(crate::config::config_dir)
    }
}

fn display_station_codec(codec: &str) -> String {
    let codec = codec.trim();
    if codec.is_empty() {
        "Unknown codec".to_string()
    } else {
        codec.to_ascii_uppercase()
    }
}

fn current_unix_time() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn progressive_volume_step(volume: u8) -> u8 {
    match volume {
        0..=15 => 2,
        16..=70 => 5,
        _ => 10,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::favorites::Library;
    use crate::radio::Station;

    fn station(name: &str, url: &str) -> Station {
        Station::basic(name, url, "Synthwave", "US", 128)
    }

    fn test_app() -> App {
        App::new(Library::in_memory(vec![station("A", "http://a")]))
    }

    #[test]
    fn play_selected_sets_playing_url_last_played_url_and_connecting_state() {
        let mut app = test_app();

        app.play_selected();

        assert_eq!(app.playback.view.playing_url.as_deref(), Some("http://a"));
        assert_eq!(
            app.library.settings.last_played_url.as_deref(),
            Some("http://a")
        );
        assert_eq!(app.playback.view.state, PlaybackState::Connecting);
    }

    #[test]
    fn retry_stream_reuses_current_url_and_resets_transient_status() {
        let mut app = test_app();
        app.playback.view.playing_url = Some("http://a".to_string());
        app.playback.view.state = PlaybackState::Error("device vanished".to_string());
        app.playback.view.current_track = Some("Old Track".to_string());
        app.playback.view.buffer_percent = 80;
        app.playback.view.buffer_seconds = 12;

        app.retry_stream();

        assert_eq!(app.playback.view.playing_url.as_deref(), Some("http://a"));
        assert_eq!(app.playback.view.state, PlaybackState::Connecting);
        assert_eq!(app.playback.view.current_track, None);
        assert_eq!(app.playback.view.buffer_percent, 0);
        assert_eq!(app.playback.view.buffer_seconds, 0);
    }

    #[test]
    fn retry_stream_without_url_sets_error_notice() {
        let mut app = test_app();

        app.retry_stream();

        assert_eq!(app.playback.view.playing_url, None);
        assert_eq!(app.playback.view.state, PlaybackState::Stopped);
        assert!(matches!(
            app.ui.notice.current.as_ref(),
            Some(AppNotice::Error(_))
        ));
    }

    #[test]
    fn play_selected_while_playing_enters_fading_out_state() {
        let mut app = test_app();
        app.playback.view.state = PlaybackState::Playing;
        app.playback.volume = 80;

        app.play_selected();

        assert_eq!(app.playback.view.playing_url.as_deref(), Some("http://a"));
        match app.playback.view.state {
            PlaybackState::FadingOut { current_volume } => {
                assert!((current_volume - 0.8).abs() < 0.001);
            }
            other => panic!("expected fading out state, got {other:?}"),
        }
    }

    #[test]
    fn stop_while_playing_enters_fading_out_and_keeps_station_context() {
        let mut app = test_app();
        app.playback.view.playing_url = Some("http://a".to_string());
        app.playback.view.state = PlaybackState::Playing;
        app.playback.volume = 80;

        app.stop_playback();

        assert_eq!(app.playback.view.playing_url.as_deref(), Some("http://a"));
        match app.playback.view.state {
            PlaybackState::FadingOut { current_volume } => {
                assert!((current_volume - 0.8).abs() < 0.001);
            }
            other => panic!("expected fading out state, got {other:?}"),
        }
    }

    #[test]
    fn space_while_connecting_stops_instead_of_restarting_playback() {
        let mut app = test_app();
        app.play_selected();

        app.toggle_pause();

        assert_eq!(app.playback.view.playing_url, None);
        assert_eq!(app.playback.view.state, PlaybackState::Stopped);
    }

    #[test]
    fn play_selected_surfaces_dead_audio_engine() {
        let mut app = test_app();
        app.playback.audio = Box::new(crate::audio::MockAudioSink::disconnected());

        app.play_selected();

        assert!(matches!(app.playback.view.state, PlaybackState::Error(_)));
        assert!(matches!(app.ui.notice.current, Some(AppNotice::Error(_))));
        assert_eq!(
            app.playback.diagnostics.last_error.as_deref(),
            Some("Audio engine command channel closed")
        );
    }

    #[test]
    fn sync_volume_reports_dead_audio_engine_without_changing_playback_state() {
        let mut app = test_app();
        app.playback.audio = Box::new(crate::audio::MockAudioSink::disconnected());
        app.playback.view.state = PlaybackState::Playing;

        assert!(!app.sync_volume());
        assert_eq!(app.playback.view.state, PlaybackState::Playing);
    }

    #[test]
    fn progressive_volume_step_uses_range_based_steps() {
        assert_eq!(progressive_volume_step(0), 2);
        assert_eq!(progressive_volume_step(15), 2);
        assert_eq!(progressive_volume_step(16), 5);
        assert_eq!(progressive_volume_step(70), 5);
        assert_eq!(progressive_volume_step(71), 10);
        assert_eq!(progressive_volume_step(100), 10);
    }

    #[test]
    fn volume_up_uses_progressive_steps_and_clamps() {
        let mut app = test_app();

        app.playback.volume = 12;
        app.volume_up();
        assert_eq!(app.playback.volume, 14);

        app.playback.volume = 45;
        app.volume_up();
        assert_eq!(app.playback.volume, 50);

        app.playback.volume = 95;
        app.volume_up();
        assert_eq!(app.playback.volume, 100);
    }

    #[test]
    fn volume_down_uses_progressive_steps_and_saturates() {
        let mut app = test_app();

        app.playback.volume = 12;
        app.volume_down();
        assert_eq!(app.playback.volume, 10);

        app.playback.volume = 45;
        app.volume_down();
        assert_eq!(app.playback.volume, 40);

        app.playback.volume = 80;
        app.volume_down();
        assert_eq!(app.playback.volume, 70);

        app.playback.volume = 1;
        app.volume_down();
        assert_eq!(app.playback.volume, 0);
    }

    #[test]
    fn volume_up_unmutes() {
        let mut app = test_app();
        app.playback.volume = 80;
        app.playback.muted = true;

        app.volume_up();

        assert_eq!(app.playback.volume, 90);
        assert!(!app.playback.muted);
    }

    #[test]
    fn toggle_mute_preserves_volume_number() {
        let mut app = test_app();
        app.playback.volume = 65;

        app.toggle_mute();

        assert!(app.playback.muted);
        assert_eq!(app.playback.volume, 65);
    }

    #[test]
    fn mp3_codec_starts_playback() {
        let mut st = station("MP3 Radio", "http://mp3");
        st.codec = "MP3".to_string();
        let mut app = App::new(Library::in_memory(vec![st]));

        app.play_selected();

        assert_eq!(app.playback.view.playing_url.as_deref(), Some("http://mp3"));
        assert_eq!(app.playback.view.state, PlaybackState::Connecting);
    }

    #[test]
    fn empty_codec_is_allowed_to_try_playback() {
        let mut st = station("Mystery Radio", "http://mystery");
        st.codec = String::new();
        let mut app = App::new(Library::in_memory(vec![st]));

        app.play_selected();

        assert_eq!(
            app.playback.view.playing_url.as_deref(),
            Some("http://mystery")
        );
        assert_eq!(app.playback.view.state, PlaybackState::Connecting);
    }

    #[test]
    fn aac_codec_now_starts_playback() {
        let mut st = station("AAC Radio", "http://aac");
        st.codec = "AAC".to_string();
        let mut app = App::new(Library::in_memory(vec![st]));

        app.play_selected();

        assert_eq!(app.playback.view.playing_url.as_deref(), Some("http://aac"));
        assert_eq!(
            app.library.settings.last_played_url.as_deref(),
            Some("http://aac")
        );
        assert_eq!(app.playback.view.state, PlaybackState::Connecting);
    }

    #[test]
    fn unsupported_codec_is_blocked_before_audio_command() {
        let mut st = station("WMA Radio", "http://wma");
        st.codec = "WMA".to_string();
        let mut app = App::new(Library::in_memory(vec![st]));

        app.play_selected();

        assert_eq!(app.playback.view.playing_url, None);
        assert_eq!(app.library.settings.last_played_url, None);
        assert!(matches!(app.playback.view.state, PlaybackState::Error(_)));
        assert!(app
            .playback
            .diagnostics
            .last_error
            .as_deref()
            .is_some_and(|msg| msg.contains("WMA")));
    }

    #[test]
    fn unsupported_codec_does_not_set_playing_url_or_last_played_url() {
        let mut st = station("WMA Radio", "http://wma");
        st.codec = "WMA".to_string();
        let mut app = App::new(Library::in_memory(vec![st]));

        app.play_selected();

        assert_eq!(app.playback.view.playing_url, None);
        assert_eq!(app.library.settings.last_played_url, None);
        assert!(matches!(app.playback.view.state, PlaybackState::Error(_)));
    }

    #[test]
    fn hls_codec_starts_playback() {
        let mut st = station("HLS Radio", "http://hls/live.m3u8");
        st.codec = "HLS".to_string();
        let mut app = App::new(Library::in_memory(vec![st]));

        app.play_selected();

        assert_eq!(
            app.playback.view.playing_url.as_deref(),
            Some("http://hls/live.m3u8")
        );
        assert_eq!(
            app.library.settings.last_played_url.as_deref(),
            Some("http://hls/live.m3u8")
        );
        assert_eq!(app.playback.view.state, PlaybackState::Connecting);
    }

    #[test]
    fn ogg_codec_now_starts_playback() {
        let mut st = station("OGG Radio", "http://ogg");
        st.codec = "OGG".to_string();
        let mut app = App::new(Library::in_memory(vec![st]));

        app.play_selected();

        assert_eq!(app.playback.view.playing_url.as_deref(), Some("http://ogg"));
        assert_eq!(app.playback.view.state, PlaybackState::Connecting);
    }

    #[test]
    fn test_export_library_success() {
        let mut app = test_app();
        let temp_dir = std::env::temp_dir().join(format!(
            "pulsedeck_test_export_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs()
        ));
        let _ = std::fs::create_dir_all(&temp_dir);
        let lib_path = temp_dir.join("library.json");
        app.library.path = Some(lib_path);

        app.export_library();

        let mut found_m3u = false;
        for entry in std::fs::read_dir(&temp_dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "m3u") {
                let name = path.file_name().unwrap().to_str().unwrap();
                assert!(name.starts_with("pulsedeck-export-"));
                let content = std::fs::read_to_string(&path).unwrap();
                assert!(content.contains("#EXTM3U"));
                assert!(content.contains(",A"));
                found_m3u = true;
            }
        }
        assert!(found_m3u, "Expected .m3u export file to be created");
        assert!(matches!(
            app.ui.notice.current.as_ref(),
            Some(crate::app::types::AppNotice::Info(_))
        ));

        // clean up
        let _ = std::fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn play_selected_clears_stale_intentional_stop_flag() {
        let mut app = test_app();
        app.playback.view.intentional_stop = true;

        app.play_selected();

        assert!(!app.playback.view.intentional_stop);
    }

    #[test]
    fn retry_stream_resets_backup_url_index_to_primary() {
        let mut app = test_app();
        app.library.stations[0].backup_urls = vec!["http://backup/a".to_string()];
        app.playback.view.playing_url = Some("http://a".to_string());
        app.playback.active_stream_url_index = 1;

        app.retry_stream();

        assert_eq!(app.playback.active_stream_url_index, 0);
        assert_eq!(app.active_stream_url().as_deref(), Some("http://a"));
    }

    #[test]
    fn stop_playback_resets_sleep_fade_factor_and_flushes_listening_time() {
        let mut app = test_app();
        app.playback.view.playing_url = Some("http://a".to_string());
        app.playback.view.state = PlaybackState::Playing;
        app.playback.sleep_fade_factor = 0.25;
        app.accumulate_listening_time(std::time::Duration::from_secs(14));
        assert_eq!(app.playback.unsaved_listen_seconds, 14);

        app.stop_playback();

        assert_eq!(app.playback.sleep_fade_factor, 1.0);
        assert_eq!(app.playback.unsaved_listen_seconds, 0);
        assert_eq!(app.library.stations[0].listen_seconds, 14);
    }

    #[test]
    fn accumulate_listening_time_flushes_when_crossing_30s_even_with_large_jump() {
        let mut app = test_app();
        app.playback.view.playing_url = Some("http://a".to_string());
        app.playback.view.state = PlaybackState::Playing;
        app.playback.unsaved_listen_seconds = 28;
        app.accumulate_listening_time(std::time::Duration::from_secs(5));

        assert_eq!(app.library.stations[0].listen_seconds, 5);
        assert_eq!(app.playback.unsaved_listen_seconds, 0);
    }

    #[test]
    fn run_library_health_check_queues_non_blocking_request_and_applies_result() {
        let mut app = test_app();
        app.run_library_health_check();

        assert!(app.playback.library_check_in_progress);
        let req = app.take_library_health_check_request();
        assert!(req.is_some());
        assert_eq!(req.unwrap().len(), 1);
        // Second call while in progress does not queue a duplicate
        app.run_library_health_check();
        assert!(app.take_library_health_check_request().is_none());

        let summary = crate::radio::library_check::LibraryCheckSummary {
            total: 2,
            healthy: 1,
            slow: 0,
            dead: 1,
            results: vec![],
        };
        app.apply_library_health_check_result(summary);
        assert!(!app.playback.library_check_in_progress);
        assert!(matches!(
            app.ui.notice.current.as_ref(),
            Some(crate::app::types::AppNotice::Info(msg)) if msg.contains("1 healthy")
        ));
    }

    #[test]
    fn bookmark_and_copy_track_notice_when_nothing_playing() {
        let mut app = test_app();
        app.bookmark_current_track();
        assert!(matches!(
            app.ui.notice.current.as_ref(),
            Some(crate::app::types::AppNotice::Error(msg)) if msg.contains("No active track title")
        ));

        app.copy_current_track_to_clipboard();
        assert!(matches!(
            app.ui.notice.current.as_ref(),
            Some(crate::app::types::AppNotice::Error(msg)) if msg.contains("No")
        ));
    }

    #[test]
    fn copy_station_url_succeeds_for_selected_station() {
        let mut app = test_app();
        app.copy_station_url_to_clipboard();
        assert!(matches!(
            app.ui.notice.current.as_ref(),
            Some(crate::app::types::AppNotice::Info(msg)) if msg.contains("Copied station URL")
        ));
    }
}
