use super::*;
use crate::action::Action;

#[derive(Debug, Clone, Default)]
pub struct CommandPaletteState {
    pub query: String,
    pub selected: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteCommand {
    SearchStations,
    RetryStream,
    StopPlayback,
    OpenSettings,
    CycleTheme,
    ToggleMetadata,
    ToggleLoudness,
    OpenEqualizer,
    ToggleEqualizerEnabled,
    CycleEqMode,
    ToggleEqAutoPreamp,
    ResetEqualizer,
    AddStation,
    EditStation,
    RefreshMetadata,
    OpenPlaybackDoctor,
    ExportLibrary,
    Discover,
    OpenHelp,
    ShowKeybindings,
    CycleSortMode,
    BookmarkCurrentTrack,
    CopyCurrentTrack,
    CopyStationUrl,
    CheckLibraryHealth,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteEntry {
    Command(PaletteCommand),
    PlayStation { name: String, url: String },
}

impl PaletteEntry {
    pub fn label(&self) -> String {
        match self {
            Self::Command(cmd) => command_label(*cmd).to_string(),
            Self::PlayStation { name, .. } => format!("Play: {name}"),
        }
    }
}

const ALWAYS_AVAILABLE_COMMANDS: &[PaletteCommand] = &[
    PaletteCommand::SearchStations,
    PaletteCommand::OpenSettings,
    PaletteCommand::CycleTheme,
    PaletteCommand::ToggleMetadata,
    PaletteCommand::ToggleLoudness,
    PaletteCommand::OpenEqualizer,
    PaletteCommand::ToggleEqualizerEnabled,
    PaletteCommand::CycleEqMode,
    PaletteCommand::ToggleEqAutoPreamp,
    PaletteCommand::ResetEqualizer,
    PaletteCommand::AddStation,
    PaletteCommand::EditStation,
    PaletteCommand::RefreshMetadata,
    PaletteCommand::OpenPlaybackDoctor,
    PaletteCommand::ExportLibrary,
    PaletteCommand::Discover,
    PaletteCommand::OpenHelp,
    PaletteCommand::ShowKeybindings,
    PaletteCommand::CycleSortMode,
    PaletteCommand::BookmarkCurrentTrack,
    PaletteCommand::CopyCurrentTrack,
    PaletteCommand::CopyStationUrl,
    PaletteCommand::CheckLibraryHealth,
];

pub fn command_label(command: PaletteCommand) -> &'static str {
    match command {
        PaletteCommand::SearchStations => "Search stations",
        PaletteCommand::RetryStream => "Retry stream",
        PaletteCommand::StopPlayback => "Stop playback",
        PaletteCommand::OpenSettings => "Open settings",
        PaletteCommand::CycleTheme => "Change theme",
        PaletteCommand::ToggleMetadata => "Toggle song info metadata",
        PaletteCommand::ToggleLoudness => "Toggle loudness normalisation",
        PaletteCommand::OpenEqualizer => "Open equalizer",
        PaletteCommand::ToggleEqualizerEnabled => "Toggle equalizer on/off",
        PaletteCommand::CycleEqMode => "Cycle equalizer mode",
        PaletteCommand::ToggleEqAutoPreamp => "Toggle equalizer auto-preamp",
        PaletteCommand::ResetEqualizer => "Reset equalizer to flat",
        PaletteCommand::AddStation => "Add custom station",
        PaletteCommand::EditStation => "Edit selected station",
        PaletteCommand::RefreshMetadata => "Refresh library metadata",
        PaletteCommand::OpenPlaybackDoctor => "Open playback doctor",
        PaletteCommand::ExportLibrary => "Export library",
        PaletteCommand::Discover => "Discover stations",
        PaletteCommand::OpenHelp => "Open help",
        PaletteCommand::ShowKeybindings => "Show keybindings",
        PaletteCommand::CycleSortMode => "Cycle sort mode",
        PaletteCommand::BookmarkCurrentTrack => "Bookmark current track",
        PaletteCommand::CopyCurrentTrack => "Copy current track (clipboard)",
        PaletteCommand::CopyStationUrl => "Copy station URL (clipboard)",
        PaletteCommand::CheckLibraryHealth => "Check library health (dead links)",
    }
}

pub fn command_action(command: PaletteCommand) -> Action {
    match command {
        PaletteCommand::SearchStations => Action::EnterSearch,
        PaletteCommand::RetryStream => Action::RetryStream,
        PaletteCommand::StopPlayback => Action::Stop,
        PaletteCommand::OpenSettings => Action::ToggleSettings,
        PaletteCommand::CycleTheme => Action::CycleThemeSetting,
        PaletteCommand::ToggleMetadata => Action::ToggleStreamMetadata,
        PaletteCommand::ToggleLoudness => Action::ToggleLoudness,
        PaletteCommand::OpenEqualizer => Action::ToggleEqualizer,
        PaletteCommand::ToggleEqualizerEnabled => Action::EqToggleEnabled,
        PaletteCommand::CycleEqMode => Action::EqCycleMode,
        PaletteCommand::ToggleEqAutoPreamp => Action::EqToggleAutoPreamp,
        PaletteCommand::ResetEqualizer => Action::EqResetFlat,
        PaletteCommand::AddStation => Action::OpenAddStation,
        PaletteCommand::EditStation => Action::OpenEditStation,
        PaletteCommand::RefreshMetadata => Action::RefreshLibraryMetadata,
        PaletteCommand::OpenPlaybackDoctor => Action::TogglePlaybackDoctor,
        PaletteCommand::ExportLibrary => Action::ExportLibrary,
        PaletteCommand::Discover => Action::Discover,
        PaletteCommand::OpenHelp => Action::ToggleHelp,
        PaletteCommand::ShowKeybindings => Action::ShowKeybindings,
        PaletteCommand::CycleSortMode => Action::CycleSortMode,
        PaletteCommand::BookmarkCurrentTrack => Action::BookmarkCurrentTrack,
        PaletteCommand::CopyCurrentTrack => Action::CopyCurrentTrack,
        PaletteCommand::CopyStationUrl => Action::CopyStationUrl,
        PaletteCommand::CheckLibraryHealth => Action::CheckLibraryHealth,
    }
}

pub fn filtered_commands(query: &str, app: &App) -> Vec<PaletteCommand> {
    let normalized = normalize_query(query);
    available_commands(app)
        .into_iter()
        .filter(|command| command_matches(command_label(*command), &normalized))
        .collect()
}

fn available_commands(app: &App) -> Vec<PaletteCommand> {
    let mut commands = ALWAYS_AVAILABLE_COMMANDS.to_vec();
    if app.playback.view.playing_url.is_some() {
        commands.insert(1, PaletteCommand::RetryStream);
    }
    if matches!(
        app.playback.view.state,
        PlaybackState::Connecting
            | PlaybackState::Playing
            | PlaybackState::Paused
            | PlaybackState::FadingOut { .. }
            | PlaybackState::Error(_)
    ) {
        commands.insert(2, PaletteCommand::StopPlayback);
    }
    commands
}

fn command_matches(label: &str, normalized_query: &str) -> bool {
    if normalized_query.is_empty() {
        return true;
    }
    let label = normalize_query(label);
    normalized_query
        .split_whitespace()
        .all(|token| label.contains(token))
}

fn normalize_query(value: &str) -> String {
    value.trim().to_ascii_lowercase()
}

/// Fuzzy match score for quick-switcher station jumps (higher is better).
/// Prefix match > substring match > ordered character subsequence match.
pub fn fuzzy_match_score(query: &str, candidate: &str) -> Option<u32> {
    let q = normalize_query(query);
    if q.is_empty() {
        return None;
    }
    let c = candidate.to_ascii_lowercase();
    if c == q {
        return Some(1000);
    }
    if c.starts_with(&q) {
        return Some(800 - (c.len().saturating_sub(q.len()).min(200) as u32));
    }
    if let Some(pos) = c.find(&q) {
        return Some(600 - (pos.min(200) as u32));
    }
    let mut c_chars = c.chars();
    let mut matched = 0u32;
    let mut span = 0u32;
    for qc in q.chars() {
        if qc.is_whitespace() {
            continue;
        }
        let mut found = false;
        for cc in c_chars.by_ref() {
            span = span.saturating_add(1);
            if cc == qc {
                matched = matched.saturating_add(1);
                found = true;
                break;
            }
        }
        if !found {
            return None;
        }
    }
    if matched == 0 {
        None
    } else {
        Some(300u32.saturating_sub(span.min(250)))
    }
}

pub fn filtered_palette_entries(query: &str, app: &App) -> Vec<PaletteEntry> {
    let mut entries: Vec<PaletteEntry> = filtered_commands(query, app)
        .into_iter()
        .map(PaletteEntry::Command)
        .collect();

    let normalized = normalize_query(query);
    if !normalized.is_empty() {
        let mut station_matches: Vec<(u32, String, String)> = app
            .library
            .stations
            .iter()
            .filter_map(|s| {
                let name_score = fuzzy_match_score(&normalized, &s.name);
                let group_score = s
                    .custom_tags
                    .iter()
                    .filter_map(|t| fuzzy_match_score(&normalized, t))
                    .max()
                    .map(|sc| sc / 2);
                let best = name_score.max(group_score)?;
                Some((best, s.name.clone(), s.url.clone()))
            })
            .collect();
        station_matches.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        for (_, name, url) in station_matches.into_iter().take(6) {
            entries.push(PaletteEntry::PlayStation { name, url });
        }
    }
    entries
}

impl App {
    pub(super) fn open_command_palette(&mut self) {
        if self.ui.input_mode != InputMode::Normal {
            return;
        }
        self.close_any_overlay();
        self.ui.input_mode = InputMode::CommandPalette;
        self.ui.command_palette.query.clear();
        self.ui.command_palette.selected = 0;
    }

