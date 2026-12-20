use super::*;
use crate::radio::station_url_matches;

const UNDO_HISTORY_LIMIT: usize = 10;

impl App {
    pub(super) fn remove_library_selection(&mut self) {
        if self.ui.input_mode == InputMode::Normal {
            if let Some(station) = self
                .visible_stations()
                .get(self.ui.nav.selected)
                .copied()
                .cloned()
            {
                let removed_index = self
                    .library
                    .stations
                    .iter()
                    .position(|saved| station_url_matches(&saved.url, &station.url))
                    .unwrap_or(self.ui.nav.selected);
                let removed_genre = self
                    .library
                    .available_genres
                    .get(self.ui.nav.selected_genre_idx)
                    .cloned()
                    .unwrap_or_else(|| "All".to_string());
                let url = station.url.clone();
                match self.library.remove(&url) {
                    Ok(true) => {
                        self.mark_library_dirty();
                        self.remember_removed_station(station, removed_index, removed_genre);
                        self.sync_equalizer();
                        self.set_info_notice("Station removed. Press u to undo");
                    }
                    Ok(false) => {}
                    Err(err) => {
                        self.remember_removed_station(station, removed_index, removed_genre);
                        self.set_operation_error_notice("Could not remove station", &err);
                    }
                }
                let count = self.visible_count();
                if self.ui.nav.selected >= count && self.ui.nav.selected > 0 {
                    self.ui.nav.selected = count - 1;
                }
            }
        }
    }

    pub(super) fn undo_remove_library_selection(&mut self) {
        if self.ui.input_mode != InputMode::Normal {
            return;
        }

        let Some((station, previous_index, previous_genre)) = self.undo_history.pop_back() else {
            self.set_info_notice("Nothing left to undo");
            return;
        };

        if self.library.contains(&station.url) {
            self.set_info_notice("Station already restored");
            return;
        }

        let station_name = station.name.clone();
        let insert_at = previous_index.min(self.library.stations.len());
        self.library.stations.insert(insert_at, station.clone());
        self.library.rebuild_genres();
        if let Some(genre_index) = self
            .library
            .available_genres
            .iter()
            .position(|genre| genre == &previous_genre)
        {
            self.ui.nav.selected_genre_idx = genre_index;
        }
        self.ui.nav.selected = self
            .visible_stations()
            .iter()
            .position(|visible| station_url_matches(&visible.url, &station.url))
            .unwrap_or(0);
        self.mark_library_dirty();
        self.sync_equalizer();
        self.set_info_notice(format!("Restored station: {station_name}"));
    }

    fn remember_removed_station(&mut self, station: Station, index: usize, genre: String) {
        self.undo_history.push_back((station, index, genre));
        while self.undo_history.len() > UNDO_HISTORY_LIMIT {
            self.undo_history.pop_front();
        }
    }

    pub(super) fn cycle_sort_mode(&mut self) {
        self.sort_mode = self.sort_mode.next();
        self.config.ui.sort_mode = self.sort_mode.to_key().to_string();
        self.persist_config_change();
        self.set_info_notice(format!("Sort: {}", self.sort_mode.label()));
    }

    pub(super) fn request_metadata_refresh(&mut self) {
        if self.library.stations.is_empty() {
            self.set_info_notice("Library is empty; nothing to refresh");
            return;
        }
        if self.metadata_refresh_pending || self.metadata_refresh_running {
            self.set_info_notice("Metadata refresh already running");
            return;
        }

        self.metadata_refresh_pending = true;
        self.set_info_notice(format!(
            "Refreshing metadata for {} stations",
            self.library.stations.len()
        ));
    }

    pub fn take_metadata_refresh_request(&mut self) -> Option<Vec<Station>> {
        if !self.metadata_refresh_pending || self.metadata_refresh_running {
            return None;
        }

        self.metadata_refresh_pending = false;
        self.metadata_refresh_running = true;
        Some(self.library.stations.clone())
    }

    pub fn apply_metadata_refresh_response(
        &mut self,
        result: Result<(usize, Vec<Station>, usize), String>,
    ) {
        self.metadata_refresh_running = false;
        match result {
            Ok((checked, matches, failed)) => {
                let summary = self
                    .library
                    .apply_metadata_refresh_results(checked, matches, failed);
                if summary.enriched > 0 {
                    self.mark_library_dirty();
                }
                self.set_info_notice(summary.notice());
            }
            Err(message) => self.set_operation_error_notice("Metadata refresh failed", &message),
        }
    }

