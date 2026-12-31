//! Transport bar and the bottom status line.
//!
//! [`TransportBar`] is one row: a state badge, a progress gauge with elapsed
//! and total time, the bar being heard, a beat indicator, the loop range and
//! follow mode. Lower-priority fields drop out first on narrow terminals. An
//! audio error replaces the gauge with the error text so it is never hidden.
//! [`StatusLine`] is the row below: key hints, a transient message, or the
//! goto prompt.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use super::theme::{self, fit, width};
use super::{MessageLevel, StatusMessage};

/// What the audio side is doing, as the transport badge shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportState<'a> {
    /// Audio is playing.
    Playing,
    /// Paused, or not started yet.
    Paused,
    /// Playback reached the end of the song.
    Ended,
    /// The first render is running; nothing can play yet.
    Synthesizing,
    /// Audio is unavailable; the text says why.
    Error(&'a str),
}

/// One-row transport display.
#[derive(Debug, Clone, PartialEq)]
pub struct TransportBar<'a> {
    /// Badge state.
    pub state: TransportState<'a>,
    /// Synthesis is still filling in the song behind the playhead.
    pub rendering: bool,
    /// Elapsed seconds at the playhead (or the cursor bar before playback).
    pub elapsed: f64,
    /// Total song length in seconds, when the timeline could be built.
    pub total: Option<f64>,
    /// Whether the times assume a default tempo (the file had none).
    pub approximate: bool,
    /// One-based bar being heard (or the cursor bar).
    pub bar: usize,
    /// Total number of bars.
    pub total_bars: usize,
    /// Current zero-based beat and beats per bar, while audio is positioned.
    pub beat: Option<(u32, u32)>,
    /// Inclusive zero-based loop range.
    pub loop_range: Option<(usize, usize)>,
    /// Loop start chosen, waiting for the end bar.
    pub loop_pending: Option<usize>,
    /// Whether the view follows playback.
    pub follow: bool,
    /// Frame counter driving the spinner.
    pub tick: usize,
}

/// Largest meter numerator drawn as dots; longer bars show `n/m` text.
const MAX_BEAT_DOTS: u32 = 12;

