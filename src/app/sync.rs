//! The meeting point of navigation and playback.
//!
//! [`dispatch`] applies an [`Action`] to [`AppState`] (pure, instant) and then
//! forwards its audio side effect to the [`PlayerRuntime`], which only sends
//! channel messages or spawns a render, so no key press waits on audio.
//! [`tick`] runs once per frame: it polls the render job, converts the engine
//! position into the UI [`Playhead`], moves the cursor in follow mode, and
//! stops cleanly at the end of the song.
//!
//! Navigation seeks the audio only while follow mode is on; with follow off,
//! browsing is decoupled from what is playing.

use crate::action::Action;
use crate::app::AppState;
use crate::playback::player::{PlaybackPosition, PlayerPhase, PlayerRuntime};
use crate::ui::{MessageLevel, Playhead};

/// Converts an engine position into the UI's playhead.
#[must_use]
pub fn playhead(position: PlaybackPosition) -> Playhead {
    Playhead {
        bar: position.source_bar,
        offset_frames: position.frame.saturating_sub(position.bar_start),
        bar_frames: position.bar_end.saturating_sub(position.bar_start),
    }
}

/// Applies `action` to the state, then forwards its audio side effect.
pub fn dispatch(state: &mut AppState, player: &mut PlayerRuntime, action: Action) {
    let was_playing = state.is_playing;
    let was_ended = state.ended;
    state.apply_action(action);
    match action {
        Action::TogglePlayback => {
            if was_ended && state.is_playing {
                player.seek_bar(&state.doc, state.cursor_bar);
            }
            player.toggle(&state.doc, state.is_playing, state.cursor_bar);
            settle_after_audio_error(state, player);
        }
        Action::Restart => {
            player.seek_bar(&state.doc, state.cursor_bar);
            if !was_playing {
                player.toggle(&state.doc, true, state.cursor_bar);
                settle_after_audio_error(state, player);
            }
        }
        Action::ToggleLoop => player.set_loop(&state.doc, state.loop_range()),
        Action::ToggleMute | Action::ToggleSolo => player.reload(&state.doc),
        Action::MoveBar(_)
        | Action::PageBar(_)
        | Action::NextSection
        | Action::PrevSection
        | Action::JumpToBar(_)
        | Action::PromptSubmit => {
            if state.follow_playback {
                player.seek_bar(&state.doc, state.cursor_bar);
            }
        }
        Action::Quit
        | Action::Tick
        | Action::MoveTrack(_)
        | Action::ToggleHelp
        | Action::ToggleFollow
        | Action::ToggleTracks
        | Action::OpenGoto
        | Action::PromptDigit(_)
        | Action::PromptBackspace
        | Action::PromptCancel
        | Action::Resize(_, _)
        | Action::None => {}
    }
}

/// A play request that failed before any audio exists leaves the transport
/// paused, so the badge shows the error instead of a phantom `PLAYING`.
fn settle_after_audio_error(state: &mut AppState, player: &PlayerRuntime) {
    if matches!(player.phase(), PlayerPhase::Error(_)) && player.position().is_none() {
        state.is_playing = false;
    }
}

/// Per-frame synchronisation of playback into the state.
pub fn tick(state: &mut AppState, player: &mut PlayerRuntime) {
    player.poll(&state.doc);
    settle_after_audio_error(state, player);
    let position = player.position();
    state.playhead = position.map(playhead);
    state.playback_frame = position.map(|position| position.frame);
    if !state.is_playing {
        return;
    }
    if state.loop_range().is_none() && player.at_end() {
        state.is_playing = false;
        state.ended = true;
        player.toggle(&state.doc, false, state.cursor_bar);
        state.notify(
            MessageLevel::Info,
            "End of song: Space plays from the top, r restarts",
        );
        return;
    }
    if state.follow_playback {
        if let Some(head) = state.playhead {
            if head.bar != state.cursor_bar {
                state.cursor_bar = head.bar;
                state.update_viewport();
            }
        }
    }
}

#[cfg(test)]
#[path = "sync_test.rs"]
mod tests;
