use ratatui::prelude::*;
use ratatui::widgets::Paragraph;

use super::theme;
use crate::app::{AppNotice, InputMode, LayoutMode, PlaybackState, VisualizerMode};
use crate::library_sort::SortMode;
use crate::ui::model::UiModel;

/// Render the bottom control bar: playback status + volume + keybinds.
pub fn render(frame: &mut Frame, area: Rect, app: &UiModel<'_>) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);

    render_status_bar(frame, chunks[0], app);
    render_keybinds(frame, chunks[1], app);
}

/// Top row of controls: playback state + station + volume.
fn render_status_bar(frame: &mut Frame, area: Rect, app: &UiModel<'_>) {
    let mut spans: Vec<Span> = Vec::new();

    match (&app.player.state, app.now_playing()) {
        (PlaybackState::Playing, Some(station)) => {
            status_chip(&mut spans, "▶", "PLAY", theme::playing());
            spans.push(Span::styled(station.name.as_str(), theme::cyan()));
            if let Some(ref track) = app.player.current_track {
                spans.push(Span::styled("  ♫ ", theme::playing()));
                spans.push(Span::styled(
                    track.as_str(),
                    Style::default()
                        .fg(theme::accent_secondary())
                        .add_modifier(Modifier::BOLD),
                ));
            }
        }
        (PlaybackState::FadingOut { .. }, Some(station)) => {
            status_chip(&mut spans, "◒", "FADE", Style::default().fg(theme::warm()));
            spans.push(Span::styled(station.name.as_str(), theme::dim()));
        }
        (PlaybackState::Paused, Some(station)) => {
            status_chip(&mut spans, "⏸", "PAUSE", theme::neon());
            spans.push(Span::styled(station.name.as_str(), theme::dim()));
        }
        (PlaybackState::Connecting, _) => {
            status_chip(&mut spans, "◌", "TUNE", Style::default().fg(theme::warm()));
            let msg = app
                .reconnect_countdown
                .as_deref()
                .unwrap_or("Connecting...");
            spans.push(Span::styled(msg, Style::default().fg(theme::warm())));
        }
        (PlaybackState::Error(e), _) => {
            status_chip(&mut spans, "✗", "ERROR", theme::error());
            let friendly = humanize_playback_error(e);
            if let Some(countdown) = &app.reconnect_countdown {
                spans.push(Span::styled(
                    format!("{friendly} · {countdown}"),
                    theme::error(),
                ));
            } else {
                spans.push(Span::styled(friendly, theme::error()));
            }
        }
        _ => {
            status_chip(&mut spans, "■", "STOP", theme::dim());
            spans.push(Span::styled("Select a station", theme::dim()));
        }
    }

    spans.push(Span::styled("  │  ", theme::dim()));
    spans.push(Span::styled(volume_label(app), theme::dim()));
    spans.push(Span::styled(volume_bar_fill(app), theme::vol_filled()));
    spans.push(Span::styled(volume_bar_empty(app), theme::vol_empty()));

    spans.push(Span::styled("  │  ", theme::dim()));
    spans.push(Span::styled(layout_label(app.layout_mode), theme::dim()));
    spans.push(Span::styled("  ", theme::dim()));
    spans.push(Span::styled(
        visualizer_label(app.visualizer_mode),
        theme::dim(),
    ));

    if app.layout_mode != LayoutMode::RightOnly {
        spans.push(Span::styled("  ", theme::dim()));
        spans.push(Span::styled(
            sort_mode_chip(app.sort_mode),
            Style::default().fg(theme::accent_secondary()),
        ));
    }

    if let Some(eq_chip) = app.equalizer.compact_chip() {
        spans.push(Span::styled("  ", theme::dim()));
        spans.push(Span::styled(eq_chip, theme::cyan()));
    }

    if let Some(remaining) = app.sleep_timer.remaining(std::time::Instant::now()) {
        let secs = remaining.as_secs();
        spans.push(Span::styled("  │  ", theme::dim()));
        spans.push(Span::styled(
            format!("\u{1F4A4} {:02}:{:02}", secs / 60, secs % 60),
            theme::dim(),
        ));
    }

    if let Some(ref elapsed) = app.elapsed_display {
        spans.push(Span::styled("  │  ", theme::dim()));
        spans.push(Span::styled(format!("⏱ {elapsed}"), theme::dim()));
    }

    if let Some(ref notice) = app.notice.current {
        spans.push(Span::styled("  │  ", theme::dim()));
        match notice {
            AppNotice::Info(message) => {
                spans.push(Span::styled(message.as_str(), theme::playing()));
            }
            AppNotice::Error(message) => {
                spans.push(Span::styled("Save warning: ", theme::error()));
                spans.push(Span::styled(message.as_str(), theme::error()));
            }
        }
    }

    let line = Line::from(spans);
    let paragraph = Paragraph::new(vec![line]).style(Style::default().bg(theme::bg()));

    frame.render_widget(paragraph, area);
}

