//! Shared colour palette, glyphs and small text helpers for the player chrome.
//!
//! Every widget takes its colours from here so the look stays consistent and a
//! palette change is one edit. Glyphs are written as Unicode escapes because
//! source files stay ASCII (see AGENTS.md); ratatui renders them as-is.

use ratatui::style::{Color, Modifier, Style};

/// Main accent: frames, the app badge, the active section.
pub const ACCENT: Color = Color::Cyan;
/// Title text.
pub const TITLE: Color = Color::White;
/// Secondary text such as the artist, separators and hints.
pub const DIM: Color = Color::DarkGray;
/// Normal body text.
pub const TEXT: Color = Color::Gray;
/// Playing state and the playhead.
pub const OK: Color = Color::Green;
/// Paused state, the cursor bar and warnings.
pub const WARN: Color = Color::Yellow;
/// Errors and the mute flag.
pub const ERROR: Color = Color::Red;
/// Loop range markers.
pub const LOOP: Color = Color::Magenta;
/// Background of the header bar.
pub const BAR_BG: Color = Color::Indexed(236);
/// Alternating backgrounds of song-map sections.
pub const SECTION_BG: [Color; 2] = [Color::Indexed(238), Color::Indexed(240)];
/// Background of the section that contains the cursor.
pub const SECTION_ACTIVE_BG: Color = Color::Indexed(24);

/// Staff lines, bar lines and the dashes between notes in the tab view.
pub const STAFF: Color = Color::Indexed(240);
/// A plainly picked fret number.
pub const NOTE: Color = Color::White;
/// A note shaped by pitch: a bend, a harmonic or a tap.
pub const NOTE_SHAPED: Color = Color::Magenta;
/// A note that barely sounds: ghost, dead, or tied from the one before.
pub const NOTE_FAINT: Color = Color::DarkGray;
/// A palm-muted note.
pub const NOTE_MUTED: Color = Color::Indexed(180);
/// An accented note.
pub const NOTE_ACCENT: Color = Color::Indexed(215);
/// Hammer-on, pull-off and slide connectors between notes.
pub const CONNECTOR: Color = Color::Indexed(109);
/// Technique annotation rows above the staff (`PM`, `LR`, `~`).
pub const ANNOTATION: Color = Color::Indexed(109);
/// Background of the bar the cursor is on.
pub const CURSOR_BAR_BG: Color = Color::Indexed(236);
/// Background of the beat currently sounding.
pub const BEAT_BG: Color = Color::Indexed(23);
/// Background of the single column the playhead is on.
pub const PLAYHEAD_BG: Color = Color::Indexed(29);

/// Filled progress cell.
pub const GAUGE_FILLED: &str = "\u{2501}";
/// Empty progress cell.
pub const GAUGE_EMPTY: &str = "\u{2500}";
/// Colour swatch for a track.
pub const SWATCH: &str = "\u{25a0}";
/// Current beat.
pub const BEAT_ON: &str = "\u{25cf}";
/// Other beats of the bar.
pub const BEAT_OFF: &str = "\u{25cb}";
/// Cursor marker on the song map.
pub const CURSOR_MARK: &str = "\u{25b2}";
/// Playhead marker on the song map.
pub const PLAYHEAD_MARK: &str = "\u{25bc}";
/// Song-map ruler cell.
pub const RULER: &str = "\u{2500}";
/// Song-map loop cell.
pub const LOOP_RULER: &str = "\u{2550}";
/// Focus marker in the track list.
pub const FOCUS: &str = "\u{25b8}";
/// Play symbol.
pub const PLAY: &str = "\u{25b6}";
/// Pause symbol.
pub const PAUSE: &str = "\u{2016}";
/// Separator between header fields.
pub const DOT: &str = " \u{00b7} ";
/// En dash for ranges.
pub const DASH: &str = "\u{2013}";
/// Em dash between title and artist.
pub const EM_DASH: &str = "\u{2014}";
/// Spinner frames shown while audio synthesizes.
pub const SPINNER: [&str; 8] = [
    "\u{280b}", "\u{2819}", "\u{2839}", "\u{2838}", "\u{283c}", "\u{2834}", "\u{2826}", "\u{2827}",
];

/// Plain style with a foreground colour.
#[must_use]
pub fn fg(color: Color) -> Style {
    Style::default().fg(color)
}

/// Bold style with a foreground colour.
#[must_use]
pub fn bold(color: Color) -> Style {
    fg(color).add_modifier(Modifier::BOLD)
}

/// Plain style with a background colour, leaving the foreground alone.
#[must_use]
pub fn bg(color: Color) -> Style {
    Style::default().bg(color)
}

/// A solid badge: dark text on a coloured background.
#[must_use]
pub fn badge(color: Color) -> Style {
    Style::default()
        .fg(Color::Black)
        .bg(color)
        .add_modifier(Modifier::BOLD)
}

/// The colour a track was given in the file, or the accent colour.
#[must_use]
pub fn track_color(color: Option<(u8, u8, u8)>) -> Color {
    color.map_or(ACCENT, |(red, green, blue)| Color::Rgb(red, green, blue))
}

/// Formats whole seconds as `m:ss` (or `h:mm:ss` past an hour).
#[must_use]
pub fn clock(seconds: f64) -> String {
    let total = if seconds.is_finite() && seconds > 0.0 {
        // Truncation to whole seconds is the intended display precision.
        seconds.floor() as u64
    } else {
        0
    };
    let (hours, minutes, secs) = (total / 3600, (total / 60) % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

/// Truncates `text` to at most `width` characters, ending in `~` when cut.
#[must_use]
pub fn fit(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count <= width {
        return text.to_string();
    }
    if width == 0 {
        return String::new();
    }
    let mut out: String = text.chars().take(width.saturating_sub(1)).collect();
    out.push('~');
    out
}

/// Display width of `text` in terminal cells, counting one cell per char.
#[must_use]
pub fn width(text: &str) -> usize {
    text.chars().count()
}

#[cfg(test)]
#[path = "theme_test.rs"]
mod tests;
