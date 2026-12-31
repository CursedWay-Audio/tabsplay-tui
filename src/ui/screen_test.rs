use super::*;

fn area(width: u16, height: u16) -> Rect {
    Rect::new(0, 0, width, height)
}

#[test]
fn tall_terminal_stacks_tracks_below_a_full_width_tab() {
    let areas = layout(area(180, 50), true, 5);
    let tracks = areas.tracks.expect("track panel");

    assert_eq!(areas.header.height, 2);
    assert_eq!(areas.map.map(|map| map.height), Some(2));
    assert_eq!(areas.tab.width, 180, "the panel must not steal tab width");
    assert_eq!(tracks.height, 7, "five tracks plus the frame");
    assert_eq!(tracks.y, areas.tab.y + areas.tab.height);
    assert_eq!(areas.status.y, 49);
    assert_eq!(areas.transport.y, 48);
}

#[test]
fn short_wide_terminal_docks_tracks_beside_the_tab() {
    let areas = layout(area(180, 15), true, 5);
    let tracks = areas.tracks.expect("side panel");

    assert_eq!(tracks.width, SIDE_PANEL_WIDTH);
    assert_eq!(tracks.y, areas.tab.y);
    assert_eq!(areas.tab.width, 180 - SIDE_PANEL_WIDTH);
}

#[test]
fn small_terminal_stacks_tracks_below_and_keeps_transport() {
    let areas = layout(area(80, 24), true, 5);
    let tracks = areas.tracks.expect("track panel fits at 80x24");

    assert_eq!(tracks.width, 80);
    assert_eq!(tracks.y, areas.tab.y + areas.tab.height);
    assert!(
        areas.tab.height >= TAB_MIN_ROWS,
        "tab keeps its six strings"
    );
    assert_eq!(areas.transport.y, 22);
    assert_eq!(areas.status.y, 23);
}

#[test]
fn hidden_panel_gives_the_tab_the_whole_body() {
    let shown = layout(area(180, 50), true, 5);
    let hidden = layout(area(180, 50), false, 5);

    assert!(hidden.tracks.is_none());
    assert!(hidden.tab.height > shown.tab.height);
}

#[test]
fn short_terminal_drops_map_then_header_row() {
    let short = layout(area(80, 14), true, 5);
    let tiny = layout(area(80, 8), true, 5);

    assert!(short.map.is_none());
    assert_eq!(short.header.height, 2);
    assert_eq!(tiny.header.height, 1);
    assert!(tiny.tracks.is_none(), "no room for the panel");
    assert_eq!(tiny.status.y, 7);
}
