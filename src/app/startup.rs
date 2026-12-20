use super::*;
#[cfg(not(test))]
use crate::audio::AudioEngine;
use crate::audio::{AudioCommand, AudioSink};
use crate::config_toml::AppConfig;
#[cfg(not(test))]
use crate::keybindings::detect_shadows;
use crate::keybindings::KeybindingRegistry;
use crate::radio::find_station_by_url;
use crate::radio::stale_query::count_stale_stations;
use crate::search_history::SearchHistoryRing;

use super::notification_cooldown::NotificationCooldown;
use super::notifier;

#[cfg_attr(test, allow(dead_code))] // Test builds never read the user keybindings file.
pub(super) const KEYBINDINGS_FILE: &str = "keybindings.json";

pub(crate) struct AppParts {
    pub library: Library,
    pub ui_state: super::ui_state::UiState,
    pub ui_state_warning: Option<String>,
    pub history: crate::history::History,
    pub history_warning: Option<String>,
    pub audio: Box<dyn AudioSink>,
    pub sample_buffer: Arc<Mutex<VecDeque<f32>>>,
    pub config: AppConfig,
    pub config_preserved: toml::Value,
    pub config_warnings: Vec<String>,
    /// True when config was loaded from a file (TOML or migrated JSON).
    pub config_loaded_from_file: bool,
}

impl AppParts {
    pub(super) fn load(library: Library) -> Self {
        // Test builds must not read (or be influenced by) the developer's real
        // state files, so they start from defaults.
        #[cfg(not(test))]
        let (ui_state, ui_state_warning) = super::ui_state::UiState::load_with_warning();
        #[cfg(test)]
        let (ui_state, ui_state_warning) = (super::ui_state::UiState::default(), None);
        let sample_buffer = Arc::new(Mutex::new(VecDeque::with_capacity(4096)));
        #[cfg(not(test))]
        let (history, history_warning) = crate::history::History::load_with_warning();
        #[cfg(test)]
        let (history, history_warning) = (crate::history::History::default(), None);

        #[cfg(not(test))]
        let (config, config_preserved, config_warnings, config_loaded_from_file) =
            load_toml_config();
        #[cfg(test)]
        let (config, config_preserved, config_warnings, config_loaded_from_file) = (
            AppConfig::default(),
            toml::Value::Table(toml::map::Map::new()),
            Vec::new(),
            false,
        );

        #[cfg(not(test))]
        let recovery_config = crate::audio::DeviceRecoveryConfig {
            max_attempts: config.playback.device_recovery_attempts,
            delay_ms: config.playback.device_recovery_delay_ms,
        };
        #[cfg(not(test))]
        let audio: Box<dyn AudioSink> =
            Box::new(AudioEngine::spawn(sample_buffer.clone(), recovery_config));
        #[cfg(test)]
        let audio: Box<dyn AudioSink> = Box::new(crate::audio::MockAudioSink::new());

        Self {
            library,
            ui_state,
            ui_state_warning,
            history,
            history_warning,
            audio,
            sample_buffer,
            config,
            config_preserved,
            config_warnings,
            config_loaded_from_file,
        }
    }
}

/// Load keybinding registry from `keybindings.json` in the config directory.
/// Returns a registry with defaults populated; custom bindings are merged on top.
/// Test builds use the default bindings, never the user's keybindings.json.
#[cfg(test)]
fn load_keybinding_registry() -> KeybindingRegistry {
    KeybindingRegistry::defaults()
}

#[cfg(not(test))]
fn load_keybinding_registry() -> KeybindingRegistry {
    let mut registry = KeybindingRegistry::defaults();

    let Some(path) = crate::config::config_path(KEYBINDINGS_FILE) else {
        return registry;
    };

    if !path.exists() {
        return registry;
    }

    match std::fs::read(&path) {
        Ok(bytes) => {
            let mut warnings = Vec::new();
            let custom = KeybindingRegistry::from_json(&bytes, &mut warnings);
            for warning in &warnings {
                eprintln!("[keybindings] {warning}");
            }
            registry.customs = custom.customs;
            let shadows = detect_shadows(&registry.defaults, &registry.customs);
            for warning in shadows {
                eprintln!("{warning}");
            }
        }
        Err(err) => {
            eprintln!("[keybindings] Could not read {}: {err}", path.display());
        }
    }

    registry
}

