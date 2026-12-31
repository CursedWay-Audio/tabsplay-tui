use super::*;

fn head(offset_frames: u64, bar_frames: u64) -> Playhead {
    Playhead {
        bar: 3,
        offset_frames,
        bar_frames,
    }
}

#[test]
fn playhead_fraction_is_the_offset_share_of_the_bar() {
    assert_eq!(head(0, 1000).fraction(), 0.0);
    assert_eq!(head(250, 1000).fraction(), 0.25);
    assert_eq!(head(999, 1000).fraction(), 0.999);
    assert_eq!(
        head(5, 0).fraction(),
        0.0,
        "zero-length bars must not divide"
    );
}

#[test]
fn playhead_beat_steps_through_the_meter_numerator() {
    // A 4/4 bar of 4000 frames: beats start at 0, 1000, 2000, 3000.
    assert_eq!(head(0, 4000).beat(4), 0);
    assert_eq!(head(999, 4000).beat(4), 0);
    assert_eq!(head(1000, 4000).beat(4), 1);
    assert_eq!(head(3999, 4000).beat(4), 3);
    // A 7/8 bar divides into seven, not four.
    assert_eq!(head(3999, 7000).beat(7), 3);
    // Past the end clamps to the last beat instead of overflowing.
    assert_eq!(head(9000, 4000).beat(4), 3);
    assert_eq!(head(10, 4000).beat(0), 0);
}
