use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};

use super::theme;
use crate::app::PlaybackState;
use crate::ui::model::UiModel;

/// Render the header area: PulseDeck logo + breadcrumb + now-playing info.
pub fn render(frame: &mut Frame, area: Rect, app: &UiModel<'_>) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(22),
            Constraint::Min(10),
            Constraint::Percentage(45),
        ])
        .split(area);

    render_logo(frame, chunks[0]);
    render_breadcrumb(frame, chunks[1], app);
    render_now_playing(frame, chunks[2], app);
}

/// ASCII-styled PulseDeck logo.
fn render_logo(frame: &mut Frame, area: Rect) {
    let logo = vec![Line::from(vec![
        Span::styled("  ░▒▓ ", theme::dim()),
        Span::styled("P U L S E", theme::neon()),
        Span::styled(" D E C K", theme::cyan()),
        Span::styled(" ▓▒░", theme::dim()),
    ])];

    let block = Block::default()
        .borders(Borders::NONE)
        .style(Style::default().bg(theme::bg()));

    let paragraph = Paragraph::new(logo).block(block).alignment(Alignment::Left);
    frame.render_widget(paragraph, area);
}

/// Breadcrumb navigation indicator in the center of the header.
fn render_breadcrumb(frame: &mut Frame, area: Rect, app: &UiModel<'_>) {
    let crumb = Line::from(Span::styled(&app.breadcrumb, theme::dim()));

    let block = Block::default()
        .borders(Borders::NONE)
        .style(Style::default().bg(theme::bg()));

    let paragraph = Paragraph::new(vec![crumb])
        .block(block)
        .alignment(Alignment::Left);
    frame.render_widget(paragraph, area);
}

/// Now-playing status on the right side of the header.
fn render_now_playing(frame: &mut Frame, area: Rect, app: &UiModel<'_>) {
    let content = match (&app.player.state, app.now_playing()) {
        (PlaybackState::Playing, Some(station)) => Line::from(vec![
            Span::styled("▶ ", theme::playing()),
            Span::styled(&station.name, theme::cyan()),
            Span::styled(" ◉ LIVE", theme::playing()),
        ]),
        (PlaybackState::FadingOut { .. }, Some(station)) => Line::from(vec![
            Span::styled("◒ ", Style::default().fg(theme::warm())),
            Span::styled(&station.name, theme::dim()),
            Span::styled(" fading...", Style::default().fg(theme::warm())),
        ]),
        (PlaybackState::Paused, Some(station)) => Line::from(vec![
            Span::styled("⏸ ", theme::neon()),
            Span::styled(&station.name, theme::dim()),
            Span::styled(" (paused)", theme::dim()),
        ]),
        (PlaybackState::Connecting, _) => Line::from(vec![
            Span::styled("◌ ", theme::neon()),
            Span::styled("Connecting...", Style::default().fg(theme::warm())),
        ]),
        (PlaybackState::Error(e), _) => Line::from(vec![
            Span::styled("✗ ", theme::error()),
            Span::styled(e.as_str(), theme::error()),
        ]),
        _ => Line::from(vec![
            Span::styled("◇ ", theme::dim()),
            Span::styled("Select a station", theme::dim()),
        ]),
    };

    let block = Block::default()
        .borders(Borders::NONE)
        .style(Style::default().bg(theme::bg()));

    let paragraph = Paragraph::new(vec![content])
        .block(block)
        .alignment(Alignment::Right);

    frame.render_widget(paragraph, area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn header_renders_logo_and_live_station_name() {
        let st =
            crate::radio::Station::basic("Banja Luka FM", "https://bl.fm/1", "Rock", "BA", 128);
        let mut app = crate::app::App::new(crate::favorites::Library::in_memory(vec![st]));
        app.playback.view.playing_url = Some("https://bl.fm/1".to_string());
        app.playback.view.state = PlaybackState::Playing;

        let model = crate::ui::model::UiModel::from(&app);
        let backend = TestBackend::new(90, 2);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, f.area(), &model)).unwrap();
        let rendered: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(rendered.contains("P U L S E"));
        assert!(rendered.contains("Banja Luka FM"));
        assert!(rendered.contains("LIVE"));
    }
}