/// Load TOML config from the config directory with library.json fallback.
/// Returns defaults if no config directory is available.
#[cfg_attr(test, allow(dead_code))]
fn load_toml_config() -> (AppConfig, toml::Value, Vec<String>, bool) {
    let Some(config_dir) = crate::config::config_dir() else {
        return (
            AppConfig::default(),
            toml::Value::Table(toml::map::Map::new()),
            Vec::new(),
            false,
        );
    };

    let toml_path = config_dir.join("pulsedeck.toml");
    let json_path = config_dir.join("library.json");
    let loaded_from_file = toml_path.exists() || json_path.exists();

    let result = crate::config_toml::io::load_config(&config_dir);
    for warning in &result.warnings {
        eprintln!("[config] {warning}");
    }
    (
        result.config,
        result.preserved,
        result.warnings,
        loaded_from_file,
    )
}

/// Build a ConfigWatcher pointed at the config directory's pulsedeck.toml.
/// Returns a watcher on a dummy path if no config directory is available.
#[cfg(test)]
fn build_config_watcher() -> ConfigWatcher {
    ConfigWatcher::new(PathBuf::new())
}

#[cfg(not(test))]
fn build_config_watcher() -> ConfigWatcher {
    let path = crate::config::config_dir()
        .map(|dir| dir.join("pulsedeck.toml"))
        .unwrap_or_default();
    ConfigWatcher::new(path)
}

/// Build a KeybindingWatcher pointed at the keybindings JSON file path.
/// Returns a watcher with None path if no config directory is available.
#[cfg(test)]
fn build_keybinding_watcher() -> crate::keybindings::watcher::KeybindingWatcher {
    crate::keybindings::watcher::KeybindingWatcher::new(None)
}

#[cfg(not(test))]
fn build_keybinding_watcher() -> crate::keybindings::watcher::KeybindingWatcher {
    let path = crate::config::config_path(KEYBINDINGS_FILE).filter(|p| p.exists());
    crate::keybindings::watcher::KeybindingWatcher::new(path)
}

pub(super) const SEARCH_HISTORY_FILE: &str = "search_history.json";

/// Load search history ring from the config directory.
/// Returns an empty ring if no config directory or file is available.
fn load_search_history(config_dir: &Option<PathBuf>) -> SearchHistoryRing {
    let Some(dir) = config_dir else {
        return SearchHistoryRing::new();
    };
    SearchHistoryRing::load(&dir.join(SEARCH_HISTORY_FILE))
}

impl App {
    pub fn new(library: Library) -> Self {
        #[cfg_attr(test, allow(unused_mut))]
        let mut app = Self::from_parts(AppParts::load(library));

        // Startup audio self-check (production only — test paths use mocks and
        // must not enumerate real hardware devices).
        #[cfg(not(test))]
        {
            let devices = crate::audio::list_output_device_names();
            let result = super::audio_check::check_audio_devices(&devices);
            if result == super::audio_check::AudioCheckResult::NoDeviceFound
                && app.ui.notice.current.is_none()
            {
                app.set_info_notice("No audio output device found — playback may not work");
            }
            app.playback.diagnostics.startup_audio_check = Some(result);
            app.playback.diagnostics.output_devices = devices;
        }

        app
    }

