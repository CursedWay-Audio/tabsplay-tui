use super::*;

use tabslib::fixtures;

#[test]
fn tuning_label_names_presets_spells_short_custom_and_counts_long() {
    assert_eq!(tuning_label(&[36, 43, 48, 53, 57, 62]), "Drop C");
    assert_eq!(tuning_label(&[25, 30, 35, 40]), "C# F# B E");
    assert_eq!(tuning_label(&[32, 39, 44, 49, 53, 58, 63]), "7-str low G#");
    assert_eq!(
        tuning_label(&[0, 0, 0, 0, 0, 0]),
        "",
        "percussion has no tuning"
    );
    assert_eq!(tuning_label(&[]), "");
}

#[test]
fn track_summaries_classify_each_track() {
    let mut doc = fixtures::repeated_frets();
    doc.tracks.extend(fixtures::bass_line().tracks);
    doc.tracks.extend(fixtures::drum_patterns().tracks);

    let summaries = track_summaries(&doc);

    assert_eq!(summaries.len(), 3);
    assert_eq!(summaries[0].kind, "Tab");
    assert_eq!(summaries[0].tuning, "E Standard");
    assert_eq!(summaries[1].tuning, "4-String Bass Standard");
    assert_eq!(summaries[2].tuning, "");
}

#[test]
fn stored_key_wins_over_the_estimate() {
    let mut doc = fixtures::scale_run();
    doc.key = Some(KeySignature {
        tonic: 1,
        minor: true,
        accidentals: None,
    });

    let label = key_label(&doc).expect("key");

    assert_eq!(label.text, "C# minor");
    assert!(!label.estimated);
}

#[test]
fn missing_key_is_estimated_and_flagged() {
    let doc = fixtures::scale_run();

    let label = key_label(&doc).expect("pitched notes give an estimate");

    assert!(label.estimated);
    assert!(!label.text.is_empty());
}
