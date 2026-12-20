use super::*;
use crate::action::Action;

impl App {
    /// Process an action and update state accordingly.
    pub fn update(&mut self, action: Action) {
        if self.ui.input_mode == InputMode::CommandPalette {
            self.handle_command_palette_action(action);
            return;
        }

        // Discover overlay intercepts navigation only when no modal overlay is active.
        if self.ui.overlays.active == ActiveOverlay::None && !self.discover_results.is_empty() {
            if let Some(discover_action) = self.remap_discover_action(&action) {
                self.update_inner(discover_action);
                return;
            }
        }

        match self.ui.overlays.active {
            ActiveOverlay::Settings if self.show_settings() => {
                self.handle_settings_action(action);
                return;
            }
            ActiveOverlay::PlaybackDoctor if matches!(action, Action::NumberJumpDigit(_)) => {
                if let Action::NumberJumpDigit(digit) = action {
                    self.handle_doctor_digit(digit);
                }
                return;
            }
            ActiveOverlay::SleepTimer => {
                self.handle_sleep_timer_action(action);
                return;
            }
            ActiveOverlay::Equalizer => {
                self.handle_equalizer_action(action);
                return;
            }
            ActiveOverlay::StationEditor => {
                self.handle_station_editor_action(action);
                return;
            }
            ActiveOverlay::Keybindings => {
                self.handle_keybindings_overlay_action(action);
                return;
            }
            _ => {}
        }

        self.update_inner(action);
    }

    /// Remap normal-mode actions to discover actions when overlay is visible.
    fn remap_discover_action(&self, action: &Action) -> Option<Action> {
        match action {
            Action::NextStation => Some(Action::DiscoverNext),
            Action::PrevStation => Some(Action::DiscoverPrev),
            Action::PlaySelected => Some(Action::DiscoverSelect),
            Action::Quit => Some(Action::DiscoverDismiss),
            _ => None,
        }
    }

