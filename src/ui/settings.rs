use super::critical;
use super::theme;
use crate::app::SettingRow;
use crate::theme_name::ThemeName;
use crate::ui::model::UiModel;
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

const MIN_SETTINGS_WIDTH: u16 = 60;
const MIN_SETTINGS_HEIGHT: u16 = 18;
/// Inner height needed for spaced two-line rows: 1 top pad + 2 * rows + 2 hint + 2 footer.
const SPACED_INNER_HEIGHT: u16 = 1 + 2 * SettingRow::COUNT as u16 + 2 + 2;

pub fn render(frame: &mut Frame, area: Rect, app: &UiModel<'_>) {
    let popup_area = settings_popup_area(area);

    if settings_area_is_compact(popup_area) {
        frame.render_widget(Clear, popup_area);
        super::render_boundary_warning(
            frame,
            popup_area,
            "Settings Too Compact",
            format!(
                "Expand terminal or close settings (overlay: {}x{})",
                popup_area.width, popup_area.height
            ),
        );
        return;
    }

    frame.render_widget(Clear, popup_area);

    let block = Block::default()
        .title(Span::styled(" PulseDeck Settings ", theme::title()))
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

    let row_height = if content_area.height >= SPACED_INNER_HEIGHT {
        2
    } else {
        1
    };
    let constraints = std::iter::once(Constraint::Length(1))
        .chain(
            SettingRow::ALL
                .iter()
                .map(|_| Constraint::Length(row_height)),
        )
        .chain([Constraint::Length(2), Constraint::Min(0)])
        .collect::<Vec<_>>();

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(content_area);

    for (offset, row) in SettingRow::ALL.iter().copied().enumerate() {
        render_setting_row(frame, chunks[offset + 1], app, row);
    }

    render_selected_description(frame, chunks[SettingRow::COUNT + 1], app);
    render_footer(frame, chunks[SettingRow::COUNT + 2]);

    if let Some(alert_area) = alert_area {
        critical::render_engine_fault_banner(frame, alert_area, &app.player.state);
    }
}

/// Center the settings overlay while expanding up to the terminal margins on
/// smaller windows (such as 80x24) so all rows remain usable.
fn settings_popup_area(area: Rect) -> Rect {
    let max_width = area.width.saturating_sub(2);
    let max_height = area.height.saturating_sub(2);
    let desired_width = (area.width * 54 / 100).max(MIN_SETTINGS_WIDTH);
    let desired_height = (area.height * 80 / 100).max(SPACED_INNER_HEIGHT + 2);
    let width = desired_width.min(max_width);
    let height = desired_height.min(max_height);
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    Rect::new(x, y, width, height)
}

fn settings_area_is_compact(area: Rect) -> bool {
    area.width < MIN_SETTINGS_WIDTH || area.height < MIN_SETTINGS_HEIGHT
}

fn render_setting_row(frame: &mut Frame, area: Rect, app: &UiModel<'_>, row: SettingRow) {
    let is_selected = app.overlays.selected_setting_idx == row.index();
    let active_style = Style::default()
        .fg(theme::accent_secondary())
        .add_modifier(Modifier::BOLD);
    let normal_style = Style::default().fg(theme::text().fg.unwrap_or_default());
    let active_bg = Style::default().bg(theme::surface_color());

    let cursor_style = active_style;
    let label_style = if is_selected {
        active_style
    } else {
        normal_style
    };

    let mut spans = vec![Span::styled(
        setting_row_cursor_symbol(is_selected),
        cursor_style,
    )];
    spans.extend(setting_row_spans(app, row, label_style));

    if app.has_settings_undo(row) {
        spans.push(Span::styled(" ↩", theme::dim()));
    }

    let mut paragraph = Paragraph::new(Line::from(spans));
    if is_selected {
        paragraph = paragraph.style(active_bg);
    }
    frame.render_widget(paragraph, area);
}

