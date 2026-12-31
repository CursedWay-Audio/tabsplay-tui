//! Application state and action handling.
//!
//! Owns the loaded score [`Document`], the cursor position, the active
//! viewport window, the modal prompt/overlay state and transient status
//! messages. [`AppState::apply_action`] is pure and in-memory: it never waits
//! on audio. The submodules are where the two halves meet: `sync` forwards
//! actions to the player and pulls the playhead back, `view` turns state into
//! the UI's view model, and `summary` derives per-track facts once at load.

use tabslib::Document;

use crate::action::{Action, InputMode};
use crate::navigation;
use crate::playback::render_stream::SAMPLE_RATE;
use crate::playback::timeline::Timeline;
use crate::ui::tab_view::{LayoutCache, visible_bars};
use crate::ui::{KeyLabel, MessageLevel, Playhead, StatusMessage, TrackSummary};

pub mod summary;
pub mod sync;
pub mod view;

/// Default number of bars visible in the ASCII tab viewport before resize.
const DEFAULT_VISIBLE_BARS: usize = 4;
/// Ticks (about 33 ms each) an info message stays on screen.
const INFO_TICKS: u16 = 90;
/// Ticks an error message stays on screen.
const ERROR_TICKS: u16 = 300;
/// Longest bar number the goto prompt accepts, in digits.
const MAX_GOTO_DIGITS: usize = 6;

/// In-memory state for the terminal score viewer and player.
pub struct AppState {
    /// Loaded score document.
    pub doc: Document,
    /// Currently active master bar index (0-based).
    pub cursor_bar: usize,
    /// Currently active track index (0-based).
    pub cursor_track: usize,
    /// First visible bar index in the tab viewport.
    pub viewport_start_bar: usize,
    /// Number of bars visible in the viewport window.
    pub visible_bars: usize,
    /// Whether audio playback is wanted (playing or about to play).
    pub is_playing: bool,
    /// Whether playback ran to the end of the song.
    pub ended: bool,
    /// Whether viewport automatically follows the playback head.
    pub follow_playback: bool,
    /// Whether the keybinding help overlay is visible.
    pub show_help: bool,
    /// Whether the track list panel is requested.
    pub show_tracks: bool,
    /// Digits typed into the goto prompt while it is open.
    pub goto_input: Option<String>,
    /// Loop start source bar, waiting for an end-bar selection.
    pub loop_start_bar: Option<usize>,
    /// Inclusive loop end source bar.
    pub loop_end_bar: Option<usize>,
    /// Current playback position, refreshed every tick by `sync`.
    pub playhead: Option<Playhead>,
    /// Engine sample frame behind [`Self::playhead`] (counts repeats).
    pub playback_frame: Option<u64>,
    /// Frame counter for animations.
    pub tick: usize,
    /// Per-track kind and tuning, computed once.
    pub summaries: Vec<TrackSummary>,
    /// Key from the file or estimated, computed once.
    pub key: Option<KeyLabel>,
    /// Display timeline at the render sample rate (song length, bar times).
    pub timeline: Option<Timeline>,
    /// Whether the application should terminate.
    pub should_quit: bool,
    /// Cached tablature layout of the active track.
    pub layout_cache: LayoutCache,
    /// Bumped whenever something the layout depends on changes.
    doc_revision: u64,
    message: Option<(StatusMessage, u16)>,
}

impl AppState {
    /// Creates a new [`AppState`] with initial cursor clamped to document bounds.
    #[must_use]
    pub fn new(doc: Document) -> Self {
        let cursor_bar = navigation::clamp_bar(&doc, 0);
        let cursor_track = navigation::clamp_track(&doc, 0);
        let viewport_start_bar = navigation::adjust_viewport(cursor_bar, 0, DEFAULT_VISIBLE_BARS);
        let summaries = summary::track_summaries(&doc);
        let key = summary::key_label(&doc);
        let (timeline, message) = match Timeline::build(&doc, SAMPLE_RATE) {
            Ok(timeline) => (Some(timeline), None),
            Err(error) => (
                None,
                Some((
                    StatusMessage {
                        text: format!("cannot time this score: {error}"),
                        level: MessageLevel::Error,
                    },
                    ERROR_TICKS,
                )),
            ),
        };

        Self {
            doc,
            cursor_bar,
            cursor_track,
            viewport_start_bar,
            visible_bars: DEFAULT_VISIBLE_BARS,
            is_playing: false,
            ended: false,
            follow_playback: true,
            show_help: false,
            show_tracks: true,
            goto_input: None,
            loop_start_bar: None,
            loop_end_bar: None,
            playhead: None,
            playback_frame: None,
            tick: 0,
            summaries,
            key,
            timeline,
            should_quit: false,
            layout_cache: LayoutCache::default(),
            doc_revision: 0,
            message,
        }
    }

