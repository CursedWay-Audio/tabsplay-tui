//! Per-score facts derived once at load for the header and track list.
//!
//! All analysis is tabslib's: `inspect::classify_track` for the instrument
//! kind, `pitch::preset_name_for_tuning` for tuning names and
//! `inspect::determine_key` when the file stores no key. This module only
//! turns the results into display strings. The pitch-name table is display
//! formatting (tabslib keeps its own private); it carries no music logic.

use tabslib::Document;
use tabslib::inspect::{MusicalMode, TrackKind};
use tabslib::model::KeySignature;

use crate::ui::{KeyLabel, TrackSummary};

/// Sharp-spelled pitch-class names, C = 0.
const PITCH_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Longest spelled-out custom tuning before falling back to a string count.
const MAX_SPELLED_TUNING: usize = 12;

/// Name of a MIDI pitch's pitch class.
fn pitch_name(pitch: i32) -> &'static str {
    usize::try_from(pitch.rem_euclid(12))
        .ok()
        .and_then(|index| PITCH_NAMES.get(index))
        .copied()
        .unwrap_or("?")
}

fn kind_label(kind: TrackKind) -> &'static str {
    match kind {
        TrackKind::Percussion => "Drums",
        TrackKind::Bass => "Bass",
        TrackKind::Empty => "Empty",
        TrackKind::Other => "Tab",
    }
}

/// Display name for a lowest-string-first tuning.
#[must_use]
pub fn tuning_label(tuning: &[i32]) -> String {
    if tuning.is_empty() || tuning.iter().all(|pitch| *pitch == 0) {
        return String::new();
    }
    if let Some(name) = tabslib::pitch::preset_name_for_tuning(tuning) {
        return name.to_string();
    }
    let spelled = tuning
        .iter()
        .map(|pitch| pitch_name(*pitch))
        .collect::<Vec<_>>()
        .join(" ");
    if spelled.len() <= MAX_SPELLED_TUNING {
        return spelled;
    }
    let lowest = tuning.iter().min().copied().unwrap_or(0);
    format!("{}-str low {}", tuning.len(), pitch_name(lowest))
}

/// Kind and tuning for every track, index-aligned with `doc.tracks`.
#[must_use]
pub fn track_summaries(doc: &Document) -> Vec<TrackSummary> {
    (0..doc.tracks.len())
        .map(|index| {
            let kind = tabslib::inspect::classify_track(doc, index)
                .map_or("?", |(kind, _)| kind_label(kind));
            let tuning = doc
                .tracks
                .get(index)
                .map_or_else(String::new, |track| tuning_label(&track.tuning));
            TrackSummary { kind, tuning }
        })
        .collect()
}

fn mode_label(mode: MusicalMode) -> &'static str {
    match mode {
        MusicalMode::Major => "major",
        MusicalMode::NaturalMinor => "minor",
        MusicalMode::Dorian => "Dorian",
        MusicalMode::Phrygian => "Phrygian",
        MusicalMode::Lydian => "Lydian",
        MusicalMode::Mixolydian => "Mixolydian",
        MusicalMode::Locrian => "Locrian",
        MusicalMode::HarmonicMinor => "harmonic minor",
        MusicalMode::PhrygianDominant => "Phrygian dominant",
    }
}

fn signature_text(key: KeySignature) -> String {
    let mode = if key.minor { "minor" } else { "major" };
    format!("{} {mode}", pitch_name(i32::from(key.tonic)))
}

/// The key stored in the file, else tabslib's estimate from the notes.
#[must_use]
pub fn key_label(doc: &Document) -> Option<KeyLabel> {
    if let Some(key) = doc.key {
        return Some(KeyLabel {
            text: signature_text(key),
            estimated: false,
        });
    }
    tabslib::inspect::determine_key(doc).map(|estimate| KeyLabel {
        text: format!(
            "{} {}",
            pitch_name(i32::from(estimate.key.tonic)),
            mode_label(estimate.mode)
        ),
        estimated: true,
    })
}

#[cfg(test)]
#[path = "summary_test.rs"]
mod tests;
