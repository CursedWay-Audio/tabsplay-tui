use super::*;

use tabslib::fixtures;

#[test]
fn goto_prompt_jumps_and_warns_when_out_of_range() {
    let mut state = AppState::new(fixtures::repeated_frets());

    state.apply_action(Action::PromptDigit(4));
    assert_eq!(state.input_mode(), InputMode::Goto);
    assert_eq!(state.goto_input.as_deref(), Some("4"));
    state.apply_action(Action::PromptSubmit);
    assert_eq!(state.cursor_bar, 3);
    assert_eq!(state.input_mode(), InputMode::Normal);
    assert!(state.message().is_none());

    state.apply_action(Action::OpenGoto);
    state.apply_action(Action::PromptDigit(9));
    state.apply_action(Action::PromptDigit(9));
    state.apply_action(Action::PromptBackspace);
    state.apply_action(Action::PromptDigit(8));
    assert_eq!(state.goto_input.as_deref(), Some("98"));
    state.apply_action(Action::PromptSubmit);
    assert_eq!(state.cursor_bar, 4, "clamped to the last bar");
    let warning = state.message().expect("out-of-range warning");
    assert_eq!(warning.level, MessageLevel::Warn);

    state.apply_action(Action::OpenGoto);
    state.apply_action(Action::PromptDigit(1));
    state.apply_action(Action::PromptCancel);
    assert_eq!(state.cursor_bar, 4, "cancel does not jump");
}

#[test]
fn page_home_end_and_restart_move_the_cursor() {
    let mut state = AppState::new(fixtures::repeated_frets());
    state.visible_bars = 2;

    state.apply_action(Action::PageBar(1));
    assert_eq!(state.cursor_bar, 2);
    state.apply_action(Action::JumpToBar(usize::MAX));
    assert_eq!(state.cursor_bar, 4);
    state.apply_action(Action::PageBar(-1));
    assert_eq!(state.cursor_bar, 2);

    state.apply_action(Action::Restart);
    assert_eq!(state.cursor_bar, 0);
    assert!(state.is_playing, "restart plays");

    state.loop_start_bar = Some(3);
    state.loop_end_bar = Some(1);
    state.apply_action(Action::MoveBar(4));
    state.apply_action(Action::Restart);
    assert_eq!(state.cursor_bar, 1, "restart goes to the loop start");
}

#[test]
fn play_after_the_end_starts_from_the_top() {
    let mut state = AppState::new(fixtures::repeated_frets());
    state.apply_action(Action::JumpToBar(5));
    state.ended = true;

    state.apply_action(Action::TogglePlayback);

    assert!(state.is_playing);
    assert!(!state.ended);
    assert_eq!(state.cursor_bar, 0);
}

#[test]
fn help_and_track_panel_toggle_and_messages_expire() {
    let mut state = AppState::new(fixtures::repeated_frets());
    assert!(state.show_tracks);
    state.apply_action(Action::ToggleTracks);
    assert!(!state.show_tracks);
    assert_eq!(
        state.message().map(|message| message.text.as_str()),
        Some("Track list hidden")
    );

    state.apply_action(Action::ToggleHelp);
    assert_eq!(state.input_mode(), InputMode::Help);

    state.apply_action(Action::ToggleMute);
    assert!(
        state
            .message()
            .is_some_and(|m| m.text.contains("Muted gtr"))
    );
    for _ in 0..INFO_TICKS {
        state.apply_action(Action::Tick);
    }
    assert!(state.message().is_none(), "info messages time out");
}

#[test]
fn summaries_and_estimated_key_are_computed_at_load() {
    let state = AppState::new(fixtures::scale_run());

    assert_eq!(state.summaries.len(), 1);
    assert!(state.key.as_ref().is_some_and(|key| key.estimated));
    assert!(state.timeline.is_some());
}

#[test]
fn app_state_initializes_with_fixture() {
    let doc = fixtures::repeated_frets();
    let total_bars = doc.master_bars.len();
    let state = AppState::new(doc);

    assert_eq!(state.cursor_bar, 0);
    assert_eq!(state.cursor_track, 0);
    assert_eq!(state.viewport_start_bar, 0);
    assert_eq!(state.visible_bars, DEFAULT_VISIBLE_BARS);
    assert!(!state.is_playing);
    assert!(state.follow_playback);
    assert!(!state.show_help);
    assert!(!state.should_quit);
    assert_eq!(state.total_bars(), total_bars);
    assert_eq!(state.total_tracks(), 1);
    assert_eq!(state.current_track_name(), "gtr");
}

