//! How a laid-out note is coloured.
//!
//! The layout hands every cell the note's own techniques verbatim and makes no
//! styling decision; this module turns them into a [`Style`] built from the
//! palette in [`super::theme`], so a palette change stays one edit. Emphasis
//! follows how much the note is heard: faint for notes that barely sound,
//! accented for notes shaped by the fretting hand.

use ratatui::style::{Modifier, Style};
use tabslib::format::ascii::Cell;
use tabslib::model::Technique;

use crate::ui::theme;

/// How loudly a note reads on the staff, highest emphasis first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Emphasis {
    /// Ghost, dead or tied: barely sounds on its own.
    Faint,
    /// Bend, harmonic or tap: the pitch is shaped by the fretting hand.
    Shaped,
    /// Accented.
    Accent,
    /// Palm muted.
    Muted,
    /// Plainly picked.
    Plain,
}

fn emphasis_of(technique: &Technique) -> Option<Emphasis> {
    match *technique {
        Technique::Ghost | Technique::Dead | Technique::TieDestination => Some(Emphasis::Faint),
        Technique::Bend { .. } | Technique::Harmonic { .. } | Technique::Tapped => {
            Some(Emphasis::Shaped)
        }
        Technique::Accent | Technique::HeavyAccent => Some(Emphasis::Accent),
        Technique::PalmMute => Some(Emphasis::Muted),
        Technique::Staccato
        | Technique::LetRing
        | Technique::TieOrigin
        | Technique::Vibrato
        | Technique::HammerOrigin
        | Technique::HammerDestination
        | Technique::Slide { .. }
        | Technique::TremoloPicking { .. }
        | Technique::Grace { .. }
        | Technique::Unsupported(_) => None,
    }
}

/// Emphasis a cell reads at: the strongest its techniques ask for.
fn emphasis(cell: &Cell) -> Emphasis {
    let mut chosen = Emphasis::Plain;
    for technique in &cell.techniques {
        let Some(found) = emphasis_of(technique) else {
            continue;
        };
        // Faint wins outright: a ghosted bend is still barely audible.
        if found == Emphasis::Faint {
            return Emphasis::Faint;
        }
        if chosen == Emphasis::Plain || found == Emphasis::Shaped {
            chosen = found;
        }
    }
    chosen
}

/// Style for a note's fret text.
#[must_use]
pub fn cell_style(cell: &Cell) -> Style {
    match emphasis(cell) {
        Emphasis::Faint => theme::fg(theme::NOTE_FAINT),
        Emphasis::Shaped => theme::bold(theme::NOTE_SHAPED),
        Emphasis::Accent => theme::bold(theme::NOTE_ACCENT),
        Emphasis::Muted => theme::fg(theme::NOTE_MUTED),
        Emphasis::Plain => theme::fg(theme::NOTE),
    }
}

/// Style for the hammer, pull or slide mark drawn after a note.
#[must_use]
pub fn connector_style() -> Style {
    theme::fg(theme::CONNECTOR)
}

/// Style for the staff dashes, bar lines and empty cells.
#[must_use]
pub fn staff_style() -> Style {
    theme::fg(theme::STAFF)
}

/// Style for the bar line that opens or closes the cursor bar.
#[must_use]
pub fn cursor_rule_style() -> Style {
    Style::default()
        .fg(theme::WARN)
        .add_modifier(Modifier::BOLD)
}

#[cfg(test)]
#[path = "style_test.rs"]
mod tests;
