use super::*;

use tabslib::fixtures;
use tabslib::format::ascii::{LayoutOptions, layout_track};

use crate::ui::tab_view::plan::plan_systems;
use crate::ui::test_support::{row, text};

fn layout_of(doc: &tabslib::Document, track: usize) -> TrackLayout {
    let last = doc.master_bars.len() - 1;
    layout_track(doc, track, 0, last, &LayoutOptions::default()).expect("fixture lays out")
}

fn paint(layout: &TrackLayout, context: &Context<'_>, width: u16, height: u16) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    let plans = plan_systems(layout, 0, width, height);
    systems(&mut buffer, area, context, &plans);
    buffer
}

/// First staff row of the first system: past the heading and annotation rows.
fn staff_top(layout: &TrackLayout, width: u16, height: u16) -> u16 {
    let plans = plan_systems(layout, 0, width, height);
    let annotations = plans.first().map_or(0, |system| system.annotations.len());
    u16::try_from(1 + annotations).expect("a system header fits u16")
}

fn context<'a>(layout: &'a TrackLayout, cursor: Option<usize>) -> Context<'a> {
    Context {
        layout,
        cursor,
        sounding: None,
        playing: false,
    }
}

#[test]
fn the_gutter_carries_tuning_note_names() {
    let doc = fixtures::repeated_frets();
    let layout = layout_of(&doc, 0);
    let buffer = paint(&layout, &context(&layout, None), 120, 20);
    let top = staff_top(&layout, 120, 20);

    let gutter: Vec<String> = (0..layout.lines.len())
        .map(|line| {
            let line = top + u16::try_from(line).unwrap();
            row(&buffer, line).chars().take(1).collect()
        })
        .collect();

    assert_eq!(gutter, ["e", "B", "G", "D", "A", "E"], "{gutter:?}");
}

#[test]
fn drum_lanes_are_labelled_by_instrument() {
    let doc = fixtures::drum_patterns();
    let layout = layout_of(&doc, 0);
    let buffer = paint(&layout, &context(&layout, None), 160, 24);
    let drawn = text(&buffer);

    assert!(layout.percussion, "the fixture is a drum track");
    for label in &layout.labels {
        assert!(
            drawn.contains(label.as_str()),
            "lane {label} missing from\n{drawn}"
        );
    }
    assert!(
        drawn.contains("Kick"),
        "a kit without a bass drum lane is wrong:\n{drawn}"
    );
}

#[test]
fn the_heading_names_bars_meters_tempo_and_sections() {
    let doc = fixtures::meters_and_sections();
    let layout = layout_of(&doc, 0);
    let buffer = paint(&layout, &context(&layout, None), 170, 24);
    let heading = row(&buffer, 0);

    assert!(heading.contains(" 1 "), "bar number missing: {heading}");
    assert!(heading.contains("[Intro]"), "section missing: {heading}");
    assert!(heading.contains("4/4"), "opening meter missing: {heading}");
    assert!(heading.contains("3/4"), "meter change missing: {heading}");
}

#[test]
fn a_tempo_change_is_written_over_the_bar_it_starts_on() {
    let doc = fixtures::tempo_changes();
    let layout = layout_of(&doc, 0);
    let buffer = paint(&layout, &context(&layout, None), 200, 24);
    let heading = row(&buffer, 0);

    assert!(heading.contains("q=105"), "{heading}");
    assert!(heading.contains("q=72"), "{heading}");
}

#[test]
fn an_empty_bar_is_drawn_as_a_staff_rather_than_collapsing() {
    let doc = fixtures::repeated_frets();
    let mut layout = layout_of(&doc, 0);
    layout.bars.truncate(1);
    for beat in &mut layout.bars[0].beats {
        beat.cells.iter_mut().for_each(|cell| *cell = None);
    }
    let buffer = paint(&layout, &context(&layout, None), 80, 12);
    let staff = row(&buffer, staff_top(&layout, 80, 12));

    assert!(
        staff.contains("|----"),
        "an empty bar keeps its full width: {staff}"
    );
}

#[test]
fn the_cursor_bar_is_marked_and_the_others_are_not() {
    let doc = fixtures::repeated_frets();
    let layout = layout_of(&doc, 0);
    let buffer = paint(&layout, &context(&layout, Some(1)), 200, 20);
    let y = staff_top(&layout, 200, 20);

    let cursor_columns: Vec<u16> = (0..buffer.area.width)
        .filter(|x| buffer[(*x, y)].style().bg == Some(theme::CURSOR_BAR_BG))
        .collect();
    let first = cursor_columns.first().copied().expect("cursor bar tinted");
    let last = cursor_columns.last().copied().expect("cursor bar tinted");

    assert_eq!(
        usize::from(last - first) + 1,
        layout.bars[1].width,
        "exactly the cursor bar's own columns are marked"
    );
    assert_eq!(
        buffer[(first - 1, y)].style().fg,
        Some(theme::WARN),
        "the cursor bar's opening rule is highlighted"
    );
    assert_eq!(
        buffer[(last + 1, y)].style().fg,
        Some(theme::WARN),
        "the cursor bar's closing rule is highlighted"
    );
}

