//! Keybinding help overlay: grouped, two columns when wide, centred.
//!
//! The overlay clears what is beneath it. While it is open the key map is
//! modal (see `action::InputMode::Help`), so keys cannot act on the hidden UI.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph, Widget};

use super::theme::{self, width};

/// Width of the popup, before clamping to the terminal.
const HELP_WIDTH: u16 = 78;
/// Inner width below which the groups stack in one column.
const TWO_COLUMN_MIN: usize = 70;
/// Width of the key column inside a group.
const KEY_COL: usize = 13;

/// A titled list of `(keys, description)` rows.
type Group = (&'static str, &'static [(&'static str, &'static str)]);

const NAVIGATE: Group = (
    "Navigate",
    &[
        ("\u{2190} \u{2192}  h l", "previous / next bar"),
        ("PgUp PgDn", "page of bars"),
        ("Home End", "first / last bar"),
        ("[  ]", "previous / next section"),
        ("g  1-9", "go to bar number"),
        ("\u{2191} \u{2193}  k j", "previous / next track"),
    ],
);

const PLAYBACK: Group = (
    "Playback",
    &[
        ("Space", "play / pause"),
        ("r", "restart (bar 1 or loop)"),
        ("L", "loop: start, end, clear"),
        ("m", "mute focused track"),
        ("s", "solo focused track"),
        ("f", "follow playback on/off"),
    ],
);

const VIEW: Group = (
    "View",
    &[
        ("t", "show / hide track list"),
        ("?", "this help"),
        ("q  Esc", "quit (Esc closes help)"),
    ],
);

/// Keybinding help popup.
pub struct HelpOverlay;

impl HelpOverlay {
    /// Returns a centred popup area that fits inside `area`.
    #[must_use]
    pub fn area(area: Rect) -> Rect {
        let width = HELP_WIDTH.min(area.width);
        let inner = usize::from(width.saturating_sub(2));
        let height = Self::wanted_height(inner).min(area.height);
        Rect {
            x: area.x.saturating_add(area.width.saturating_sub(width) / 2),
            y: area
                .y
                .saturating_add(area.height.saturating_sub(height) / 2),
            width,
            height,
        }
    }

    fn wanted_height(inner_width: usize) -> u16 {
        let rows = if inner_width >= TWO_COLUMN_MIN {
            // Navigate beside Playback, then View; each group has a title row.
            NAVIGATE.1.len().max(PLAYBACK.1.len()) + 1 + 1 + VIEW.1.len() + 1
        } else {
            NAVIGATE.1.len() + PLAYBACK.1.len() + VIEW.1.len() + 3 + 2
        };
        u16::try_from(rows.saturating_add(2)).unwrap_or(u16::MAX)
    }
}

fn group_lines(group: Group, cells: usize) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from(Span::styled(
        group.0,
        theme::bold(theme::ACCENT),
    ))];
    for (keys, description) in group.1 {
        let pad = KEY_COL.saturating_sub(width(keys));
        let text = theme::fit(description, cells.saturating_sub(KEY_COL + 1));
        lines.push(Line::from(vec![
            Span::styled(
                format!(" {keys}{}", " ".repeat(pad)),
                theme::bold(theme::WARN),
            ),
            Span::styled(text, theme::fg(theme::TEXT)),
        ]));
    }
    lines
}

fn side_by_side(
    left: Vec<Line<'static>>,
    right: Vec<Line<'static>>,
    half: usize,
) -> Vec<Line<'static>> {
    let rows = left.len().max(right.len());
    (0..rows)
        .map(|row| {
            let mut spans = Vec::new();
            let mut used = 0;
            if let Some(line) = left.get(row) {
                used = line.width();
                spans.extend(line.spans.iter().cloned());
            }
            spans.push(Span::raw(" ".repeat(half.saturating_sub(used))));
            if let Some(line) = right.get(row) {
                spans.extend(line.spans.iter().cloned());
            }
            Line::from(spans)
        })
        .collect()
}

impl Widget for HelpOverlay {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        Clear.render(area, buffer);
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(theme::fg(theme::ACCENT))
            .title(Span::styled(" Keys ", theme::bold(theme::TITLE)))
            .title_bottom(Line::from(Span::styled(
                " ? or Esc to close ",
                theme::fg(theme::DIM),
            )));
        let inner = block.inner(area);
        block.render(area, buffer);
        let cells = usize::from(inner.width);
        let lines = if cells >= TWO_COLUMN_MIN {
            let half = cells / 2;
            let mut lines = side_by_side(
                group_lines(NAVIGATE, half),
                group_lines(PLAYBACK, half),
                half,
            );
            lines.push(Line::default());
            lines.extend(group_lines(VIEW, half));
            lines
        } else {
            let mut lines = group_lines(NAVIGATE, cells);
            lines.push(Line::default());
            lines.extend(group_lines(PLAYBACK, cells));
            lines.push(Line::default());
            lines.extend(group_lines(VIEW, cells));
            lines
        };
        Paragraph::new(lines).render(inner, buffer);
    }
}

#[cfg(test)]
#[path = "help_test.rs"]
mod tests;