    fn update_inner(&mut self, action: Action) {
        match action {
            Action::NextStation => self.next_station(),
            Action::PrevStation => self.prev_station(),

            Action::PlaySelected => self.play_selected(),
            Action::TogglePause => self.toggle_pause(),
            Action::Stop => self.stop_playback(),
            Action::RetryStream => self.retry_stream(),

            Action::VolumeUp => self.volume_up(),
            Action::VolumeDown => self.volume_down(),
            Action::ToggleMute => self.toggle_mute(),

            Action::EnterSearch => self.enter_search(),
            Action::ExitSearch => self.exit_search(),
            Action::SearchInput(c) => self.search_input(c),
            Action::SearchBackspace => self.search_backspace(),
            Action::SearchConfirm => self.confirm_search(),
            Action::SearchAudition => self.audition_search_result(),
            Action::SearchHistoryUp => self.search_history_up(),
            Action::SearchHistoryDown => self.search_history_down(),

            Action::OpenCommandPalette => self.open_command_palette(),
            Action::CommandPaletteConfirm
            | Action::CommandPaletteClose
            | Action::CommandPaletteInput(_)
            | Action::CommandPaletteBackspace
            | Action::CommandPaletteNext
            | Action::CommandPalettePrev => {}

            Action::RemoveLibrarySelection => self.remove_library_selection(),
            Action::UndoRemoveLibrarySelection => self.undo_remove_library_selection(),
            Action::NextGenre => self.next_genre(),
            Action::PrevGenre => self.prev_genre(),

            Action::EnterLibraryFilter => self.enter_library_filter(),
            Action::ExitLibraryFilter => self.exit_library_filter(),
            Action::LibraryFilterInput(c) => self.library_filter_input(c),
            Action::LibraryFilterBackspace => self.library_filter_backspace(),
            Action::LibraryFilterConfirm => self.library_filter_confirm(),

            // Station preset slots
            Action::PlaySlot(n) => self.play_slot(n),
            Action::AssignSlot(n) => self.assign_slot(n),

            Action::ToggleFavorite => self.toggle_favorite(),

            // Number jump
            Action::NumberJumpDigit(c) => self.handle_number_jump_digit(c),
            Action::NumberJumpConfirm => self.handle_number_jump_confirm(),

            Action::ToggleHelp => self.toggle_help(),
            Action::ToggleStationDetails => self.toggle_station_details(),
            Action::ToggleRecentTracks => self.toggle_recent_tracks(),
            Action::TogglePlaybackDoctor => self.toggle_playback_doctor(),
            Action::StepSettingForward | Action::StepSettingBackward => {}
            Action::ToggleSettings => self.toggle_settings(),
            Action::CycleThemeSetting => self.cycle_theme_setting(),
            Action::ToggleStreamMetadata => self.toggle_stream_metadata_setting(),
            Action::ToggleLoudness => self.toggle_loudness_setting(),
            Action::RefreshLibraryMetadata => self.request_metadata_refresh(),
            Action::CycleLayout => self.cycle_layout(),
            Action::ToggleVisualizerMode => self.toggle_visualizer_mode(),
            Action::CycleSortMode => self.cycle_sort_mode(),
            // UndoSetting is handled by the settings overlay when visible;
            // it's a no-op here in normal mode.
            Action::UndoSetting => {}
            Action::ToggleSleepTimer => self.toggle_sleep_timer(),
            Action::ToggleEqualizer => self.toggle_equalizer(),
            Action::OpenAddStation => self.open_add_station(),
            Action::OpenEditStation => self.open_edit_station(),
            Action::ShowKeybindings => self.show_keybindings(),
            Action::SleepTimerIncrease
            | Action::SleepTimerDecrease
            | Action::SleepTimerPreset(_)
            | Action::SleepTimerClear
            | Action::EqPrevBand
            | Action::EqNextBand
            | Action::EqBandUp
            | Action::EqBandDown
            | Action::EqCyclePreset
            | Action::EqCyclePresetPrev
            | Action::EqClearStationProfile
            | Action::EqStartSavePreset
            | Action::EqSaveInput(_)
            | Action::EqSaveBackspace
            | Action::EqSaveConfirm
            | Action::EqSaveCancel
            | Action::EqDeletePreset
            | Action::StationEditorClose
            | Action::StationEditorSubmit
            | Action::StationEditorNextField
            | Action::StationEditorPrevField
            | Action::StationEditorInput(_)
            | Action::StationEditorBackspace
            | Action::StationEditorCursorLeft
            | Action::StationEditorCursorRight
            | Action::StationEditorCursorHome
            | Action::StationEditorCursorEnd
            | Action::StationEditorClearField
            | Action::StationEditorDeleteWord
            | Action::StationEditorPaste(_)
            | Action::StationEditorTestUrl => {}
            Action::EqToggleEnabled
            | Action::EqCycleMode
            | Action::EqToggleAutoPreamp
            | Action::EqResetFlat => self.handle_equalizer_action(action),
            Action::PasteText(text) => self.handle_paste_text(&text),
            Action::ClearInput => self.handle_clear_input(),
            Action::ExportLibrary => self.export_library(),
            Action::BookmarkCurrentTrack => self.bookmark_current_track(),
            Action::CopyCurrentTrack => self.copy_current_track_to_clipboard(),
            Action::CopyStationUrl => self.copy_station_url_to_clipboard(),
            Action::CheckLibraryHealth => self.run_library_health_check(),

            Action::Discover => self.handle_discover(),
            Action::DiscoverNext => self.discover_next(),
            Action::DiscoverPrev => self.discover_prev(),
            Action::DiscoverSelect => self.discover_select(),
            Action::DiscoverDismiss => self.discover_dismiss(),

            Action::ToggleMiniMode => self.toggle_mini_mode(),

            Action::Tick => self.tick(),
            Action::Quit => self.quit(),
        }
    }

    fn handle_clear_input(&mut self) {
        match self.ui.input_mode {
            InputMode::Search => self.search_clear(),
            InputMode::LibraryFilter => self.library_filter_clear(),
            InputMode::CommandPalette => self.command_palette_clear(),
            InputMode::EqualizerSave => {
                if let Some(buf) = self.ui.overlays.eq_save_name.as_mut() {
                    buf.clear();
                }
            }
            InputMode::StationEditor => {
                self.handle_station_editor_action(Action::StationEditorClearField)
            }
            _ => {}
        }
    }

