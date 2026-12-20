use crate::app::{StationEditorField, StationEditorMode, StationUrlTestStatus};
use crate::ui::model::UiModel;
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use super::{critical, theme};

const MIN_EDITOR_WIDTH: u16 = 56;
const MIN_EDITOR_HEIGHT: u16 = 16;

pub fn render(frame: &mut Frame, area: Rect, app: &UiModel<'_>) {
    let popup_area = editor_popup_area(area);

    if editor_area_is_compact(popup_area) {
        frame.render_widget(Clear, popup_area);
        super::render_boundary_warning(
            frame,
            popup_area,
            "Station Editor Too Compact",
            format!(
                "Expand terminal or close editor (overlay: {}x{})",
                popup_area.width, popup_area.height
            ),
        );
        return;
    }

    frame.render_widget(Clear, popup_area);

    let title = match app.station_editor.mode {
        StationEditorMode::Add => " ✦ Add Station ✦ ",
        StationEditorMode::Edit { .. } => " ✦ Edit Station ✦ ",
    };

    let block = Block::default()
        .title(Span::styled(title, theme::title()))
        .borders(Borders::ALL)
        .border_style(
            Style::default()
                .fg(theme::highlight())
                .add_modifier(Modifier::BOLD),
        )
        .border_type(ratatui::widgets::BorderType::Rounded)
        .style(theme::clear());

    let inner_area = block.inner(popup_area);
    let (content_area, alert_area) =
        critical::split_overlay_alert_area(inner_area, &app.player.state);
    frame.render_widget(block, popup_area);

    let max_val_width = usize::from(content_area.width.saturating_sub(18)).max(12);
    let paragraph = Paragraph::new(editor_lines(app, max_val_width));
    frame.render_widget(paragraph, content_area);

    if let Some(alert_area) = alert_area {
        critical::render_engine_fault_banner(frame, alert_area, &app.player.state);
    }
}

fn editor_popup_area(area: Rect) -> Rect {
    let width = area.width.min(68).max(MIN_EDITOR_WIDTH.min(area.width));
    let height = area.height.min(22).max(MIN_EDITOR_HEIGHT.min(area.height));
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    Rect::new(x, y, width, height)
}

fn editor_area_is_compact(area: Rect) -> bool {
    area.width < MIN_EDITOR_WIDTH || area.height < MIN_EDITOR_HEIGHT
}

fn editor_lines(app: &UiModel<'_>, max_val_width: usize) -> Vec<Line<'static>> {
    let editor = app.station_editor;
    let active_style = Style::default()
        .fg(theme::highlight())
        .add_modifier(Modifier::BOLD);
    let mut lines: Vec<Line<'static>> = vec![Line::from("")];

    for field in StationEditorField::ALL {
        let is_active = editor.active_field == field;
        let value = editor.field_value(field);
        let prefix = if is_active { " > " } else { "   " };
        let label = format!("{:<11} ", format!("{}:", field.label()));

        let mut spans = vec![
            Span::styled(prefix, active_style),
            Span::styled(
                label,
                if is_active {
                    active_style
                } else {
                    theme::cyan()
                },
            ),
        ];

        if value.is_empty() && !is_active {
            spans.push(Span::styled(field.placeholder().to_string(), theme::dim()));
        } else if is_active {
            let rendered = visible_window_with_cursor(value, editor.cursor, max_val_width);
            spans.push(Span::styled(rendered, theme::text()));
        } else {
            let shown = visible_tail(value, max_val_width);
            spans.push(Span::styled(shown, theme::text()));
        }
        lines.push(Line::from(spans));
        lines.push(Line::from(""));
    }

    // Feedback line: validation error takes precedence, otherwise URL test status
    if let Some(err) = &editor.error {
        lines.push(Line::from(vec![
            Span::styled("  ! ", theme::error()),
            Span::styled(err.clone(), theme::error()),
        ]));
    } else {
        match &editor.test_status {
            StationUrlTestStatus::Idle => lines.push(Line::from("")),
            StationUrlTestStatus::Testing => lines.push(Line::from(vec![
                Span::styled("  … ", theme::cyan()),
                Span::styled("Testing stream URL...", theme::dim()),
            ])),
            StationUrlTestStatus::Ok(summary) => lines.push(Line::from(vec![
                Span::styled("  ✓ ", active_style),
                Span::styled(summary.clone(), theme::cyan()),
            ])),
            StationUrlTestStatus::Failed(err) => lines.push(Line::from(vec![
                Span::styled("  ! ", theme::error()),
                Span::styled(format!("URL test failed: {err}"), theme::error()),
            ])),
        }
    }

    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled("  Tab/↑↓ ", theme::cyan()),
        Span::styled("field ", theme::dim()),
        Span::styled("Ctrl+t ", theme::cyan()),
        Span::styled("test URL ", theme::dim()),
        Span::styled("Ctrl+u ", theme::cyan()),
        Span::styled("clear ", theme::dim()),
        Span::styled("Enter ", theme::cyan()),
        Span::styled("save ", theme::dim()),
        Span::styled("Esc ", theme::cyan()),
        Span::styled("cancel", theme::dim()),
    ]));

    lines
}

fn visible_tail(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let skip = count.saturating_sub(max_chars.saturating_sub(1));
    format!("…{}", text.chars().skip(skip).collect::<String>())
}

fn visible_window_with_cursor(text: &str, cursor: usize, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let pos = cursor.min(chars.len());
    let mut with_cursor = String::with_capacity(text.len() + 3);
    for &c in &chars[..pos] {
        with_cursor.push(c);
    }
    with_cursor.push('█');
    for &c in &chars[pos..] {
        with_cursor.push(c);
    }

    let total = chars.len() + 1;
    if total <= max_chars {
        return with_cursor;
    }
    let window = max_chars.saturating_sub(1).max(4);
    let start = pos
        .saturating_sub(window / 2)
        .min(total.saturating_sub(window));
    let slice: String = with_cursor.chars().skip(start).take(window).collect();
    if start > 0 {
        format!("…{slice}")
    } else {
        slice
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_popup_fits_standard_80x24_terminal() {
        let area = editor_popup_area(Rect::new(0, 0, 80, 24));
        assert!(!editor_area_is_compact(area));
        assert!(area.width <= 80);
        assert!(area.height <= 24);
    }

    #[test]
    fn visible_tail_preserves_end_of_long_url() {
        let shown = visible_tail("https://stream.example.org/very/long/path.mp3", 16);
        assert!(shown.starts_with('…'));
        assert!(shown.ends_with("path.mp3"));
    }

    #[test]
    fn visible_window_keeps_cursor_in_view() {
        let shown = visible_window_with_cursor("https://stream.example.org/radio/live.mp3", 8, 16);
        assert!(shown.contains('█'));
    }
}
