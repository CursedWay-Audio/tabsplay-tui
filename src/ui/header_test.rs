use super::*;

use ratatui::style::Color;

use crate::ui::test_support::{render, row, style_of};

fn summary() -> TrackSummary {
    TrackSummary {
        kind: "Tab",
        tuning: "Drop C".to_string(),
    }
}

fn header<'a>(key: &'a KeyLabel, summary: &'a TrackSummary) -> Header<'a> {
    Header {
        title: "Paper Lantern Road",
        artist: "The Placeholders",
        key: Some(key),
        tempo: Some(85.0),
        meter: (7, 8),
        total: Some(197.0),
        approximate: false,
        total_bars: 98,
        track_name: "GTR1",
        track_number: 1,
        total_tracks: 3,
        track_color: Some((10, 200, 30)),
        summary: Some(summary),
        muted: true,
        soloed: false,
        section: Some("Verse 1"),
        bar: 12,
    }
}

fn key() -> KeyLabel {
    KeyLabel {
        text: "C# minor".to_string(),
        estimated: false,
    }
}

#[test]
fn title_row_carries_song_facts() {
    let (key, summary) = (key(), summary());
    let buffer = render(header(&key, &summary), 160, 2);
    let top = row(&buffer, 0);

    assert!(top.contains("Paper Lantern Road"), "{top}");
    assert!(top.contains("The Placeholders"), "{top}");
    assert!(top.contains("C# minor"), "{top}");
    assert!(top.contains("85 BPM"), "{top}");
    assert!(top.contains("7/8"), "{top}");
    assert!(top.contains("98 bars"), "{top}");
    assert!(top.contains("3:17"), "{top}");
}

#[test]
fn track_row_shows_colour_kind_tuning_flags_section_and_bar() {
    let (key, summary) = (key(), summary());
    let buffer = render(header(&key, &summary), 160, 2);
    let second = row(&buffer, 1);

    assert!(second.contains("GTR1"), "{second}");
    assert!(second.contains("1/3"), "{second}");
    assert!(
        second.contains("Tab") && second.contains("Drop C"),
        "{second}"
    );
    assert!(second.contains(" M "), "mute flag: {second}");
    assert!(!second.contains(" S "), "not soloed: {second}");
    assert!(second.contains("Verse 1"), "{second}");
    assert!(second.contains("bar 12/98"), "{second}");
    let swatch = style_of(&buffer, theme::SWATCH).expect("swatch");
    assert_eq!(swatch.fg, Some(Color::Rgb(10, 200, 30)), "file colour");
}

#[test]
fn unknown_tempo_and_estimated_key_are_marked_not_invented() {
    let summary = summary();
    let estimated = KeyLabel {
        text: "D# Phrygian".to_string(),
        estimated: true,
    };
    let mut model = header(&estimated, &summary);
    model.tempo = None;
    model.approximate = true;
    let top = row(&render(model, 160, 2), 0);

    assert!(top.contains("? BPM"), "{top}");
    assert!(top.contains("~D# Phrygian"), "{top}");
    assert!(top.contains("~3:17"), "{top}");
}

#[test]
fn fractional_tempo_keeps_its_decimal() {
    assert_eq!(format_bpm(120.0), "120 BPM");
    assert_eq!(format_bpm(92.5), "92.5 BPM");
}

#[test]
fn narrow_header_truncates_title_before_dropping_tempo() {
    let (key, summary) = (key(), summary());
    let mut model = header(&key, &summary);
    model.title = "The Placeholders - 01 - Paper Lantern Road (drop C) (demo take 1)";
    let top = row(&render(model, 80, 2), 0);

    assert!(top.contains("85 BPM"), "{top}");
    assert!(
        top.contains('~'),
        "a long title is cut with a marker: {top}"
    );
    assert_eq!(top.chars().count(), 80);
}

#[test]
fn one_row_area_shows_only_the_title_row() {
    let (key, summary) = (key(), summary());
    let buffer = render(header(&key, &summary), 120, 1);

    assert!(row(&buffer, 0).contains("85 BPM"));
    assert!(!row(&buffer, 0).contains("bar 12/98"));
}