    fn handle_paste_text(&mut self, text: &str) {
        let sanitized: String = text
            .chars()
            .map(|c| {
                if c == '\r' || c == '\n' || c == '\t' {
                    ' '
                } else {
                    c
                }
            })
            .filter(|c| !c.is_control())
            .take(256)
            .collect();
        let trimmed = sanitized.trim();
        if trimmed.is_empty() {
            return;
        }
        match self.ui.input_mode {
            InputMode::Search => {
                for c in trimmed.chars() {
                    self.search_input(c);
                }
            }
            InputMode::LibraryFilter => {
                for c in trimmed.chars() {
                    self.library_filter_input(c);
                }
            }
            _ => {}
        }
    }

    pub(super) fn tick(&mut self) {
        let now = std::time::Instant::now();
        let delta = now.duration_since(self.ui.last_tick_instant);
        self.ui.last_tick_instant = now;

        self.ui.tick_count += 1;
        self.playback.elapsed_timer.tick(delta);
        self.accumulate_listening_time(delta);
        self.ui.volume_flash_remaining = self.ui.volume_flash_remaining.saturating_sub(delta);
        self.tick_notice();
        self.poll_audio_status();
        self.update_visualizer();
        self.drive_reconnect(now);
        self.check_sleep_timer(now);
        self.check_number_jump_timeout(now);
        self.check_config_reload(now);
        self.check_keybinding_reload(now);
        self.flush_persistence();
    }

    pub(super) fn quit(&mut self) {
        if self.close_any_overlay() {
            return;
        }

        // Flush any pending persistence before exiting so the last change
        // (e.g. a just-toggled setting) is never lost on quit.
        self.flush_listening_time();
        self.force_flush_persistence();
        self.stop_audio_before_quit();
        self.ui.should_quit = true;
    }

    /// Force an immediate, clean shutdown regardless of overlay state.
    /// Used by the SIGINT/SIGTERM path: flush persistence, stop audio, and quit.
    pub(crate) fn shutdown(&mut self) {
        self.flush_listening_time();
        self.force_flush_persistence();
        self.stop_audio_before_quit();
        self.ui.should_quit = true;
    }

    fn next_station(&mut self) {
        if self.ui.input_mode == InputMode::LibraryFilter {
            self.library_filter_next();
            return;
        }
        let count = self.visible_count();
        if count > 0 {
            self.ui.nav.selected = (self.ui.nav.selected + 1) % count;
            debug_assert!(
                self.ui.nav.selected < count,
                "selected index out of bounds after next"
            );
        }
    }

