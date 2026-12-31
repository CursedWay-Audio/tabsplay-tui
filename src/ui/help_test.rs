use super::*;

use crate::ui::test_support::{render, text};

#[test]
fn help_area_is_centered_and_clamped() {
    let area = HelpOverlay::area(Rect::new(0, 0, 100, 30));

    assert_eq!(area, Rect::new(11, 8, 78, 14));
}

#[test]
fn help_area_fits_small_terminal() {
    let area = HelpOverlay::area(Rect::new(4, 2, 20, 5));

    assert_eq!(area, Rect::new(4, 2, 20, 5));
}

#[test]
fn wide_help_puts_groups_side_by_side_and_lists_every_key() {
    let buffer = render(HelpOverlay, 78, 14);
    let all = text(&buffer);
    let navigate_row = all
        .lines()
        .find(|line| line.contains("Navigate"))
        .expect("navigate title");

    assert!(navigate_row.contains("Playback"), "two columns: {all}");
    for key in [
        "PgUp",
        "Home",
        "g  1-9",
        "Space",
        "restart",
        "loop",
        "mute",
        "solo",
        "track list",
    ] {
        assert!(all.contains(key), "missing {key}: {all}");
    }
}

#[test]
fn narrow_help_stacks_groups() {
    let buffer = render(HelpOverlay, 50, 30);
    let all = text(&buffer);
    let navigate_row = all
        .lines()
        .find(|line| line.contains("Navigate"))
        .expect("navigate title");

    assert!(!navigate_row.contains("Playback"), "{all}");
    assert!(all.contains("Playback") && all.contains("View"), "{all}");
}

#[test]
fn overlay_clears_what_is_beneath() {
    let area = Rect::new(0, 0, 78, 14);
    let mut buffer = Buffer::empty(area);
    for y in 0..14 {
        for x in 0..78 {
            buffer[(x, y)].set_symbol("#");
        }
    }
    HelpOverlay.render(area, &mut buffer);

    assert!(!text(&buffer).contains('#'));
}
