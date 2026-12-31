//! Which systems of a laid-out track fit the tab area, and how tall each is.
//!
//! Planning is the one place that decides what the tab view shows. It packs
//! bars into systems exactly as [`tabslib::format::ascii::wrap`] does, but
//! starting at the viewport's first bar and stopping when the rows run out, so
//! the drawing pass and the app's `visible_bars` agree by construction.
//!
//! A system is one header row, one row per technique annotation present in it,
//! and one row per staff line. Systems are separated by a blank row.

use std::ops::Range;

use tabslib::format::ascii::{Annotation, TrackLayout};
use tabslib::model::HarmonicKind;

/// Top-to-bottom order of annotation rows, matching tabslib's reference
/// renderer so a terminal system lines up with `render_layout` output.
const ROW_ORDER: [Annotation; 12] = [
    Annotation::PalmMute,
    Annotation::LetRing,
    Annotation::Vibrato,
    Annotation::Tapped,
    Annotation::Harmonic(HarmonicKind::Natural),
    Annotation::Harmonic(HarmonicKind::Artificial),
    Annotation::Harmonic(HarmonicKind::Pinch),
    Annotation::Harmonic(HarmonicKind::Tap),
    Annotation::Harmonic(HarmonicKind::Semi),
    Annotation::Harmonic(HarmonicKind::Feedback),
    Annotation::Accent,
    Annotation::Staccato,
];

/// One system of bars placed in the tab area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemPlan {
    /// Bars of the system, as indices into [`TrackLayout::bars`].
    pub bars: Range<usize>,
    /// Annotation rows this system needs, top row first.
    pub annotations: Vec<Annotation>,
    /// Rows the system occupies: header, annotations and staff lines.
    pub rows: u16,
}

/// Annotation rows a bar range needs, in [`ROW_ORDER`].
fn annotations_in(layout: &TrackLayout, bars: Range<usize>) -> Vec<Annotation> {
    let bars = layout.bars.get(bars).unwrap_or(&[]);
    ROW_ORDER
        .into_iter()
        .filter(|kind| {
            bars.iter()
                .flat_map(|bar| bar.beats.iter())
                .any(|beat| beat.annotations.contains(kind))
        })
        .collect()
}

/// Packs bars from `start` into systems of at most `width` columns, keeping as
/// many as fit `height` rows.
///
/// The first system is always planned, even when it is taller or wider than the
/// area: a clipped staff is more useful than an empty pane, and it keeps
/// `visible_bars` at one rather than zero on a very small terminal.
#[must_use]
pub fn plan_systems(
    layout: &TrackLayout,
    start: usize,
    width: u16,
    height: u16,
) -> Vec<SystemPlan> {
    let mut systems = Vec::new();
    if layout.bars.is_empty() || width == 0 || height == 0 || start >= layout.bars.len() {
        return systems;
    }
    let columns = usize::from(width);
    let base = layout.label_width().saturating_add(1);
    let staff_rows = layout.lines.len();
    let mut used_rows: u16 = 0;
    let mut index = start;

    while index < layout.bars.len() {
        let mut end = index;
        let mut used = base;
        while let Some(bar) = layout.bars.get(end) {
            let needed = bar.width.saturating_add(1);
            if end > index && used.saturating_add(needed) > columns {
                break;
            }
            used = used.saturating_add(needed);
            end = end.saturating_add(1);
        }
        let mut annotations = annotations_in(layout, index..end);
        // On a pane too short for a whole system, annotation rows are the first
        // thing to go: losing a PM row costs a hint, losing a staff line costs
        // notes. Later systems keep theirs or are left out entirely, so the
        // rows never differ between two systems on the same screen.
        if systems.is_empty() {
            let staff_and_heading = staff_rows.saturating_add(1);
            annotations.truncate(usize::from(height).saturating_sub(staff_and_heading));
        }
        let rows = u16::try_from(
            1usize
                .saturating_add(annotations.len())
                .saturating_add(staff_rows),
        )
        .unwrap_or(u16::MAX);
        let separator = u16::from(!systems.is_empty());
        let wanted = used_rows.saturating_add(separator).saturating_add(rows);
        if !systems.is_empty() && wanted > height {
            break;
        }
        systems.push(SystemPlan {
            bars: index..end,
            annotations,
            rows,
        });
        used_rows = wanted;
        index = end;
        if used_rows >= height {
            break;
        }
    }
    systems
}

/// Bars the planned systems cover, at least one while the track has bars.
#[must_use]
pub fn bars_shown(systems: &[SystemPlan]) -> usize {
    systems
        .iter()
        .map(|system| system.bars.len())
        .sum::<usize>()
        .max(1)
}

#[cfg(test)]
#[path = "plan_test.rs"]
mod tests;