    /// The key map to use for the next key press.
    #[must_use]
    pub fn input_mode(&self) -> InputMode {
        if self.show_help {
            InputMode::Help
        } else if self.goto_input.is_some() {
            InputMode::Goto
        } else {
            InputMode::Normal
        }
    }

    /// Returns the score title or a fallback default.
    #[must_use]
    pub fn score_title<'a>(&'a self, fallback: &'a str) -> &'a str {
        if self.doc.title.trim().is_empty() {
            fallback
        } else {
            &self.doc.title
        }
    }

    /// Total number of master bars in the score.
    #[must_use]
    pub fn total_bars(&self) -> usize {
        self.doc.master_bars.len()
    }

    /// Total number of tracks in the score.
    #[must_use]
    pub fn total_tracks(&self) -> usize {
        self.doc.tracks.len()
    }

    /// Returns the name of the currently active track.
    #[must_use]
    pub fn current_track_name(&self) -> &str {
        self.doc
            .tracks
            .get(self.cursor_track)
            .map(|t| t.name.as_str())
            .unwrap_or("Track 1")
    }

    /// Returns the active section name spanning the current bar, if any.
    #[must_use]
    pub fn active_section(&self) -> Option<&str> {
        self.doc
            .master_bars
            .iter()
            .take(self.cursor_bar.saturating_add(1))
            .rev()
            .find_map(|mb| mb.section.as_deref())
    }

    /// The current status message, if one is showing.
    #[must_use]
    pub fn message(&self) -> Option<&StatusMessage> {
        self.message.as_ref().map(|(message, _)| message)
    }

    /// Shows a status message; errors stay longer than confirmations.
    pub fn notify(&mut self, level: MessageLevel, text: impl Into<String>) {
        let ticks = match level {
            MessageLevel::Info => INFO_TICKS,
            MessageLevel::Warn | MessageLevel::Error => ERROR_TICKS,
        };
        self.message = Some((
            StatusMessage {
                text: text.into(),
                level,
            },
            ticks,
        ));
    }

    /// Where `r` restarts from: the loop start, or the first bar.
    #[must_use]
    pub fn restart_bar(&self) -> usize {
        self.loop_range().map_or(0, |(start, _)| start)
    }

    /// Adjusts `viewport_start_bar` so that `cursor_bar` stays in view.
    pub fn update_viewport(&mut self) {
        self.viewport_start_bar = navigation::adjust_viewport(
            self.cursor_bar,
            self.viewport_start_bar,
            self.visible_bars,
        );
    }

    /// Refreshes the cached layout and the bar window for the tab pane.
    ///
    /// `width` and `height` are the pane's inner size. The window is measured
    /// on the cached layout with the same packing the pane draws with, so the
    /// viewport and the drawn systems always cover the same bars.
    pub fn update_viewport_area(&mut self, width: u16, height: u16) {
        let start = self.viewport_start_bar;
        let bars = self
            .layout_cache
            .ensure(&self.doc, self.cursor_track, self.doc_revision)
            .map_or(1, |layout| visible_bars(layout, start, width, height));
        if let Some(error) = self.layout_cache.take_error() {
            self.notify(MessageLevel::Error, error);
        }
        self.visible_bars = bars.max(1);
        self.update_viewport();
    }

    /// Returns the configured inclusive source-bar loop range.
    #[must_use]
    pub fn loop_range(&self) -> Option<(usize, usize)> {
        self.loop_start_bar
            .zip(self.loop_end_bar)
            .map(|(start, end)| {
                if start <= end {
                    (start, end)
                } else {
                    (end, start)
                }
            })
    }

    fn set_cursor(&mut self, bar: usize) {
        self.cursor_bar = navigation::clamp_bar(&self.doc, bar);
        self.ended = false;
        self.update_viewport();
    }

