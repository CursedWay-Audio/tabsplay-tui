use super::*;

use tabslib::fixtures;

use crate::ui::test_support::{column_of, render, row, style_of};

fn map(doc: &Document) -> SongMap<'_> {
    SongMap {
        doc,
        cursor_bar: 0,
        playhead: None,
        loop_range: None,
        loop_pending: None,
    }
}

#[test]
fn segments_cover_every_bar_and_keep_names() {
    // Sections at bars 0 (Intro), 2 (Verse) and 4 (Chorus) of six.
    let doc = fixtures::meters_and_sections();

    let names: Vec<(usize, usize, String)> = segments(&doc)
        .into_iter()
        .map(|s| (s.start, s.end, s.name))
        .collect();

    assert_eq!(
        names,
        vec![
            (0, 2, "Intro".to_string()),
            (2, 4, "Verse".to_string()),
            (4, 6, "Chorus".to_string()),
        ]
    );
}

#[test]
fn bars_before_the_first_marker_get_an_unnamed_segment() {
    let mut doc = fixtures::meters_and_sections();
    doc.master_bars[0].section = None;

    let first = segments(&doc).into_iter().next().expect("segment");

    assert_eq!((first.start, first.end, first.name.as_str()), (0, 2, ""));
}

#[test]
fn section_row_labels_sections_at_proportional_columns() {
    let doc = fixtures::meters_and_sections();
    let buffer = render(map(&doc), 60, 2);
    let labels = row(&buffer, 0);

    // Six bars over sixty columns: ten columns per bar, twenty per section.
    assert_eq!(labels.find("Intro"), Some(1));
    assert_eq!(labels.find("Verse"), Some(21));
    assert_eq!(labels.find("Chorus"), Some(41));
}

#[test]
fn active_section_is_highlighted() {
    let doc = fixtures::meters_and_sections();
    let mut model = map(&doc);
    model.cursor_bar = 3;
    let buffer = render(model, 60, 2);

    let verse = style_of(&buffer, "V").expect("Verse label");
    let intro = style_of(&buffer, "I").expect("Intro label");
    assert_eq!(verse.bg, Some(theme::SECTION_ACTIVE_BG));
    assert_ne!(intro.bg, Some(theme::SECTION_ACTIVE_BG));
}

#[test]
fn ruler_marks_cursor_playhead_and_loop() {
    let doc = fixtures::meters_and_sections();
    let model = SongMap {
        doc: &doc,
        cursor_bar: 1,
        playhead: Some(Playhead {
            bar: 4,
            offset_frames: 500,
            bar_frames: 1000,
        }),
        loop_range: Some((2, 3)),
        loop_pending: None,
    };
    let buffer = render(model, 60, 2);

    // Cursor bar 1 spans columns 10..20; its marker sits in the middle.
    assert_eq!(column_of(&buffer, 1, theme::CURSOR_MARK), Some(14));
    // Half-way through bar 4 is column 45.
    assert_eq!(column_of(&buffer, 1, theme::PLAYHEAD_MARK), Some(45));
    // Loop bars 2..=3 are columns 20..40.
    assert_eq!(column_of(&buffer, 1, theme::LOOP_RULER), Some(20));
    let ruler = row(&buffer, 1);
    assert_eq!(ruler.matches(theme::LOOP_RULER).count(), 20, "{ruler}");
}

#[test]
fn long_scores_compress_into_the_width() {
    let doc = fixtures::meters_and_sections();
    let mut model = map(&doc);
    model.cursor_bar = 5;
    let buffer = render(model, 3, 2);

    // Six bars in three columns: bar 5 lands in the last column.
    assert_eq!(column_of(&buffer, 1, theme::CURSOR_MARK), Some(2));
}

#[test]
fn score_without_sections_says_so() {
    let doc = fixtures::repeated_frets();
    let buffer = render(map(&doc), 60, 2);

    assert!(row(&buffer, 0).contains("no sections"));
}