impl TransportBar<'_> {
    fn badge(&self) -> Span<'static> {
        let spinner = theme::SPINNER
            .get(self.tick % theme::SPINNER.len())
            .copied()
            .unwrap_or("*");
        match self.state {
            TransportState::Playing => Span::styled(
                format!(" {} PLAYING ", theme::PLAY),
                theme::badge(theme::OK),
            ),
            TransportState::Paused => Span::styled(
                format!(" {} PAUSED ", theme::PAUSE),
                theme::badge(theme::WARN),
            ),
            TransportState::Ended => Span::styled(" ENDED ".to_string(), theme::badge(theme::DIM)),
            TransportState::Synthesizing => Span::styled(
                format!(" {spinner} SYNTHESIZING "),
                theme::badge(theme::ACCENT),
            ),
            TransportState::Error(_) => {
                Span::styled(" ! ERROR ".to_string(), theme::badge(theme::ERROR))
            }
        }
    }

    fn time_text(&self) -> String {
        let prefix = if self.approximate { "~" } else { "" };
        match self.total {
            Some(total) => format!(
                " {}{} / {}{} ",
                prefix,
                theme::clock(self.elapsed),
                prefix,
                theme::clock(total)
            ),
            None => format!(" {} / --:-- ", theme::clock(self.elapsed)),
        }
    }

    fn beat_spans(&self) -> Vec<Span<'static>> {
        let Some((beat, beats)) = self.beat else {
            return Vec::new();
        };
        if beats == 0 {
            return Vec::new();
        }
        let mut spans = vec![Span::styled("  beat ", theme::fg(theme::DIM))];
        if beats > MAX_BEAT_DOTS {
            spans.push(Span::styled(
                format!("{}/{}", beat.saturating_add(1), beats),
                theme::bold(theme::OK),
            ));
            return spans;
        }
        for index in 0..beats {
            let (glyph, style) = if index == beat {
                (theme::BEAT_ON, theme::bold(theme::OK))
            } else {
                (theme::BEAT_OFF, theme::fg(theme::DIM))
            };
            if index > 0 {
                spans.push(Span::raw(" "));
            }
            spans.push(Span::styled(glyph, style));
        }
        spans
    }

    fn loop_spans(&self) -> Vec<Span<'static>> {
        let label = Span::styled("  loop ", theme::fg(theme::DIM));
        let value = match (self.loop_range, self.loop_pending) {
            (Some((start, end)), _) => Span::styled(
                format!(
                    "{}{}{}",
                    start.saturating_add(1),
                    theme::DASH,
                    end.saturating_add(1)
                ),
                theme::bold(theme::LOOP),
            ),
            (None, Some(start)) => Span::styled(
                format!("{}{}?", start.saturating_add(1), theme::DASH),
                theme::fg(theme::LOOP),
            ),
            (None, None) => Span::styled("off", theme::fg(theme::DIM)),
        };
        vec![label, value]
    }

    fn follow_spans(&self) -> Vec<Span<'static>> {
        let (text, style) = if self.follow {
            ("on", theme::fg(theme::ACCENT))
        } else {
            ("off", theme::fg(theme::WARN))
        };
        vec![
            Span::styled("  follow ", theme::fg(theme::DIM)),
            Span::styled(text, style),
        ]
    }

    fn bar_spans(&self) -> Vec<Span<'static>> {
        vec![
            Span::styled(" bar ", theme::fg(theme::DIM)),
            Span::styled(
                format!("{}/{}", self.bar, self.total_bars),
                theme::bold(theme::TEXT),
            ),
        ]
    }

    fn gauge(&self, cells: usize) -> Vec<Span<'static>> {
        let ratio = match self.total {
            Some(total) if total > 0.0 => (self.elapsed / total).clamp(0.0, 1.0),
            _ => 0.0,
        };
        // Rounding a ratio in [0, 1] times a small cell count is the intent.
        let filled = ((ratio * cells as f64).round() as usize).min(cells);
        let color = match self.state {
            TransportState::Playing => theme::OK,
            TransportState::Paused
            | TransportState::Ended
            | TransportState::Synthesizing
            | TransportState::Error(_) => theme::ACCENT,
        };
        vec![
            Span::styled(theme::GAUGE_FILLED.repeat(filled), theme::fg(color)),
            Span::styled(
                theme::GAUGE_EMPTY.repeat(cells.saturating_sub(filled)),
                theme::fg(theme::DIM),
            ),
        ]
    }
}

fn spans_width(spans: &[Span<'_>]) -> usize {
    spans.iter().map(|span| width(&span.content)).sum()
}

impl Widget for TransportBar<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let total_width = usize::from(area.width);
        let badge = self.badge();
        let mut line = vec![Span::raw(" "), badge];
        if self.rendering {
            let spinner = theme::SPINNER
                .get(self.tick % theme::SPINNER.len())
                .copied()
                .unwrap_or("*");
            line.push(Span::styled(
                format!(" {spinner} rendering"),
                theme::fg(theme::ACCENT),
            ));
        }
        let time = Span::styled(self.time_text(), theme::bold(theme::TITLE));
        if let TransportState::Error(message) = self.state {
            let used = spans_width(&line).saturating_add(width(&time.content));
            let room = total_width.saturating_sub(used).saturating_sub(1);
            line.push(Span::styled(
                format!(" {}", fit(message, room.saturating_sub(1))),
                theme::fg(theme::ERROR),
            ));
            let pad =
                total_width.saturating_sub(spans_width(&line).saturating_add(width(&time.content)));
            line.push(Span::raw(" ".repeat(pad)));
            line.push(time);
            Paragraph::new(Line::from(line)).render(area, buffer);
            return;
        }

        // Optional fields in the order they are dropped when space runs out.
        let mut optional = vec![
            self.follow_spans(),
            self.beat_spans(),
            self.loop_spans(),
            self.bar_spans(),
        ];
        let min_gauge = 8;
        let fixed = spans_width(&line)
            .saturating_add(width(&time.content))
            .saturating_add(3);
        loop {
            let extra: usize = optional.iter().map(|spans| spans_width(spans)).sum();
            if fixed.saturating_add(extra).saturating_add(min_gauge) <= total_width
                || optional.is_empty()
            {
                break;
            }
            optional.remove(0);
        }
        let extra: usize = optional.iter().map(|spans| spans_width(spans)).sum();
        let gauge_cells = total_width.saturating_sub(fixed.saturating_add(extra));
        line.push(Span::raw("  "));
        line.extend(self.gauge(gauge_cells));
        line.push(time);
        for spans in optional.into_iter().rev() {
            line.extend(spans);
        }
        Paragraph::new(Line::from(line)).render(area, buffer);
    }
}

