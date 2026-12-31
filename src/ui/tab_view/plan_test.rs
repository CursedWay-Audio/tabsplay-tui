use super::*;

use tabslib::fixtures;
use tabslib::format::ascii::{LayoutOptions, layout_track};

fn layout_of(doc: &tabslib::Document) -> TrackLayout {
    let last = doc.master_bars.len() - 1;
    layout_track(doc, 0, 0, last, &LayoutOptions::default()).expect("fixture lays out")
}

#[test]
fn a_narrow_pane_splits_the_bars_across_several_systems() {
    let doc = fixtures::repeated_frets();
    let layout = layout_of(&doc);
    let one_bar = layout.bars[0].width + layout.label_width() + 2;

    let wide = plan_systems(&layout, 0, 400, 60);
    let narrow = plan_systems(&layout, 0, u16::try_from(one_bar).unwrap(), 60);

    assert_eq!(wide.len(), 1, "everything fits one system when wide");
    assert!(
        narrow.len() > 1,
        "a one-bar-wide pane must stack systems, got {narrow:?}"
    );
    assert!(
        narrow.iter().all(|system| system.bars.len() == 1),
        "each system holds the single bar that fits"
    );
}

#[test]
fn systems_stop_when_the_rows_run_out() {
    let doc = fixtures::repeated_frets();
    let layout = layout_of(&doc);
    let one_bar = u16::try_from(layout.bars[0].width + layout.label_width() + 2).unwrap();
    let system_rows = plan_systems(&layout, 0, one_bar, u16::MAX)[0].rows;

    let tall = plan_systems(&layout, 0, one_bar, system_rows * 3 + 2);
    let short = plan_systems(&layout, 0, one_bar, system_rows);

    assert_eq!(short.len(), 1, "only one system fits its own height");
    assert_eq!(tall.len(), 3, "three systems and their separators fit");
    assert_eq!(bars_shown(&short), 1);
    assert_eq!(bars_shown(&tall), 3);
}

#[test]
fn a_short_pane_drops_annotation_rows_before_staff_lines() {
    let doc = fixtures::every_technique();
    let layout = layout_of(&doc);
    let one_bar = u16::try_from(layout.bars[0].width + layout.label_width() + 2).unwrap();
    let staff_and_heading = u16::try_from(layout.lines.len() + 1).unwrap();

    let roomy = plan_systems(&layout, 0, one_bar, staff_and_heading + 4);
    let exact = plan_systems(&layout, 0, one_bar, staff_and_heading);

    assert!(
        !roomy[0].annotations.is_empty(),
        "with room, the technique rows are drawn"
    );
    assert!(
        exact[0].annotations.is_empty(),
        "with no room, the staff wins over the annotation rows"
    );
    assert_eq!(
        exact[0].rows, staff_and_heading,
        "every string keeps its row"
    );
}

#[test]
fn the_first_system_survives_a_pane_too_small_for_it() {
    let doc = fixtures::repeated_frets();
    let layout = layout_of(&doc);

    let tiny = plan_systems(&layout, 0, 6, 2);

    assert_eq!(tiny.len(), 1, "a clipped system beats an empty pane");
    assert_eq!(bars_shown(&tiny), 1);
}

#[test]
fn planning_starts_at_the_requested_bar() {
    let doc = fixtures::repeated_frets();
    let layout = layout_of(&doc);
    let one_bar = u16::try_from(layout.bars[0].width + layout.label_width() + 2).unwrap();

    let plans = plan_systems(&layout, 2, one_bar, 200);

    assert_eq!(plans.first().map(|system| system.bars.start), Some(2));
    assert!(plans.is_empty() || plans[0].bars.start == 2);
    assert!(plan_systems(&layout, 99, 200, 200).is_empty());
}

#[test]
fn annotation_rows_appear_only_where_the_technique_does() {
    let doc = fixtures::every_technique();
    let layout = layout_of(&doc);
    let palm_mute = layout
        .bars
        .iter()
        .position(|bar| {
            bar.beats
                .iter()
                .any(|beat| beat.annotations.contains(&Annotation::PalmMute))
        })
        .expect("the fixture has a palm-muted bar");
    let plain = layout
        .bars
        .iter()
        .position(|bar| bar.beats.iter().all(|beat| beat.annotations.is_empty()))
        .expect("the fixture has a bar with no annotations");
    let one_bar = u16::try_from(layout.bars[0].width + layout.label_width() + 2).unwrap();

    let muted = plan_systems(&layout, palm_mute, one_bar, 200);
    let bare = plan_systems(&layout, plain, one_bar, 200);

    assert!(
        muted[0].annotations.contains(&Annotation::PalmMute),
        "the palm-muted bar needs a PM row"
    );
    assert!(
        bare[0].annotations.is_empty(),
        "a bar with no techniques needs no annotation rows"
    );
    assert_eq!(
        muted[0].rows,
        bare[0].rows + 1,
        "the PM row makes that system one taller"
    );
}
