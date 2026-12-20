use crate::app::visualizer::gradient::{color_band_for_row, ColorBand};
use crate::ui::model::UiModel;
use crate::ui::theme;
use ratatui::prelude::*;
use ratatui::widgets::Paragraph;

pub(super) fn render_spectrum_analyzer(frame: &mut Frame, area: Rect, app: &UiModel<'_>) {
    let width = area.width as usize;
    let height = area.height as usize;
    let peaks = &app.visualizer_peaks;
    let holds = app.visualizer_peak_holds;

    if peaks.is_empty() {
        frame.render_widget(Paragraph::new(Vec::<Line<'static>>::new()), area);
        return;
    }

    let palette = theme::active_palette();
    let max_bar_rows = height.saturating_sub(1).max(1) as f32;
    let mut lines = Vec::with_capacity(height);
    for row in 0..height {
        let mut spans = Vec::with_capacity(width);
        let row_from_bottom = height - 1 - row;

        for col in 0..width {
            let (band, is_spacer) = spectrum_column_slot(col, width, peaks.len());
            let val = if is_spacer { 0.0 } else { peaks[band] };
            let hold_val = if is_spacer {
                0.0
            } else {
                holds.get(band).copied().unwrap_or(0.0)
            };
            let bar_height_f = val * max_bar_rows;
            let bar_height = bar_height_f.round() as usize;
            let height_in_row = bar_height_f - row_from_bottom as f32;

            let hold_row_from_bottom = (hold_val * max_bar_rows).floor() as usize;
            let is_peak_cap = !is_spacer
                && height_in_row <= 0.0
                && hold_val > 0.08
                && hold_val > val + 0.04
                && row_from_bottom == hold_row_from_bottom;

            let (char_str, color) = if is_peak_cap {
                ("▔", palette.accent)
            } else if height_in_row <= 0.0 {
                (" ", palette.bg)
            } else {
                let ch = if height_in_row >= 1.0 {
                    "█"
                } else {
                    let level = (height_in_row * 8.0).round() as usize;
                    let blocks = [" ", " ", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
                    blocks[level.min(8)]
                };
                let row_in_bar = bar_height.saturating_sub(1).saturating_sub(row_from_bottom);
                let col_color = match color_band_for_row(row_in_bar, bar_height) {
                    Some(ColorBand::Bottom) => palette.success,
                    Some(ColorBand::Middle) => palette.highlight,
                    Some(ColorBand::Top) => palette.accent,
                    None => palette.accent,
                };
                (ch, col_color)
            };

            let style = Style::default().fg(color).add_modifier(Modifier::BOLD);
            spans.push(Span::styled(char_str, style));
        }
        lines.push(Line::from(spans));
    }

    frame.render_widget(Paragraph::new(lines), area);
}

fn spectrum_column_slot(col: usize, width: usize, bands: usize) -> (usize, bool) {
    if bands == 0 || width == 0 {
        return (0, false);
    }

    let band = (col * bands / width).min(bands - 1);
    let start = band * width / bands;
    let end = ((band + 1) * width / bands).min(width);
    let band_width = end.saturating_sub(start);
    let is_spacer = band_width >= 3 && col + 1 == end;

    (band, is_spacer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectrum_column_slot_adds_spacer_when_band_is_wide() {
        let (band, spacer) = spectrum_column_slot(3, 160, 40);

        assert_eq!(band, 0);
        assert!(spacer);
    }

    #[test]
    fn spectrum_column_slot_maps_last_column_to_last_band() {
        let (band, _) = spectrum_column_slot(159, 160, 40);

        assert_eq!(band, 39);
    }

    #[test]
    fn spectrum_renders_peak_hold_caps_and_handles_tiny_areas_safely() {
        let mut app = crate::app::App::new(crate::favorites::Library::in_memory(vec![]));
        app.ui.visualizer_peaks = vec![0.25; 40];
        app.ui.visualizer_peak_holds = vec![0.85; 40];

        let backend = ratatui::backend::TestBackend::new(80, 10);
        let mut terminal = ratatui::Terminal::new(backend).expect("test terminal");
        terminal
            .draw(|f| {
                let model = crate::ui::model::UiModel::from(&app);
                render_spectrum_analyzer(f, f.area(), &model);
            })
            .expect("spectrum render at 80x10");

        let rendered: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(
            rendered.contains('▔'),
            "expected floating peak-hold caps in spectrum output"
        );

        // Tiny / degenerate areas must never panic
        for (w, h) in [(0, 0), (1, 1), (10, 2)] {
            let tiny_backend = ratatui::backend::TestBackend::new(w, h);
            let mut tiny_term = ratatui::Terminal::new(tiny_backend).expect("tiny terminal");
            tiny_term
                .draw(|f| {
                    let model = crate::ui::model::UiModel::from(&app);
                    render_spectrum_analyzer(f, f.area(), &model);
                })
                .expect("tiny spectrum render");
        }
    }
}