    fn prev_station(&mut self) {
        if self.ui.input_mode == InputMode::LibraryFilter {
            self.library_filter_prev();
            return;
        }
        let count = self.visible_count();
        if count > 0 {
            self.ui.nav.selected = if self.ui.nav.selected == 0 {
                count - 1
            } else {
                self.ui.nav.selected - 1
            };
            debug_assert!(
                self.ui.nav.selected < count,
                "selected index out of bounds after prev"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::favorites::Library;
    use crate::radio::Station;
    use crate::recommend::ScoredStation;

    fn station(name: &str, url: &str) -> Station {
        Station::basic(name, url, "Synthwave", "US", 128)
    }

    fn test_app() -> App {
        App::new(Library::in_memory(vec![
            station("A", "http://a"),
            station("B", "http://b"),
        ]))
    }

    // ---- Mode-gating: settings overlay swallows actions --------------------

    #[test]
    fn settings_overlay_swallows_play_and_navigation() {
        let mut app = test_app();
        app.ui.overlays.active = ActiveOverlay::Settings;
        app.ui.overlays.selected_setting_idx = 0;
        app.ui.nav.selected = 0;

        app.update(Action::NextStation);
        // NextStation in settings navigates settings rows, not the station list
        assert_eq!(app.ui.overlays.selected_setting_idx, 1);
        // Station nav unchanged
        assert_eq!(app.ui.nav.selected, 0);
    }

    #[test]
    fn settings_overlay_swallows_search_entry() {
        let mut app = test_app();
        app.ui.overlays.active = ActiveOverlay::Settings;

        app.update(Action::EnterSearch);

        assert_eq!(app.ui.input_mode, InputMode::Normal);
        assert_eq!(app.ui.overlays.active, ActiveOverlay::Settings);
    }

    // ---- Mode-gating: sleep timer overlay isolation ------------------------

    #[test]
    fn sleep_timer_overlay_swallows_non_timer_actions() {
        let mut app = test_app();
        app.ui.overlays.active = ActiveOverlay::SleepTimer;
        app.ui.input_mode = InputMode::SleepTimer;

        app.update(Action::NextStation);

        // Navigation should not change station index
        assert_eq!(app.ui.nav.selected, 0);
    }

    // ---- Action routing: basic dispatch ------------------------------------

    #[test]
    fn play_selected_action_triggers_connecting_state() {
        let mut app = test_app();

        app.update(Action::PlaySelected);

        assert_eq!(app.playback.view.state, PlaybackState::Connecting);
        assert_eq!(app.playback.view.playing_url.as_deref(), Some("http://a"));
    }

    #[test]
    fn stop_action_stops_playback() {
        let mut app = test_app();
        app.playback.view.playing_url = Some("http://a".to_string());
        app.playback.view.state = PlaybackState::Connecting;

        app.update(Action::Stop);

        assert_eq!(app.playback.view.state, PlaybackState::Stopped);
    }

    #[test]
    fn next_station_wraps_around() {
        let mut app = test_app();
        app.ui.nav.selected = 1;

        app.update(Action::NextStation);

        assert_eq!(app.ui.nav.selected, 0);
    }

    #[test]
    fn prev_station_wraps_around() {
        let mut app = test_app();
        app.ui.nav.selected = 0;

        app.update(Action::PrevStation);

        assert_eq!(app.ui.nav.selected, 1);
    }

    #[test]
    fn quit_action_quits_when_no_overlay_active() {
        let mut app = test_app();

        app.update(Action::Quit);

        assert!(app.ui.should_quit);
    }

    #[test]
    fn quit_action_closes_overlay_before_quitting() {
        let mut app = test_app();
        app.ui.overlays.active = ActiveOverlay::Help;

        app.update(Action::Quit);

        assert!(!app.ui.should_quit);
        assert_eq!(app.ui.overlays.active, ActiveOverlay::None);
    }

    #[test]
    fn shutdown_forces_quit_even_with_overlay_open() {
        let mut app = test_app();
        app.ui.overlays.active = ActiveOverlay::Help;

        // Unlike quit(), shutdown() bypasses overlay-close and always quits.
        app.shutdown();

        assert!(app.ui.should_quit);
    }

    // ---- Command palette mode routing ------------------------------------

    #[test]
    fn command_palette_mode_routes_to_palette_handler() {
        let mut app = test_app();
        app.ui.input_mode = InputMode::CommandPalette;

        // Actions should be handled by palette handler, not the main dispatch
        app.update(Action::CommandPaletteClose);

        assert_eq!(app.ui.input_mode, InputMode::Normal);
    }

    // ---- Tick action always runs ------------------------------------------

    #[test]
    fn paste_text_works_in_search_and_library_filter_and_strips_newlines() {
        let mut app = App::new(Library::in_memory(vec![Station::basic(
            "Ambient One",
            "http://a",
            "Ambient",
            "US",
            128,
        )]));
        app.update(Action::EnterSearch);
        app.update(Action::PasteText("tag:ambient\nradio\t".to_string()));
        assert_eq!(app.search.query, "tag:ambient radio");

        app.update(Action::ExitSearch);
        app.update(Action::EnterLibraryFilter);
        app.update(Action::PasteText("ambient\r\n".to_string()));
        assert_eq!(app.library_filter_query, "ambient");
    }

    #[test]
    fn normal_mode_eq_quick_actions_toggle_and_cycle() {
        let mut app = App::new(Library::in_memory(vec![]));
        assert!(!app.config.audio.eq_enabled);
        app.update(Action::EqToggleEnabled);
        assert!(app.config.audio.eq_enabled);

        assert_eq!(app.config.audio.eq_mode, "global");
        app.update(Action::EqCycleMode);
        assert_eq!(app.config.audio.eq_mode, "per_station");

        assert!(app.config.audio.eq_auto_preamp);
        app.update(Action::EqToggleAutoPreamp);
        assert!(!app.config.audio.eq_auto_preamp);
    }

    #[test]
    fn tick_increments_tick_count() {
        let mut app = test_app();
        let before = app.ui.tick_count;

        app.update(Action::Tick);

        assert_eq!(app.ui.tick_count, before + 1);
    }

    // ---- ToggleMiniMode --------------------------------------------------

    #[test]
    fn f6_toggles_normal_to_mini() {
        let mut app = test_app();
        assert_eq!(app.ui.display_mode, DisplayMode::Normal);

        app.update(Action::ToggleMiniMode);

        assert_eq!(app.ui.display_mode, DisplayMode::Mini);
    }

    #[test]
    fn f6_toggles_mini_to_normal() {
        let mut app = test_app();
        app.ui.display_mode = DisplayMode::Mini;

        app.update(Action::ToggleMiniMode);

        assert_eq!(app.ui.display_mode, DisplayMode::Normal);
    }

    #[test]
    fn f6_ignored_during_search_input_mode() {
        let mut app = test_app();
        app.ui.input_mode = InputMode::Search;

        app.update(Action::ToggleMiniMode);

        assert_eq!(app.ui.display_mode, DisplayMode::Normal);
    }

    #[test]
    fn f6_ignored_during_command_palette_input_mode() {
        let mut app = test_app();
        app.ui.input_mode = InputMode::CommandPalette;

        app.update(Action::ToggleMiniMode);

        assert_eq!(app.ui.display_mode, DisplayMode::Normal);
    }

    // ---- Elapsed timer lifecycle integration -----------------------------

    #[test]
    fn elapsed_timer_resets_and_starts_on_play() {
        let mut app = test_app();
        app.playback.elapsed_timer.start();
        app.playback
            .elapsed_timer
            .tick(std::time::Duration::from_secs(30));

        app.play_selected();

        assert_eq!(
            app.playback.elapsed_timer.elapsed(),
            std::time::Duration::ZERO
        );
        assert!(app.playback.elapsed_timer.is_running());
    }

    #[test]
    fn elapsed_timer_pauses_on_pause() {
        let mut app = test_app();
        app.playback.view.state = PlaybackState::Playing;
        app.playback.elapsed_timer.start();
        app.playback
            .elapsed_timer
            .tick(std::time::Duration::from_secs(10));

        app.toggle_pause();

        assert!(!app.playback.elapsed_timer.is_running());
        assert_eq!(
            app.playback.elapsed_timer.elapsed(),
            std::time::Duration::from_secs(10)
        );
    }

    #[test]
    fn elapsed_timer_ticks_during_playing() {
        let mut app = test_app();
        app.playback.elapsed_timer.start();

        app.playback
            .elapsed_timer
            .tick(std::time::Duration::from_secs(5));

        assert_eq!(
            app.playback.elapsed_timer.elapsed(),
            std::time::Duration::from_secs(5)
        );
    }

    #[test]
    fn elapsed_timer_resets_on_stop() {
        let mut app = test_app();
        app.playback.view.playing_url = Some("http://a".to_string());
        app.playback.view.state = PlaybackState::Connecting;
        app.playback.elapsed_timer.start();
        app.playback
            .elapsed_timer
            .tick(std::time::Duration::from_secs(20));

        app.stop_playback();

        assert_eq!(
            app.playback.elapsed_timer.elapsed(),
            std::time::Duration::ZERO
        );
        assert!(!app.playback.elapsed_timer.is_running());
    }

    // ---- Mini mode Ctrl+C during Connecting state -----------------------

    #[test]
    fn quit_in_mini_mode_connecting_resets_timer_and_quits() {
        let mut app = test_app();
        app.ui.display_mode = DisplayMode::Mini;
        app.playback.view.state = PlaybackState::Connecting;
        app.playback.view.playing_url = Some("http://a".to_string());
        app.playback.elapsed_timer.start();
        app.playback
            .elapsed_timer
            .tick(std::time::Duration::from_secs(15));

        app.update(Action::Quit);

        assert!(app.ui.should_quit);
        assert_eq!(
            app.playback.elapsed_timer.elapsed(),
            std::time::Duration::ZERO
        );
        assert!(!app.playback.elapsed_timer.is_running());
    }

    // ---- Volume flash in mini mode ----------------------------------------

    #[test]
    fn volume_up_in_mini_mode_sets_flash_timer() {
        let mut app = test_app();
        app.ui.display_mode = DisplayMode::Mini;

        app.update(Action::VolumeUp);

        assert_eq!(
            app.ui.volume_flash_remaining,
            std::time::Duration::from_millis(1500)
        );
    }

    #[test]
    fn volume_down_in_mini_mode_sets_flash_timer() {
        let mut app = test_app();
        app.ui.display_mode = DisplayMode::Mini;
        app.playback.volume = 50;

        app.update(Action::VolumeDown);

        assert_eq!(
            app.ui.volume_flash_remaining,
            std::time::Duration::from_millis(1500)
        );
    }

    #[test]
    fn volume_up_in_normal_mode_does_not_set_flash_timer() {
        let mut app = test_app();
        app.ui.display_mode = DisplayMode::Normal;

        app.update(Action::VolumeUp);

        assert_eq!(app.ui.volume_flash_remaining, std::time::Duration::ZERO);
    }

    #[test]
    fn tick_decrements_volume_flash_remaining() {
        let mut app = test_app();
        app.ui.volume_flash_remaining = std::time::Duration::from_millis(1500);

        app.update(Action::Tick);

        assert!(app.ui.volume_flash_remaining < std::time::Duration::from_millis(1500));
    }

    #[test]
    fn tick_does_not_underflow_volume_flash_remaining() {
        let mut app = test_app();
        app.ui.volume_flash_remaining = std::time::Duration::ZERO;

        app.update(Action::Tick);

        assert_eq!(app.ui.volume_flash_remaining, std::time::Duration::ZERO);
    }

    // ---- Discover overlay key interception --------------------------------

    fn test_app_with_discover() -> App {
        let mut app = test_app();
        app.discover_results = vec![
            ScoredStation {
                station: station("Disco A", "http://disco-a"),
                score: 3,
            },
            ScoredStation {
                station: station("Disco B", "http://disco-b"),
                score: 2,
            },
            ScoredStation {
                station: station("Disco C", "http://disco-c"),
                score: 1,
            },
        ];
        app.discover_cursor = 0;
        app
    }

    #[test]
    fn discover_visible_quit_triggers_dismiss() {
        let mut app = test_app_with_discover();

        app.update(Action::Quit);

        assert!(app.discover_results.is_empty());
        assert!(!app.ui.should_quit);
    }

    #[test]
    fn discover_visible_play_selected_triggers_select() {
        let mut app = test_app_with_discover();
        app.discover_cursor = 1;

        app.update(Action::PlaySelected);

        assert!(app.discover_results.is_empty());
        assert!(app.library.contains("http://disco-b"));
    }

    #[test]
    fn discover_visible_next_station_triggers_discover_next() {
        let mut app = test_app_with_discover();

        app.update(Action::NextStation);

        assert_eq!(app.discover_cursor, 1);
    }

    #[test]
    fn discover_visible_prev_station_triggers_discover_prev() {
        let mut app = test_app_with_discover();
        app.discover_cursor = 2;

        app.update(Action::PrevStation);

        assert_eq!(app.discover_cursor, 1);
    }

    #[test]
    fn discover_visible_non_intercepted_action_passes_through() {
        let mut app = test_app_with_discover();

        app.update(Action::VolumeUp);

        // Volume changed, discover results unchanged
        assert!(!app.discover_results.is_empty());
    }

    #[test]
    fn discover_empty_quit_quits_normally() {
        let mut app = test_app();

        app.update(Action::Quit);

        assert!(app.ui.should_quit);
    }
}
