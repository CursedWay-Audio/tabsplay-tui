use super::*;

use crate::ui::test_support::{render, row, style_of};

fn bar(state: TransportState<'_>) -> TransportBar<'_> {
    TransportBar {
        state,
        rendering: false,
        elapsed: 30.0,
        total: Some(60.0),
        approximate: false,
        bar: 5,
        total_bars: 9,
        beat: Some((2, 4)),
        loop_range: Some((4, 7)),
        loop_pending: None,
        follow: true,
        tick: 0,
    }
}

fn count(text: &str, glyph: &str) -> usize {
    text.matches(glyph).count()
}

#[test]
fn playing_bar_shows_badge_time_gauge_beat_and_loop() {
    let buffer = render(bar(TransportState::Playing), 120, 1);
    let line = row(&buffer, 0);

    assert!(line.contains("PLAYING"), "{line}");
    assert!(line.contains("0:30 / 1:00"), "{line}");
    assert!(line.contains("bar 5/9"), "{line}");
    assert!(line.contains(&format!("loop 5{}8", theme::DASH)), "{line}");
    assert!(line.contains("follow on"), "{line}");
    let filled = count(&line, theme::GAUGE_FILLED);
    let empty = count(&line, theme::GAUGE_EMPTY);
    assert!(filled > 0 && empty > 0, "gauge must show progress: {line}");
    assert!(
        filled.abs_diff(empty) <= 1,
        "half-way must fill half the gauge ({filled} vs {empty}): {line}"
    );
    // The third beat of four is the lit one.
    let dots: Vec<&str> = line
        .split_whitespace()
        .filter(|word| *word == theme::BEAT_ON || *word == theme::BEAT_OFF)
        .collect();
    assert_eq!(
        dots,
        vec![
            theme::BEAT_OFF,
            theme::BEAT_OFF,
            theme::BEAT_ON,
            theme::BEAT_OFF
        ]
    );
    let badge = style_of(&buffer, "P").expect("badge text");
    assert_eq!(badge.bg, Some(theme::OK), "PLAYING must be a green badge");
}

#[test]
fn paused_and_ended_badges_differ_from_playing() {
    let paused = row(&render(bar(TransportState::Paused), 120, 1), 0);
    let ended = row(&render(bar(TransportState::Ended), 120, 1), 0);

    assert!(paused.contains("PAUSED") && !paused.contains("PLAYING"));
    assert!(ended.contains("ENDED"));
}

#[test]
fn synthesizing_badge_animates_its_spinner() {
    let first = row(&render(bar(TransportState::Synthesizing), 120, 1), 0);
    let mut later = bar(TransportState::Synthesizing);
    later.tick = 1;
    let second = row(&render(later, 120, 1), 0);

    assert!(first.contains("SYNTHESIZING"));
    assert_ne!(
        first, second,
        "the spinner frame must advance with the tick"
    );
}

#[test]
fn error_state_shows_the_reason_instead_of_the_gauge() {
    let buffer = render(bar(TransportState::Error("no SoundFont found")), 120, 1);
    let line = row(&buffer, 0);

    assert!(line.contains("ERROR"), "{line}");
    assert!(line.contains("no SoundFont found"), "{line}");
    assert_eq!(count(&line, theme::GAUGE_FILLED), 0, "{line}");
    assert!(line.contains("0:30 / 1:00"), "time stays visible: {line}");
    let reason = style_of(&buffer, "S").expect("reason text");
    assert_eq!(reason.fg, Some(theme::ERROR));
}

#[test]
fn narrow_bar_drops_follow_and_beat_before_time() {
    let line = row(&render(bar(TransportState::Playing), 60, 1), 0);

    assert!(line.contains("PLAYING"), "{line}");
    assert!(line.contains("0:30 / 1:00"), "{line}");
    assert!(!line.contains("follow"), "follow goes first: {line}");
    assert!(!line.contains(theme::BEAT_ON), "beat goes next: {line}");
}

#[test]
fn approximate_times_are_marked() {
    let mut transport = bar(TransportState::Paused);
    transport.approximate = true;
    let line = row(&render(transport, 120, 1), 0);

    assert!(line.contains("~0:30 / ~1:00"), "{line}");
}

#[test]
fn pending_loop_and_no_loop_read_differently() {
    let mut pending = bar(TransportState::Paused);
    pending.loop_range = None;
    pending.loop_pending = Some(2);
    let mut none = bar(TransportState::Paused);
    none.loop_range = None;

    assert!(row(&render(pending, 120, 1), 0).contains(&format!("loop 3{}?", theme::DASH)));
    assert!(row(&render(none, 120, 1), 0).contains("loop off"));
}

#[test]
fn status_line_prefers_prompt_then_message_then_hints() {
    let message = StatusMessage {
        text: "Muted gtr".to_string(),
        level: MessageLevel::Error,
    };
    let prompt = row(
        &render(
            StatusLine {
                goto_input: Some("12"),
                total_bars: 98,
                message: Some(&message),
            },
            80,
            1,
        ),
        0,
    );
    let shown = render(
        StatusLine {
            goto_input: None,
            total_bars: 98,
            message: Some(&message),
        },
        80,
        1,
    );
    let hints = row(
        &render(
            StatusLine {
                goto_input: None,
                total_bars: 98,
                message: None,
            },
            80,
            1,
        ),
        0,
    );

    assert!(prompt.contains("Go to bar: 12"), "{prompt}");
    assert!(prompt.contains(&format!("1{}98", theme::DASH)), "{prompt}");
    assert!(row(&shown, 0).contains("Muted gtr"));
    assert_eq!(style_of(&shown, "M").and_then(|s| s.fg), Some(theme::ERROR));
    assert!(
        hints.contains("Space play") && hints.contains("? help"),
        "{hints}"
    );
}

#[test]
fn hints_drop_low_priority_keys_when_narrow() {
    let wide = hints_line(200);
    let narrow = hints_line(40);
    let text =
        |line: &Line<'_>| -> String { line.spans.iter().map(|s| s.content.as_ref()).collect() };

    assert!(text(&wide).contains("follow"));
    assert!(text(&narrow).contains("play"));
    assert!(!text(&narrow).contains("follow"));
    assert!(narrow.width() <= 40);
}
