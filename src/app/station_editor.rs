use super::*;
use crate::action::Action;
use crate::audio::AudioCommand;
use crate::radio::{clean_tag_values, station_url_matches, Station};

const MAX_NAME_LEN: usize = 120;
const MAX_URL_LEN: usize = 512;
const MAX_META_LEN: usize = 48;
const MAX_TAGS_LEN: usize = 160;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum StationEditorMode {
    #[default]
    Add,
    Edit {
        original_url: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StationEditorField {
    #[default]
    Name,
    Url,
    Genre,
    Country,
    Tags,
    Groups,
    BackupUrls,
}

impl StationEditorField {
    pub const ALL: [Self; 7] = [
        Self::Name,
        Self::Url,
        Self::Genre,
        Self::Country,
        Self::Tags,
        Self::Groups,
        Self::BackupUrls,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Url => "Stream URL",
            Self::BackupUrls => "Backup URLs",
            Self::Genre => "Genre",
            Self::Country => "Country",
            Self::Tags => "Tags",
            Self::Groups => "Groups",
        }
    }

    pub fn placeholder(self) -> &'static str {
        match self {
            Self::Name => "e.g. SomaFM Groove Salad",
            Self::Url => "https://stream.example.com/live.mp3",
            Self::BackupUrls => "optional, comma-separated fallback URLs",
            Self::Genre => "Custom",
            Self::Country => "optional, e.g. US",
            Self::Tags => "optional, comma-separated (e.g. jazz, chill)",
            Self::Groups => "optional custom groups (e.g. work, night)",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Name => Self::Url,
            Self::Url => Self::Genre,
            Self::Genre => Self::Country,
            Self::Country => Self::Tags,
            Self::Tags => Self::Groups,
            Self::Groups => Self::BackupUrls,
            Self::BackupUrls => Self::Name,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Name => Self::BackupUrls,
            Self::Url => Self::Name,
            Self::Genre => Self::Url,
            Self::Country => Self::Genre,
            Self::Tags => Self::Country,
            Self::Groups => Self::Tags,
            Self::BackupUrls => Self::Groups,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum StationUrlTestStatus {
    #[default]
    Idle,
    Testing,
    Ok(String),
    Failed(String),
}

#[derive(Debug, Clone, Default)]
pub struct StationEditorState {
    pub mode: StationEditorMode,
    pub active_field: StationEditorField,
    pub name: String,
    pub url: String,
    pub backup_urls: String,
    pub genre: String,
    pub country: String,
    pub tags: String,
    pub groups: String,
    /// Character index within the currently focused field.
    pub cursor: usize,
    pub error: Option<String>,
    pub test_status: StationUrlTestStatus,
    pub pending_url_test: Option<String>,
}

impl StationEditorState {
    pub fn for_add() -> Self {
        Self {
            mode: StationEditorMode::Add,
            active_field: StationEditorField::Name,
            name: String::new(),
            url: String::new(),
            backup_urls: String::new(),
            genre: String::new(),
            country: String::new(),
            tags: String::new(),
            groups: String::new(),
            cursor: 0,
            error: None,
            test_status: StationUrlTestStatus::Idle,
            pending_url_test: None,
        }
    }

    pub fn for_edit(station: &Station) -> Self {
        let cursor = station.name.chars().count();
        Self {
            mode: StationEditorMode::Edit {
                original_url: station.url.clone(),
            },
            active_field: StationEditorField::Name,
            name: station.name.clone(),
            url: station.url.clone(),
            backup_urls: station.backup_urls.join(", "),
            genre: station.genre.clone(),
            country: station.country.clone(),
            tags: station.tags.join(", "),
            groups: station.custom_tags.join(", "),
            cursor,
            error: None,
            test_status: StationUrlTestStatus::Idle,
            pending_url_test: None,
        }
    }

    pub fn field_value(&self, field: StationEditorField) -> &str {
        match field {
            StationEditorField::Name => &self.name,
            StationEditorField::Url => &self.url,
            StationEditorField::BackupUrls => &self.backup_urls,
            StationEditorField::Genre => &self.genre,
            StationEditorField::Country => &self.country,
            StationEditorField::Tags => &self.tags,
            StationEditorField::Groups => &self.groups,
        }
    }

    fn active_value_mut(&mut self) -> (&mut String, usize) {
        match self.active_field {
            StationEditorField::Name => (&mut self.name, MAX_NAME_LEN),
            StationEditorField::Url => (&mut self.url, MAX_URL_LEN),
            StationEditorField::BackupUrls => (&mut self.backup_urls, MAX_URL_LEN * 2),
            StationEditorField::Genre => (&mut self.genre, MAX_META_LEN),
            StationEditorField::Country => (&mut self.country, MAX_META_LEN),
            StationEditorField::Tags => (&mut self.tags, MAX_TAGS_LEN),
            StationEditorField::Groups => (&mut self.groups, MAX_TAGS_LEN),
        }
    }

    fn move_to_field(&mut self, field: StationEditorField) {
        self.active_field = field;
        self.cursor = self.field_value(field).chars().count();
    }

    fn clamped_cursor(&self) -> usize {
        self.cursor
            .min(self.field_value(self.active_field).chars().count())
    }
}

fn char_to_byte_index(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(idx, _)| idx)
        .unwrap_or(s.len())
}

pub fn validate_station_url(raw_url: &str) -> Result<(), &'static str> {
    let url = raw_url.trim();
    if url.is_empty() {
        return Err("Stream URL cannot be empty");
    }
    if url.chars().any(char::is_whitespace) {
        return Err("Stream URL cannot contain whitespace");
    }
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or("Stream URL must start with http:// or https://")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() {
        return Err("Stream URL must include a host");
    }
    Ok(())
}

pub fn validate_station_fields(name: &str, url: &str) -> Result<(), &'static str> {
    if name.trim().is_empty() {
        return Err("Station name cannot be empty");
    }
    validate_station_url(url)
}