    pub(super) fn command_palette_clear(&mut self) {
        self.ui.command_palette.query.clear();
        self.ui.command_palette.selected = 0;
    }

    pub(super) fn close_command_palette(&mut self) {
        if self.ui.input_mode == InputMode::CommandPalette {
            self.ui.input_mode = InputMode::Normal;
            self.ui.command_palette.query.clear();
            self.ui.command_palette.selected = 0;
        }
    }

    pub(super) fn handle_command_palette_action(&mut self, action: Action) {
        match action {
            Action::CommandPaletteInput(c) => {
                const COMMAND_PALETTE_MAX_QUERY_CHARS: usize = 128;
                if self.ui.command_palette.query.chars().count() < COMMAND_PALETTE_MAX_QUERY_CHARS {
                    self.ui.command_palette.query.push(c);
                    self.clamp_command_palette_selection();
                }
            }
            Action::PasteText(text) => {
                const COMMAND_PALETTE_MAX_QUERY_CHARS: usize = 128;
                let remaining = COMMAND_PALETTE_MAX_QUERY_CHARS
                    .saturating_sub(self.ui.command_palette.query.chars().count());
                for c in text.chars().filter(|c| !c.is_control()).take(remaining) {
                    self.ui.command_palette.query.push(c);
                }
                self.clamp_command_palette_selection();
            }
            Action::ClearInput => {
                self.command_palette_clear();
            }
            Action::CommandPaletteBackspace => {
                self.ui.command_palette.query.pop();
                self.clamp_command_palette_selection();
            }
            Action::CommandPaletteNext => self.step_command_palette_selection(true),
            Action::CommandPalettePrev => self.step_command_palette_selection(false),
            Action::CommandPaletteClose => self.close_command_palette(),
            Action::CommandPaletteConfirm => self.confirm_command_palette(),
            Action::Tick => self.tick(),
            Action::Quit => self.quit(),
            _ => {}
        }
    }