    /// Construct the App from pre-loaded parts.
    ///
    /// # Startup Sequence & Precedence
    ///
    /// 1. **Library** loaded from `library.json` (stations, favorites, last_played_url)
    /// 2. **UiState** loaded from `ui-state.json` (volume, mute, layout, visualizer, display mode)
    /// 3. **Config (TOML)** loaded from `pulsedeck.toml` (single source of truth for preferences)
    /// 4. **Keybindings** loaded from `keybindings.json` (custom overrides defaults)
    /// 5. **Search history** loaded from `search_history.json`
    /// 6. **Watchers** created for config and keybinding hot-reload
    ///
    /// ## Precedence:
    /// - `pulsedeck.toml` is the canonical store for all user preferences.
    /// - `library.json` stores only library data (stations, favorites, slots, last_played_url).
    /// - `main.rs` sets a default theme before `App::new`; `apply_config_to_settings` applies the TOML theme.
    /// - UiState (volume, layout) is independent of TOML config.
    pub(super) fn from_parts(parts: AppParts) -> Self {
        let config = parts.config;
        let config_preserved = parts.config_preserved;
        let config_loaded_from_file = parts.config_loaded_from_file;

        let output_device = config.audio.output_device.as_deref();
        let diagnostics_output_device = crate::audio::output_device_display_name(output_device);
        let diagnostics_metadata_enabled = config.ui.stream_metadata_enabled;
        let ui = UiRuntimeState::from_ui_state(&parts.ui_state);
        let playback = PlaybackRuntime::new(
            &parts.ui_state,
            PlaybackOptions {
                output_device: diagnostics_output_device,
                metadata_enabled: diagnostics_metadata_enabled,
                reconnect_max_attempts: config.playback.reconnect_max_attempts,
                reconnect_backoff_seconds: config.playback.reconnect_backoff_seconds.clone(),
            },
            parts.audio,
            parts.sample_buffer,
        );

        let keybinding_registry = load_keybinding_registry();

        let config_watcher = build_config_watcher();

        #[cfg(not(test))]
        let config_dir = crate::config::config_dir();
        #[cfg(test)]
        let config_dir: Option<std::path::PathBuf> = None;

        let keybinding_watcher = build_keybinding_watcher();

        let search_history = load_search_history(&config_dir);

        #[cfg(not(test))]
        let app_notifier: Box<dyn notifier::Notifier> = Box::new(notifier::DesktopNotifier);
        #[cfg(test)]
        let app_notifier: Box<dyn notifier::Notifier> = Box::new(notifier::CountingNotifier::new());

        // Tests must not claim a name on the developer's session bus.
        let app_remote = if cfg!(test) {
            Box::new(remote::NullRemote)
        } else {
            remote::system_remote(config.ui.media_controls)
        };

        let mut app = Self {
            library: parts.library,
            search: SearchState::default(),
            history: parts.history,
            song_history: VecDeque::new(),
            undo_history: VecDeque::new(),
            ui,
            playback,
            library_filter_query: String::new(),
            number_jump: NumberJump::new(),
            metadata_refresh_pending: false,
            metadata_refresh_running: false,
            persist: persist::PersistFlags::default(),
            keybinding_registry,
            sort_mode: crate::library_sort::SortMode::from_key(&config.ui.sort_mode)
                .unwrap_or(crate::library_sort::SortMode::FavoritesFirst),
            notification_cooldown: NotificationCooldown::new(),
            notifier: app_notifier,
            remote: app_remote,
            remote_published: None,
            discover_results: Vec::new(),
            discover_cursor: 0,
            discover_fetch_pending: None,
            config,
            config_preserved,
            config_dir,
            config_watcher,
            keybinding_watcher,
            search_history,
            settings_undo: SettingsUndoStack::new(),
            stale_dismissed_at: parts.ui_state.stale_dismissed_at(),
            radio_browser_status: super::radio_status::RadioBrowserStatus::new(),
        };

        if config_loaded_from_file {
            app.apply_config_to_settings();
        }
        app.sync_startup_audio_settings();
        app.apply_startup_warnings(parts.ui_state_warning, parts.history_warning);
        app.apply_config_warnings(parts.config_warnings);
        app.apply_config_dir_warning();
        app.apply_stale_station_notice();
        app.apply_startup_autoplay();
        app
    }

