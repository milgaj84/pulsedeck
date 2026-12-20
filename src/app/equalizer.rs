use super::*;
use crate::action::Action;
use crate::audio::equalizer::{
    clamp_band_db, sanitize_custom_preset_name, smart_eq_preset_for_station, EqMode, EqPreset,
    EQ_BAND_COUNT, MAX_CUSTOM_PRESETS, MAX_PRESET_NAME_LEN,
};
use crate::audio::AudioCommand;
use crate::radio::station_url_matches;

/// Where the currently active equalizer curve originates from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EqSource {
    Global,
    Station(String),
    SmartAuto(EqPreset),
}

impl EqSource {
    pub fn label(&self) -> String {
        match self {
            Self::Global => "Global".to_string(),
            Self::Station(_) => "Station".to_string(),
            Self::SmartAuto(preset) => format!("Auto ({})", preset.label()),
        }
    }
}

/// Resolved equalizer state for the current playback/selection context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveEq {
    pub enabled: bool,
    pub mode: EqMode,
    pub auto_preamp: bool,
    pub preset_key: String,
    pub preset_label: String,
    pub is_custom_preset: bool,
    pub bands: [i8; EQ_BAND_COUNT],
    pub source: EqSource,
    pub has_station_override: bool,
    pub context_station_name: Option<String>,
}

impl EffectiveEq {
    /// Short badge for the main TUI status bar when the equalizer is active.
    pub fn compact_chip(&self) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let tag = match &self.source {
            EqSource::SmartAuto(preset) => format!("Auto·{}", preset.label()),
            EqSource::Station(_) => format!("Stn·{}", self.preset_label),
            EqSource::Global => self.preset_label.clone(),
        };
        Some(format!("[EQ: {tag}]"))
    }
}

impl App {
    /// Active EQ mode from configuration.
    pub fn eq_mode(&self) -> EqMode {
        EqMode::from_key(&self.config.audio.eq_mode).unwrap_or(EqMode::Global)
    }

    /// URL of the station that owns the current EQ context: the currently
    /// playing station if any, otherwise the highlighted library station.
    fn eq_context_station_index(&self) -> Option<usize> {
        if let Some(playing_url) = self.playback.view.playing_url.as_deref() {
            if let Some(idx) = self
                .library
                .stations
                .iter()
                .position(|s| station_url_matches(&s.url, playing_url))
            {
                return Some(idx);
            }
        }
        let visible = self.visible_stations();
        let selected_url = visible.get(self.ui.nav.selected).map(|s| s.url.as_str())?;
        self.library
            .stations
            .iter()
            .position(|s| station_url_matches(&s.url, selected_url))
    }

    /// Resolve the active equalizer settings according to `eq_mode` and priority:
    /// `Per-Station override > Smart Auto (genre/tags) > Global`.
    pub fn effective_equalizer(&self) -> EffectiveEq {
        let mode = self.eq_mode();
        let enabled = self.config.audio.eq_enabled;
        let auto_preamp = self.config.audio.eq_auto_preamp;
        let station = self
            .eq_context_station_index()
            .and_then(|idx| self.library.stations.get(idx));
        let context_station_name = station.map(|s| s.name.clone());
        let has_station_override = station.and_then(|s| s.eq_bands).is_some();

        let (bands, raw_preset, source) = match mode {
            EqMode::Global => (
                self.config.audio.eq_bands,
                self.config.audio.eq_preset.clone(),
                EqSource::Global,
            ),
            EqMode::PerStation => {
                if let Some(st) = station {
                    if let Some(st_bands) = st.eq_bands {
                        let key = st
                            .eq_preset
                            .clone()
                            .unwrap_or_else(|| self.identify_preset_key(st_bands));
                        (st_bands, key, EqSource::Station(st.name.clone()))
                    } else {
                        (
                            self.config.audio.eq_bands,
                            self.config.audio.eq_preset.clone(),
                            EqSource::Global,
                        )
                    }
                } else {
                    (
                        self.config.audio.eq_bands,
                        self.config.audio.eq_preset.clone(),
                        EqSource::Global,
                    )
                }
            }
            EqMode::SmartAuto => {
                if let Some(st) = station {
                    if let Some(st_bands) = st.eq_bands {
                        let key = st
                            .eq_preset
                            .clone()
                            .unwrap_or_else(|| self.identify_preset_key(st_bands));
                        (st_bands, key, EqSource::Station(st.name.clone()))
                    } else {
                        let auto = smart_eq_preset_for_station(&st.genre, &st.tags);
                        (
                            auto.gains(),
                            auto.key().to_string(),
                            EqSource::SmartAuto(auto),
                        )
                    }
                } else {
                    (
                        self.config.audio.eq_bands,
                        self.config.audio.eq_preset.clone(),
                        EqSource::Global,
                    )
                }
            }
        };

        let is_custom_preset = self.config.audio.eq_presets.contains_key(&raw_preset);
        let preset_label = if is_custom_preset {
            raw_preset.clone()
        } else if let Some(builtin) = EqPreset::from_key(&raw_preset) {
            builtin.label().to_string()
        } else {
            EqPreset::from_gains(bands).label().to_string()
        };

        EffectiveEq {
            enabled,
            mode,
            auto_preamp,
            preset_key: raw_preset,
            preset_label,
            is_custom_preset,
            bands,
            source,
            has_station_override,
            context_station_name,
        }
    }

