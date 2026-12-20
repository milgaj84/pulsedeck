use crate::audio::equalizer::{EQ_BAND_COUNT, EQ_LABELS};
use crate::ui::model::UiModel;
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use super::{critical, theme};

const MIN_EQ_WIDTH: u16 = 58;
const MIN_EQ_HEIGHT: u16 = 18;

/// Vertical scale rows from +12 dB down to -12 dB in 4 dB steps (7 rows).
/// Center row (index 3) is 0 dB.
const SCALE_LEVELS: [i8; 7] = [12, 8, 4, 0, -4, -8, -12];

pub fn render(frame: &mut Frame, area: Rect, app: &UiModel<'_>) {
    let popup_area = eq_popup_area(area);

    if eq_area_is_compact(popup_area) {
        frame.render_widget(Clear, popup_area);
        super::render_boundary_warning(
            frame,
            popup_area,
            "Equalizer Too Compact",
            format!(
                "Expand terminal or close equalizer (overlay: {}x{})",
                popup_area.width, popup_area.height
            ),
        );
        return;
    }

    frame.render_widget(Clear, popup_area);

    let block = Block::default()
        .title(Span::styled(" ✦ 5-Band Equalizer ✦ ", theme::title()))
        .borders(Borders::ALL)
        .border_style(
            Style::default()
                .fg(theme::accent_secondary())
                .add_modifier(Modifier::BOLD),
        )
        .border_type(ratatui::widgets::BorderType::Rounded)
        .style(theme::clear());

    let inner_area = block.inner(popup_area);
    let (content_area, alert_area) =
        critical::split_overlay_alert_area(inner_area, &app.player.state);
    frame.render_widget(block, popup_area);

    let paragraph = Paragraph::new(eq_lines(app));
    frame.render_widget(paragraph, content_area);

    if let Some(alert_area) = alert_area {
        critical::render_engine_fault_banner(frame, alert_area, &app.player.state);
    }
}

fn eq_popup_area(area: Rect) -> Rect {
    let width = area.width.min(68).max(MIN_EQ_WIDTH.min(area.width));
    let height = area.height.min(20).max(MIN_EQ_HEIGHT.min(area.height));
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    Rect::new(x, y, width, height)
}

fn eq_area_is_compact(area: Rect) -> bool {
    area.width < MIN_EQ_WIDTH || area.height < MIN_EQ_HEIGHT
}

fn highlight_bold() -> Style {
    Style::default()
        .fg(theme::highlight())
        .add_modifier(Modifier::BOLD)
}

