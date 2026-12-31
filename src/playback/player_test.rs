use super::*;

use tabslib::fixtures;
use tabslib::model::TempoChange;

fn missing_soundfont() -> PlayerRuntime {
    PlayerRuntime::new(Some(PathBuf::from("/nonexistent/tabsplay-test.sf2")))
}

#[test]
fn runtime_starts_idle_without_resolving_a_soundfont() {
    let runtime = missing_soundfont();

    assert_eq!(runtime.phase(), PlayerPhase::Idle);
    assert!(runtime.position().is_none());
    assert!(!runtime.at_end());
}

#[test]
fn play_without_a_soundfont_reports_an_error() {
    let doc = fixtures::repeated_frets();
    let mut runtime = missing_soundfont();

    runtime.toggle(&doc, true, 0);

    match runtime.phase() {
        PlayerPhase::Error(text) => assert!(text.contains("soundfont"), "{text}"),
        other => panic!("expected an error, got {other:?}"),
    }
}

#[test]
fn pause_and_mixer_changes_before_first_play_do_nothing() {
    let doc = fixtures::repeated_frets();
    let mut runtime = missing_soundfont();

    runtime.toggle(&doc, false, 0);
    runtime.reload(&doc);
    runtime.seek_bar(&doc, 2);
    runtime.set_loop(&doc, Some((1, 2)));

    assert_eq!(
        runtime.phase(),
        PlayerPhase::Idle,
        "nothing may resolve a soundfont before the user asks to play"
    );
}

#[test]
fn reconcile_holds_the_seek_target_until_the_engine_catches_up() {
    let pending = Some(PendingSeek {
        frame: 88_200,
        polls_left: 3,
    });

    // The engine still reports the old position: trust the target.
    assert_eq!(reconcile(10, pending, 44_100), 88_200);
    // The engine has reached the target region: trust the engine.
    assert_eq!(reconcile(90_000, pending, 44_100), 90_000);
    // Grace period over: trust the engine even if it disagrees.
    let expired = Some(PendingSeek {
        frame: 88_200,
        polls_left: 0,
    });
    assert_eq!(reconcile(10, expired, 44_100), 10);
    assert_eq!(reconcile(10, None, 44_100), 10);
}

#[test]
fn playback_position_resolves_bar_and_offset() {
    let mut doc = fixtures::repeated_frets();
    doc.tempo_map.push(TempoChange {
        at_bar: 0,
        bpm: 120.0,
        linear: false,
    });
    // 4/4 at 120 BPM and 44.1 kHz: 88_200 frames per bar.
    let timeline = Timeline::build(&doc, 44_100).expect("timeline");

    let position = PlaybackPosition::at(&timeline, 88_200 + 22_050).expect("inside bar 2");

    assert_eq!(position.source_bar, 1);
    assert_eq!(position.bar_start, 88_200);
    assert_eq!(position.bar_end, 176_400);
    assert_eq!(position.frame, 110_250);
    assert_eq!(position.total_frames, 5 * 88_200);
    assert!(
        PlaybackPosition::at(&timeline, 5 * 88_200).is_none(),
        "past the end"
    );
}