    /// Match `gains` against built-in presets first, then user custom presets, else `"custom"`.
    fn identify_preset_key(&self, gains: [i8; EQ_BAND_COUNT]) -> String {
        let builtin = EqPreset::from_gains(gains);
        if builtin != EqPreset::Custom {
            return builtin.key().to_string();
        }
        if let Some((name, _)) = self
            .config
            .audio
            .eq_presets
            .iter()
            .find(|(_, &preset_gains)| preset_gains == gains)
        {
            return name.clone();
        }
        EqPreset::Custom.key().to_string()
    }

    /// Push the resolved equalizer configuration to the audio engine.
    pub(super) fn sync_equalizer(&self) -> bool {
        let eff = self.effective_equalizer();
        self.playback.audio.send(AudioCommand::SetEqualizer {
            enabled: eff.enabled,
            gains_db: eff.bands,
            auto_preamp: eff.auto_preamp,
        })
    }

    /// Open or close the 5-band graphic equalizer overlay.
    pub(super) fn toggle_equalizer(&mut self) {
        self.ui.overlays.eq_save_name = None;
        self.toggle_equalizer_overlay();
    }

    /// Ordered catalog of selectable presets: built-ins followed by user presets.
    fn eq_preset_catalog(&self) -> Vec<(String, String, [i8; EQ_BAND_COUNT])> {
        let mut items: Vec<(String, String, [i8; EQ_BAND_COUNT])> = EqPreset::BUILTINS
            .iter()
            .map(|&p| (p.key().to_string(), p.label().to_string(), p.gains()))
            .collect();
        for (name, &gains) in &self.config.audio.eq_presets {
            items.push((name.clone(), name.clone(), gains));
        }
        items
    }

    /// Write updated EQ bands/preset either to the active station (in PerStation /
    /// SmartAuto mode when a library station is in context) or to Global config.
    fn apply_eq_curve(
        &mut self,
        preset_key: String,
        bands: [i8; EQ_BAND_COUNT],
        auto_enable: bool,
    ) {
        if auto_enable {
            self.config.audio.eq_enabled = true;
        }
        let mode = self.eq_mode();
        if mode != EqMode::Global {
            if let Some(idx) = self.eq_context_station_index() {
                if let Some(station) = self.library.stations.get_mut(idx) {
                    station.eq_preset = Some(preset_key);
                    station.eq_bands = Some(bands);
                    self.mark_library_dirty();
                    if auto_enable {
                        self.persist_config_change();
                    }
                    self.sync_equalizer();
                    return;
                }
            }
        }
        self.config.audio.eq_preset = preset_key;
        self.config.audio.eq_bands = bands;
        self.sync_equalizer();
        self.persist_config_change();
    }