    /// Adaptive TUI poll interval: stays at `active_tick` while playback or
    /// animations/network tasks are active, and relaxes to an energy-saving
    /// idle cadence when paused or stopped (crossterm still wakes instantly on
    /// any key, paste, or resize event).
    pub fn recommended_poll_interval(
        &self,
        active_tick: std::time::Duration,
    ) -> std::time::Duration {
        const IDLE_TICK: std::time::Duration = std::time::Duration::from_millis(200);

        let playback_active = matches!(
            self.playback.view.state,
            PlaybackState::Playing | PlaybackState::Connecting | PlaybackState::FadingOut { .. }
        );
        let visualizer_settling = self
            .ui
            .visualizer_peaks
            .iter()
            .chain(self.ui.visualizer_peak_holds.iter())
            .any(|&v| v > 0.005);
        let async_activity = self.search.searching_api
            || self.search.pending_api_search.is_some()
            || self.discover_fetch_pending.is_some()
            || self
                .playback
                .reconnect
                .next_retry_in_secs(std::time::Instant::now())
                .is_some()
            || self.ui.notice.current.is_some();

        if playback_active || visualizer_settling || async_activity {
            active_tick
        } else {
            IDLE_TICK.max(active_tick)
        }
    }

    pub fn should_quit(&self) -> bool {
        self.ui.should_quit
    }

    pub fn input_mode(&self) -> &InputMode {
        &self.ui.input_mode
    }

    pub fn display_mode(&self) -> &DisplayMode {
        &self.ui.display_mode
    }

    fn sync_startup_audio_settings(&mut self) {
        self.sync_output_device();
        self.sync_stream_metadata();
        self.sync_loudness();
        self.sync_pause_on_device_disconnect();
        self.sync_equalizer();
        self.sync_volume();
    }

    fn apply_startup_warnings(
        &mut self,
        ui_state_warning: Option<String>,
        history_warning: Option<String>,
    ) {
        let mut startup_warnings = self.library.load_warnings.clone();
        if let Some(warning) = ui_state_warning {
            startup_warnings.push(warning);
        }
        if let Some(warning) = history_warning {
            startup_warnings.push(warning);
        }

        match startup_warnings.len() {
            0 => {}
            1 => self.set_error_notice(startup_warnings.remove(0)),
            count => self.set_error_notice(format!(
                "{count} config files had load warnings; using safe defaults where needed"
            )),
        }
    }

    fn apply_startup_autoplay(&mut self) {
        if !self.config.playback.autoplay_last {
            return;
        }

        let Some(url) = self.library.settings.last_played_url.clone() else {
            return;
        };

        // If the URL matches a known library station, check codec capability
        // before attempting autoplay. Unknown stations (not in library) are
        // allowed to try in case the library state is stale.
        if let Some(station) = find_station_by_url(&self.library.stations, &url).cloned() {
            if !self.can_attempt_station_playback(&station) {
                return;
            }
        }

        if let Some(pos) =
            super::audio_status::last_played_station_position(&self.library.stations, &url)
        {
            self.ui.nav.selected = pos;
        }
        self.playback.view.playing_url = Some(url.clone());
        self.playback.view.state = PlaybackState::Connecting;
        self.playback.elapsed_timer.reset();
        self.playback.elapsed_timer.start();
        if self.send_audio_command(AudioCommand::Play(url)) {
            self.sync_volume();
            self.sync_equalizer();
        }
    }

    /// Apply loaded TOML config values to the active UI theme.
    fn apply_config_to_settings(&mut self) {
        let theme = crate::theme_name::ThemeName::from_key(&self.config.ui.theme);
        crate::ui::theme::set_active(theme);
    }

    fn apply_config_warnings(&mut self, warnings: Vec<String>) {
        for warning in warnings {
            self.library.load_warnings.push(warning);
        }
    }

    /// Warn the user if no config directory is available (settings won't persist).
    fn apply_config_dir_warning(&mut self) {
        #[cfg(not(test))]
        if self.config_dir.is_none() {
            self.set_info_notice("Settings won't persist — config directory unavailable");
        }
    }