/// One key hint: the key and what it does.
type Hint = (&'static str, &'static str);

/// Key hints in priority order; the tail is dropped on narrow terminals.
const HINTS: [Hint; 12] = [
    ("Space", "play"),
    ("\u{2190}\u{2192}", "bar"),
    ("\u{2191}\u{2193}", "track"),
    ("?", "help"),
    ("q", "quit"),
    ("[ ]", "section"),
    ("g", "goto"),
    ("L", "loop"),
    ("r", "restart"),
    ("m/s", "mute/solo"),
    ("t", "tracks"),
    ("f", "follow"),
];

/// Bottom row: goto prompt, transient message, or key hints.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusLine<'a> {
    /// Digits typed into the goto prompt, when it is open.
    pub goto_input: Option<&'a str>,
    /// Number of bars, for the prompt's range hint.
    pub total_bars: usize,
    /// Transient message.
    pub message: Option<&'a StatusMessage>,
}

impl Widget for StatusLine<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let total_width = usize::from(area.width);
        let line = if let Some(input) = self.goto_input {
            Line::from(vec![
                Span::styled(" Go to bar: ", theme::bold(theme::ACCENT)),
                Span::styled(input.to_string(), theme::bold(theme::TITLE)),
                Span::styled(
                    "_",
                    Style::default()
                        .fg(theme::ACCENT)
                        .add_modifier(Modifier::SLOW_BLINK),
                ),
                Span::styled(
                    format!(
                        "   1{}{}  Enter jump  Esc cancel",
                        theme::DASH,
                        self.total_bars
                    ),
                    theme::fg(theme::DIM),
                ),
            ])
        } else if let Some(message) = self.message {
            let (prefix, color) = match message.level {
                MessageLevel::Info => (" ", theme::ACCENT),
                MessageLevel::Warn => (" ! ", theme::WARN),
                MessageLevel::Error => (" ! ", theme::ERROR),
            };
            Line::from(Span::styled(
                fit(
                    &format!("{prefix}{}", message.text),
                    total_width.saturating_sub(1),
                ),
                theme::bold(color),
            ))
        } else {
            hints_line(total_width)
        };
        Paragraph::new(line).render(area, buffer);
    }
}

fn hints_line(total_width: usize) -> Line<'static> {
    let mut spans = vec![Span::raw(" ")];
    let mut used = 1;
    for (key, label) in HINTS {
        let cost = width(key) + width(label) + 4;
        if used + cost > total_width {
            break;
        }
        spans.push(Span::styled(key, Style::default().fg(Color::Gray)));
        spans.push(Span::styled(format!(" {label}   "), theme::fg(theme::DIM)));
        used += cost;
    }
    Line::from(spans)
}

#[cfg(test)]
#[path = "transport_test.rs"]
mod tests;
