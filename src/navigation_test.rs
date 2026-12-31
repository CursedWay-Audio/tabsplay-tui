use super::*;

use tabslib::Document;
use tabslib::fixtures;
use tabslib::model::MasterBar;

#[test]
fn empty_document_clamps_to_zero() {
    let doc = Document::default();
    assert_eq!(clamp_bar(&doc, 5), 0);
    assert_eq!(clamp_track(&doc, 3), 0);
    assert_eq!(move_bar(&doc, 0, 1), 0);
    assert_eq!(move_bar(&doc, 0, -1), 0);
    assert_eq!(move_track(&doc, 0, 1), 0);
    assert_eq!(move_track(&doc, 0, -1), 0);
    assert_eq!(next_section(&doc, 0), 0);
    assert_eq!(prev_section(&doc, 0), 0);
    assert_eq!(jump_to_bar(&doc, 10), 0);
}

#[test]
fn move_bar_within_and_across_boundaries() {
    let doc = fixtures::repeated_frets();
    let total = doc.master_bars.len();
    assert!(total >= 5, "fixture should have at least 5 bars");

    // Move forward by 1
    assert_eq!(move_bar(&doc, 0, 1), 1);
    // Move forward by multiple
    assert_eq!(move_bar(&doc, 1, 3), 4);
    // Clamp forward to end of score
    assert_eq!(move_bar(&doc, 2, 100), total - 1);

    // Move backward by 1
    assert_eq!(move_bar(&doc, 3, -1), 2);
    // Move backward by multiple
    assert_eq!(move_bar(&doc, 4, -3), 1);
    // Clamp backward to start of score
    assert_eq!(move_bar(&doc, 2, -50), 0);

    // Zero delta leaves cursor unchanged
    assert_eq!(move_bar(&doc, 3, 0), 3);
}

#[test]
fn move_track_clamps_at_top_and_bottom() {
    let mut doc = fixtures::meters_and_sections();
    assert_eq!(doc.tracks.len(), 1);

    // Single track document clamps to 0
    assert_eq!(move_track(&doc, 0, 1), 0);
    assert_eq!(move_track(&doc, 0, -1), 0);

    // Add dummy tracks to test multi-track navigation
    let mut t2 = doc.tracks[0].clone();
    t2.id = 1;
    t2.name = "Bass".into();
    let mut t3 = doc.tracks[0].clone();
    t3.id = 2;
    t3.name = "Drums".into();
    doc.tracks.push(t2);
    doc.tracks.push(t3);
    assert_eq!(doc.tracks.len(), 3);

    assert_eq!(move_track(&doc, 0, 1), 1);
    assert_eq!(move_track(&doc, 1, 1), 2);
    // Clamps at bottom
    assert_eq!(move_track(&doc, 2, 1), 2);
    assert_eq!(move_track(&doc, 1, 10), 2);

    // Upwards
    assert_eq!(move_track(&doc, 2, -1), 1);
    assert_eq!(move_track(&doc, 1, -1), 0);
    // Clamps at top
    assert_eq!(move_track(&doc, 0, -1), 0);
    assert_eq!(move_track(&doc, 2, -10), 0);
}

#[test]
fn section_navigation_advances_and_rewinds_correctly() {
    // meters_and_sections has 6 bars:
    // Bar 0: "Intro"
    // Bar 1: None
    // Bar 2: "Verse"
    // Bar 3: None
    // Bar 4: "Chorus"
    // Bar 5: None
    let doc = fixtures::meters_and_sections();
    assert_eq!(doc.master_bars.len(), 6);
    assert_eq!(doc.master_bars[0].section.as_deref(), Some("Intro"));
    assert_eq!(doc.master_bars[2].section.as_deref(), Some("Verse"));
    assert_eq!(doc.master_bars[4].section.as_deref(), Some("Chorus"));

    // Next section navigation
    assert_eq!(next_section(&doc, 0), 2);
    assert_eq!(next_section(&doc, 1), 2);
    assert_eq!(next_section(&doc, 2), 4);
    assert_eq!(next_section(&doc, 3), 4);
    // At or beyond last section: stays at current bar
    assert_eq!(next_section(&doc, 4), 4);
    assert_eq!(next_section(&doc, 5), 5);

    // Prev section navigation:
    // From bar 5 (middle of Chorus): rewind to start of Chorus (bar 4)
    assert_eq!(prev_section(&doc, 5), 4);
    // From bar 4 (already at Chorus start): rewind to previous section (Verse, bar 2)
    assert_eq!(prev_section(&doc, 4), 2);
    // From bar 3 (middle of Verse): rewind to start of Verse (bar 2)
    assert_eq!(prev_section(&doc, 3), 2);
    // From bar 2 (already at Verse start): rewind to Intro (bar 0)
    assert_eq!(prev_section(&doc, 2), 0);
    // From bar 1 (middle of Intro): rewind to start of Intro (bar 0)
    assert_eq!(prev_section(&doc, 1), 0);
    // From bar 0: stays at 0
    assert_eq!(prev_section(&doc, 0), 0);
}

