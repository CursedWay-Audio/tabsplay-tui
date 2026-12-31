use super::*;

use ratatui::style::Color;
use tabslib::fixtures;

use crate::ui::test_support::{render, row, style_of, text};

fn two_track_doc() -> Document {
    let mut doc = fixtures::repeated_frets();
    let mut bass = fixtures::bass_line().tracks.remove(0);
    bass.mute = true;
    bass.solo = true;
    doc.tracks.push(bass);
    doc
}

fn summaries() -> Vec<TrackSummary> {
    vec![
        TrackSummary {
            kind: "Tab",
            tuning: "E Standard".to_string(),
        },
        TrackSummary {
            kind: "Bass",
            tuning: "E A D G".to_string(),
        },
    ]
}

#[test]
fn lists_every_track_with_kind_tuning_and_flags() {
    let doc = two_track_doc();
    let summaries = summaries();
    let buffer = render(
        TrackList {
            doc: &doc,
            summaries: &summaries,
            focused: 0,
        },
        50,
        4,
    );
    let first = row(&buffer, 1);
    let second = row(&buffer, 2);

    assert!(first.contains("gtr") && first.contains("Tab"), "{first}");
    assert!(first.contains("E Standard"), "{first}");
    assert!(
        first
            .trim_end_matches('\u{2502}')
            .trim_end()
            .ends_with("\u{00b7} \u{00b7}"),
        "{first}"
    );
    assert!(
        second.contains("bass") && second.contains("Bass"),
        "{second}"
    );
    assert!(second.contains("E A D G"), "{second}");
    assert!(second.contains("M S"), "mute and solo flags: {second}");
}

#[test]
fn focused_track_is_marked_and_uses_file_colour_swatches() {
    let doc = two_track_doc();
    let summaries = summaries();
    let buffer = render(
        TrackList {
            doc: &doc,
            summaries: &summaries,
            focused: 1,
        },
        50,
        4,
    );

    assert!(!row(&buffer, 1).contains(theme::FOCUS));
    assert!(row(&buffer, 2).contains(theme::FOCUS));
    let swatch = style_of(&buffer, theme::SWATCH).expect("swatch");
    assert_eq!(
        swatch.fg,
        Some(Color::Rgb(255, 0, 0)),
        "guitar fixture is red"
    );
}

#[test]
fn scrolls_to_keep_the_focused_track_visible() {
    let mut doc = two_track_doc();
    for index in 0..6 {
        let mut extra = doc.tracks[0].clone();
        extra.name = format!("extra{index}");
        doc.tracks.push(extra);
    }
    let buffer = render(
        TrackList {
            doc: &doc,
            summaries: &[],
            focused: 7,
        },
        50,
        5,
    );
    let all = text(&buffer);

    assert!(all.contains("extra5"), "focused row visible: {all}");
    assert!(!all.contains("gtr"), "first rows scrolled away: {all}");
    assert_eq!(TrackList::wanted_height(8), 10);
}
