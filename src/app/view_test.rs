use super::*;

use tabslib::fixtures;
use tabslib::model::TempoChange;

use crate::action::Action;
use crate::ui::Playhead;

fn state_with_tempo() -> AppState {
    let mut doc = fixtures::repeated_frets();
    doc.tempo_map.push(TempoChange {
        at_bar: 0,
        bpm: 120.0,
        linear: false,
    });
    doc.tempo_map.push(TempoChange {
        at_bar: 3,
        bpm: 60.0,
        linear: false,
    });
    AppState::new(doc)
}

#[test]
fn badge_follows_phase_and_intent() {
    let mut state = state_with_tempo();
    let error = PlayerPhase::Error("no SoundFont".to_string());
    assert_eq!(
        state.screen(&error, "f").transport.state,
        TransportState::Error("no SoundFont")
    );
    assert_eq!(
        state.screen(&PlayerPhase::Idle, "f").transport.state,
        TransportState::Paused
    );
    state.is_playing = true;
    assert_eq!(
        state
            .screen(&PlayerPhase::Synthesizing, "f")
            .transport
            .state,
        TransportState::Synthesizing
    );
    let ready = PlayerPhase::Ready { rendering: true };
    let screen = state.screen(&ready, "f");
    assert_eq!(screen.transport.state, TransportState::Playing);
    assert!(screen.transport.rendering);
    state.is_playing = false;
    state.ended = true;
    assert_eq!(
        state
            .screen(&PlayerPhase::Ready { rendering: false }, "f")
            .transport
            .state,
        TransportState::Ended
    );
}

#[test]
fn elapsed_is_the_cursor_bar_time_before_playback() {
    let mut state = state_with_tempo();
    state.apply_action(Action::JumpToBar(3));

    let screen = state.screen(&PlayerPhase::Idle, "f");

    // Two 4/4 bars at 120 BPM precede bar 3.
    assert_eq!(screen.transport.elapsed, 4.0);
    // Three bars at 120 BPM plus two at 60 BPM.
    assert_eq!(screen.transport.total, Some(14.0));
    assert!(!screen.transport.approximate);
    assert_eq!(screen.header.tempo, Some(120.0));
}

#[test]
fn header_tempo_follows_the_playhead_while_playing() {
    let mut state = state_with_tempo();
    state.is_playing = true;
    state.playhead = Some(Playhead {
        bar: 4,
        offset_frames: 44_100,
        bar_frames: 176_400,
    });
    state.playback_frame = Some(3 * 88_200 + 88_200 * 2 + 44_100);

    let screen = state.screen(&PlayerPhase::Ready { rendering: false }, "f");

    assert_eq!(screen.header.tempo, Some(60.0));
    assert_eq!(screen.transport.bar, 5);
    assert_eq!(screen.transport.beat, Some((1, 4)));
    assert_eq!(screen.transport.elapsed, 11.0);
}

#[test]
fn missing_tempo_map_is_shown_as_unknown_and_approximate() {
    let state = AppState::new(fixtures::repeated_frets());

    let screen = state.screen(&PlayerPhase::Idle, "file.gp");

    assert_eq!(screen.header.tempo, None);
    assert!(screen.transport.approximate && screen.header.approximate);
    assert_eq!(screen.transport.beat, None, "no beat without a playhead");
}
