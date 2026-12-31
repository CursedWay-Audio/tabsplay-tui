//! Ratatui widgets for score content and application chrome.
//!
//! Widgets read only the [`tabslib::Document`] and plain view-model values
//! defined here. Anything derived from playback or `tabslib::inspect` (the
//! playhead, track kinds, the detected key, the song length) is computed by
//! `app` and handed in, so `ui` never reaches into `playback`.

pub mod file_picker;
pub mod header;
pub mod help;
pub mod screen;
pub mod song_map;
pub mod tab_view;
pub mod theme;
pub mod track_list;
pub mod transport;

#[cfg(test)]
pub(crate) mod test_support;

/// Where audio playback currently is, in score terms.
///
/// Derived by `app` from the engine's sample counter through the playback
/// timeline, so it follows repeats: `bar` is the source master bar of the
/// occurrence being heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Playhead {
    /// Zero-based source master-bar index being heard.
    pub bar: usize,
    /// Sample frames elapsed since this bar occurrence started.
    pub offset_frames: u64,
    /// Length of this bar occurrence in sample frames.
    pub bar_frames: u64,
}

impl Playhead {
    /// Position inside the bar in `[0, 1)`; `0` for a zero-length bar.
    #[must_use]
    pub fn fraction(&self) -> f64 {
        if self.bar_frames == 0 {
            return 0.0;
        }
        let offset = self.offset_frames.min(self.bar_frames) as f64;
        (offset / self.bar_frames as f64).clamp(0.0, 1.0)
    }

    /// Zero-based beat index for a bar with `beats` beats (the meter numerator).
    #[must_use]
    pub fn beat(&self, beats: u32) -> u32 {
        if self.bar_frames == 0 || beats == 0 {
            return 0;
        }
        let offset = u128::from(self.offset_frames.min(self.bar_frames));
        let index = offset.saturating_mul(u128::from(beats)) / u128::from(self.bar_frames);
        u32::try_from(index)
            .unwrap_or(u32::MAX)
            .min(beats.saturating_sub(1))
    }
}

/// Per-track facts computed once at load by `app` (via `tabslib::inspect`
/// and `tabslib::pitch`) for the track list and header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackSummary {
    /// Short instrument kind, e.g. `Tab`, `Bass`, `Drums`, `Empty`.
    pub kind: &'static str,
    /// Tuning preset name or a compact fallback; empty for percussion.
    pub tuning: String,
}

/// The score key, from the file or estimated from its notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyLabel {
    /// Display text such as `C# minor`.
    pub text: String,
    /// Whether the key was estimated rather than stored in the file.
    pub estimated: bool,
}

/// Severity of a status-line message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageLevel {
    /// Confirmation of a user action.
    Info,
    /// Something the user should know but that did not fail.
    Warn,
    /// A failure; never silently dropped.
    Error,
}

/// A transient message shown in place of the key hints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusMessage {
    /// Message text.
    pub text: String,
    /// Severity, which picks the colour.
    pub level: MessageLevel,
}

#[cfg(test)]
#[path = "mod_test.rs"]
mod tests;
