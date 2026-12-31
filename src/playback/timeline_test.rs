use super::*;

use super::super::render_stream::SAMPLE_RATE;
use tabslib::fixtures;
use tabslib::model::TempoChange;

#[test]
fn timeline_maps_four_four_bars_at_120_bpm() {
    let mut doc = fixtures::meters_and_sections();
    doc.tempo_map.push(TempoChange {
        at_bar: 0,
        bpm: 120.0,
        linear: false,
    });
    let timeline = Timeline::build(&doc, SAMPLE_RATE).expect("fixture timeline");

    assert_eq!(timeline.sample_at_bar(0), Some(0));
    assert_eq!(timeline.sample_at_bar(1), Some(88_200));
    assert_eq!(timeline.bar_at_sample(88_199), Some(0));
    assert_eq!(timeline.bar_at_sample(88_200), Some(1));
}

#[test]
fn timeline_expands_repeat_order_and_applies_source_tempo() {
    let mut doc = fixtures::repeated_frets();
    doc.master_bars[0].repeat_start = true;
    let last = doc.master_bars.len().saturating_sub(1);
    doc.master_bars[last].repeat_end = Some(2);
    doc.tempo_map.push(TempoChange {
        at_bar: 0,
        bpm: 120.0,
        linear: false,
    });
    doc.tempo_map.push(TempoChange {
        at_bar: 1,
        bpm: 60.0,
        linear: false,
    });
    let timeline = Timeline::build(&doc, SAMPLE_RATE).expect("fixture timeline");

    assert_eq!(timeline.len(), doc.master_bars.len().saturating_mul(2));
    assert_eq!(timeline.occurrence(0).map(|bar| bar.source_bar), Some(0));
    assert_eq!(
        timeline
            .occurrence(doc.master_bars.len())
            .map(|bar| bar.source_bar),
        Some(0)
    );
    assert_eq!(timeline.sample_at_bar(1), Some(88_200));
    assert_eq!(timeline.sample_at_bar(2), Some(264_600));
}

#[test]
fn timeline_rejects_invalid_meter() {
    let mut doc = fixtures::repeated_frets();
    doc.master_bars[0].time = (0, 4);

    assert_eq!(
        Timeline::build(&doc, SAMPLE_RATE),
        Err(TimelineError::InvalidMeter(0, 4, 0))
    );
}
