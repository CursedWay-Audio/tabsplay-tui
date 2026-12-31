use super::*;

use tabslib::fixtures;

use crate::ui::test_support::{render, row, text};

fn cached(doc: &Document, track: usize) -> LayoutCache {
    let mut cache = LayoutCache::default();
    cache.ensure(doc, track, 0);
    cache
}

#[test]
fn the_gutter_reads_tuning_letters_not_string_numbers() {
    let doc = fixtures::repeated_frets();
    let cache = cached(&doc, 0);
    let buffer = render(TabView::new(&doc, cache.get(0), 0, 0, 0), 120, 14);
    let drawn = text(&buffer);
    // Inside the frame, a staff row is `<label>|----`: the rule sits at x = 2.
    let gutter: Vec<String> = (0..buffer.area.height)
        .filter(|y| buffer[(2, *y)].symbol() == "|")
        .map(|y| buffer[(1, y)].symbol().to_string())
        .collect();

    assert!(!drawn.contains("s0"), "string numbers are gone:\n{drawn}");
    assert_eq!(gutter, ["e", "B", "G", "D", "A", "E"], "{drawn}");
}

#[test]
fn a_tall_pane_stacks_several_systems() {
    let doc = fixtures::repeated_frets();
    let cache = cached(&doc, 0);
    let layout = cache.get(0).expect("layout");
    let one_bar = u16::try_from(layout.bars[0].width + layout.label_width() + 2).unwrap();

    let short = render(TabView::new(&doc, cache.get(0), 0, 0, 0), one_bar + 2, 11);
    let tall = render(TabView::new(&doc, cache.get(0), 0, 0, 0), one_bar + 2, 30);

    assert!(
        short.content().iter().all(|cell| cell.symbol() != "2"),
        "one system fits eleven rows, so bar 2 is off screen:\n{}",
        text(&short)
    );
    assert!(
        text(&tall).contains('2'),
        "a tall pane must stack the next system:\n{}",
        text(&tall)
    );
}

#[test]
fn the_frame_titles_the_track_and_the_bars_actually_drawn() {
    let doc = fixtures::repeated_frets();
    let cache = cached(&doc, 0);
    let buffer = render(TabView::new(&doc, cache.get(0), 0, 0, 0), 120, 14);
    let top = row(&buffer, 0);

    assert!(top.contains(" gtr "), "{top}");
    assert!(
        top.contains(&format!("bars 1{}5 of 5", theme::DASH)),
        "{top}"
    );
}

#[test]
fn a_score_with_no_bars_says_so_instead_of_panicking() {
    let mut doc = fixtures::repeated_frets();
    doc.master_bars.clear();
    let cache = cached(&doc, 0);
    let buffer = render(TabView::new(&doc, cache.get(0), 0, 0, 0), 60, 10);

    assert!(text(&buffer).contains("No bars to display"));
    assert!(row(&buffer, 0).contains("no bars"));
}

#[test]
fn the_playhead_lights_the_beat_it_is_inside() {
    let doc = fixtures::repeated_frets();
    let cache = cached(&doc, 0);
    let head = Playhead {
        bar: 0,
        offset_frames: 0,
        bar_frames: 400,
    };
    let quiet = render(TabView::new(&doc, cache.get(0), 0, 0, 0), 120, 14);
    let playing = render(
        TabView::new(&doc, cache.get(0), 0, 0, 0)
            .playhead(Some(head))
            .playing(true),
        120,
        14,
    );

    let lit = |buffer: &ratatui::buffer::Buffer| {
        (0..buffer.area.width)
            .filter(|x| buffer[(*x, 3)].style().bg == Some(theme::PLAYHEAD_BG))
            .count()
    };

    assert_eq!(lit(&quiet), 0, "no playhead without a position");
    assert_eq!(lit(&playing), 1, "the playhead is one column wide");
}

#[test]
fn the_playhead_follows_the_fraction_through_the_bar() {
    let doc = fixtures::repeated_frets();
    let cache = cached(&doc, 0);
    let column = |offset: u64| {
        let buffer = render(
            TabView::new(&doc, cache.get(0), 0, 0, 0)
                .playhead(Some(Playhead {
                    bar: 0,
                    offset_frames: offset,
                    bar_frames: 400,
                }))
                .playing(true),
            160,
            14,
        );
        (0..buffer.area.width)
            .find(|x| buffer[(*x, 3)].style().bg == Some(theme::PLAYHEAD_BG))
            .expect("a playhead column")
    };

    let start = column(0);
    let middle = column(200);
    let late = column(380);

    assert!(start < middle, "{start} !< {middle}");
    assert!(middle < late, "{middle} !< {late}");
}

