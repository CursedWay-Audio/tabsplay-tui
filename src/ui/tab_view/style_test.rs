use super::*;

use tabslib::model::HarmonicKind;

fn cell(techniques: Vec<Technique>) -> Cell {
    Cell {
        text: "7".to_string(),
        fret: Some(7),
        pitch: Some(52),
        voice: 0,
        techniques,
        connector: None,
    }
}

#[test]
fn a_plainly_picked_note_reads_as_a_plain_note() {
    assert_eq!(cell_style(&cell(Vec::new())).fg, Some(theme::NOTE));
}

#[test]
fn notes_that_barely_sound_are_dimmed() {
    for technique in [Technique::Ghost, Technique::Dead, Technique::TieDestination] {
        assert_eq!(
            cell_style(&cell(vec![technique])).fg,
            Some(theme::NOTE_FAINT),
            "{technique:?} must read faint"
        );
    }
}

#[test]
fn bends_harmonics_and_taps_are_accented() {
    for technique in [
        Technique::Bend {
            origin: 0,
            middle: 50,
            dest: 100,
        },
        Technique::Harmonic {
            kind: HarmonicKind::Natural,
            fret: Some(12),
        },
        Technique::Tapped,
    ] {
        let style = cell_style(&cell(vec![technique]));
        assert_eq!(
            style.fg,
            Some(theme::NOTE_SHAPED),
            "{technique:?} must read as a shaped note"
        );
        assert!(style.add_modifier.contains(Modifier::BOLD));
    }
}

#[test]
fn palm_mutes_and_accents_read_apart_from_plain_notes() {
    assert_eq!(
        cell_style(&cell(vec![Technique::PalmMute])).fg,
        Some(theme::NOTE_MUTED)
    );
    assert_eq!(
        cell_style(&cell(vec![Technique::Accent])).fg,
        Some(theme::NOTE_ACCENT)
    );
    assert_eq!(
        cell_style(&cell(vec![Technique::HeavyAccent])).fg,
        Some(theme::NOTE_ACCENT)
    );
}

#[test]
fn a_ghosted_bend_still_reads_faint() {
    let ghosted = cell(vec![
        Technique::Bend {
            origin: 0,
            middle: 50,
            dest: 100,
        },
        Technique::Ghost,
    ]);

    assert_eq!(cell_style(&ghosted).fg, Some(theme::NOTE_FAINT));
}

#[test]
fn a_shaped_note_outranks_a_palm_mute_on_the_same_note() {
    let both = cell(vec![
        Technique::PalmMute,
        Technique::Harmonic {
            kind: HarmonicKind::Pinch,
            fret: None,
        },
    ]);

    assert_eq!(cell_style(&both).fg, Some(theme::NOTE_SHAPED));
}

#[test]
fn the_cursor_bar_line_stands_out_from_the_staff() {
    assert_ne!(cursor_rule_style().fg, staff_style().fg);
    assert_ne!(connector_style().fg, staff_style().fg);
}
