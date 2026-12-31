//! Proves the tabslib dependency links and round-trips a generated fixture.

use tabslib::format::ascii;

#[test]
fn fixture_round_trips_through_gp_and_renders_identically() {
    let original = tabslib::fixtures::scale_run();
    let bytes = tabslib::save(&original).expect("fixture saves as .gp");
    let loaded = tabslib::load(&bytes).expect("saved bytes load again");

    assert_eq!(loaded.master_bars.len(), original.master_bars.len());
    let last = original.master_bars.len() - 1;
    let before = ascii::render_track(&original, 0, 0, last).expect("original renders");
    let after = ascii::render_track(&loaded, 0, 0, last).expect("loaded renders");
    assert!(
        before.contains('|'),
        "render must contain bar lines: {before}"
    );
    assert_eq!(before, after, "frets must survive the .gp round trip");
}