#[test]
fn sounding_resolves_the_beat_from_the_bar_fraction() {
    let doc = fixtures::repeated_frets();
    let cache = cached(&doc, 0);
    let layout = cache.get(0).expect("layout");
    let beats = layout.bars[0].beats.len();
    assert!(beats > 1, "the fixture bar has several beats");

    let first = sounding(
        layout,
        Playhead {
            bar: 0,
            offset_frames: 0,
            bar_frames: 400,
        },
    )
    .expect("a beat at the start of the bar");
    let last = sounding(
        layout,
        Playhead {
            bar: 0,
            offset_frames: 399,
            bar_frames: 400,
        },
    )
    .expect("a beat at the end of the bar");

    assert_eq!(first.beat, 0);
    assert_eq!(last.beat, beats - 1, "the last beat of the bar sounds last");
}

#[test]
fn the_cache_is_not_rebuilt_until_its_key_changes() {
    let mut doc = fixtures::repeated_frets();
    let mut cache = LayoutCache::default();
    let before = cache
        .ensure(&doc, 0, 0)
        .expect("a layout")
        .bars
        .first()
        .and_then(|bar| bar.beats.first())
        .and_then(|beat| beat.cells.iter().flatten().next())
        .map(|cell| cell.text.clone());

    for bar in &mut doc.bars {
        for voice in &mut bar.voices {
            for beat in &mut voice.beats {
                for note in &mut beat.notes {
                    note.fret = Some(17);
                }
            }
        }
    }

    let stale = cache
        .ensure(&doc, 0, 0)
        .expect("a layout")
        .bars
        .first()
        .and_then(|bar| bar.beats.first())
        .and_then(|beat| beat.cells.iter().flatten().next())
        .map(|cell| cell.text.clone());
    let rebuilt = cache
        .ensure(&doc, 0, 1)
        .expect("a layout")
        .bars
        .first()
        .and_then(|bar| bar.beats.first())
        .and_then(|beat| beat.cells.iter().flatten().next())
        .map(|cell| cell.text.clone());

    assert_eq!(stale, before, "an unchanged key must not re-lay out");
    assert_eq!(rebuilt, Some("17".to_string()), "a new revision rebuilds");
}

#[test]
fn a_very_short_beat_does_not_stretch_its_bar_off_the_screen() {
    let doc = fixtures::all_note_values();
    let mut wide = LayoutCache::default();
    let loose = ascii::layout_track(
        &doc,
        0,
        0,
        doc.master_bars.len() - 1,
        &LayoutOptions::default(),
    )
    .expect("fixture lays out");
    let tight = wide.ensure(&doc, 0, 0).expect("a layout");

    let widest_loose = loose.bars.iter().map(|bar| bar.width).max().unwrap_or(0);
    let widest_tight = tight.bars.iter().map(|bar| bar.width).max().unwrap_or(0);

    assert!(
        widest_tight < widest_loose,
        "the terminal options must bound the widest bar: {widest_tight} vs {widest_loose}"
    );
}

#[test]
fn the_cache_only_answers_for_the_track_it_holds() {
    let doc = fixtures::repeated_frets();
    let cache = cached(&doc, 0);

    assert!(cache.get(0).is_some());
    assert!(cache.get(1).is_none(), "another track is not this layout");
}

#[test]
fn a_layout_failure_is_reported_once_and_not_swallowed() {
    let doc = fixtures::repeated_frets();
    let mut cache = LayoutCache::default();

    assert!(cache.ensure(&doc, 9, 0).is_none(), "track 9 does not exist");
    assert!(cache.take_error().is_some(), "the failure must surface");
    assert!(cache.take_error().is_none(), "and only surface once");
}

#[test]
fn the_bar_window_grows_with_the_pane() {
    let doc = fixtures::repeated_frets();
    let cache = cached(&doc, 0);
    let layout = cache.get(0).expect("layout");
    let one_bar = u16::try_from(layout.bars[0].width + layout.label_width() + 2).unwrap();

    let cramped = visible_bars(layout, 0, one_bar, 8);
    let taller = visible_bars(layout, 0, one_bar, 30);
    let wider = visible_bars(layout, 0, one_bar * 3, 8);

    assert_eq!(cramped, 1);
    assert!(taller > cramped, "more rows show more bars: {taller}");
    assert!(wider > cramped, "more columns show more bars: {wider}");
}

#[test]
fn a_bass_track_is_drawn_on_its_own_four_strings() {
    let doc = fixtures::bass_line();
    let cache = cached(&doc, 0);
    let layout = cache.get(0).expect("layout");
    let buffer = render(TabView::new(&doc, cache.get(0), 0, 0, 0), 140, 14);
    let drawn = text(&buffer);
    let staves = drawn.lines().filter(|line| line.contains("|----")).count();

    assert_eq!(layout.lines.len(), 4, "a four-string bass");
    assert_eq!(
        staves, 3,
        "four strings, the lowest of which carries the line:\n{drawn}"
    );
    assert!(!drawn.contains("e|"), "no phantom high E string:\n{drawn}");
}