impl App {
    pub(super) fn open_add_station(&mut self) {
        self.ui.station_editor = StationEditorState::for_add();
        self.open_station_editor_overlay();
    }

    pub(super) fn open_edit_station(&mut self) {
        let Some(station) = self
            .visible_stations()
            .get(self.ui.nav.selected)
            .copied()
            .cloned()
        else {
            self.set_info_notice("No station selected to edit");
            return;
        };
        self.ui.station_editor = StationEditorState::for_edit(&station);
        self.open_station_editor_overlay();
    }

    /// Consume a queued URL test request for the async runtime driver.
    pub fn take_station_url_test_request(&mut self) -> Option<String> {
        self.ui.station_editor.pending_url_test.take()
    }

    /// Apply the result of an asynchronous stream URL test.
    pub fn apply_station_url_test_result(
        &mut self,
        tested_url: String,
        result: Result<String, String>,
    ) {
        if self.ui.overlays.active != ActiveOverlay::StationEditor {
            return;
        }
        if self.ui.station_editor.url.trim() != tested_url.trim() {
            return;
        }
        self.ui.station_editor.test_status = match result {
            Ok(summary) => StationUrlTestStatus::Ok(summary),
            Err(err) => StationUrlTestStatus::Failed(err),
        };
    }

    pub(super) fn handle_station_editor_action(&mut self, action: Action) {
        match action {
            Action::StationEditorNextField => {
                let next = self.ui.station_editor.active_field.next();
                self.ui.station_editor.move_to_field(next);
            }
            Action::StationEditorPrevField => {
                let prev = self.ui.station_editor.active_field.prev();
                self.ui.station_editor.move_to_field(prev);
            }
            Action::StationEditorCursorLeft => {
                let pos = self.ui.station_editor.clamped_cursor();
                self.ui.station_editor.cursor = pos.saturating_sub(1);
            }
            Action::StationEditorCursorRight => {
                let len = self
                    .ui
                    .station_editor
                    .field_value(self.ui.station_editor.active_field)
                    .chars()
                    .count();
                let pos = self.ui.station_editor.clamped_cursor();
                self.ui.station_editor.cursor = (pos + 1).min(len);
            }
            Action::StationEditorCursorHome => {
                self.ui.station_editor.cursor = 0;
            }
            Action::StationEditorCursorEnd => {
                self.ui.station_editor.cursor = self
                    .ui
                    .station_editor
                    .field_value(self.ui.station_editor.active_field)
                    .chars()
                    .count();
            }
            Action::StationEditorInput(c) => {
                if !c.is_control() {
                    let pos = self.ui.station_editor.clamped_cursor();
                    let is_url = self.ui.station_editor.active_field == StationEditorField::Url;
                    let (buf, limit) = self.ui.station_editor.active_value_mut();
                    if buf.chars().count() < limit {
                        let byte_idx = char_to_byte_index(buf, pos);
                        buf.insert(byte_idx, c);
                        self.ui.station_editor.cursor = pos + 1;
                    }
                    self.ui.station_editor.error = None;
                    if is_url {
                        self.ui.station_editor.test_status = StationUrlTestStatus::Idle;
                    }
                }
            }
            Action::StationEditorPaste(raw) => {
                let is_url = self.ui.station_editor.active_field == StationEditorField::Url;
                let cleaned: String = if is_url {
                    raw.chars()
                        .filter(|c| !c.is_control() && !c.is_whitespace())
                        .collect()
                } else {
                    raw.chars()
                        .map(|c| {
                            if c == '\n' || c == '\r' || c == '\t' {
                                ' '
                            } else {
                                c
                            }
                        })
                        .filter(|c| !c.is_control())
                        .collect()
                };
                if cleaned.is_empty() {
                    return;
                }
                let pos = self.ui.station_editor.clamped_cursor();
                let (buf, limit) = self.ui.station_editor.active_value_mut();
                let remaining = limit.saturating_sub(buf.chars().count());
                let to_insert: String = cleaned.chars().take(remaining).collect();
                let inserted_chars = to_insert.chars().count();
                if inserted_chars > 0 {
                    let byte_idx = char_to_byte_index(buf, pos);
                    buf.insert_str(byte_idx, &to_insert);
                    self.ui.station_editor.cursor = pos + inserted_chars;
                    self.ui.station_editor.error = None;
                    if is_url {
                        self.ui.station_editor.test_status = StationUrlTestStatus::Idle;
                    }
                }
            }
            Action::StationEditorBackspace => {
                let pos = self.ui.station_editor.clamped_cursor();
                if pos > 0 {
                    let is_url = self.ui.station_editor.active_field == StationEditorField::Url;
                    let (buf, _) = self.ui.station_editor.active_value_mut();
                    let start = char_to_byte_index(buf, pos - 1);
                    let end = char_to_byte_index(buf, pos);
                    buf.drain(start..end);
                    self.ui.station_editor.cursor = pos - 1;
                    self.ui.station_editor.error = None;
                    if is_url {
                        self.ui.station_editor.test_status = StationUrlTestStatus::Idle;
                    }
                }
            }
            Action::StationEditorClearField => {
                let is_url = self.ui.station_editor.active_field == StationEditorField::Url;
                let (buf, _) = self.ui.station_editor.active_value_mut();
                buf.clear();
                self.ui.station_editor.cursor = 0;
                self.ui.station_editor.error = None;
                if is_url {
                    self.ui.station_editor.test_status = StationUrlTestStatus::Idle;
                }
            }
            Action::StationEditorDeleteWord => {
                let pos = self.ui.station_editor.clamped_cursor();
                if pos > 0 {
                    let is_url = self.ui.station_editor.active_field == StationEditorField::Url;
                    let (buf, _) = self.ui.station_editor.active_value_mut();
                    let chars: Vec<char> = buf.chars().collect();
                    let mut new_pos = pos;
                    while new_pos > 0 && chars[new_pos - 1].is_whitespace() {
                        new_pos -= 1;
                    }
                    while new_pos > 0 && !chars[new_pos - 1].is_whitespace() {
                        new_pos -= 1;
                    }
                    let start = char_to_byte_index(buf, new_pos);
                    let end = char_to_byte_index(buf, pos);
                    buf.drain(start..end);
                    self.ui.station_editor.cursor = new_pos;
                    self.ui.station_editor.error = None;
                    if is_url {
                        self.ui.station_editor.test_status = StationUrlTestStatus::Idle;
                    }
                }
            }
            Action::StationEditorTestUrl => {
                let url = self.ui.station_editor.url.trim().to_string();
                if let Err(msg) = validate_station_url(&url) {
                    self.ui.station_editor.error = Some(msg.to_string());
                    self.ui.station_editor.test_status = StationUrlTestStatus::Idle;
                    return;
                }
                self.ui.station_editor.error = None;
                self.ui.station_editor.test_status = StationUrlTestStatus::Testing;
                self.ui.station_editor.pending_url_test = Some(url);
            }
            Action::StationEditorSubmit => self.submit_station_editor(),
            Action::StationEditorClose | Action::Quit => {
                self.ui.station_editor.error = None;
                self.ui.station_editor.pending_url_test = None;
                self.close_any_overlay();
            }
            Action::Tick => self.tick(),
            _ => {}
        }
    }

