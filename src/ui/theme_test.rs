use super::*;

#[test]
fn clock_formats_minutes_and_hours() {
    assert_eq!(clock(0.0), "0:00");
    assert_eq!(clock(5.9), "0:05");
    assert_eq!(clock(197.2), "3:17");
    assert_eq!(clock(3725.0), "1:02:05");
    assert_eq!(clock(-3.0), "0:00");
    assert_eq!(clock(f64::NAN), "0:00");
}

#[test]
fn fit_truncates_with_a_marker_only_when_needed() {
    assert_eq!(fit("Chorus", 10), "Chorus");
    assert_eq!(fit("Pre-Chorus 1", 6), "Pre-C~");
    assert_eq!(fit("anything", 0), "");
    // Counts characters, not bytes, so Cyrillic names are not cut mid-letter.
    assert_eq!(
        fit("\u{041f}\u{0440}\u{0438}\u{043f}\u{0435}\u{0432}", 4),
        "\u{041f}\u{0440}\u{0438}~"
    );
}

#[test]
fn track_color_uses_the_file_colour_when_present() {
    assert_eq!(track_color(Some((1, 2, 3))), Color::Rgb(1, 2, 3));
    assert_eq!(track_color(None), ACCENT);
}
