use crate::app::PaletteEntry;
use crate::ui::model::UiModel;
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph};

use super::theme;

const MIN_COMMAND_PALETTE_WIDTH: u16 = 52;
const MIN_COMMAND_PALETTE_HEIGHT: u16 = 9;
const MAX_VISIBLE_COMMANDS: usize = 7;

pub fn render(frame: &mut Frame, area: Rect, app: &UiModel<'_>) {
    let popup_area = super::centered_rect(58, 36, area);

    if command_palette_area_is_compact(popup_area) {
        frame.render_widget(Clear, popup_area);
        super::render_boundary_warning(
            frame,
            popup_area,
            "Command Palette Too Compact",
            format!(
                "Expand terminal or close palette (overlay: {}x{})",
                popup_area.width, popup_area.height
            ),
        );
        return;
    }

    frame.render_widget(Clear, popup_area);

    let block = Block::default()
        .title(Span::styled(" ⌘ Command Palette ", theme::title()))
        .borders(Borders::ALL)
        .border_style(theme::border())
        .border_type(ratatui::widgets::BorderType::Rounded)
        .style(theme::clear());
    let inner = block.inner(popup_area);
    frame.render_widget(block, popup_area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(inner);

    render_input(frame, chunks[0], &app.command_palette.query);
    render_commands(frame, chunks[1], app);
    render_hint(frame, chunks[2]);
}

fn render_input(frame: &mut Frame, area: Rect, query: &str) {
    let input = if query.is_empty() {
        Line::from(vec![
            Span::styled(": ", theme::cyan()),
            Span::styled("type a command or station name", theme::dim()),
            Span::styled("█", Style::default().fg(theme::highlight())),
        ])
    } else {
        Line::from(vec![
            Span::styled(": ", theme::cyan()),
            Span::styled(query.to_string(), theme::text()),
            Span::styled("█", Style::default().fg(theme::highlight())),
        ])
    };

    frame.render_widget(Paragraph::new(vec![input]), area);
}

fn palette_window(total: usize, selected: usize, max_visible: usize) -> (usize, usize) {
    if total == 0 || max_visible == 0 {
        return (0, 0);
    }
    let clamped = selected.min(total - 1);
    let start = if clamped >= max_visible {
        clamped + 1 - max_visible
    } else {
        0
    };
    let end = (start + max_visible).min(total);
    (start, end)
}

fn render_commands(frame: &mut Frame, area: Rect, app: &UiModel<'_>) {
    let entries = app.command_palette_entries();
    let selected = app
        .command_palette
        .selected
        .min(entries.len().saturating_sub(1));
    let max_rows = usize::from(area.height).clamp(1, MAX_VISIBLE_COMMANDS);
    let (start, end) = palette_window(entries.len(), selected, max_rows);

    let items = if entries.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            "No matching commands or stations",
            theme::dim(),
        )))]
    } else {
        entries[start..end]
            .iter()
            .enumerate()
            .map(|(offset, entry)| {
                let abs_idx = start + offset;
                let marker = if abs_idx == selected { "▸ " } else { "  " };
                let style = if abs_idx == selected {
                    theme::selected()
                } else if matches!(entry, PaletteEntry::PlayStation { .. }) {
                    theme::cyan()
                } else {
                    theme::text()
                };
                ListItem::new(Line::from(vec![
                    Span::styled(marker, theme::cyan()),
                    Span::styled(entry.label(), style),
                ]))
            })
            .collect()
    };

    let list = List::new(items).highlight_symbol("");
    let mut state = ListState::default();
    if !entries.is_empty() {
        state.select(Some(selected.saturating_sub(start)));
    }
    frame.render_stateful_widget(list, area, &mut state);
}

fn render_hint(frame: &mut Frame, area: Rect) {
    let hint = Paragraph::new(Line::from(vec![
        Span::styled("↑/↓", theme::cyan()),
        Span::styled(" select  ", theme::dim()),
        Span::styled("Enter", theme::cyan()),
        Span::styled(" run  ", theme::dim()),
        Span::styled("Esc", theme::cyan()),
        Span::styled(" close", theme::dim()),
    ]));
    frame.render_widget(hint, area);
}

fn command_palette_area_is_compact(area: Rect) -> bool {
    area.width < MIN_COMMAND_PALETTE_WIDTH || area.height < MIN_COMMAND_PALETTE_HEIGHT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_palette_rejects_tiny_area() {
        assert!(command_palette_area_is_compact(Rect::new(0, 0, 40, 10)));
        assert!(command_palette_area_is_compact(Rect::new(0, 0, 60, 8)));
        assert!(!command_palette_area_is_compact(Rect::new(0, 0, 60, 10)));
    }

    #[test]
    fn palette_window_scrolls_to_keep_selected_item_visible() {
        assert_eq!(palette_window(5, 0, 7), (0, 5));
        assert_eq!(palette_window(12, 0, 7), (0, 7));
        assert_eq!(palette_window(12, 6, 7), (0, 7));
        assert_eq!(palette_window(12, 7, 7), (1, 8));
        assert_eq!(palette_window(12, 11, 7), (5, 12));
        assert_eq!(palette_window(0, 0, 7), (0, 0));
    }
}