    /// Applies a domain [`Action`] to the state.
    ///
    /// Matches exhaustively without wildcard arms to ensure every variant is
    /// explicitly handled.
    pub fn apply_action(&mut self, action: Action) {
        match action {
            Action::Quit => {
                if self.show_help {
                    self.show_help = false;
                } else {
                    self.should_quit = true;
                }
            }
            Action::Tick => {
                self.tick = self.tick.wrapping_add(1);
                if let Some((_, ticks)) = &mut self.message {
                    *ticks = ticks.saturating_sub(1);
                    if *ticks == 0 {
                        self.message = None;
                    }
                }
            }
            Action::MoveBar(delta) => {
                self.set_cursor(navigation::move_bar(&self.doc, self.cursor_bar, delta));
            }
            Action::PageBar(pages) => {
                let step = isize::try_from(self.visible_bars.max(1)).unwrap_or(1);
                let delta = pages.saturating_mul(step);
                self.set_cursor(navigation::move_bar(&self.doc, self.cursor_bar, delta));
            }
            Action::MoveTrack(delta) => {
                self.cursor_track = navigation::move_track(&self.doc, self.cursor_track, delta);
            }
            Action::NextSection => {
                self.set_cursor(navigation::next_section(&self.doc, self.cursor_bar));
            }
            Action::PrevSection => {
                self.set_cursor(navigation::prev_section(&self.doc, self.cursor_bar));
            }
            Action::JumpToBar(bar) => {
                self.set_cursor(navigation::jump_to_bar(&self.doc, bar));
            }
            Action::TogglePlayback => {
                self.is_playing = !self.is_playing;
                if self.is_playing && self.ended {
                    let bar = self.restart_bar();
                    self.set_cursor(bar);
                }
            }
            Action::Restart => {
                let bar = self.restart_bar();
                self.set_cursor(bar);
                self.is_playing = true;
            }
            Action::ToggleLoop => self.cycle_loop(),
            Action::ToggleMute => {
                if let Some(track) = self.doc.tracks.get_mut(self.cursor_track) {
                    track.mute = !track.mute;
                    let muted = track.mute;
                    let text =
                        format!("{} {}", if muted { "Muted" } else { "Unmuted" }, track.name);
                    self.doc_revision = self.doc_revision.wrapping_add(1);
                    self.notify(MessageLevel::Info, text);
                }
            }
            Action::ToggleSolo => {
                if let Some(track) = self.doc.tracks.get_mut(self.cursor_track) {
                    track.solo = !track.solo;
                    let soloed = track.solo;
                    let text = format!(
                        "{} {}",
                        if soloed { "Soloed" } else { "Unsoloed" },
                        track.name
                    );
                    self.doc_revision = self.doc_revision.wrapping_add(1);
                    self.notify(MessageLevel::Info, text);
                }
            }
            Action::ToggleHelp => {
                self.show_help = !self.show_help;
            }
            Action::ToggleFollow => {
                self.follow_playback = !self.follow_playback;
                self.notify(
                    MessageLevel::Info,
                    if self.follow_playback {
                        "Follow playback on"
                    } else {
                        "Follow playback off"
                    },
                );
            }
            Action::ToggleTracks => {
                self.show_tracks = !self.show_tracks;
                self.notify(
                    MessageLevel::Info,
                    if self.show_tracks {
                        "Track list shown"
                    } else {
                        "Track list hidden"
                    },
                );
            }
            Action::OpenGoto => {
                self.goto_input = Some(String::new());
            }
            Action::PromptDigit(digit) => {
                let input = self.goto_input.get_or_insert_with(String::new);
                if input.len() < MAX_GOTO_DIGITS {
                    input.push(char::from(b'0'.saturating_add(digit.min(9))));
                }
            }
            Action::PromptBackspace => {
                if let Some(input) = &mut self.goto_input {
                    input.pop();
                }
            }
            Action::PromptSubmit => self.submit_goto(),
            Action::PromptCancel => {
                self.goto_input = None;
            }
            // The next draw measures the real pane and re-windows from there.
            Action::Resize(_cols, _rows) => self.update_viewport(),
            Action::None => {}
        }
    }

    fn cycle_loop(&mut self) {
        match (self.loop_start_bar, self.loop_end_bar) {
            (None, _) => {
                self.loop_start_bar = Some(self.cursor_bar);
                let text = format!(
                    "Loop from bar {}: move to the end bar and press L",
                    self.cursor_bar.saturating_add(1)
                );
                self.notify(MessageLevel::Info, text);
            }
            (Some(_), None) => {
                self.loop_end_bar = Some(self.cursor_bar);
                if let Some((start, end)) = self.loop_range() {
                    let text = format!(
                        "Looping bars {}-{}; press L again to clear",
                        start.saturating_add(1),
                        end.saturating_add(1)
                    );
                    self.notify(MessageLevel::Info, text);
                }
            }
            (Some(_), Some(_)) => {
                self.loop_start_bar = None;
                self.loop_end_bar = None;
                self.notify(MessageLevel::Info, "Loop cleared");
            }
        }
    }

    fn submit_goto(&mut self) {
        let Some(input) = self.goto_input.take() else {
            return;
        };
        let Ok(bar) = input.parse::<usize>() else {
            return;
        };
        let total = self.total_bars();
        self.set_cursor(navigation::jump_to_bar(&self.doc, bar));
        if bar == 0 || bar > total {
            let text = format!(
                "Bar {bar} is outside 1-{total}; went to bar {}",
                self.cursor_bar.saturating_add(1)
            );
            self.notify(MessageLevel::Warn, text);
        }
    }
}

#[cfg(test)]
#[path = "app_test.rs"]
mod tests;