    fn apply_stale_station_notice(&mut self) {
        let now = super::audio_status::current_unix_epoch();
        if super::ui_state::should_suppress_stale_notice(self.stale_dismissed_at, now) {
            return;
        }
        let now_str = now.to_string();
        let count = count_stale_stations(&self.library.stations, &now_str);
        if count > 0 {
            self.stale_dismissed_at = Some(now);
            self.mark_ui_state_dirty();
            self.set_info_notice(format!("{count} stations have been failing for 30+ days"));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn test_parts(library: Library) -> AppParts {
        AppParts {
            library,
            ui_state: super::super::ui_state::UiState::from_app_values(
                37,
                true,
                LayoutMode::RightOnly,
                VisualizerMode::SimOscilloscope,
                DisplayMode::Normal,
                None,
            ),
            ui_state_warning: None,
            history: crate::history::History::default(),
            history_warning: None,
            audio: Box::new(crate::audio::MockAudioSink::disconnected()),
            sample_buffer: Arc::new(Mutex::new(VecDeque::with_capacity(4096))),
            config: AppConfig::default(),
            config_preserved: toml::Value::Table(toml::map::Map::new()),
            config_warnings: Vec::new(),
            config_loaded_from_file: false,
        }
    }

    #[test]
    fn from_parts_uses_injected_ui_state_without_loading_runtime_files() {
        let app = App::from_parts(test_parts(Library::in_memory(vec![])));

        assert_eq!(app.playback.volume, 37);
        assert!(app.playback.muted);
        assert_eq!(app.ui.layout_mode, LayoutMode::RightOnly);
        assert_eq!(app.ui.visualizer_mode, VisualizerMode::SimOscilloscope);
    }

    #[test]
    fn from_parts_shows_single_startup_warning_verbatim() {
        let mut library = Library::in_memory(vec![]);
        library.load_warnings.push("bad library".to_string());

        let app = App::from_parts(test_parts(library));

        assert!(matches!(
            app.ui.notice.current,
            Some(AppNotice::Error(ref message)) if message == "bad library"
        ));
    }

    #[test]
    fn from_parts_summarizes_multiple_startup_warnings() {
        let mut parts = test_parts(Library::in_memory(vec![]));
        parts.ui_state_warning = Some("bad ui".to_string());
        parts.history_warning = Some("bad history".to_string());

        let app = App::from_parts(parts);

        assert!(matches!(
            app.ui.notice.current,
            Some(AppNotice::Error(ref message))
                if message.contains("2 config files had load warnings")
        ));
    }

    #[test]
    fn from_parts_autoplay_uses_normalized_last_played_url_and_reports_dead_engine() {
        let mut library = Library::in_memory(vec![Station::basic(
            "Saved",
            "HTTP://STREAM/",
            "Radio",
            "US",
            128,
        )]);
        library.settings.last_played_url = Some("http://stream".to_string());

        let mut parts = test_parts(library);
        parts.config.playback.autoplay_last = true;
        let app = App::from_parts(parts);

        assert_eq!(app.ui.nav.selected, 0);
        assert_eq!(
            app.playback.view.playing_url.as_deref(),
            Some("http://stream")
        );
        assert_eq!(
            app.playback.view.state,
            PlaybackState::Error("Audio engine stopped".to_string())
        );
    }

    #[test]
    fn startup_autoplay_allows_aac_codec() {
        let mut station = Station::basic("AAC Radio", "http://aac", "Pop", "US", 128);
        station.codec = "AAC".to_string();

        let mut library = Library::in_memory(vec![station]);
        library.settings.last_played_url = Some("http://aac".to_string());

        let mut parts = test_parts(library);
        parts.config.playback.autoplay_last = true;
        let app = App::from_parts(parts);

        assert_eq!(app.playback.view.playing_url.as_deref(), Some("http://aac"));
    }

    #[test]
    fn startup_autoplay_blocks_unsupported_codec() {
        let mut station = Station::basic("WMA Radio", "http://wma", "Pop", "US", 128);
        station.codec = "WMA".to_string();

        let mut library = Library::in_memory(vec![station]);
        library.settings.last_played_url = Some("http://wma".to_string());

        let mut parts = test_parts(library);
        parts.config.playback.autoplay_last = true;
        let app = App::from_parts(parts);

        assert_eq!(app.playback.view.playing_url, None);
        assert!(matches!(app.playback.view.state, PlaybackState::Error(_)));
    }

    #[test]
    fn test_builds_start_from_defaults_instead_of_the_users_state_files() {
        // A saved non-default visualizer mode on the developer's machine must
        // not leak into tests (it once made other tests fail locally).
        let parts = AppParts::load(Library::in_memory(vec![]));

        assert_eq!(parts.ui_state.visualizer_mode(), 0);
        assert!(parts.ui_state_warning.is_none());
        assert!(parts.history_warning.is_none());
        assert!(parts.config_warnings.is_empty());
        assert!(!parts.config_loaded_from_file);
    }

    #[test]
    fn startup_autoplay_allows_hls_codec() {
        let mut station = Station::basic("HLS Radio", "http://hls/live.m3u8", "Pop", "US", 128);
        station.codec = "HLS".to_string();

        let mut library = Library::in_memory(vec![station]);
        library.settings.last_played_url = Some("http://hls/live.m3u8".to_string());

        let mut parts = test_parts(library);
        parts.config.playback.autoplay_last = true;
        let app = App::from_parts(parts);

        assert_eq!(
            app.playback.view.playing_url.as_deref(),
            Some("http://hls/live.m3u8")
        );
    }

    #[test]
    fn startup_autoplay_allows_unknown_codec() {
        let mut station = Station::basic("Mystery", "http://mystery", "Pop", "US", 128);
        station.codec = String::new();

        let mut library = Library::in_memory(vec![station]);
        library.settings.last_played_url = Some("http://mystery".to_string());

        let mut parts = test_parts(library);
        parts.config.playback.autoplay_last = true;
        let app = App::from_parts(parts);

        assert_eq!(
            app.playback.view.playing_url.as_deref(),
            Some("http://mystery")
        );
    }

    #[test]
    fn startup_autoplay_allows_url_not_in_library() {
        let mut library = Library::in_memory(vec![]);
        library.settings.last_played_url = Some("http://unknown-station".to_string());

        let mut parts = test_parts(library);
        parts.config.playback.autoplay_last = true;
        let app = App::from_parts(parts);

        assert_eq!(
            app.playback.view.playing_url.as_deref(),
            Some("http://unknown-station")
        );
    }

    #[test]
    fn from_parts_applies_config_when_loaded_from_file() {
        let library = Library::in_memory(vec![]);
        let mut parts = test_parts(library);
        parts.config_loaded_from_file = true;
        parts.config.ui.theme = "Terminal".to_string();
        parts.config.ui.notifications_enabled = false;
        parts.config.ui.stream_metadata_enabled = false;
        parts.config.playback.autoplay_last = true;
        parts.config.playback.save_history = true;
        parts.config.audio.output_device = Some("USB DAC".to_string());

        let app = App::from_parts(parts);

        assert_eq!(app.config.ui.theme, "Terminal");
        assert!(!app.config.ui.notifications_enabled);
        assert!(!app.config.ui.stream_metadata_enabled);
        assert!(app.config.playback.autoplay_last);
        assert!(app.config.playback.save_history);
        assert_eq!(app.config.audio.output_device.as_deref(), Some("USB DAC"));
    }

    #[test]
    fn from_parts_uses_config_defaults_without_config_file() {
        let library = Library::in_memory(vec![]);
        let parts = test_parts(library);
        let app = App::from_parts(parts);

        assert_eq!(app.config.ui.theme, "Retrowave");
        assert!(app.config.ui.notifications_enabled);
        assert!(!app.config.playback.autoplay_last);
    }

    #[test]
    fn from_parts_stores_config_and_preserved() {
        let library = Library::in_memory(vec![]);
        let mut parts = test_parts(library);
        parts.config.audio.default_volume = 42;

        let app = App::from_parts(parts);

        assert_eq!(app.config.audio.default_volume, 42);
        assert_eq!(
            app.config_preserved,
            toml::Value::Table(toml::map::Map::new())
        );
    }

    #[test]
    fn from_parts_config_warnings_appear_in_load_warnings() {
        let library = Library::in_memory(vec![]);
        let mut parts = test_parts(library);
        parts.config_warnings = vec!["bad config value".to_string()];

        let app = App::from_parts(parts);

        assert!(app
            .library
            .load_warnings
            .contains(&"bad config value".to_string()));
    }

    #[test]
    fn test_app_initializes_with_search_history_ring() {
        let mut app = App::from_parts(test_parts(Library::in_memory(vec![])));
        app.search_history = crate::search_history::SearchHistoryRing::new();

        assert!(app.search_history.is_empty());
        assert_eq!(app.search_history.len(), 0);
    }

    #[test]
    fn test_startup_with_stale_stations_shows_notice() {
        use crate::radio::StationHealth;

        // Station that failed 40+ days ago with failure_count >= 3 → stale
        let mut station = Station::basic("Dead Radio", "http://dead", "Rock", "US", 128);
        station.health = StationHealth {
            last_success_at: Some("1700000000".to_string()), // old success
            last_failure_at: Some("1700100000".to_string()), // ~40 days before "now"
            failure_count: Some(5),
            success_count: None,
            last_error_summary: "timeout".to_string(),
        };

        // "now" is 40 days after last_failure_at: 1700100000 + (40 * 86400) = 1703556000
        // We use real time via unix_now_string(), so set failure far enough in the past
        // to be >30 days ago relative to the actual current time.
        let far_past = "1600000000"; // well over 30 days ago from any reasonable "now"
        station.health.last_failure_at = Some(far_past.to_string());
        station.health.last_success_at = Some("1500000000".to_string());

        let library = Library::in_memory(vec![station]);
        let app = App::from_parts(test_parts(library));

        assert!(matches!(
            app.ui.notice.current,
            Some(AppNotice::Info(ref msg)) if msg.contains("1 stations have been failing for 30+ days")
        ));
    }

    #[test]
    fn test_startup_without_stale_stations_no_notice() {
        // Healthy station — no failures
        let station = Station::basic("Good Radio", "http://good", "Jazz", "US", 128);
        let library = Library::in_memory(vec![station]);
        let app = App::from_parts(test_parts(library));

        // No stale notice should be set (notice is None since there are no warnings either)
        match &app.ui.notice.current {
            None => {} // OK - no notice at all
            Some(AppNotice::Info(msg)) => {
                assert!(
                    !msg.contains("stations have been failing"),
                    "Should not show stale notice for healthy stations"
                );
            }
            Some(AppNotice::Error(_)) => {} // Could be other startup warnings, not stale
        }
    }

    #[test]
    fn from_parts_loads_sort_mode_from_config() {
        use crate::library_sort::SortMode;

        let mut parts = test_parts(Library::in_memory(vec![]));
        parts.config.ui.sort_mode = "alphabetical".to_string();

        let app = App::from_parts(parts);

        assert_eq!(app.sort_mode, SortMode::Alphabetical);
    }

    #[test]
    fn from_parts_defaults_sort_mode_on_invalid_config_value() {
        use crate::library_sort::SortMode;

        let mut parts = test_parts(Library::in_memory(vec![]));
        parts.config.ui.sort_mode = "nonsense".to_string();

        let app = App::from_parts(parts);

        assert_eq!(app.sort_mode, SortMode::FavoritesFirst);
    }

    #[test]
    fn from_parts_defaults_sort_mode_on_empty_config_value() {
        use crate::library_sort::SortMode;

        let mut parts = test_parts(Library::in_memory(vec![]));
        parts.config.ui.sort_mode = String::new();

        let app = App::from_parts(parts);

        assert_eq!(app.sort_mode, SortMode::FavoritesFirst);
    }

    #[test]
    fn from_parts_syncs_pause_on_device_disconnect_setting_to_audio_engine() {
        let mut parts = test_parts(Library::in_memory(vec![]));
        parts.config.audio.pause_on_device_disconnect = false;
        parts.audio = Box::new(crate::audio::MockAudioSink::new());
        let app = App::from_parts(parts);
        assert!(!app.config.audio.pause_on_device_disconnect);
        assert!(app.sync_pause_on_device_disconnect());
    }
}