    pub(super) fn next_genre(&mut self) {
        if self.show_help() {
            self.ui.nav.help_tab_index = (self.ui.nav.help_tab_index + 1) % 6;
            return;
        }
        if self.ui.input_mode == InputMode::Normal {
            let count = self.library.available_genres.len();
            if count > 0 {
                self.remember_current_genre_selection();
                self.ui.nav.selected_genre_idx = (self.ui.nav.selected_genre_idx + 1) % count;
                self.select_remembered_genre_station_or_default();
            }
        }
    }

    pub(super) fn prev_genre(&mut self) {
        if self.show_help() {
            self.ui.nav.help_tab_index = if self.ui.nav.help_tab_index == 0 {
                5
            } else {
                self.ui.nav.help_tab_index - 1
            };
            return;
        }
        if self.ui.input_mode == InputMode::Normal {
            let count = self.library.available_genres.len();
            if count > 0 {
                self.remember_current_genre_selection();
                self.ui.nav.selected_genre_idx = if self.ui.nav.selected_genre_idx == 0 {
                    count - 1
                } else {
                    self.ui.nav.selected_genre_idx - 1
                };
                self.select_remembered_genre_station_or_default();
            }
        }
    }

    pub(super) fn remember_current_genre_selection(&mut self) {
        if self.ui.input_mode != InputMode::Normal {
            return;
        }

        if let Some(genre) = self.current_genre_key() {
            self.ui
                .nav
                .genre_selection_memory
                .insert(genre, self.ui.nav.selected);
        }
    }

    fn select_remembered_genre_station_or_default(&mut self) {
        let count = self.visible_count();
        if count == 0 {
            self.ui.nav.selected = 0;
            return;
        }

        if let Some(remembered) = self
            .current_genre_key()
            .and_then(|genre| self.ui.nav.genre_selection_memory.get(&genre).copied())
        {
            self.ui.nav.selected = remembered.min(count - 1);
            return;
        }

        self.select_playing_station_or_first_visible();
    }

    fn current_genre_key(&self) -> Option<String> {
        self.library
            .available_genres
            .get(self.ui.nav.selected_genre_idx)
            .cloned()
    }