fn status_chip(spans: &mut Vec<Span>, icon: &'static str, label: &'static str, style: Style) {
    spans.push(Span::styled(" ", theme::dim()));
    spans.push(Span::styled(icon, style));
    spans.push(Span::styled(" ", theme::dim()));
    spans.push(Span::styled(label, style.add_modifier(Modifier::BOLD)));
    spans.push(Span::styled("  ", theme::dim()));
}

fn volume_label(app: &UiModel<'_>) -> String {
    if app.muted {
        "VOL MUTE ".to_string()
    } else {
        format!("VOL {:>3}% ", app.volume)
    }
}

fn volume_bar_fill(app: &UiModel<'_>) -> String {
    let filled = if app.muted {
        0
    } else {
        (app.volume as usize / 5).min(20)
    };

    "█".repeat(filled)
}

fn volume_bar_empty(app: &UiModel<'_>) -> String {
    let filled = if app.muted {
        0
    } else {
        (app.volume as usize / 5).min(20)
    };
    let empty = 20usize.saturating_sub(filled);

    "░".repeat(empty)
}

fn layout_label(layout_mode: LayoutMode) -> &'static str {
    match layout_mode {
        LayoutMode::Split => "SPLIT VIEW",
        LayoutMode::LeftOnly => "LIBRARY FOCUS",
        LayoutMode::RightOnly => "SIGNAL FOCUS",
    }
}

fn visualizer_label(visualizer_mode: VisualizerMode) -> &'static str {
    match visualizer_mode {
        VisualizerMode::Spectrum => "RTA",
        VisualizerMode::RealOscilloscope => "REAL OSC",
        VisualizerMode::SimOscilloscope => "SIM OSC",
    }
}

fn sort_mode_chip(mode: SortMode) -> String {
    format!("[{}]", mode.chip())
}

/// Bottom row: keyboard shortcut hints, mode-aware.
fn render_keybinds(frame: &mut Frame, area: Rect, app: &UiModel<'_>) {
    let paragraph = Paragraph::new(vec![footer_line(app)]).style(Style::default().bg(theme::bg()));

    frame.render_widget(paragraph, area);
}

