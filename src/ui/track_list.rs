//! Track list panel: every track with its colour, kind, tuning and mixer flags.
//!
//! The focused track is marked and highlighted; muted tracks are dimmed and
//! flagged `M`, soloed tracks flagged `S`. The list scrolls to keep the focused
//! track visible when there are more tracks than rows.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph, Widget};
use tabslib::Document;

use super::TrackSummary;
use super::theme::{self, fit, width};

/// Widest name column, so kind and tuning stay near the name on wide screens.
const MAX_NAME: usize = 32;

/// Track list view model.
#[derive(Debug, Clone, Copy)]
pub struct TrackList<'a> {
    /// Score whose tracks are listed.
    pub doc: &'a Document,
    /// Per-track kind and tuning, index-aligned with `doc.tracks`.
    pub summaries: &'a [TrackSummary],
    /// Zero-based focused track.
    pub focused: usize,
}

impl TrackList<'_> {
    /// Rows needed to show every track, including the frame.
    #[must_use]
    pub fn wanted_height(track_count: usize) -> u16 {
        u16::try_from(track_count.saturating_add(2)).unwrap_or(u16::MAX)
    }

    fn row(&self, index: usize, cells: usize) -> Line<'static> {
        let Some(track) = self.doc.tracks.get(index) else {
            return Line::default();
        };
        let focused = index == self.focused;
        let summary = self.summaries.get(index);
        let kind = summary.map_or("", |s| s.kind);
        let tuning = summary.map_or("", |s| s.tuning.as_str());
        let color = theme::track_color(track.color);
        let marker = if focused { theme::FOCUS } else { " " };
        let number = format!("{:>2} ", index.saturating_add(1));
        let flags_width = 4;
        let kind_col = 6;
        let tuning_col = if cells >= 44 { 13 } else { 0 };
        let name_room = cells
            .saturating_sub(1 + width(&number) + 2 + kind_col + tuning_col + flags_width)
            .clamp(4, MAX_NAME);
        let name = fit(&track.name, name_room);
        let name_pad = name_room.saturating_sub(width(&name));
        let mut name_style = if focused {
            theme::bold(theme::TITLE)
        } else {
            theme::fg(theme::TEXT)
        };
        if track.mute {
            name_style = theme::fg(theme::DIM).add_modifier(Modifier::CROSSED_OUT);
        }
        let mut spans = vec![
            Span::styled(marker, theme::bold(theme::ACCENT)),
            Span::styled(number, theme::fg(theme::DIM)),
            Span::styled(theme::SWATCH, theme::fg(color)),
            Span::raw(" "),
            Span::styled(name, name_style),
            Span::raw(" ".repeat(name_pad)),
            Span::styled(
                format!(" {:<width$}", fit(kind, kind_col - 1), width = kind_col - 1),
                theme::fg(theme::DIM),
            ),
        ];
        if tuning_col > 0 {
            spans.push(Span::styled(
                format!(
                    " {:<width$}",
                    fit(tuning, tuning_col - 1),
                    width = tuning_col - 1
                ),
                theme::fg(theme::DIM),
            ));
        }
        spans.push(Span::raw(" "));
        spans.push(if track.mute {
            Span::styled("M", theme::badge(theme::ERROR))
        } else {
            Span::styled("\u{00b7}", theme::fg(theme::DIM))
        });
        spans.push(Span::raw(" "));
        spans.push(if track.solo {
            Span::styled("S", theme::badge(theme::WARN))
        } else {
            Span::styled("\u{00b7}", theme::fg(theme::DIM))
        });
        let mut line = Line::from(spans);
        if focused {
            line = line.style(ratatui::style::Style::default().bg(theme::BAR_BG));
        }
        line
    }
}

impl Widget for TrackList<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(theme::fg(theme::DIM))
            .title(Span::styled(" Tracks ", theme::bold(theme::ACCENT)))
            .title_bottom(Line::from(Span::styled(
                " t hide  m/s mute/solo ",
                theme::fg(theme::DIM),
            )));
        let inner = block.inner(area);
        block.render(area, buffer);
        let rows = usize::from(inner.height);
        let cells = usize::from(inner.width);
        if rows == 0 {
            return;
        }
        let count = self.doc.tracks.len();
        let first = if self.focused >= rows {
            self.focused.saturating_add(1).saturating_sub(rows)
        } else {
            0
        };
        let lines = (first..count.min(first.saturating_add(rows)))
            .map(|index| self.row(index, cells))
            .collect::<Vec<_>>();
        Paragraph::new(lines).render(inner, buffer);
    }
}

#[cfg(test)]
#[path = "track_list_test.rs"]
mod tests;