    fn select_playing_station_or_first_visible(&mut self) {
        let next_selected = self
            .playback
            .view
            .playing_url
            .as_deref()
            .and_then(|playing_url| {
                self.visible_stations()
                    .iter()
                    .position(|station| station_url_matches(&station.url, playing_url))
            })
            .unwrap_or(0);

        self.ui.nav.selected = next_selected;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::favorites::Library;
    use crate::radio::Station;

    fn station(name: &str, url: &str, genre: &str) -> Station {
        Station::basic(name, url, genre, "US", 128)
    }

    fn notice_text(app: &App) -> Option<&str> {
        match app.ui.notice.current.as_ref() {
            Some(AppNotice::Info(message)) | Some(AppNotice::Error(message)) => {
                Some(message.as_str())
            }
            None => None,
        }
    }

    fn genre_index(app: &App, genre: &str) -> usize {
        app.library
            .available_genres
            .iter()
            .position(|candidate| candidate == genre)
            .unwrap()
    }

    #[test]
    fn metadata_refresh_request_sets_pending_once() {
        let mut app = App::new(Library::in_memory(vec![station(
            "A",
            "http://a",
            "Synthwave",
        )]));

        app.update(Action::RefreshLibraryMetadata);
        let request = app.take_metadata_refresh_request().unwrap();
        app.update(Action::RefreshLibraryMetadata);

        assert_eq!(request.len(), 1);
        assert_eq!(notice_text(&app), Some("Metadata refresh already running"));
        assert!(app.take_metadata_refresh_request().is_none());
    }

    #[test]
    fn metadata_refresh_response_applies_summary_notice() {
        let mut saved = station("A", "http://a", "Synthwave");
        saved.bitrate = 0;
        let mut app = App::new(Library::in_memory(vec![saved]));
        app.update(Action::RefreshLibraryMetadata);
        assert!(app.take_metadata_refresh_request().is_some());

        let mut rich = station("A Rich", "http://a", "Ambient");
        rich.codec = "MP3".to_string();
        app.apply_metadata_refresh_response(Ok((1, vec![rich], 0)));

        assert_eq!(app.library.stations[0].name, "A");
        assert_eq!(app.library.stations[0].genre, "Synthwave");
        assert_eq!(app.library.stations[0].codec, "MP3");
        assert_eq!(
            notice_text(&app),
            Some("Metadata refresh: 1 checked, 1 enriched, 0 unchanged, 0 failed")
        );
    }

    #[test]
    fn remove_library_selection_removes_selected_station() {
        let mut app = App::new(Library::in_memory(vec![
            station("A", "http://a", "Synthwave"),
            station("B", "http://b", "Synthwave"),
        ]));
        app.ui.nav.selected = 0;

        app.remove_library_selection();

        assert!(!app.library.contains("http://a"));
        assert!(app.library.contains("http://b"));
        assert_eq!(notice_text(&app), Some("Station removed. Press u to undo"));
    }

    #[test]
    fn undo_remove_library_selection_restores_last_removed_station() {
        let mut app = App::new(Library::in_memory(vec![
            station("A", "http://a", "Synthwave"),
            station("B", "http://b", "Synthwave"),
        ]));
        app.ui.nav.selected = 0;

        app.update(Action::RemoveLibrarySelection);
        app.update(Action::UndoRemoveLibrarySelection);

        assert_eq!(app.library.stations.len(), 2);
        assert_eq!(app.library.stations[0].name, "A");
        assert_eq!(app.library.stations[1].name, "B");
        assert_eq!(app.ui.nav.selected, 0);
        assert_eq!(notice_text(&app), Some("Restored station: A"));
    }

    #[test]
    fn undo_remove_restores_selection_inside_genre_filter() {
        let mut app = App::new(Library::in_memory(vec![
            station("Synth A", "http://synth-a", "Synthwave"),
            station("Ambient A", "http://ambient-a", "Ambient"),
            station("Synth B", "http://synth-b", "Synthwave"),
        ]));
        app.ui.nav.selected_genre_idx = app
            .library
            .available_genres
            .iter()
            .position(|genre| genre == "Synthwave")
            .unwrap();
        app.ui.nav.selected = 1;

        app.update(Action::RemoveLibrarySelection);
        app.update(Action::UndoRemoveLibrarySelection);

        assert_eq!(app.library.stations[2].name, "Synth B");
        assert_eq!(app.visible_stations()[app.ui.nav.selected].name, "Synth B");
    }

    #[test]
    fn now_playing_uses_undo_snapshot_after_playing_station_removal() {
        let mut app = App::new(Library::in_memory(vec![station(
            "A",
            "http://a",
            "Synthwave",
        )]));
        app.playback.view.playing_url = Some("http://a".to_string());

        app.update(Action::RemoveLibrarySelection);

        assert_eq!(
            app.now_playing().map(|station| station.name.as_str()),
            Some("A")
        );
    }

    #[test]
    fn undo_without_removed_station_shows_notice() {
        let mut app = App::new(Library::in_memory(vec![station(
            "A",
            "http://a",
            "Synthwave",
        )]));

        app.update(Action::UndoRemoveLibrarySelection);

        assert!(app.library.contains("http://a"));
        assert_eq!(notice_text(&app), Some("Nothing left to undo"));
    }

    #[test]
    fn repeated_removals_restore_in_reverse_order() {
        let mut app = App::new(Library::in_memory(vec![
            station("A", "http://a", "Synthwave"),
            station("B", "http://b", "Synthwave"),
            station("C", "http://c", "Synthwave"),
        ]));

        app.ui.nav.selected = 0;
        app.update(Action::RemoveLibrarySelection);
        app.ui.nav.selected = 0;
        app.update(Action::RemoveLibrarySelection);

        assert!(!app.library.contains("http://a"));
        assert!(!app.library.contains("http://b"));
        assert_eq!(app.undo_history.len(), 2);

        app.update(Action::UndoRemoveLibrarySelection);
        assert!(app.library.contains("http://b"));
        assert!(!app.library.contains("http://a"));
        assert_eq!(notice_text(&app), Some("Restored station: B"));

        app.update(Action::UndoRemoveLibrarySelection);
        assert!(app.library.contains("http://a"));
        assert_eq!(notice_text(&app), Some("Restored station: A"));
        assert_eq!(
            app.library
                .stations
                .iter()
                .map(|station| station.name.as_str())
                .collect::<Vec<_>>(),
            vec!["A", "B", "C"]
        );
    }

    #[test]
    fn undo_history_keeps_only_ten_most_recent_removals() {
        let stations = (0..11)
            .map(|idx| {
                station(
                    &format!("Station {idx}"),
                    &format!("http://{idx}"),
                    "Synthwave",
                )
            })
            .collect::<Vec<_>>();
        let mut app = App::new(Library::in_memory(stations));

        for _ in 0..11 {
            app.ui.nav.selected = 0;
            app.update(Action::RemoveLibrarySelection);
        }

        assert_eq!(app.undo_history.len(), 10);

        for _ in 0..10 {
            app.update(Action::UndoRemoveLibrarySelection);
        }

        assert!(!app.library.contains("http://0"));
        assert!(app.library.contains("http://1"));
        assert!(app.library.contains("http://10"));
        assert_eq!(app.undo_history.len(), 0);
    }

    #[test]
    fn next_genre_selects_playing_station_when_visible() {
        let mut app = App::new(Library::in_memory(vec![
            station("Ambient A", "http://ambient-a", "Ambient"),
            station("Synth A", "http://synth-a", "Synthwave"),
            station("Ambient B", "http://ambient-b", "Ambient"),
        ]));
        app.ui.nav.selected_genre_idx = genre_index(&app, "All");
        app.ui.nav.selected = 1;
        app.playback.view.playing_url = Some("http://ambient-b".to_string());

        app.update(Action::NextGenre);

        assert_eq!(
            app.library.available_genres[app.ui.nav.selected_genre_idx],
            "Ambient"
        );
        assert_eq!(
            app.visible_stations()[app.ui.nav.selected].url,
            "http://ambient-b"
        );
    }

    #[test]
    fn prev_genre_selects_playing_station_when_visible() {
        let mut app = App::new(Library::in_memory(vec![
            station("Ambient A", "http://ambient-a", "Ambient"),
            station("Synth A", "http://synth-a", "Synthwave"),
            station("Ambient B", "http://ambient-b", "Ambient"),
        ]));
        app.ui.nav.selected_genre_idx = genre_index(&app, "Synthwave");
        app.ui.nav.selected = 0;
        app.playback.view.playing_url = Some("http://ambient-b".to_string());

        app.update(Action::PrevGenre);

        assert_eq!(
            app.library.available_genres[app.ui.nav.selected_genre_idx],
            "Ambient"
        );
        assert_eq!(
            app.visible_stations()[app.ui.nav.selected].url,
            "http://ambient-b"
        );
    }

    #[test]
    fn genre_switch_falls_back_to_first_station_when_playing_is_absent() {
        let mut app = App::new(Library::in_memory(vec![
            station("Ambient A", "http://ambient-a", "Ambient"),
            station("Synth A", "http://synth-a", "Synthwave"),
            station("Ambient B", "http://ambient-b", "Ambient"),
        ]));
        app.ui.nav.selected_genre_idx = genre_index(&app, "All");
        app.ui.nav.selected = 2;
        app.playback.view.playing_url = Some("http://synth-a".to_string());

        app.update(Action::NextGenre);

        assert_eq!(
            app.library.available_genres[app.ui.nav.selected_genre_idx],
            "Ambient"
        );
        assert_eq!(app.ui.nav.selected, 0);
        assert_eq!(
            app.visible_stations()[app.ui.nav.selected].url,
            "http://ambient-a"
        );
    }

    #[test]
    fn next_genre_restores_remembered_selection_when_returning() {
        let mut app = App::new(Library::in_memory(vec![
            station("Ambient A", "http://ambient-a", "Ambient"),
            station("Ambient B", "http://ambient-b", "Ambient"),
            station("Synth A", "http://synth-a", "Synthwave"),
            station("Synth B", "http://synth-b", "Synthwave"),
        ]));
        app.ui.nav.selected_genre_idx = genre_index(&app, "Ambient");
        app.ui.nav.selected = 1;

        app.update(Action::NextGenre);
        app.ui.nav.selected = 1;
        app.update(Action::PrevGenre);

        assert_eq!(
            app.library.available_genres[app.ui.nav.selected_genre_idx],
            "Ambient"
        );
        assert_eq!(
            app.visible_stations()[app.ui.nav.selected].url,
            "http://ambient-b"
        );
    }

    #[test]
    fn remembered_genre_selection_clamps_after_station_removal() {
        let mut app = App::new(Library::in_memory(vec![
            station("Ambient A", "http://ambient-a", "Ambient"),
            station("Ambient B", "http://ambient-b", "Ambient"),
            station("Synth A", "http://synth-a", "Synthwave"),
        ]));
        app.ui.nav.selected_genre_idx = genre_index(&app, "Ambient");
        app.ui.nav.selected = 1;
        app.remember_current_genre_selection();
        app.library.remove("http://ambient-b").unwrap();
        app.library.rebuild_genres();

        app.update(Action::NextGenre);
        app.update(Action::PrevGenre);

        assert_eq!(
            app.library.available_genres[app.ui.nav.selected_genre_idx],
            "Ambient"
        );
        assert_eq!(app.ui.nav.selected, 0);
    }

    #[test]
    fn test_cycle_sort_mode_advances_and_shows_notice() {
        use crate::library_sort::SortMode;

        let mut app = App::new(Library::in_memory(vec![station(
            "A",
            "http://a",
            "Synthwave",
        )]));

        app.update(Action::CycleSortMode);

        assert_eq!(app.sort_mode, SortMode::Alphabetical);
        assert_eq!(notice_text(&app), Some("Sort: Alphabetical"));
    }

    #[test]
    fn test_cycle_sort_mode_wraps_around() {
        use crate::library_sort::SortMode;

        let mut app = App::new(Library::in_memory(vec![station(
            "A",
            "http://a",
            "Synthwave",
        )]));

        app.update(Action::CycleSortMode); // → Alphabetical
        app.update(Action::CycleSortMode); // → RecentlyAdded
        app.update(Action::CycleSortMode); // → MostPlayed
        app.update(Action::CycleSortMode); // → FavoritesFirst

        assert_eq!(app.sort_mode, SortMode::FavoritesFirst);
        assert_eq!(notice_text(&app), Some("Sort: Favorites First"));
    }

    #[test]
    fn test_cycle_sort_mode_persists_to_config() {
        use crate::library_sort::SortMode;

        let mut app = App::new(Library::in_memory(vec![station(
            "A",
            "http://a",
            "Synthwave",
        )]));

        app.update(Action::CycleSortMode);

        assert_eq!(app.sort_mode, SortMode::Alphabetical);
        assert_eq!(app.config.ui.sort_mode, "alphabetical");
    }

    #[test]
    fn test_cycle_sort_mode_persists_each_step() {
        let mut app = App::new(Library::in_memory(vec![station(
            "A",
            "http://a",
            "Synthwave",
        )]));

        app.update(Action::CycleSortMode);
        assert_eq!(app.config.ui.sort_mode, "alphabetical");

        app.update(Action::CycleSortMode);
        assert_eq!(app.config.ui.sort_mode, "recently_added");

        app.update(Action::CycleSortMode);
        assert_eq!(app.config.ui.sort_mode, "most_played");

        app.update(Action::CycleSortMode);
        assert_eq!(app.config.ui.sort_mode, "favorites_first");
    }

    #[test]
    fn test_visible_stations_uses_active_sort_mode() {
        use crate::library_sort::SortMode;

        let mut app = App::new(Library::in_memory(vec![
            station("Zeta", "http://z", "Synthwave"),
            station("Alpha", "http://a", "Synthwave"),
            station("Beta", "http://b", "Synthwave"),
        ]));
        app.sort_mode = SortMode::Alphabetical;

        let visible = app.visible_stations();
        let names: Vec<&str> = visible.iter().map(|s| s.name.as_str()).collect();

        assert_eq!(names, vec!["Alpha", "Beta", "Zeta"]);
    }
}
