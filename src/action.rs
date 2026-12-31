//! Application actions and keybinding dispatch.
//!
//! Maps terminal key events into high-level domain [`Action`] values. The map
//! depends on the [`InputMode`]: the help overlay and the goto prompt are
//! modal, so keys cannot act on the UI hidden behind them.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Which key map is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    /// Normal browsing and playback keys.
    Normal,
    /// The help overlay is open; only closing keys act.
    Help,
    /// The goto-bar prompt is collecting digits.
    Goto,
}

/// High-level actions handled by the application event loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Exit the application.
    Quit,
    /// Periodic tick for UI animations and playback head synchronization.
    Tick,
    /// Move cursor by a delta number of bars (negative = backwards).
    MoveBar(isize),
    /// Move cursor by a delta number of screens of bars (negative = backwards).
    PageBar(isize),
    /// Move cursor by a delta number of tracks (negative = upwards).
    MoveTrack(isize),
    /// Advance to the next section marker.
    NextSection,
    /// Return to the previous section marker.
    PrevSection,
    /// Jump directly to a 1-based bar number (clamped to the score).
    JumpToBar(usize),
    /// Toggle audio playback between playing and paused.
    TogglePlayback,
    /// Jump to the loop start (or bar 1) and play from there.
    Restart,
    /// Set loop start, then loop end, then clear, at the cursor bar.
    ToggleLoop,
    /// Toggle mute on the active track.
    ToggleMute,
    /// Toggle solo on the active track.
    ToggleSolo,
    /// Toggle the keybinding help overlay.
    ToggleHelp,
    /// Toggle follow-mode (viewport follows audio playback head).
    ToggleFollow,
    /// Show or hide the track list panel.
    ToggleTracks,
    /// Open the goto-bar prompt.
    OpenGoto,
    /// Append a digit to the goto prompt (opening it if closed).
    PromptDigit(u8),
    /// Delete the last goto digit.
    PromptBackspace,
    /// Jump to the typed bar and close the prompt.
    PromptSubmit,
    /// Close the goto prompt without jumping.
    PromptCancel,
    /// Terminal viewport was resized (columns, rows).
    Resize(u16, u16),
    /// No operation or unmapped event.
    None,
}

impl Action {
    /// Maps a crossterm key event to an [`Action`] under the given mode.
    #[must_use]
    pub fn from_key(key: KeyEvent, mode: InputMode) -> Self {
        // Ctrl+c always exits immediately regardless of active view.
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return Self::Quit;
        }
        match mode {
            InputMode::Normal => Self::from_normal_key(key.code),
            InputMode::Help => match key.code {
                KeyCode::Char('?' | 'q') | KeyCode::Esc | KeyCode::Enter => Self::ToggleHelp,
                _ => Self::None,
            },
            InputMode::Goto => match key.code {
                KeyCode::Char(c) if c.is_ascii_digit() => digit(c),
                KeyCode::Backspace => Self::PromptBackspace,
                KeyCode::Enter => Self::PromptSubmit,
                KeyCode::Esc | KeyCode::Char('q' | 'g') => Self::PromptCancel,
                _ => Self::None,
            },
        }
    }

    fn from_normal_key(code: KeyCode) -> Self {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => Self::Quit,
            KeyCode::Left | KeyCode::Char('h') => Self::MoveBar(-1),
            KeyCode::Right | KeyCode::Char('l') => Self::MoveBar(1),
            KeyCode::PageUp => Self::PageBar(-1),
            KeyCode::PageDown => Self::PageBar(1),
            KeyCode::Home => Self::JumpToBar(1),
            KeyCode::End => Self::JumpToBar(usize::MAX),
            KeyCode::Up | KeyCode::Char('k') => Self::MoveTrack(-1),
            KeyCode::Down | KeyCode::Char('j') => Self::MoveTrack(1),
            KeyCode::Char('[') => Self::PrevSection,
            KeyCode::Char(']') => Self::NextSection,
            KeyCode::Char(' ') => Self::TogglePlayback,
            KeyCode::Char('r') => Self::Restart,
            KeyCode::Char('L') => Self::ToggleLoop,
            KeyCode::Char('m') => Self::ToggleMute,
            KeyCode::Char('s') => Self::ToggleSolo,
            KeyCode::Char('f') => Self::ToggleFollow,
            KeyCode::Char('t') => Self::ToggleTracks,
            KeyCode::Char('g') => Self::OpenGoto,
            KeyCode::Char(c @ '1'..='9') => digit(c),
            KeyCode::Char('?') => Self::ToggleHelp,
            _ => Self::None,
        }
    }
}

fn digit(c: char) -> Action {
    c.to_digit(10)
        .and_then(|value| u8::try_from(value).ok())
        .map_or(Action::None, Action::PromptDigit)
}

#[cfg(test)]
#[path = "action_test.rs"]
mod tests;
