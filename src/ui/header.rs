//! Two-row header: song facts on top, the focused track underneath.
//!
//! Row one carries the title and artist on the left and key, tempo, meter,
//! bar count and length on the right. Row two names the focused track with
//! its file colour, kind, tuning and mute/solo flags, plus the cursor's
//! section and bar. The title is truncated before any right-hand fact is.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use super::theme::{self, fit, width};
use super::{KeyLabel, TrackSummary};

/// Minimum title cells kept before right-hand facts start to drop.
const MIN_TITLE: usize = 12;

/// Header view model.
#[derive(Debug, Clone, PartialEq)]
pub struct Header<'a> {
    /// Score title (or the file name when the score has none).
    pub title: &'a str,
    /// Score artist; empty when unknown.
    pub artist: &'a str,
    /// Key from the file or estimated.
    pub key: Option<&'a KeyLabel>,
    /// Tempo at the displayed bar; `None` when the file has no tempo map.
    pub tempo: Option<f64>,
    /// Meter at the displayed bar.
    pub meter: (u32, u32),
    /// Song length in seconds.
    pub total: Option<f64>,
    /// Whether the length assumes a default tempo.
    pub approximate: bool,
    /// Number of bars.
    pub total_bars: usize,
    /// Focused track name.
    pub track_name: &'a str,
    /// One-based focused track number.
    pub track_number: usize,
    /// Number of tracks.
    pub total_tracks: usize,
    /// Track colour from the file.
    pub track_color: Option<(u8, u8, u8)>,
    /// Kind and tuning of the focused track.
    pub summary: Option<&'a TrackSummary>,
    /// Focused track is muted.
    pub muted: bool,
    /// Focused track is soloed.
    pub soloed: bool,
    /// Section containing the cursor.
    pub section: Option<&'a str>,
    /// One-based cursor bar.
    pub bar: usize,
}