fn render_selected_description(frame: &mut Frame, area: Rect, app: &UiModel<'_>) {
    let row = SettingRow::from_index(app.overlays.selected_setting_idx)
        .unwrap_or(SettingRow::Notifications);
    let paragraph = Paragraph::new(vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  Hint: ", theme::cyan()),
            Span::styled(setting_description(row), theme::dim()),
        ]),
    ]);
    frame.render_widget(paragraph, area);
}

fn setting_row_cursor_symbol(is_selected: bool) -> &'static str {
    if is_selected {
        " >  "
    } else {
        "    "
    }
}

fn setting_description(row: SettingRow) -> &'static str {
    match row {
        SettingRow::Notifications => "Show current track changes while you listen.",
        SettingRow::AutoplayLast => "Start the previous station automatically on launch.",
        SettingRow::OutputDevice => {
            "Choose Default or a detected speaker, headset, pulse, or pipewire device."
        }
        SettingRow::PauseOnDeviceDisconnect => {
            "Pause playback when headphones or speakers unplug instead of auto-reconnecting."
        }
        SettingRow::Theme => {
            "Change PulseDeck's color palette instantly; settings save automatically."
        }
        SettingRow::StreamMetadata => {
            "Request stream song-title metadata when stations support it."
        }
        SettingRow::SaveHistory => {
            "Save played tracks to history.json so they persist across restarts."
        }
        SettingRow::LoudnessNormalization => {
            "Keep stations at a similar volume, so you do not reach for the volume key."
        }
        SettingRow::LoudnessTarget => {
            "How loud stations are made: -14 louder, -16 default, -23 broadcast standard."
        }
        SettingRow::EqMode => {
            "Global (one EQ), Per-Station (saved per station), or Smart Auto (by genre)."
        }
        SettingRow::EqAutoPreamp => {
            "Automatically reduce headroom on EQ boosts to prevent clipping."
        }
    }
}