#[test]
fn app_state_navigation_actions() {
    let doc = fixtures::repeated_frets();
    let total_bars = doc.master_bars.len();
    let mut state = AppState::new(doc);

    // Move forward by 1 bar
    state.apply_action(Action::MoveBar(1));
    assert_eq!(state.cursor_bar, 1);
    assert_eq!(state.viewport_start_bar, 0);

    // Jump to bar 5 (index 4)
    state.apply_action(Action::JumpToBar(5));
    assert_eq!(state.cursor_bar, 4);
    // With visible_bars = 4, cursor 4 turns the page to [4, 8)
    assert_eq!(state.viewport_start_bar, 4);

    // Move backward by 2 bars
    state.apply_action(Action::MoveBar(-2));
    assert_eq!(state.cursor_bar, 2);
    // Cursor 2 is behind the page, so the page turns back to [0, 4)
    assert_eq!(state.viewport_start_bar, 0);

    // Clamp forward
    state.apply_action(Action::MoveBar(100));
    assert_eq!(state.cursor_bar, total_bars - 1);

    // Clamp backward
    state.apply_action(Action::MoveBar(-100));
    assert_eq!(state.cursor_bar, 0);
    assert_eq!(state.viewport_start_bar, 0);
}

#[test]
fn app_state_section_actions_and_active_section() {
    let doc = fixtures::meters_and_sections();
    let mut state = AppState::new(doc);

    // Initially at bar 0 ("Intro")
    assert_eq!(state.cursor_bar, 0);
    assert_eq!(state.active_section(), Some("Intro"));

    // Advance to bar 1: still in "Intro" section
    state.apply_action(Action::MoveBar(1));
    assert_eq!(state.cursor_bar, 1);
    assert_eq!(state.active_section(), Some("Intro"));

    // Jump to next section -> bar 2 ("Verse")
    state.apply_action(Action::NextSection);
    assert_eq!(state.cursor_bar, 2);
    assert_eq!(state.active_section(), Some("Verse"));

    // Advance to next section -> bar 4 ("Chorus")
    state.apply_action(Action::NextSection);
    assert_eq!(state.cursor_bar, 4);
    assert_eq!(state.active_section(), Some("Chorus"));

    // Move to bar 5 -> still in "Chorus"
    state.apply_action(Action::MoveBar(1));
    assert_eq!(state.cursor_bar, 5);
    assert_eq!(state.active_section(), Some("Chorus"));

    // PrevSection from bar 5 returns to start of Chorus (bar 4)
    state.apply_action(Action::PrevSection);
    assert_eq!(state.cursor_bar, 4);

    // PrevSection from bar 4 returns to Verse (bar 2)
    state.apply_action(Action::PrevSection);
    assert_eq!(state.cursor_bar, 2);
}

#[test]
fn app_state_toggles_and_track_controls() {
    let doc = fixtures::meters_and_sections();
    let mut state = AppState::new(doc);

    // Playback toggle
    assert!(!state.is_playing);
    state.apply_action(Action::TogglePlayback);
    assert!(state.is_playing);
    state.apply_action(Action::TogglePlayback);
    assert!(!state.is_playing);

    // Follow playback toggle
    assert!(state.follow_playback);
    state.apply_action(Action::ToggleFollow);
    assert!(!state.follow_playback);
    assert_eq!(
        state.message().map(|message| message.text.as_str()),
        Some("Follow playback off")
    );

    // Help overlay toggle
    assert!(!state.show_help);
    state.apply_action(Action::ToggleHelp);
    assert!(state.show_help);

    state.apply_action(Action::Quit);
    assert!(!state.show_help);
    assert!(!state.should_quit);

    // Mute and solo toggles
    assert!(!state.doc.tracks[0].mute);
    state.apply_action(Action::ToggleMute);
    assert!(state.doc.tracks[0].mute);

    assert!(!state.doc.tracks[0].solo);
    state.apply_action(Action::ToggleSolo);
    assert!(state.doc.tracks[0].solo);

    // Quit action
    state.apply_action(Action::Quit);
    assert!(state.should_quit);
}

#[test]
fn app_state_noop_actions_preserve_state() {
    let doc = fixtures::repeated_frets();
    let mut state = AppState::new(doc);

    state.apply_action(Action::Tick);
    state.apply_action(Action::ToggleLoop);
    state.apply_action(Action::Resize(80, 24));
    state.apply_action(Action::None);

    assert_eq!(state.cursor_bar, 0);
    assert_eq!(state.cursor_track, 0);
    assert!(!state.should_quit);
}

#[test]
fn app_state_cycles_loop_markers_at_the_cursor() {
    let doc = fixtures::repeated_frets();
    let mut state = AppState::new(doc);

    state.apply_action(Action::ToggleLoop);
    assert_eq!(state.loop_range(), None);
    assert_eq!(state.loop_start_bar, Some(0));

    state.apply_action(Action::MoveBar(2));
    state.apply_action(Action::ToggleLoop);
    assert_eq!(state.loop_range(), Some((0, 2)));

    state.apply_action(Action::ToggleLoop);
    assert_eq!(state.loop_range(), None);
    assert_eq!(state.loop_start_bar, None);
    assert_eq!(state.loop_end_bar, None);
}