#[test]
fn the_gutter_rule_is_highlighted_when_the_first_bar_holds_the_cursor() {
    let doc = fixtures::repeated_frets();
    let layout = layout_of(&doc, 0);
    let buffer = paint(&layout, &context(&layout, Some(0)), 200, 20);
    let y = staff_top(&layout, 200, 20);
    let gutter = u16::try_from(layout.label_width()).expect("labels fit u16");

    assert_eq!(buffer[(gutter, y)].style().fg, Some(theme::WARN));
}

#[test]
fn the_sounding_beat_is_lit_and_the_playhead_sits_inside_it() {
    let doc = fixtures::repeated_frets();
    let layout = layout_of(&doc, 0);
    let mut ctx = context(&layout, Some(0));
    ctx.sounding = Some(Sounding {
        position: 0,
        beat: 1,
        progress: 0.0,
    });
    ctx.playing = true;
    let buffer = paint(&layout, &ctx, 200, 20);
    let y = staff_top(&layout, 200, 20);

    let beat = &layout.bars[0].beats[1];
    let lit: Vec<u16> = (0..buffer.area.width)
        .filter(|x| {
            matches!(
                buffer[(*x, y)].style().bg,
                Some(theme::BEAT_BG | theme::PLAYHEAD_BG)
            )
        })
        .collect();

    assert_eq!(
        lit.len(),
        beat.width,
        "the whole sounding beat is lit, not one column"
    );
    assert_eq!(
        buffer[(lit[0], y)].style().bg,
        Some(theme::PLAYHEAD_BG),
        "the playhead sits at the start of the beat at progress 0"
    );
}

#[test]
fn the_playhead_column_is_absent_while_paused() {
    let doc = fixtures::repeated_frets();
    let layout = layout_of(&doc, 0);
    let mut ctx = context(&layout, Some(0));
    ctx.sounding = Some(Sounding {
        position: 0,
        beat: 1,
        progress: 0.5,
    });
    let buffer = paint(&layout, &ctx, 200, 20);
    let y = staff_top(&layout, 200, 20);

    let playhead =
        (0..buffer.area.width).any(|x| buffer[(x, y)].style().bg == Some(theme::PLAYHEAD_BG));
    let beat = (0..buffer.area.width).any(|x| buffer[(x, y)].style().bg == Some(theme::BEAT_BG));

    assert!(!playhead, "a paused transport draws no playhead column");
    assert!(beat, "the beat under the paused head is still lit");
}

#[test]
fn the_playhead_advances_across_its_beat() {
    let doc = fixtures::repeated_frets();
    let layout = layout_of(&doc, 0);
    let column_at = |progress: f64| {
        let mut ctx = context(&layout, None);
        ctx.sounding = Some(Sounding {
            position: 0,
            beat: 1,
            progress,
        });
        ctx.playing = true;
        let buffer = paint(&layout, &ctx, 200, 20);
        let y = staff_top(&layout, 200, 20);
        (0..buffer.area.width)
            .find(|x| buffer[(*x, y)].style().bg == Some(theme::PLAYHEAD_BG))
            .expect("a playhead column")
    };

    assert!(
        column_at(0.9) > column_at(0.0),
        "the playhead must move as the beat plays out"
    );
}

#[test]
fn a_technique_row_is_drawn_above_the_staff() {
    let doc = fixtures::every_technique();
    let layout = layout_of(&doc, 0);
    let buffer = paint(&layout, &context(&layout, None), 200, 30);
    let drawn = text(&buffer);

    assert!(drawn.contains("PM"), "no palm-mute row in\n{drawn}");
}

#[test]
fn notes_keep_the_columns_the_layout_gave_them() {
    let doc = fixtures::scale_run();
    let layout = layout_of(&doc, 0);
    let buffer = paint(&layout, &context(&layout, None), 200, 20);
    let gutter = u16::try_from(layout.label_width()).unwrap() + 1;
    let top = staff_top(&layout, 200, 20);

    let bar = &layout.bars[0];
    let (line, beat, cell) = bar
        .beats
        .iter()
        .find_map(|beat| {
            beat.cells
                .iter()
                .position(|cell| cell.is_some())
                .map(|line| (line, beat, beat.cells[line].clone().unwrap()))
        })
        .expect("the fixture sounds a note");
    let x = gutter + u16::try_from(beat.column).unwrap();
    let y = top + u16::try_from(line).unwrap();
    let drawn: String = cell
        .text
        .chars()
        .enumerate()
        .map(|(offset, _)| {
            buffer[(x + u16::try_from(offset).unwrap(), y)]
                .symbol()
                .to_string()
        })
        .collect();

    assert_eq!(drawn, cell.text, "the note is not where the layout put it");
}