    fn confirm_command_palette(&mut self) {
        let Some(entry) = self
            .command_palette_entries()
            .get(self.ui.command_palette.selected)
            .cloned()
        else {
            self.set_error_notice("No matching command");
            return;
        };

        self.close_command_palette();
        match entry {
            PaletteEntry::Command(command) => self.update(command_action(command)),
            PaletteEntry::PlayStation { url, .. } => {
                let visible_has_target = self
                    .visible_stations()
                    .iter()
                    .any(|s| crate::radio::station_url_matches(&s.url, &url));
                self.library_filter_query.clear();
                if !visible_has_target {
                    self.ui.nav.selected_genre_idx = 0;
                }
                self.select_station_by_url(&url);
                self.play_selected();
            }
        }
    }

    fn step_command_palette_selection(&mut self, forward: bool) {
        let len = self.command_palette_entries().len();
        if len == 0 {
            self.ui.command_palette.selected = 0;
            return;
        }

        self.ui.command_palette.selected = if forward {
            (self.ui.command_palette.selected + 1) % len
        } else if self.ui.command_palette.selected == 0 {
            len - 1
        } else {
            self.ui.command_palette.selected - 1
        };
    }

    fn clamp_command_palette_selection(&mut self) {
        let len = self.command_palette_entries().len();
        if len == 0 {
            self.ui.command_palette.selected = 0;
        } else {
            self.ui.command_palette.selected = self.ui.command_palette.selected.min(len - 1);
        }
    }

