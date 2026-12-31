use super::*;

use std::path::PathBuf;

use tabslib::fixtures;

fn missing_soundfont() -> PlayerRuntime {
    PlayerRuntime::new(Some(PathBuf::from("/nonexistent/tabsplay-test.sf2")))
}

#[test]
fn playhead_is_the_offset_inside_the_bar_occurrence() {
    let head = playhead(PlaybackPosition {
        playback_index: 7,
        source_bar: 3,
        bar_start: 1_000,
        bar_end: 5_000,
        frame: 2_000,
        total_frames: 9_000,
        sample_rate: 44_100,
    });

    assert_eq!(head.bar, 3, "the source bar, not the playback index");
    assert_eq!(head.offset_frames, 1_000);
    assert_eq!(head.bar_frames, 4_000);
}

#[test]
fn failed_play_leaves_the_transport_paused_with_an_error() {
    let mut state = AppState::new(fixtures::repeated_frets());
    let mut player = missing_soundfont();

    dispatch(&mut state, &mut player, Action::TogglePlayback);

    assert!(!state.is_playing, "no phantom PLAYING without audio");
    assert!(matches!(player.phase(), PlayerPhase::Error(_)));
}

#[test]
fn failed_restart_moves_the_cursor_but_stays_paused() {
    let mut state = AppState::new(fixtures::repeated_frets());
    let mut player = missing_soundfont();
    dispatch(&mut state, &mut player, Action::MoveBar(3));

    dispatch(&mut state, &mut player, Action::Restart);

    assert_eq!(state.cursor_bar, 0);
    assert!(!state.is_playing);
}

#[test]
fn navigation_and_tick_never_need_audio() {
    let mut state = AppState::new(fixtures::meters_and_sections());
    let mut player = missing_soundfont();

    dispatch(&mut state, &mut player, Action::NextSection);
    dispatch(&mut state, &mut player, Action::PageBar(1));
    tick(&mut state, &mut player);

    assert_eq!(state.cursor_bar, 5);
    assert_eq!(state.playhead, None);
    assert_eq!(
        player.phase(),
        PlayerPhase::Idle,
        "browsing must not start audio"
    );
}
