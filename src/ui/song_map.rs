//! Song map: a two-row overview of the whole score across the full width.
//!
//! Row one splits the width into the score's sections (from
//! `master_bars[].section`) as labelled, alternately shaded segments, with the
//! cursor's section highlighted. Row two is a ruler that marks the cursor bar,
//! the playhead (placed by its position inside the bar, so it glides) and the
//! loop range. Bars map to columns proportionally, so any length fits.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use tabslib::Document;

use super::Playhead;
use super::theme::{self, fit};

/// Song map view model.
#[derive(Debug, Clone, Copy)]
pub struct SongMap<'a> {
    /// Score whose sections are drawn.
    pub doc: &'a Document,
    /// Zero-based cursor bar.
    pub cursor_bar: usize,
    /// Current playhead, if audio is positioned.
    pub playhead: Option<Playhead>,
    /// Inclusive zero-based loop range.
    pub loop_range: Option<(usize, usize)>,
    /// Loop start waiting for its end bar.
    pub loop_pending: Option<usize>,
}

/// A labelled run of bars `[start, end)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    /// First bar.
    pub start: usize,
    /// One past the last bar.
    pub end: usize,
    /// Section name; empty for bars before the first marker.
    pub name: String,
}

/// Splits the score into section segments covering every bar.
#[must_use]
pub fn segments(doc: &Document) -> Vec<Segment> {
    let total = doc.master_bars.len();
    let mut starts: Vec<(usize, String)> = doc
        .master_bars
        .iter()
        .enumerate()
        .filter_map(|(index, bar)| bar.section.clone().map(|name| (index, name)))
        .collect();
    if starts.first().is_none_or(|(start, _)| *start > 0) {
        starts.insert(0, (0, String::new()));
    }
    let mut result = Vec::with_capacity(starts.len());
    for (position, (start, name)) in starts.iter().enumerate() {
        let end = starts
            .get(position.saturating_add(1))
            .map_or(total, |(next, _)| *next);
        if *start < end {
            result.push(Segment {
                start: *start,
                end,
                name: name.clone(),
            });
        }
    }
    result
}

/// First column of `bar` when `bars` bars share `cells` columns.
fn column(bar: usize, bars: usize, cells: usize) -> usize {
    if bars == 0 {
        return 0;
    }
    bar.saturating_mul(cells) / bars
}

impl SongMap<'_> {
    fn section_row(&self, cells: usize) -> Line<'static> {
        let bars = self.doc.master_bars.len();
        let segments = segments(self.doc);
        let only_unnamed = segments.len() == 1 && segments.iter().all(|s| s.name.is_empty());
        let mut spans = Vec::with_capacity(segments.len());
        for (index, segment) in segments.iter().enumerate() {
            let from = column(segment.start, bars, cells);
            // Exact proportional columns keep the row aligned with the ruler;
            // a section narrower than one column is simply not labelled.
            let to = column(segment.end, bars, cells);
            let span_width = to.saturating_sub(from);
            if span_width == 0 {
                continue;
            }
            let active = (segment.start..segment.end).contains(&self.cursor_bar);
            let bg = if active {
                theme::SECTION_ACTIVE_BG
            } else {
                theme::SECTION_BG
                    .get(index % theme::SECTION_BG.len())
                    .copied()
                    .unwrap_or(theme::BAR_BG)
            };
            let name = if only_unnamed {
                format!("no sections {} {} bars", theme::EM_DASH, bars)
            } else {
                segment.name.clone()
            };
            let label = fit(&format!(" {name}"), span_width);
            let pad = span_width.saturating_sub(theme::width(&label));
            let style = if active {
                theme::bold(theme::TITLE).bg(bg)
            } else {
                theme::fg(theme::TEXT).bg(bg)
            };
            spans.push(Span::styled(format!("{label}{}", " ".repeat(pad)), style));
        }
        Line::from(spans)
    }

    fn ruler_row(&self, cells: usize) -> Line<'static> {
        let bars = self.doc.master_bars.len();
        let cursor_from = column(self.cursor_bar, bars, cells);
        let cursor_to = column(self.cursor_bar.saturating_add(1), bars, cells)
            .max(cursor_from.saturating_add(1));
        let cursor_mark = cursor_from.saturating_add(cursor_to.saturating_sub(cursor_from + 1) / 2);
        let playhead_col = self.playhead.and_then(|playhead| {
            if bars == 0 {
                return None;
            }
            let position = playhead.bar as f64 + playhead.fraction();
            // Column index of a position already bounded by the bar count.
            let col = (position * cells as f64 / bars as f64).floor() as usize;
            Some(col.min(cells.saturating_sub(1)))
        });
        let loop_cols = self
            .loop_range
            .or(self.loop_pending.map(|bar| (bar, bar)))
            .map(|(start, end)| {
                let from = column(start, bars, cells);
                let to = column(end.saturating_add(1), bars, cells).max(from.saturating_add(1));
                (from, to)
            });
        let mut spans = Vec::with_capacity(cells);
        for col in 0..cells {
            let in_loop = loop_cols.is_some_and(|(from, to)| (from..to).contains(&col));
            let (glyph, style): (&str, Style) = if playhead_col == Some(col) {
                (theme::PLAYHEAD_MARK, theme::bold(theme::OK))
            } else if col == cursor_mark {
                (theme::CURSOR_MARK, theme::bold(theme::WARN))
            } else if (cursor_from..cursor_to).contains(&col) {
                (theme::GAUGE_FILLED, theme::fg(theme::WARN))
            } else if in_loop {
                (theme::LOOP_RULER, theme::fg(theme::LOOP))
            } else {
                (theme::RULER, theme::fg(theme::DIM))
            };
            spans.push(Span::styled(glyph, style));
        }
        Line::from(spans)
    }
}

impl Widget for SongMap<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let cells = usize::from(area.width);
        if cells == 0 || self.doc.master_bars.is_empty() {
            return;
        }
        let mut lines = vec![self.section_row(cells)];
        if area.height > 1 {
            lines.push(self.ruler_row(cells));
        }
        Paragraph::new(lines).render(area, buffer);
    }
}

#[cfg(test)]
#[path = "song_map_test.rs"]
mod tests;