    fn submit_station_editor(&mut self) {
        let name = self.ui.station_editor.name.trim().to_string();
        let url = self.ui.station_editor.url.trim().to_string();
        let genre_raw = self.ui.station_editor.genre.trim();
        let genre = if genre_raw.is_empty() {
            "Custom".to_string()
        } else {
            genre_raw.to_string()
        };
        let country = self.ui.station_editor.country.trim().to_string();
        let tags = clean_tag_values(
            self.ui
                .station_editor
                .tags
                .split(',')
                .map(str::to_string)
                .collect(),
        );

        let backup_urls: Vec<String> = self
            .ui
            .station_editor
            .backup_urls
            .split(',')
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .map(str::to_string)
            .collect();
        for backup in &backup_urls {
            if let Err(msg) = validate_station_url(backup) {
                self.ui.station_editor.error = Some(format!("Backup URL invalid: {msg}"));
                return;
            }
        }
        let custom_tags = clean_tag_values(
            self.ui
                .station_editor
                .groups
                .split(',')
                .map(str::to_string)
                .collect(),
        );

        if let Err(msg) = validate_station_fields(&name, &url) {
            self.ui.station_editor.error = Some(msg.to_string());
            return;
        }
        self.ui.station_editor.error = None;

        match self.ui.station_editor.mode.clone() {
            StationEditorMode::Add => {
                if self.library.contains(&url) {
                    self.ui.station_editor.error =
                        Some("A station with this URL already exists".to_string());
                    return;
                }
                let mut station = Station::basic(&name, &url, &genre, &country, 0);
                station.tags = tags;
                station.backup_urls = backup_urls;
                station.custom_tags = custom_tags;
                match self.library.add(station) {
                    Ok(true) => {
                        self.select_station_by_url(&url);
                        self.mark_library_dirty();
                        self.close_any_overlay();
                        self.set_info_notice(format!("Added station: {name}"));
                    }
                    Ok(false) => {
                        self.ui.station_editor.error =
                            Some("A station with this URL already exists".to_string());
                    }
                    Err(err) => {
                        self.ui.station_editor.error =
                            Some(format!("Could not add station: {err}"));
                    }
                }
            }
            StationEditorMode::Edit { original_url } => {
                let Some(idx) = self
                    .library
                    .stations
                    .iter()
                    .position(|s| station_url_matches(&s.url, &original_url))
                else {
                    self.close_any_overlay();
                    self.set_error_notice("Station no longer exists in library");
                    return;
                };

                let url_changed = !station_url_matches(&original_url, &url);
                if url_changed
                    && self
                        .library
                        .stations
                        .iter()
                        .enumerate()
                        .any(|(i, s)| i != idx && station_url_matches(&s.url, &url))
                {
                    self.ui.station_editor.error =
                        Some("Another station already uses this URL".to_string());
                    return;
                }

                let was_playing = self
                    .playback
                    .view
                    .playing_url
                    .as_deref()
                    .is_some_and(|p| station_url_matches(p, &original_url));

                if let Some(station) = self.library.stations.get_mut(idx) {
                    station.name = name.clone();
                    station.url = url.clone();
                    station.backup_urls = backup_urls;
                    station.genre = genre;
                    station.country = country;
                    station.tags = tags;
                    station.custom_tags = custom_tags;
                }

                if url_changed {
                    if self.library.settings.favorites.contains(&original_url) {
                        self.library.settings.favorites.toggle(&original_url);
                        self.library.settings.favorites.toggle(&url);
                    }
                    for slot in 1..=5 {
                        if let Some(slot_url) = self.library.settings.station_slots.get(slot) {
                            if station_url_matches(slot_url, &original_url) {
                                self.library.settings.station_slots.assign(slot, &url);
                            }
                        }
                    }
                    if self
                        .library
                        .settings
                        .last_played_url
                        .as_deref()
                        .is_some_and(|u| station_url_matches(u, &original_url))
                    {
                        self.library.settings.last_played_url = Some(url.clone());
                    }
                }

                self.library.rebuild_genres();
                self.select_station_by_url(&url);
                self.mark_library_dirty();
                self.close_any_overlay();

                if url_changed && was_playing {
                    self.playback.view.playing_url = Some(url.clone());
                    if matches!(
                        self.playback.view.state,
                        PlaybackState::Playing | PlaybackState::Connecting | PlaybackState::Paused
                    ) {
                        self.playback.view.reset_transient_status();
                        self.playback.view.state = PlaybackState::Connecting;
                        if self.send_audio_command(AudioCommand::Play(url)) {
                            self.sync_volume();
                            self.sync_equalizer();
                        }
                    }
                    self.set_info_notice(format!("Updated station & reconnecting: {name}"));
                } else {
                    self.sync_equalizer();
                    self.set_info_notice(format!("Updated station: {name}"));
                }
            }
        }
    }