    pub fn command_palette_entries(&self) -> Vec<PaletteEntry> {
        filtered_palette_entries(&self.ui.command_palette.query, self)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn fuzzy_quick_switcher_ranks_and_plays_matching_station() {
        let mut app = super::App::new(crate::favorites::Library::in_memory(vec![
            crate::radio::Station::basic(
                "SomaFM: Groove Salad",
                "http://soma",
                "Ambient",
                "US",
                128,
            ),
            crate::radio::Station::basic("Nightride FM", "http://night", "Synthwave", "US", 128),
        ]));
        assert!(super::fuzzy_match_score("gsalad", "SomaFM: Groove Salad").is_some());
        assert!(
            super::fuzzy_match_score("night", "Nightride FM").unwrap()
                > super::fuzzy_match_score("nfm", "Nightride FM").unwrap()
        );

        app.open_command_palette();
        for ch in "nightride".chars() {
            app.handle_command_palette_action(crate::action::Action::CommandPaletteInput(ch));
        }
        let entries = app.command_palette_entries();
        assert!(entries.iter().any(|e| matches!(
            e,
            super::PaletteEntry::PlayStation { name, .. } if name == "Nightride FM"
        )));

        app.handle_command_palette_action(crate::action::Action::CommandPaletteConfirm);
        assert_eq!(
            app.playback.view.playing_url.as_deref(),
            Some("http://night")
        );
    }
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
    fn filters_commands_case_insensitively_by_tokens() {
        let app = test_app();

        let commands = filtered_commands("SONG meta", &app);

        assert_eq!(commands, vec![PaletteCommand::ToggleMetadata]);
    }

    #[test]
    fn retry_is_hidden_when_no_stream_exists() {
        let app = test_app();

        assert!(!filtered_commands("retry", &app).contains(&PaletteCommand::RetryStream));
    }

    #[test]
    fn retry_is_available_when_stream_exists() {
        let mut app = test_app();
        app.playback.view.playing_url = Some("http://a".to_string());

        assert_eq!(
            filtered_commands("retry", &app),
            vec![PaletteCommand::RetryStream]
        );
    }

    #[test]
    fn refresh_metadata_command_is_available() {
        let app = test_app();

        assert_eq!(
            filtered_commands("refresh metadata", &app),
            vec![PaletteCommand::RefreshMetadata]
        );
    }

    #[test]
    fn opens_only_from_normal_mode() {
        let mut app = test_app();
        app.ui.input_mode = InputMode::Search;

        app.open_command_palette();
        assert_eq!(app.ui.input_mode, InputMode::Search);

        app.ui.input_mode = InputMode::Normal;
        app.open_command_palette();
        assert_eq!(app.ui.input_mode, InputMode::CommandPalette);
    }

    #[test]
    fn confirm_executes_selected_command_and_closes() {
        let mut app = test_app();
        app.update(Action::OpenCommandPalette);
        app.update(Action::CommandPaletteInput('s'));
        app.update(Action::CommandPaletteInput('e'));

        app.update(Action::CommandPaletteConfirm);

        assert_eq!(app.ui.input_mode, InputMode::Search);
    }

    #[test]
    fn close_clears_query() {
        let mut app = test_app();
        app.update(Action::OpenCommandPalette);
        app.update(Action::CommandPaletteInput('x'));

        app.update(Action::CommandPaletteClose);

        assert_eq!(app.ui.input_mode, InputMode::Normal);
        assert!(app.ui.command_palette.query.is_empty());
    }

    #[test]
    fn empty_query_returns_all_available_commands() {
        let app = test_app();

        let commands = filtered_commands("", &app);

        assert!(
            commands.len() >= 8,
            "Expected at least 8 always-available commands, got {}",
            commands.len()
        );
        assert_eq!(commands.len(), ALWAYS_AVAILABLE_COMMANDS.len());
    }

    #[test]
    fn non_matching_query_returns_zero_results() {
        let app = test_app();

        let commands = filtered_commands("zzz", &app);

        assert!(commands.is_empty());
    }

    #[test]
    fn multi_token_conjunctive_matching() {
        let app = test_app();

        // "open settings" has both "open" and "settings" tokens
        let commands = filtered_commands("open settings", &app);
        assert_eq!(commands, vec![PaletteCommand::OpenSettings]);

        // "open" alone matches multiple commands (settings, playback doctor, help)
        let open_commands = filtered_commands("open", &app);
        assert!(open_commands.len() > 1);

        // A query where only one token matches but not the other returns nothing
        let commands = filtered_commands("open zzz", &app);
        assert!(commands.is_empty());
    }

    #[test]
    fn leading_trailing_whitespace_is_trimmed() {
        let app = test_app();

        let trimmed = filtered_commands("search", &app);
        let with_whitespace = filtered_commands("  search  ", &app);

        assert_eq!(trimmed, with_whitespace);
        assert!(!trimmed.is_empty());
    }

    #[test]
    fn show_keybindings_command_is_available() {
        let app = test_app();

        let commands = filtered_commands("keybindings", &app);

        assert_eq!(commands, vec![PaletteCommand::ShowKeybindings]);
    }

    #[test]
    fn show_keybindings_command_maps_to_action() {
        assert_eq!(
            command_action(PaletteCommand::ShowKeybindings),
            Action::ShowKeybindings
        );
    }

    #[test]
    fn cycle_sort_mode_appears_in_unfiltered_list() {
        let app = test_app();

        let commands = filtered_commands("", &app);

        assert!(commands.contains(&PaletteCommand::CycleSortMode));
    }

    #[test]
    fn filtering_on_sort_includes_cycle_sort_mode() {
        let app = test_app();

        let commands = filtered_commands("sort", &app);

        assert!(commands.contains(&PaletteCommand::CycleSortMode));
    }

    #[test]
    fn filtering_on_cycle_includes_cycle_sort_mode() {
        let app = test_app();

        let commands = filtered_commands("cycle", &app);

        assert!(commands.contains(&PaletteCommand::CycleSortMode));
    }

    #[test]
    fn cycle_sort_mode_command_advances_sort_mode() {
        let mut app = test_app();
        let initial_mode = app.sort_mode;

        app.update(Action::OpenCommandPalette);
        app.ui.command_palette.query = "cycle sort".to_string();
        app.update(Action::CommandPaletteConfirm);

        assert_ne!(app.sort_mode, initial_mode);
        assert_eq!(app.sort_mode, initial_mode.next());
    }

    #[test]
    fn command_palette_input_and_paste_enforce_char_cap() {
        let mut app = App::new(Library::in_memory(vec![]));
        app.update(Action::OpenCommandPalette);
        for _ in 0..100 {
            app.update(Action::CommandPaletteInput('ć'));
        }
        app.update(Action::PasteText("đ".repeat(100)));
        assert_eq!(app.ui.command_palette.query.chars().count(), 128);
        app.update(Action::CommandPaletteInput('z'));
        assert_eq!(app.ui.command_palette.query.chars().count(), 128);
    }

    #[test]
    fn quick_switcher_clears_active_library_filter_when_station_is_hidden() {
        let mut app = App::new(Library::in_memory(vec![
            Station::basic("Jazz One", "https://jazz.example/1", "Jazz", "US", 128),
            Station::basic(
                "Synth Two",
                "https://synth.example/2",
                "Synthwave",
                "DE",
                192,
            ),
        ]));
        app.library.available_genres = vec![
            "All".to_string(),
            crate::favorites::resolve_parent_genre("Jazz").to_string(),
        ];
        app.ui.nav.selected_genre_idx = 1;
        app.library_filter_query = "jazz".to_string();
        assert_eq!(app.visible_stations().len(), 1);

        app.update(Action::OpenCommandPalette);
        app.ui.command_palette.query = "Synth Two".to_string();
        let entries = app.command_palette_entries();
        let station_idx = entries
            .iter()
            .position(
                |e| matches!(e, PaletteEntry::PlayStation { name, .. } if name == "Synth Two"),
            )
            .expect("Synth Two should appear in quick-switcher");
        app.ui.command_palette.selected = station_idx;

        app.update(Action::CommandPaletteConfirm);

        assert!(app.library_filter_query.is_empty());
        assert_eq!(app.ui.nav.selected_genre_idx, 0);
        assert_eq!(
            app.playback.view.playing_url.as_deref(),
            Some("https://synth.example/2")
        );
    }
}