fn eq_lines(app: &UiModel<'_>) -> Vec<Line<'static>> {
    let eq = &app.equalizer;
    let enabled = eq.enabled;
    let bands = eq.bands;
    let selected = app.overlays.selected_eq_band.min(EQ_BAND_COUNT - 1);

    let mut lines: Vec<Line<'static>> = Vec::new();

    // Row 1: Status, Mode, Auto-Preamp
    let status_span = if enabled {
        Span::styled("[ON] ", highlight_bold())
    } else {
        Span::styled("[OFF]", theme::dim())
    };
    let max_boost = bands.iter().copied().max().unwrap_or(0).max(0);
    let preamp_span = if eq.auto_preamp {
        let label = if enabled && max_boost > 0 {
            format!("On (-{max_boost} dB)")
        } else {
            "On (0 dB)".to_string()
        };
        Span::styled(label, highlight_bold())
    } else {
        Span::styled("Off", theme::dim())
    };
    lines.push(Line::from(vec![
        Span::styled("  EQ: ", theme::cyan()),
        status_span,
        Span::styled("  Mode: ", theme::cyan()),
        Span::styled(eq.mode.label().to_string(), highlight_bold()),
        Span::styled("  Preamp: ", theme::cyan()),
        preamp_span,
    ]));

    // Row 2: Active Preset + Source (Global / Station / Auto)
    let preset_tag = if eq.is_custom_preset {
        format!("{} ★", eq.preset_label)
    } else {
        eq.preset_label.clone()
    };
    lines.push(Line::from(vec![
        Span::styled("  Preset: ", theme::cyan()),
        Span::styled(preset_tag, highlight_bold()),
        Span::styled("   Source: ", theme::cyan()),
        Span::styled(eq.source.label(), theme::text()),
    ]));
    lines.push(Line::from(""));

    // 7-row vertical bar graph (+12 dB .. 0 dB .. -12 dB)
    for &level in &SCALE_LEVELS {
        let mut spans: Vec<Span<'static>> = Vec::new();
        let axis_label = match level {
            12 => " +12dB │ ",
            0 => "   0dB ├─",
            -12 => " -12dB │ ",
            _ => "       │ ",
        };
        spans.push(Span::styled(axis_label, theme::dim()));

        for (i, &gain) in bands.iter().enumerate() {
            let is_selected = i == selected;
            let cell = bar_cell(gain, level);
            let style = if !enabled {
                theme::dim()
            } else if is_selected {
                highlight_bold()
            } else if cell_is_lit(gain, level) {
                Style::default().fg(theme::accent_secondary())
            } else {
                theme::dim()
            };
            spans.push(Span::styled(cell, style));
            if i + 1 < EQ_BAND_COUNT {
                let gap = if level == 0 { "───" } else { "   " };
                spans.push(Span::styled(gap, theme::dim()));
            }
        }
        lines.push(Line::from(spans));
    }

    // Frequency labels
    let mut freq_spans: Vec<Span<'static>> = vec![Span::styled("         ", theme::dim())];
    for (i, label) in EQ_LABELS.iter().enumerate() {
        let style = if i == selected {
            highlight_bold()
        } else {
            theme::text()
        };
        freq_spans.push(Span::styled(format!("{label:^6}"), style));
        if i + 1 < EQ_BAND_COUNT {
            freq_spans.push(Span::styled("   ", theme::dim()));
        }
    }
    lines.push(Line::from(freq_spans));

    // Exact dB values
    let mut val_spans: Vec<Span<'static>> = vec![Span::styled("         ", theme::dim())];
    for (i, &gain) in bands.iter().enumerate() {
        let text = if gain == 0 {
            " 0 dB".to_string()
        } else {
            format!("{gain:+3}dB")
        };
        let style = if i == selected {
            highlight_bold()
        } else if !enabled {
            theme::dim()
        } else {
            theme::cyan()
        };
        val_spans.push(Span::styled(format!("{text:^6}"), style));
        if i + 1 < EQ_BAND_COUNT {
            val_spans.push(Span::styled("   ", theme::dim()));
        }
    }
    lines.push(Line::from(val_spans));

    // Selection caret row
    let mut caret_spans: Vec<Span<'static>> = vec![Span::styled("         ", theme::dim())];
    for i in 0..EQ_BAND_COUNT {
        let mark = if i == selected {
            "  ▲▲  "
        } else {
            "      "
        };
        caret_spans.push(Span::styled(mark, highlight_bold()));
        if i + 1 < EQ_BAND_COUNT {
            caret_spans.push(Span::styled("   ", theme::dim()));
        }
    }
    lines.push(Line::from(caret_spans));
    lines.push(Line::from(""));

    // Either inline Save Preset prompt or compact 2-line key hints
    if let Some(name) = app.overlays.eq_save_name.as_deref() {
        lines.push(Line::from(vec![
            Span::styled("  Save preset: ", theme::cyan()),
            Span::styled(format!("{name}█"), highlight_bold()),
        ]));
        lines.push(Line::from(vec![
            Span::styled("  Enter ", theme::cyan()),
            Span::styled("save  ", theme::dim()),
            Span::styled("Esc ", theme::cyan()),
            Span::styled("cancel", theme::dim()),
        ]));
    } else {
        lines.push(Line::from(vec![
            Span::styled("  ←/→ ", theme::cyan()),
            Span::styled("band ", theme::dim()),
            Span::styled("↑/↓ ", theme::cyan()),
            Span::styled("±1dB ", theme::dim()),
            Span::styled("p/P ", theme::cyan()),
            Span::styled("preset ", theme::dim()),
            Span::styled("m ", theme::cyan()),
            Span::styled("mode ", theme::dim()),
            Span::styled("Space ", theme::cyan()),
            Span::styled("bypass", theme::dim()),
        ]));
        lines.push(Line::from(vec![
            Span::styled("  s ", theme::cyan()),
            Span::styled("save ", theme::dim()),
            Span::styled("d ", theme::cyan()),
            Span::styled("del ", theme::dim()),
            Span::styled("a ", theme::cyan()),
            Span::styled("preamp ", theme::dim()),
            Span::styled("c ", theme::cyan()),
            Span::styled("clr stn ", theme::dim()),
            Span::styled("0 ", theme::cyan()),
            Span::styled("flat ", theme::dim()),
            Span::styled("Esc ", theme::cyan()),
            Span::styled("close", theme::dim()),
        ]));
    }

    lines
}

fn cell_is_lit(gain: i8, level: i8) -> bool {
    if level > 0 {
        gain >= level - 2
    } else if level < 0 {
        gain <= level + 2
    } else {
        true
    }
}

fn bar_cell(gain: i8, level: i8) -> &'static str {
    if level > 0 {
        if gain >= level {
            " ████ "
        } else if gain >= level - 2 {
            " ▄▄▄▄ "
        } else {
            "  ··  "
        }
    } else if level < 0 {
        if gain <= level {
            " ████ "
        } else if gain <= level + 2 {
            " ▀▀▀▀ "
        } else {
            "  ··  "
        }
    } else if gain == 0 {
        "──══──"
    } else {
        "─████─"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eq_popup_fits_standard_80x24_terminal() {
        let area = eq_popup_area(Rect::new(0, 0, 80, 24));
        assert!(!eq_area_is_compact(area));
        assert!(area.width <= 80);
        assert!(area.height <= 24);
    }

    #[test]
    fn eq_overlay_rejects_tiny_area() {
        assert!(eq_area_is_compact(Rect::new(0, 0, 40, 12)));
    }

    #[test]
    fn bar_cell_renders_boost_cut_and_flat() {
        assert_eq!(bar_cell(0, 0), "──══──");
        assert_eq!(bar_cell(6, 4), " ████ ");
        assert_eq!(bar_cell(-8, -8), " ████ ");
        assert_eq!(bar_cell(0, 12), "  ··  ");
    }
}