    pub(super) fn select_station_by_url(&mut self, url: &str) {
        if let Some(pos) = self
            .visible_stations()
            .iter()
            .position(|s| station_url_matches(&s.url, url))
        {
            self.ui.nav.selected = pos;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::favorites::Library;

    fn test_app_with(stations: Vec<Station>) -> App {
        App::new(Library::in_memory(stations))
    }

    #[test]
    fn validate_rejects_empty_name_and_bad_urls() {
        assert!(validate_station_fields("", "https://example.com/a.mp3").is_err());
        assert!(validate_station_fields("Test", "").is_err());
        assert!(validate_station_fields("Test", "ftp://example.com/a.mp3").is_err());
        assert!(validate_station_fields("Test", "https://").is_err());
        assert!(validate_station_fields("Test", "https://example.com/a b.mp3").is_err());
        assert!(validate_station_fields("Test", "https://example.com/live.mp3").is_ok());
        assert!(validate_station_fields("Test", "http://radio.local:8000/stream").is_ok());
    }

    #[test]
    fn add_station_workflow_persists_tags_and_selects_new_station() {
        let mut app = test_app_with(vec![]);
        app.update(Action::OpenAddStation);
        assert_eq!(app.ui.overlays.active, ActiveOverlay::StationEditor);
        assert_eq!(app.ui.input_mode, InputMode::StationEditor);

        for c in "My Radio".chars() {
            app.update(Action::StationEditorInput(c));
        }
        app.update(Action::StationEditorNextField);
        app.update(Action::StationEditorPaste(
            "  https://stream.example.org/live.mp3\n".to_string(),
        ));
        app.update(Action::StationEditorNextField);
        for c in "Jazz".chars() {
            app.update(Action::StationEditorInput(c));
        }
        app.update(Action::StationEditorNextField);
        for c in "RS".chars() {
            app.update(Action::StationEditorInput(c));
        }
        app.update(Action::StationEditorNextField);
        for c in "smooth, chill".chars() {
            app.update(Action::StationEditorInput(c));
        }
        app.update(Action::StationEditorSubmit);

        assert_eq!(app.ui.overlays.active, ActiveOverlay::None);
        assert_eq!(app.library.stations.len(), 1);
        assert_eq!(app.library.stations[0].name, "My Radio");
        assert_eq!(
            app.library.stations[0].url,
            "https://stream.example.org/live.mp3"
        );
        assert_eq!(app.library.stations[0].genre, "Jazz");
        assert_eq!(app.library.stations[0].country, "RS");
        assert_eq!(
            app.library.stations[0].tags,
            vec!["smooth".to_string(), "chill".to_string()]
        );
    }

    #[test]
    fn cursor_navigation_clear_and_delete_word_work() {
        let mut app = test_app_with(vec![]);
        app.update(Action::OpenAddStation);
        app.update(Action::StationEditorPaste("Hello World".to_string()));
        assert_eq!(app.ui.station_editor.cursor, 11);

        app.update(Action::StationEditorDeleteWord);
        assert_eq!(app.ui.station_editor.name, "Hello ");
        assert_eq!(app.ui.station_editor.cursor, 6);

        app.update(Action::StationEditorCursorHome);
        app.update(Action::StationEditorInput('X'));
        assert_eq!(app.ui.station_editor.name, "XHello ");

        app.update(Action::StationEditorClearField);
        assert_eq!(app.ui.station_editor.name, "");
        assert_eq!(app.ui.station_editor.cursor, 0);
    }

    #[test]
    fn test_url_queues_request_and_applies_matching_result() {
        let mut app = test_app_with(vec![]);
        app.update(Action::OpenAddStation);
        app.update(Action::StationEditorNextField);
        app.update(Action::StationEditorPaste(
            "https://stream.example.org/live.mp3".to_string(),
        ));
        app.update(Action::StationEditorTestUrl);

        assert_eq!(
            app.ui.station_editor.test_status,
            StationUrlTestStatus::Testing
        );
        let req = app.take_station_url_test_request();
        assert_eq!(req.as_deref(), Some("https://stream.example.org/live.mp3"));

        app.apply_station_url_test_result(
            "https://stream.example.org/live.mp3".to_string(),
            Ok("HTTP 200 · audio/mpeg".to_string()),
        );
        assert_eq!(
            app.ui.station_editor.test_status,
            StationUrlTestStatus::Ok("HTTP 200 · audio/mpeg".to_string())
        );
    }

    #[test]
    fn add_station_rejects_invalid_url_and_stays_open() {
        let mut app = test_app_with(vec![]);
        app.update(Action::OpenAddStation);
        for c in "Bad Radio".chars() {
            app.update(Action::StationEditorInput(c));
        }
        app.update(Action::StationEditorNextField);
        for c in "not-a-url".chars() {
            app.update(Action::StationEditorInput(c));
        }
        app.update(Action::StationEditorSubmit);

        assert_eq!(app.ui.overlays.active, ActiveOverlay::StationEditor);
        assert!(app.ui.station_editor.error.is_some());
        assert!(app.library.stations.is_empty());
    }

    #[test]
    fn edit_station_updates_fields_and_migrates_favorite_on_url_change() {
        let mut station = Station::basic(
            "Old Name",
            "https://old.example/live.mp3",
            "Rock",
            "US",
            128,
        );
        station.favicon = "https://cdn.example/icon.png".to_string();
        station.eq_bands = Some([2, 1, 0, -1, 1]);
        let mut app = test_app_with(vec![station]);
        app.library
            .settings
            .favorites
            .toggle("https://old.example/live.mp3");
        app.playback.view.playing_url = Some("https://old.example/live.mp3".to_string());
        app.playback.view.state = PlaybackState::Playing;

        app.update(Action::OpenEditStation);
        assert_eq!(app.ui.station_editor.name, "Old Name");

        app.update(Action::StationEditorClearField);
        for c in "New Name".chars() {
            app.update(Action::StationEditorInput(c));
        }
        app.update(Action::StationEditorNextField);
        app.update(Action::StationEditorClearField);
        app.update(Action::StationEditorPaste(
            "https://new.example/stream.mp3".to_string(),
        ));
        app.update(Action::StationEditorSubmit);

        assert_eq!(app.ui.overlays.active, ActiveOverlay::None);
        assert_eq!(app.library.stations[0].name, "New Name");
        assert_eq!(
            app.library.stations[0].url,
            "https://new.example/stream.mp3"
        );
        assert_eq!(
            app.library.stations[0].favicon,
            "https://cdn.example/icon.png"
        );
        assert_eq!(app.library.stations[0].eq_bands, Some([2, 1, 0, -1, 1]));
        assert!(app
            .library
            .settings
            .favorites
            .contains("https://new.example/stream.mp3"));
        assert!(!app
            .library
            .settings
            .favorites
            .contains("https://old.example/live.mp3"));
        assert_eq!(
            app.playback.view.playing_url.as_deref(),
            Some("https://new.example/stream.mp3")
        );
    }

    #[test]
    fn esc_cancels_without_mutating_library() {
        let mut app = test_app_with(vec![]);
        app.update(Action::OpenAddStation);
        for c in "Draft".chars() {
            app.update(Action::StationEditorInput(c));
        }
        app.update(Action::StationEditorClose);
        assert_eq!(app.ui.overlays.active, ActiveOverlay::None);
        assert_eq!(app.ui.input_mode, InputMode::Normal);
        assert!(app.library.stations.is_empty());
    }

    #[test]
    fn unicode_serbian_and_emoji_cursor_editing_and_word_delete() {
        let mut app = test_app_with(vec![]);
        app.update(Action::OpenAddStation);

        for c in "Banja Čačak 🎵".chars() {
            app.update(Action::StationEditorInput(c));
        }
        assert_eq!(app.ui.station_editor.name, "Banja Čačak 🎵");

        // Move left across emoji + space, insert 'š' inside "Čačak"
        app.update(Action::StationEditorCursorLeft);
        app.update(Action::StationEditorCursorLeft);
        app.update(Action::StationEditorInput('š'));
        assert_eq!(app.ui.station_editor.name, "Banja Čačakš 🎵");

        // Backspace removes 'š' cleanly
        app.update(Action::StationEditorBackspace);
        assert_eq!(app.ui.station_editor.name, "Banja Čačak 🎵");

        // Home + insert prefix, then End + delete word removes emoji
        app.update(Action::StationEditorCursorHome);
        app.update(Action::StationEditorInput('Đ'));
        assert!(app.ui.station_editor.name.starts_with("ĐBanja"));

        app.update(Action::StationEditorCursorEnd);
        app.update(Action::StationEditorDeleteWord);
        assert_eq!(app.ui.station_editor.name, "ĐBanja Čačak ");

        // Paste multi-byte Serbian text with newline control chars stripped/normalized
        app.update(Action::StationEditorPaste("Živorad\r\n".to_string()));
        assert!(!app.ui.station_editor.name.contains('\n'));
        assert!(!app.ui.station_editor.name.contains('\r'));
        assert_eq!(
            app.ui.station_editor.name.trim_end(),
            "ĐBanja Čačak Živorad"
        );
    }

    #[test]
    fn station_editor_rejects_invalid_backup_url_and_saves_valid_groups_and_backups() {
        let mut app = App::new(Library::in_memory(vec![]));
        app.update(Action::OpenAddStation);
        app.ui.station_editor.name = "Work Radio".to_string();
        app.ui.station_editor.url = "https://primary.example/stream.mp3".to_string();
        app.ui.station_editor.groups = "work, late-night".to_string();
        app.ui.station_editor.backup_urls = "ftp://bad.example/stream".to_string();

        app.update(Action::StationEditorSubmit);
        assert!(app.ui.station_editor.error.is_some());
        assert!(app.library.stations.is_empty());

        app.ui.station_editor.backup_urls =
            "https://mirror1.example/stream.mp3, https://mirror2.example/stream.mp3".to_string();
        app.update(Action::StationEditorSubmit);

        assert!(app.ui.station_editor.error.is_none());
        assert_eq!(app.library.stations.len(), 1);
        let saved = &app.library.stations[0];
        assert_eq!(saved.custom_tags, vec!["work", "late-night"]);
        assert_eq!(
            saved.backup_urls,
            vec![
                "https://mirror1.example/stream.mp3",
                "https://mirror2.example/stream.mp3"
            ]
        );
    }
}