impl Header<'_> {
    fn facts(&self) -> Vec<Vec<Span<'static>>> {
        let mut facts = Vec::new();
        if let Some(key) = self.key {
            let style = if key.estimated {
                theme::fg(theme::TEXT)
            } else {
                theme::bold(theme::TITLE)
            };
            let text = if key.estimated {
                format!("~{}", key.text)
            } else {
                key.text.clone()
            };
            facts.push(vec![Span::styled(text, style)]);
        }
        facts.push(match self.tempo {
            Some(bpm) => vec![Span::styled(format_bpm(bpm), theme::bold(theme::TITLE))],
            None => vec![Span::styled("? BPM", theme::fg(theme::DIM))],
        });
        facts.push(vec![Span::styled(
            format!("{}/{}", self.meter.0, self.meter.1),
            theme::bold(theme::TITLE),
        )]);
        facts.push(vec![Span::styled(
            format!("{} bars", self.total_bars),
            theme::fg(theme::TEXT),
        )]);
        if let Some(total) = self.total {
            let prefix = if self.approximate { "~" } else { "" };
            facts.push(vec![Span::styled(
                format!("{prefix}{}", theme::clock(total)),
                theme::bold(theme::TITLE),
            )]);
        }
        facts
    }

    fn title_row(&self, cells: usize) -> Line<'static> {
        let bg = Style::default().bg(theme::BAR_BG);
        let badge = Span::styled(" tabsplay ", theme::badge(theme::ACCENT));
        let mut facts = self.facts();
        let fact_width = |facts: &Vec<Vec<Span<'static>>>| -> usize {
            facts
                .iter()
                .map(|spans| spans.iter().map(|s| width(&s.content)).sum::<usize>())
                .sum::<usize>()
                .saturating_add(facts.len().saturating_mul(width(theme::DOT)))
        };
        let lead = width(&badge.content).saturating_add(1);
        // Drop the least important facts (from the end) until a title fits.
        while !facts.is_empty()
            && lead
                .saturating_add(MIN_TITLE)
                .saturating_add(fact_width(&facts))
                > cells
        {
            facts.pop();
        }
        let right = fact_width(&facts);
        let room = cells.saturating_sub(lead).saturating_sub(right);
        let artist = if self.artist.is_empty() {
            String::new()
        } else {
            format!(" {} {}", theme::EM_DASH, self.artist)
        };
        let title = fit(self.title, room.saturating_sub(1));
        let artist = fit(
            &artist,
            room.saturating_sub(width(&title)).saturating_sub(1),
        );
        let mut spans = vec![
            badge,
            Span::styled(" ", bg),
            Span::styled(title.clone(), theme::bold(theme::TITLE).bg(theme::BAR_BG)),
            Span::styled(artist.clone(), theme::fg(theme::TEXT).bg(theme::BAR_BG)),
        ];
        let used = lead
            .saturating_add(width(&title))
            .saturating_add(width(&artist));
        let pad = cells.saturating_sub(used).saturating_sub(right);
        spans.push(Span::styled(" ".repeat(pad), bg));
        for (index, fact) in facts.into_iter().enumerate() {
            let separator = if index == 0 { "   " } else { theme::DOT };
            spans.push(Span::styled(
                separator,
                theme::fg(theme::DIM).bg(theme::BAR_BG),
            ));
            spans.extend(fact.into_iter().map(|span| {
                let style = span.style.bg(theme::BAR_BG);
                span.style(style)
            }));
        }
        Line::from(spans)
    }

    fn track_row(&self, cells: usize) -> Line<'static> {
        let color = theme::track_color(self.track_color);
        let mut right = Vec::new();
        if let Some(section) = self.section {
            right.push(Span::styled("section ", theme::fg(theme::DIM)));
            right.push(Span::styled(fit(section, 24), theme::bold(theme::ACCENT)));
            right.push(Span::raw("   "));
        }
        right.push(Span::styled("bar ", theme::fg(theme::DIM)));
        right.push(Span::styled(
            format!("{}/{} ", self.bar, self.total_bars),
            theme::bold(theme::WARN),
        ));
        let right_width: usize = right.iter().map(|s| width(&s.content)).sum();

        let mut tail = vec![Span::styled(
            format!("  {}/{}", self.track_number, self.total_tracks),
            theme::fg(theme::DIM),
        )];
        if let Some(summary) = self.summary {
            tail.push(Span::styled(
                format!("  {}", summary.kind),
                theme::fg(theme::TEXT),
            ));
            if !summary.tuning.is_empty() {
                tail.push(Span::styled(theme::DOT, theme::fg(theme::DIM)));
                tail.push(Span::styled(summary.tuning.clone(), theme::fg(theme::TEXT)));
            }
        }
        if self.muted {
            tail.push(Span::raw(" "));
            tail.push(Span::styled(" M ", theme::badge(theme::ERROR)));
        }
        if self.soloed {
            tail.push(Span::raw(" "));
            tail.push(Span::styled(" S ", theme::badge(theme::WARN)));
        }
        let tail_width: usize = tail.iter().map(|s| width(&s.content)).sum();
        let lead = 3;
        let name_room = cells
            .saturating_sub(lead)
            .saturating_sub(right_width)
            .saturating_sub(tail_width)
            .max(8);
        let name = fit(self.track_name, name_room);
        let mut spans = vec![
            Span::raw(" "),
            Span::styled(theme::SWATCH, theme::fg(color)),
            Span::raw(" "),
            Span::styled(name.clone(), theme::bold(color)),
        ];
        let used = lead.saturating_add(width(&name)).saturating_add(tail_width);
        if used.saturating_add(right_width) <= cells {
            spans.extend(tail);
        }
        let used: usize = spans.iter().map(|s| width(&s.content)).sum();
        spans.push(Span::raw(
            " ".repeat(cells.saturating_sub(used).saturating_sub(right_width)),
        ));
        spans.extend(right);
        Line::from(spans)
    }
}

fn format_bpm(bpm: f64) -> String {
    if (bpm - bpm.round()).abs() < 0.05 {
        format!("{bpm:.0} BPM")
    } else {
        format!("{bpm:.1} BPM")
    }
}

impl Widget for Header<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let cells = usize::from(area.width);
        let mut lines = vec![self.title_row(cells)];
        if area.height > 1 {
            lines.push(self.track_row(cells));
        }
        Paragraph::new(lines).render(area, buffer);
    }
}

#[cfg(test)]
#[path = "header_test.rs"]
mod tests;