fn footer_line(app: &UiModel<'_>) -> Line<'static> {
    if app.show_help() {
        return hint_line(
            &[("h/?/Esc/q", "Close help")],
            Some("full control reference"),
        );
    }
    if app.show_station_details() {
        return hint_line(
            &[("i/Esc/q", "Close details")],
            Some("selected station info"),
        );
    }
    if app.show_recent_tracks() {
        let suffix = if app.config.playback.save_history {
            "persistent track history"
        } else {
            "session track list"
        };
        return hint_line(&[("g/Esc/q", "Close recent tracks")], Some(suffix));
    }

    if app.show_sleep_timer() {
        return hint_line(
            &[
                ("↑/+ ↓/-", "±5 min"),
                ("1-6", "Presets"),
                ("0/c", "Off"),
                ("t/Esc", "Close"),
            ],
            Some("sleep timer"),
        );
    }

    match app.input_mode {
        InputMode::Search => hint_line(
            &[
                ("Tab", "Audition"),
                ("Enter", "Save+Play"),
                ("Esc", "Back"),
                ("↑↓", "Results"),
            ],
            Some("worldwide station search"),
        ),
        InputMode::CommandPalette => hint_line(
            &[("↑↓", "Select"), ("Enter", "Run"), ("Esc", "Close")],
            Some("command palette"),
        ),
        InputMode::Normal => normal_mode_footer(app),
        InputMode::SleepTimer => normal_mode_footer(app),
        InputMode::Equalizer => hint_line(
            &[
                ("←/→", "Band"),
                ("↑/↓", "±1dB"),
                ("p/P", "Preset"),
                ("m", "Mode"),
                ("s/d", "Save/Del"),
                ("Space", "Bypass"),
                ("Esc", "Close"),
            ],
            Some("equalizer"),
        ),
        InputMode::EqualizerSave => hint_line(
            &[("Enter", "Save preset"), ("Esc", "Cancel")],
            Some("save EQ preset"),
        ),
        InputMode::StationEditor => hint_line(
            &[("Tab/↑↓", "Field"), ("Enter", "Save"), ("Esc", "Cancel")],
            Some("station editor"),
        ),
        InputMode::LibraryFilter => hint_line(
            &[("↑↓", "Move"), ("Enter", "Play"), ("Esc", "Back")],
            Some("filtering library"),
        ),
    }
}

fn normal_mode_footer(app: &UiModel<'_>) -> Line<'static> {
    if matches!(app.player.state, PlaybackState::Error(_)) {
        return hint_line(
            &[
                ("r", "Retry"),
                ("s", "Stop"),
                (",", "Audio Output"),
                ("/", "Search"),
            ],
            Some("recover playback"),
        );
    }

    if app.visible_count() == 0 {
        return hint_line(
            &[
                ("/", "Search"),
                (",", "Settings"),
                ("h", "Help"),
                ("q", "Quit"),
            ],
            Some("start by finding a station"),
        );
    }

    if app.notice.current.is_some() {
        return hint_line(
            &[
                ("u", "Undo"),
                ("Enter", "Play"),
                ("/", "Search"),
                ("h", "Help"),
            ],
            Some("last action available"),
        );
    }

    match app.player.state {
        PlaybackState::Playing
        | PlaybackState::Paused
        | PlaybackState::Connecting
        | PlaybackState::FadingOut { .. } => hint_line(
            &[
                ("Space", "Pause"),
                ("s", "Stop"),
                ("+/-", "Volume"),
                ("v", "Visualizer"),
                ("i", "Details"),
                ("g", "Tracks"),
            ],
            Some("listening"),
        ),
        PlaybackState::Stopped | PlaybackState::Error(_) => hint_line(
            &[
                ("Enter", "Play"),
                ("/", "Search"),
                ("i", "Details"),
                ("b", "Layout"),
                (",", "Settings"),
                ("h", "Help"),
            ],
            None,
        ),
    }
}

fn hint_line(
    hints: &[(&'static str, &'static str)],
    suffix: Option<&'static str>,
) -> Line<'static> {
    let mut spans = Vec::new();

    for (idx, (key, label)) in hints.iter().enumerate() {
        if idx > 0 {
            spans.push(Span::styled("  ", theme::dim()));
        }
        spans.push(Span::styled(" [", theme::dim()));
        spans.push(Span::styled(*key, theme::cyan()));
        spans.push(Span::styled("] ", theme::dim()));
        spans.push(Span::styled(*label, theme::dim()));
    }

    if let Some(suffix) = suffix {
        spans.push(Span::styled("  ", theme::dim()));
        spans.push(Span::styled(
            suffix,
            Style::default()
                .fg(theme::accent_secondary())
                .add_modifier(Modifier::ITALIC),
        ));
    }

    Line::from(spans)
}

/// Turn raw network/HTTP/decoder errors into short, readable messages for the
/// status bar while leaving clear PulseDeck messages intact.
pub(crate) fn humanize_playback_error(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("web page instead of audio") {
        return "Station returned a web page instead of audio".to_string();
    }
    if lower.contains("dns error")
        || lower.contains("failed to lookup address")
        || lower.contains("name or service not known")
        || lower.contains("nodename nor servname")
    {
        return "No internet / DNS unreachable".to_string();
    }
    if lower.contains("connection refused") {
        return "Station refused connection".to_string();
    }
    if lower.contains("timed out") || lower.contains("timeout") {
        return "Station timed out".to_string();
    }
    if raw == "HTTP 403" {
        return "Access denied by station (HTTP 403)".to_string();
    }
    if raw == "HTTP 404" {
        return "Stream not found (HTTP 404)".to_string();
    }
    if lower.contains("too many redirects") || lower.contains("blocked redirect") {
        return "Stream redirect loop or unsupported redirect".to_string();
    }
    if lower.contains("certificate")
        || lower.contains("tls")
        || lower.contains("ssl")
        || lower.contains("handshake")
    {
        return "Secure connection (TLS) failed".to_string();
    }
    if lower.contains("connection reset") || lower.contains("broken pipe") {
        return "Station dropped the connection".to_string();
    }
    if raw == "HTTP 401" {
        return "Station requires authentication (HTTP 401)".to_string();
    }
    if raw == "HTTP 410" {
        return "Stream is no longer available (HTTP 410)".to_string();
    }
    if raw == "HTTP 429" {
        return "Too many requests to station (HTTP 429)".to_string();
    }
    if raw == "HTTP 502" || raw == "HTTP 503" || raw == "HTTP 504" {
        return format!("Station server temporarily unavailable ({raw})");
    }
    raw.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{App, PlaybackState};
    use crate::favorites::Library;
    use crate::library_sort::SortMode;
    use crate::radio::Station;
    use crate::ui::model::UiModel;

    #[test]
    fn layout_labels_use_user_facing_focus_terms() {
        assert_eq!(layout_label(LayoutMode::Split), "SPLIT VIEW");
        assert_eq!(layout_label(LayoutMode::LeftOnly), "LIBRARY FOCUS");
        assert_eq!(layout_label(LayoutMode::RightOnly), "SIGNAL FOCUS");
    }

    #[test]
    fn visualizer_labels_drop_scope_jargon() {
        assert_eq!(visualizer_label(VisualizerMode::Spectrum), "RTA");
        assert_eq!(
            visualizer_label(VisualizerMode::RealOscilloscope),
            "REAL OSC"
        );
        assert_eq!(visualizer_label(VisualizerMode::SimOscilloscope), "SIM OSC");
    }

    #[test]
    fn sort_mode_chip_updates_when_sort_mode_changes() {
        let mut app = App::new(Library::in_memory(vec![Station::basic(
            "A", "http://a", "Genre", "US", 128,
        )]));

        app.sort_mode = SortMode::FavoritesFirst;
        let model = UiModel::from(&app);
        assert_eq!(model.sort_mode.chip(), 'F');

        app.sort_mode = SortMode::Alphabetical;
        let model = UiModel::from(&app);
        assert_eq!(model.sort_mode.chip(), 'A');

        app.sort_mode = SortMode::RecentlyAdded;
        let model = UiModel::from(&app);
        assert_eq!(model.sort_mode.chip(), 'R');

        app.sort_mode = SortMode::MostPlayed;
        let model = UiModel::from(&app);
        assert_eq!(model.sort_mode.chip(), 'M');
    }

    #[test]
    fn sort_mode_chip_formats_with_brackets() {
        assert_eq!(sort_mode_chip(SortMode::FavoritesFirst), "[F]");
        assert_eq!(sort_mode_chip(SortMode::Alphabetical), "[A]");
        assert_eq!(sort_mode_chip(SortMode::RecentlyAdded), "[R]");
        assert_eq!(sort_mode_chip(SortMode::MostPlayed), "[M]");
    }

    #[test]
    fn test_elapsed_display_present_when_playing() {
        let mut app = App::new(Library::in_memory(vec![Station::basic(
            "A", "http://a", "Genre", "US", 128,
        )]));
        app.playback.view.state = PlaybackState::Playing;
        app.playback.elapsed_timer.start();
        app.playback
            .elapsed_timer
            .tick(std::time::Duration::from_secs(125));

        let model = UiModel::from(&app);

        assert_eq!(model.elapsed_display, Some("02:05".to_string()));
    }

    #[test]
    fn test_elapsed_display_present_when_paused() {
        let mut app = App::new(Library::in_memory(vec![Station::basic(
            "A", "http://a", "Genre", "US", 128,
        )]));
        app.playback.view.state = PlaybackState::Paused;
        app.playback.elapsed_timer.start();
        app.playback
            .elapsed_timer
            .tick(std::time::Duration::from_secs(42));
        app.playback.elapsed_timer.pause();

        let model = UiModel::from(&app);

        assert_eq!(model.elapsed_display, Some("00:42".to_string()));
    }

    #[test]
    fn test_elapsed_display_hidden_when_stopped() {
        let app = App::new(Library::in_memory(vec![Station::basic(
            "A", "http://a", "Genre", "US", 128,
        )]));

        let model = UiModel::from(&app);

        assert_eq!(model.elapsed_display, None);
    }

    #[test]
    fn search_footer_shows_tab_for_audition_and_not_space() {
        let mut app = App::new(Library::in_memory(vec![]));
        app.ui.input_mode = crate::app::InputMode::Search;
        let model = UiModel::from(&app);

        let text: String = footer_line(&model)
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect::<Vec<_>>()
            .join(" ");

        assert!(text.contains("Tab"), "{text}");
        assert!(text.contains("Audition"), "{text}");
        assert!(!text.contains("Space"), "{text}");
    }

    #[test]
    fn library_filter_footer_shows_filter_keys_not_normal_mode_keys() {
        let mut app = App::new(Library::in_memory(vec![]));
        app.ui.input_mode = crate::app::InputMode::LibraryFilter;
        let model = UiModel::from(&app);

        let text: String = footer_line(&model)
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect::<Vec<_>>()
            .join(" ");

        assert!(text.contains("Move"), "{text}");
        assert!(text.contains("Esc"), "{text}");
        for normal_only in ["Space", "Visualizer", "Details", "Stop"] {
            assert!(!text.contains(normal_only), "{text}");
        }
    }

    #[test]
    fn humanize_playback_error_simplifies_common_network_and_http_errors() {
        assert_eq!(
            humanize_playback_error("Connection failed: dns error: failed to lookup address"),
            "No internet / DNS unreachable"
        );
        assert_eq!(
            humanize_playback_error("Connection failed: connection refused"),
            "Station refused connection"
        );
        assert_eq!(
            humanize_playback_error("Connection failed: stream read timed out after 8 seconds"),
            "Station timed out"
        );
        assert_eq!(
            humanize_playback_error("HTTP 403"),
            "Access denied by station (HTTP 403)"
        );
        assert_eq!(
            humanize_playback_error("HTTP 404"),
            "Stream not found (HTTP 404)"
        );
        assert_eq!(
            humanize_playback_error("HTTP 503"),
            "Station server temporarily unavailable (HTTP 503)"
        );
        assert_eq!(
            humanize_playback_error("Connection failed: station returned a web page instead of audio (possible captive portal)"),
            "Station returned a web page instead of audio"
        );
        assert_eq!(
            humanize_playback_error("Connection failed: invalid peer certificate: Expired"),
            "Secure connection (TLS) failed"
        );
        assert_eq!(
            humanize_playback_error("Connection failed: too many redirects (limit 5)"),
            "Stream redirect loop or unsupported redirect"
        );
        assert_eq!(
            humanize_playback_error("Connection failed: Connection reset by peer"),
            "Station dropped the connection"
        );
        assert_eq!(
            humanize_playback_error("HTTP 410"),
            "Stream is no longer available (HTTP 410)"
        );
        assert_eq!(
            humanize_playback_error("HTTP 429"),
            "Too many requests to station (HTTP 429)"
        );
        assert_eq!(
            humanize_playback_error("Opus audio with 6 channels is not supported"),
            "Opus audio with 6 channels is not supported"
        );
    }

    #[test]
    fn volume_bar_clamps_out_of_range_volume_without_underflow() {
        let mut app = crate::app::App::new(crate::favorites::Library::in_memory(vec![]));
        app.playback.volume = 150;
        let model = crate::ui::model::UiModel::from(&app);
        assert_eq!(volume_bar_fill(&model).chars().count(), 20);
        assert_eq!(volume_bar_empty(&model).chars().count(), 0);
    }
}