fn setting_row_spans(app: &UiModel<'_>, row: SettingRow, label_style: Style) -> Vec<Span<'static>> {
    match row {
        SettingRow::Notifications => checkbox_row(
            app.config.ui.notifications_enabled,
            "Desktop Song Notifications",
            label_style,
        ),
        SettingRow::AutoplayLast => checkbox_row(
            app.config.playback.autoplay_last,
            "Autoplay Last Played Station on Boot",
            label_style,
        ),
        SettingRow::OutputDevice => vec![
            icon_span("[ audio ] "),
            Span::styled("Audio Output: ", label_style),
            Span::styled(
                audio_output_label(app.config.audio.output_device.as_deref()),
                Style::default()
                    .fg(theme::highlight())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" (Space/Right forward, Left back)", theme::dim()),
        ],
        SettingRow::PauseOnDeviceDisconnect => checkbox_row(
            app.config.audio.pause_on_device_disconnect,
            "Pause on Audio Device Unplug",
            label_style,
        ),
        SettingRow::Theme => {
            let current_theme = ThemeName::from_key(&app.config.ui.theme);
            vec![
                icon_span("[ theme ] "),
                Span::styled("Theme: ", label_style),
                Span::styled(
                    format!("{} ", current_theme.label()),
                    Style::default()
                        .fg(theme::highlight())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled("(Space/Right forward, Left back)", theme::dim()),
            ]
        }
        SettingRow::StreamMetadata => checkbox_row(
            app.config.ui.stream_metadata_enabled,
            "Stream Song Info Metadata",
            label_style,
        ),
        SettingRow::SaveHistory => checkbox_row(
            app.config.playback.save_history,
            "Save Track History (g Overlay)",
            label_style,
        ),
        SettingRow::LoudnessNormalization => checkbox_row(
            app.config.audio.loudness_normalization,
            "Even Out Station Loudness",
            label_style,
        ),
        SettingRow::LoudnessTarget => vec![
            icon_span("[ level ] "),
            Span::styled("Loudness Target: ", label_style),
            Span::styled(
                format!("{} LUFS ", app.config.audio.loudness_target_lufs),
                Style::default()
                    .fg(theme::highlight())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("(Space/Right louder, Left quieter)", theme::dim()),
        ],
        SettingRow::EqMode => vec![
            icon_span("[  eq   ] "),
            Span::styled("Equalizer Mode: ", label_style),
            Span::styled(
                format!("{} ", app.equalizer.mode.label()),
                Style::default()
                    .fg(theme::highlight())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("(Space/Right forward, Left back)", theme::dim()),
        ],
        SettingRow::EqAutoPreamp => checkbox_row(
            app.config.audio.eq_auto_preamp,
            "Equalizer Auto-Preamp Headroom",
            label_style,
        ),
    }
}

fn audio_output_label(value: Option<&str>) -> String {
    crate::audio::output_device_display_name(value)
}

fn checkbox_row(enabled: bool, label: &'static str, label_style: Style) -> Vec<Span<'static>> {
    vec![
        Span::styled(
            if enabled { "[x] " } else { "[ ] " },
            Style::default()
                .fg(if enabled {
                    theme::accent_secondary()
                } else {
                    theme::dim().fg.unwrap_or_default()
                })
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(label, label_style),
    ]
}

fn icon_span(icon: &'static str) -> Span<'static> {
    Span::styled(
        icon,
        Style::default()
            .fg(theme::highlight())
            .add_modifier(Modifier::BOLD),
    )
}

fn render_footer(frame: &mut Frame, area: Rect) {
    let footer_line = Line::from(vec![
        Span::styled(
            "  Up/Down or j/k",
            Style::default()
                .fg(theme::highlight())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Move  |  ", theme::dim()),
        Span::styled(
            "Space/Right/l",
            Style::default()
                .fg(theme::highlight())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Next  |  ", theme::dim()),
        Span::styled(
            "Left/h",
            Style::default()
                .fg(theme::highlight())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Previous  |  ", theme::dim()),
        Span::styled(
            "Esc/Comma",
            Style::default()
                .fg(theme::highlight())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Close  |  saved automatically", theme::dim()),
    ]);
    let footer = Paragraph::new(vec![Line::from(""), footer_line]).alignment(Alignment::Center);
    frame.render_widget(footer, area);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_output_label_defaults_to_default() {
        assert_eq!(
            audio_output_label(None),
            crate::audio::DEFAULT_OUTPUT_DEVICE_LABEL
        );
        assert_eq!(
            audio_output_label(Some("BlueZ Headphones")),
            "BlueZ Headphones"
        );
    }

    #[test]
    fn selected_row_uses_cursor() {
        assert_eq!(setting_row_cursor_symbol(true), " >  ");
        assert_eq!(setting_row_cursor_symbol(false), "    ");
    }

    #[test]
    fn setting_descriptions_cover_all_rows() {
        for row in SettingRow::ALL {
            assert!(!setting_description(row).is_empty());
        }
    }

    #[test]
    fn settings_overlay_rejects_tiny_area() {
        assert!(settings_area_is_compact(Rect::new(
            0,
            0,
            MIN_SETTINGS_WIDTH - 1,
            MIN_SETTINGS_HEIGHT,
        )));
        assert!(settings_area_is_compact(Rect::new(
            0,
            0,
            MIN_SETTINGS_WIDTH,
            MIN_SETTINGS_HEIGHT - 1,
        )));
    }

    #[test]
    fn settings_overlay_accepts_minimum_area_and_standard_80x24() {
        assert!(!settings_area_is_compact(Rect::new(
            0,
            0,
            MIN_SETTINGS_WIDTH,
            MIN_SETTINGS_HEIGHT,
        )));
        let popup = settings_popup_area(Rect::new(0, 0, 80, 24));
        assert!(!settings_area_is_compact(popup), "80x24 gave {popup:?}");
        assert!(popup.width >= MIN_SETTINGS_WIDTH);
        assert!(popup.height >= MIN_SETTINGS_HEIGHT);
    }

    #[test]
    fn every_row_fits_in_the_minimum_area() {
        // Compact mode: 1 top pad, one 1-line row each, 2-line description, 2-line footer + 2 borders.
        let compact_needed = 1 + SettingRow::COUNT as u16 + 2 + 2;
        assert!(
            compact_needed + 2 <= MIN_SETTINGS_HEIGHT + 1,
            "{compact_needed}"
        );
    }
}