    /// Handle actions while the equalizer overlay is open. Changes apply live
    /// to the running audio stream and persist to `pulsedeck.toml` or `library.json`.
    pub(super) fn handle_equalizer_action(&mut self, action: Action) {
        match action {
            Action::EqPrevBand => {
                self.ui.overlays.selected_eq_band = if self.ui.overlays.selected_eq_band == 0 {
                    EQ_BAND_COUNT - 1
                } else {
                    self.ui.overlays.selected_eq_band - 1
                };
            }
            Action::EqNextBand => {
                self.ui.overlays.selected_eq_band =
                    (self.ui.overlays.selected_eq_band + 1) % EQ_BAND_COUNT;
            }
            Action::EqBandUp => self.adjust_selected_eq_band(1),
            Action::EqBandDown => self.adjust_selected_eq_band(-1),
            Action::EqToggleEnabled => {
                self.config.audio.eq_enabled = !self.config.audio.eq_enabled;
                self.sync_equalizer();
                self.persist_config_change();
                let label = if self.config.audio.eq_enabled {
                    "On"
                } else {
                    "Off (Bypass)"
                };
                self.set_info_notice(format!("Equalizer: {label}"));
            }
            Action::EqToggleAutoPreamp => {
                self.config.audio.eq_auto_preamp = !self.config.audio.eq_auto_preamp;
                self.sync_equalizer();
                self.persist_config_change();
                let label = if self.config.audio.eq_auto_preamp {
                    "On"
                } else {
                    "Off"
                };
                self.set_info_notice(format!("EQ Auto-Preamp: {label}"));
            }
            Action::EqCycleMode => {
                let next = self.eq_mode().cycle_next();
                self.config.audio.eq_mode = next.key().to_string();
                self.sync_equalizer();
                self.persist_config_change();
                self.set_info_notice(format!("EQ mode: {}", next.label()));
            }
            Action::EqCyclePreset => self.cycle_eq_preset(1),
            Action::EqCyclePresetPrev => self.cycle_eq_preset(-1),
            Action::EqResetFlat => {
                self.apply_eq_curve(
                    EqPreset::Flat.key().to_string(),
                    EqPreset::Flat.gains(),
                    false,
                );
                self.set_info_notice("EQ reset to Flat");
            }
            Action::EqClearStationProfile => {
                if let Some(idx) = self.eq_context_station_index() {
                    if let Some(station) = self.library.stations.get_mut(idx) {
                        if station.eq_bands.is_some() || station.eq_preset.is_some() {
                            station.eq_bands = None;
                            station.eq_preset = None;
                            let name = station.name.clone();
                            self.mark_library_dirty();
                            self.sync_equalizer();
                            self.set_info_notice(format!("Cleared station EQ for {name}"));
                            return;
                        }
                    }
                }
                self.set_info_notice("No per-station EQ override to clear");
            }
            Action::EqStartSavePreset => {
                if self.config.audio.eq_presets.len() >= MAX_CUSTOM_PRESETS {
                    self.set_error_notice(format!(
                        "Custom preset limit reached ({MAX_CUSTOM_PRESETS})"
                    ));
                    return;
                }
                self.ui.overlays.eq_save_name = Some(String::new());
                self.ui.input_mode = InputMode::EqualizerSave;
            }
            Action::PasteText(text) if self.ui.input_mode == InputMode::EqualizerSave => {
                if let Some(buf) = self.ui.overlays.eq_save_name.as_mut() {
                    for c in text
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(crate::audio::equalizer::MAX_PRESET_NAME_LEN)
                    {
                        if buf.chars().count() < crate::audio::equalizer::MAX_PRESET_NAME_LEN {
                            buf.push(c);
                        }
                    }
                }
            }
            Action::EqSaveInput(c) => {
                if let Some(buf) = self.ui.overlays.eq_save_name.as_mut() {
                    if !c.is_control()
                        && (c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
                        && buf.chars().count() < MAX_PRESET_NAME_LEN
                    {
                        buf.push(c);
                    }
                }
            }
            Action::EqSaveBackspace => {
                if let Some(buf) = self.ui.overlays.eq_save_name.as_mut() {
                    buf.pop();
                }
            }
            Action::ClearInput if self.ui.input_mode == InputMode::EqualizerSave => {
                if let Some(buf) = self.ui.overlays.eq_save_name.as_mut() {
                    buf.clear();
                }
            }
            Action::EqSaveCancel => {
                self.ui.overlays.eq_save_name = None;
                self.ui.input_mode = InputMode::Equalizer;
            }
            Action::EqSaveConfirm => self.confirm_save_eq_preset(),
            Action::EqDeletePreset => self.delete_active_custom_preset(),
            Action::ToggleEqualizer | Action::Quit => {
                self.ui.overlays.eq_save_name = None;
                self.close_any_overlay();
            }
            Action::Tick => self.tick(),
            _ => {}
        }
    }

    fn cycle_eq_preset(&mut self, step: isize) {
        let catalog = self.eq_preset_catalog();
        if catalog.is_empty() {
            return;
        }
        let eff = self.effective_equalizer();
        let current_idx = catalog
            .iter()
            .position(|(key, _, _)| key.eq_ignore_ascii_case(&eff.preset_key));
        let next_idx = match current_idx {
            Some(idx) => (idx as isize + step).rem_euclid(catalog.len() as isize) as usize,
            None if step >= 0 => 0,
            None => catalog.len() - 1,
        };
        let (key, label, gains) = catalog[next_idx].clone();
        let auto_enable = key != EqPreset::Flat.key();
        self.apply_eq_curve(key, gains, auto_enable);
        self.set_info_notice(format!("EQ preset: {label}"));
    }

    fn adjust_selected_eq_band(&mut self, delta: i8) {
        let eff = self.effective_equalizer();
        let mut bands = eff.bands;
        let idx = self.ui.overlays.selected_eq_band.min(EQ_BAND_COUNT - 1);
        bands[idx] = clamp_band_db(bands[idx].saturating_add(delta));
        let matched_key = self.identify_preset_key(bands);
        self.apply_eq_curve(matched_key, bands, true);
    }

    fn confirm_save_eq_preset(&mut self) {
        let raw = self.ui.overlays.eq_save_name.take().unwrap_or_default();
        self.ui.input_mode = InputMode::Equalizer;

        let Some(name) = sanitize_custom_preset_name(&raw) else {
            self.set_error_notice("Invalid or reserved preset name");
            return;
        };
        let eff = self.effective_equalizer();
        self.config.audio.eq_presets.insert(name.clone(), eff.bands);
        self.apply_eq_curve(name.clone(), eff.bands, true);
        self.persist_config_change();
        self.set_info_notice(format!("Saved EQ preset: {name}"));
    }

    fn delete_active_custom_preset(&mut self) {
        let eff = self.effective_equalizer();
        if !eff.is_custom_preset {
            self.set_info_notice("Built-in presets cannot be deleted");
            return;
        }
        let name = eff.preset_key.clone();
        if self.config.audio.eq_presets.remove(&name).is_some() {
            let mut library_touched = false;
            for station in &mut self.library.stations {
                if station
                    .eq_preset
                    .as_deref()
                    .is_some_and(|p| p.eq_ignore_ascii_case(&name))
                {
                    station.eq_preset = Some("custom".to_string());
                    library_touched = true;
                }
            }
            if library_touched {
                self.mark_library_dirty();
            }
            if self.config.audio.eq_preset.eq_ignore_ascii_case(&name) {
                self.config.audio.eq_preset = "custom".to_string();
            }
            let fallback_key = self.identify_preset_key(eff.bands);
            self.apply_eq_curve(fallback_key, eff.bands, false);
            self.persist_config_change();
            self.set_info_notice(format!("Deleted EQ preset: {name}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::equalizer::{MAX_EQ_DB, MIN_EQ_DB};
    use crate::favorites::Library;
    use crate::radio::Station;

    fn test_app() -> App {
        App::new(Library::in_memory(vec![]))
    }

    fn test_app_with_stations() -> App {
        let stations = vec![
            Station::basic(
                "Jazz FM",
                "https://jazz.example/live.mp3",
                "Jazz",
                "US",
                128,
            ),
            Station::basic(
                "News Radio",
                "https://news.example/live.mp3",
                "Talk",
                "GB",
                96,
            ),
        ];
        App::new(Library::in_memory(stations))
    }

    #[test]
    fn toggle_equalizer_opens_and_closes_overlay_and_mode() {
        let mut app = test_app();

        app.update(Action::ToggleEqualizer);
        assert_eq!(app.ui.overlays.active, ActiveOverlay::Equalizer);
        assert_eq!(app.ui.input_mode, InputMode::Equalizer);

        app.update(Action::ToggleEqualizer);
        assert_eq!(app.ui.overlays.active, ActiveOverlay::None);
        assert_eq!(app.ui.input_mode, InputMode::Normal);
    }

    #[test]
    fn band_navigation_wraps_across_five_bands() {
        let mut app = test_app();
        app.update(Action::ToggleEqualizer);
        assert_eq!(app.ui.overlays.selected_eq_band, 0);

        app.update(Action::EqPrevBand);
        assert_eq!(app.ui.overlays.selected_eq_band, 4);

        app.update(Action::EqNextBand);
        assert_eq!(app.ui.overlays.selected_eq_band, 0);
    }

    #[test]
    fn adjusting_band_auto_enables_eq_and_marks_custom_preset() {
        let mut app = test_app();
        app.update(Action::ToggleEqualizer);
        assert!(!app.config.audio.eq_enabled);

        app.update(Action::EqBandUp);
        assert!(app.config.audio.eq_enabled);
        assert_eq!(app.config.audio.eq_bands, [1, 0, 0, 0, 0]);
        assert_eq!(app.config.audio.eq_preset, "custom");

        app.update(Action::EqBandDown);
        assert_eq!(app.config.audio.eq_bands, [0, 0, 0, 0, 0]);
        assert_eq!(app.config.audio.eq_preset, "flat");
    }

    #[test]
    fn band_adjustment_clamps_to_limits() {
        let mut app = test_app();
        app.update(Action::ToggleEqualizer);
        app.config.audio.eq_bands[0] = MAX_EQ_DB;
        app.update(Action::EqBandUp);
        assert_eq!(app.config.audio.eq_bands[0], MAX_EQ_DB);

        app.config.audio.eq_bands[0] = MIN_EQ_DB;
        app.update(Action::EqBandDown);
        assert_eq!(app.config.audio.eq_bands[0], MIN_EQ_DB);
    }

    #[test]
    fn cycle_preset_steps_through_builtins_and_enables_non_flat() {
        let mut app = test_app();
        app.update(Action::ToggleEqualizer);

        app.update(Action::EqCyclePreset);
        assert_eq!(app.config.audio.eq_preset, "warm");
        assert_eq!(app.config.audio.eq_bands, EqPreset::Warm.gains());
        assert!(app.config.audio.eq_enabled);

        app.update(Action::EqCyclePreset);
        assert_eq!(app.config.audio.eq_preset, "vocal");
        assert_eq!(app.config.audio.eq_bands, EqPreset::Vocal.gains());

        app.update(Action::EqCyclePresetPrev);
        assert_eq!(app.config.audio.eq_preset, "warm");
    }

    #[test]
    fn reset_flat_zeroes_all_bands() {
        let mut app = test_app();
        app.update(Action::ToggleEqualizer);
        app.config.audio.eq_bands = [5, 3, -2, 1, 4];
        app.config.audio.eq_preset = "custom".to_string();

        app.update(Action::EqResetFlat);
        assert_eq!(app.config.audio.eq_bands, [0, 0, 0, 0, 0]);
        assert_eq!(app.config.audio.eq_preset, "flat");
    }

    #[test]
    fn toggle_enabled_flips_state_without_losing_bands() {
        let mut app = test_app();
        app.update(Action::ToggleEqualizer);
        app.config.audio.eq_bands = [3, 2, 0, -1, -2];
        app.config.audio.eq_enabled = true;

        app.update(Action::EqToggleEnabled);
        assert!(!app.config.audio.eq_enabled);
        assert_eq!(app.config.audio.eq_bands, [3, 2, 0, -1, -2]);
    }

    #[test]
    fn smart_auto_and_per_station_override_precedence() {
        let mut app = test_app_with_stations();
        app.config.audio.eq_enabled = true;
        app.config.audio.eq_mode = "smart_auto".to_string();

        // Station 0 is Jazz -> Smart Auto picks Jazz preset.
        let eff = app.effective_equalizer();
        assert_eq!(eff.source, EqSource::SmartAuto(EqPreset::Jazz));
        assert_eq!(eff.bands, EqPreset::Jazz.gains());

        // Adjust band 0 in SmartAuto mode -> writes per-station override on Jazz FM.
        app.update(Action::ToggleEqualizer);
        app.update(Action::EqBandUp);
        let eff = app.effective_equalizer();
        assert_eq!(eff.source, EqSource::Station("Jazz FM".to_string()));
        assert!(eff.has_station_override);
        assert_eq!(eff.bands[0], EqPreset::Jazz.gains()[0] + 1);

        // Clear station override -> reverts immediately to Smart Auto (Jazz).
        app.update(Action::EqClearStationProfile);
        let eff = app.effective_equalizer();
        assert_eq!(eff.source, EqSource::SmartAuto(EqPreset::Jazz));
        assert!(!eff.has_station_override);
    }

    #[test]
    fn save_and_delete_custom_preset_workflow() {
        let mut app = test_app();
        app.update(Action::ToggleEqualizer);
        app.update(Action::EqBandUp);
        app.update(Action::EqBandUp);
        assert_eq!(app.config.audio.eq_bands, [2, 0, 0, 0, 0]);

        app.update(Action::EqStartSavePreset);
        assert_eq!(app.ui.input_mode, InputMode::EqualizerSave);
        for c in "Studio".chars() {
            app.update(Action::EqSaveInput(c));
        }
        app.update(Action::EqSaveConfirm);

        assert_eq!(app.ui.input_mode, InputMode::Equalizer);
        assert_eq!(
            app.config.audio.eq_presets.get("Studio"),
            Some(&[2, 0, 0, 0, 0])
        );
        assert_eq!(app.config.audio.eq_preset, "Studio");

        // Delete active custom preset.
        app.update(Action::EqDeletePreset);
        assert!(!app.config.audio.eq_presets.contains_key("Studio"));
        assert_eq!(app.config.audio.eq_preset, "custom");
    }

    #[test]
    fn deleting_custom_preset_cleans_dangling_station_and_global_references() {
        let mut app = test_app_with_stations();
        app.config.audio.eq_mode = "per_station".to_string();
        app.config
            .audio
            .eq_presets
            .insert("Studio".to_string(), [3, 1, 0, -1, 2]);
        app.config.audio.eq_preset = "Studio".to_string();
        app.library.stations[0].eq_preset = Some("Studio".to_string());
        app.library.stations[0].eq_bands = Some([3, 1, 0, -1, 2]);
        app.library.stations[1].eq_preset = Some("Studio".to_string());
        app.library.stations[1].eq_bands = Some([3, 1, 0, -1, 2]);
        app.playback.view.playing_url = Some(app.library.stations[0].url.clone());

        app.update(Action::ToggleEqualizer);
        app.update(Action::EqDeletePreset);

        assert!(!app.config.audio.eq_presets.contains_key("Studio"));
        assert_eq!(app.config.audio.eq_preset, "custom");
        assert_eq!(app.library.stations[0].eq_preset.as_deref(), Some("custom"));
        assert_eq!(app.library.stations[1].eq_preset.as_deref(), Some("custom"));
        assert_eq!(app.library.stations[1].eq_bands, Some([3, 1, 0, -1, 2]));
    }
}