#[test]
fn section_navigation_when_first_section_is_not_bar_zero() {
    let mut doc = fixtures::scale_run();
    // Ensure document has at least 8 bars
    while doc.master_bars.len() < 8 {
        let i = doc.master_bars.len();
        doc.master_bars.push(MasterBar {
            index: i,
            time: (4, 4),
            section: None,
            double_bar: false,
            bar_ids: vec![],
            repeat_start: false,
            repeat_end: None,
            alternate_ending: 0,
            direction: None,
            key: None,
            extended_properties: vec![],
            origin: None,
        });
    }

    // Set sections at bar 3 and bar 6
    doc.master_bars[3].section = Some("Solo".into());
    doc.master_bars[6].section = Some("Outro".into());

    // From bar 0, next section is bar 3
    assert_eq!(next_section(&doc, 0), 3);
    assert_eq!(next_section(&doc, 2), 3);
    assert_eq!(next_section(&doc, 3), 6);

    // From bar 2 (before any section marker), prev section rewinds to 0
    assert_eq!(prev_section(&doc, 2), 0);
    // From bar 3 (at Solo start), prev section rewinds to 0
    assert_eq!(prev_section(&doc, 3), 0);
    // From bar 5 (middle of Solo), prev section rewinds to bar 3
    assert_eq!(prev_section(&doc, 5), 3);
    // From bar 6 (at Outro start), prev section rewinds to bar 3
    assert_eq!(prev_section(&doc, 6), 3);
    // From bar 7 (middle of Outro), prev section rewinds to bar 6
    assert_eq!(prev_section(&doc, 7), 6);
}

#[test]
fn jump_to_bar_clamping() {
    let doc = fixtures::repeated_frets();
    let total = doc.master_bars.len();

    // 1-based bar 1 -> index 0
    assert_eq!(jump_to_bar(&doc, 1), 0);
    // 1-based bar 3 -> index 2
    assert_eq!(jump_to_bar(&doc, 3), 2);
    // 1-based last bar -> index total - 1
    assert_eq!(jump_to_bar(&doc, total), total - 1);
    // 0 is clamped to bar 1 (index 0)
    assert_eq!(jump_to_bar(&doc, 0), 0);
    // Huge number is clamped to end
    assert_eq!(jump_to_bar(&doc, 9999), total - 1);
}

#[test]
fn navigation_across_repeat_markers_and_alternate_endings() {
    // Build a score with repeat markers and alternate endings:
    // Bar 0: normal
    // Bar 1: repeat start
    // Bar 2: repeat body
    // Bar 3: alternate ending 1 + repeat end
    // Bar 4: alternate ending 2
    // Bar 5: normal
    let mut doc = fixtures::repeated_frets();
    doc.master_bars = (0..6)
        .map(|i| MasterBar {
            index: i,
            time: (4, 4),
            section: if i == 1 {
                Some("Repeated Theme".into())
            } else {
                None
            },
            double_bar: false,
            bar_ids: vec![i as i32],
            repeat_start: i == 1,
            repeat_end: if i == 3 { Some(2) } else { None },
            alternate_ending: match i {
                3 => 1,
                4 => 2,
                _ => 0,
            },
            direction: None,
            key: None,
            extended_properties: vec![],
            origin: None,
        })
        .collect();

    // Manual navigation is purely linear across written score bars:
    let mut cur = 0;
    // Step forward 1 by 1 through repeat start, body, endings, to end
    for expected in 1..=5 {
        cur = move_bar(&doc, cur, 1);
        assert_eq!(cur, expected);
    }
    // Clamps at bar 5
    assert_eq!(move_bar(&doc, cur, 1), 5);

    // Step backward 1 by 1
    for expected in (0..=4).rev() {
        cur = move_bar(&doc, cur, -1);
        assert_eq!(cur, expected);
    }
    // Clamps at bar 0
    assert_eq!(move_bar(&doc, cur, -1), 0);

    // Direct jump across repeat boundaries lands exactly on target bar
    assert_eq!(jump_to_bar(&doc, 4), 3); // Alternate ending 1
    assert_eq!(jump_to_bar(&doc, 5), 4); // Alternate ending 2

    // Section jumping into the repeated theme
    assert_eq!(next_section(&doc, 0), 1);
    assert_eq!(prev_section(&doc, 4), 1);
}

#[test]
fn adjust_viewport_turns_whole_pages_around_the_cursor() {
    let visible = 4;

    // Zero visible bars defaults to cursor.
    assert_eq!(adjust_viewport(5, 0, 0), 5);

    // Cursor inside window [0, 4) -> viewport remains 0.
    assert_eq!(adjust_viewport(0, 0, visible), 0);
    assert_eq!(adjust_viewport(1, 0, visible), 0);
    assert_eq!(adjust_viewport(3, 0, visible), 0);

    // Stepping one bar past the page turns a whole page, so the systems on
    // screen keep their bars instead of every one of them shifting left.
    assert_eq!(adjust_viewport(4, 0, visible), 4);
    assert_eq!(adjust_viewport(7, 4, visible), 4);
    assert_eq!(adjust_viewport(8, 4, visible), 8);

    // A long jump lands on the page that contains the cursor.
    assert_eq!(adjust_viewport(10, 0, visible), 8);
    assert_eq!(adjust_viewport(10, 1, visible), 9);

    // Stepping back before the page start turns back a whole page.
    assert_eq!(adjust_viewport(7, 8, visible), 4);
    assert_eq!(adjust_viewport(0, 8, visible), 0);
    assert_eq!(adjust_viewport(0, 6, visible), 0);
}

#[test]
fn adjust_viewport_keeps_the_cursor_inside_the_page_it_returns() {
    let visible = 5;
    for start in [0usize, 3, 5, 17] {
        for cursor in 0usize..40 {
            let page = adjust_viewport(cursor, start, visible);
            assert!(
                page <= cursor && cursor < page + visible,
                "cursor {cursor} fell outside page {page} (start {start})"
            );
        }
    }
}
