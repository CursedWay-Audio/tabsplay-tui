//! Pure cursor navigation routines over a score document.
//!
//! Moving the cursor is a pure, in-memory operation that never blocks on
//! audio synthesis or I/O. All functions clamp positions within valid score
//! and track boundaries.

use tabslib::Document;

/// Clamps a bar index within the score's master bar bounds `[0, len - 1]`.
///
/// Returns `0` if the document contains no master bars.
#[must_use]
pub fn clamp_bar(doc: &Document, bar: usize) -> usize {
    if doc.master_bars.is_empty() {
        0
    } else {
        bar.min(doc.master_bars.len().saturating_sub(1))
    }
}

/// Clamps a track index within the score's track bounds `[0, len - 1]`.
///
/// Returns `0` if the document contains no tracks.
#[must_use]
pub fn clamp_track(doc: &Document, track: usize) -> usize {
    if doc.tracks.is_empty() {
        0
    } else {
        track.min(doc.tracks.len().saturating_sub(1))
    }
}

/// Moves the cursor by `delta` bars, clamping to `[0, total_bars - 1]`.
#[must_use]
pub fn move_bar(doc: &Document, current_bar: usize, delta: isize) -> usize {
    if doc.master_bars.is_empty() {
        return 0;
    }
    let max_bar = doc.master_bars.len().saturating_sub(1);
    if delta >= 0 {
        let step = usize::try_from(delta).unwrap_or(0);
        current_bar.saturating_add(step).min(max_bar)
    } else {
        let step = usize::try_from(-delta).unwrap_or(0);
        current_bar.saturating_sub(step)
    }
}

/// Moves the cursor by `delta` tracks, clamping to `[0, total_tracks - 1]`.
#[must_use]
pub fn move_track(doc: &Document, current_track: usize, delta: isize) -> usize {
    if doc.tracks.is_empty() {
        return 0;
    }
    let max_track = doc.tracks.len().saturating_sub(1);
    if delta >= 0 {
        let step = usize::try_from(delta).unwrap_or(0);
        current_track.saturating_add(step).min(max_track)
    } else {
        let step = usize::try_from(-delta).unwrap_or(0);
        current_track.saturating_sub(step)
    }
}

/// Advances to the next section marker strictly after `current_bar`.
///
/// Returns `current_bar` if no section marker exists after `current_bar`.
#[must_use]
pub fn next_section(doc: &Document, current_bar: usize) -> usize {
    if doc.master_bars.is_empty() {
        return 0;
    }
    let current = clamp_bar(doc, current_bar);
    doc.master_bars
        .iter()
        .enumerate()
        .skip(current.saturating_add(1))
        .find(|(_, mb)| mb.section.is_some())
        .map_or(current, |(idx, _)| idx)
}

/// Returns the previous section marker relative to `current_bar`.
///
/// If `current_bar` is strictly past the start of its active section, jumps to
/// the start of that active section. If `current_bar` is already at the section
/// start, jumps to the preceding section marker. If no earlier section marker
/// exists, jumps to bar `0`.
#[must_use]
pub fn prev_section(doc: &Document, current_bar: usize) -> usize {
    if doc.master_bars.is_empty() {
        return 0;
    }
    let current = clamp_bar(doc, current_bar);

    // Find the section that begins at or before `current`.
    let current_section_start = doc
        .master_bars
        .iter()
        .take(current.saturating_add(1))
        .rposition(|mb| mb.section.is_some());

    match current_section_start {
        Some(sec_start) if current > sec_start => sec_start,
        Some(sec_start) if sec_start > 0 => doc
            .master_bars
            .iter()
            .take(sec_start)
            .rposition(|mb| mb.section.is_some())
            .unwrap_or(0),
        _ => 0,
    }
}

/// Jumps directly to a 1-based bar number, clamping to score boundaries.
///
/// Bar `1` maps to 0-based index `0`. Bar `0` is clamped to index `0`.
#[must_use]
pub fn jump_to_bar(doc: &Document, bar_1_based: usize) -> usize {
    if doc.master_bars.is_empty() {
        return 0;
    }
    let target_0_based = bar_1_based.saturating_sub(1);
    clamp_bar(doc, target_0_based)
}

/// Adjusts the viewport start bar so that `cursor_bar` remains visible within
/// the window `[viewport_start, viewport_start + visible_bars)`.
///
/// The window moves in whole pages rather than one bar at a time: the tab pane
/// shows several stacked systems, and shifting it by a single bar would reflow
/// every system on the screen on each key press. Stepping off the end of the
/// page turns to the next page, so the systems around the cursor stay put while
/// it moves across them.
#[must_use]
pub fn adjust_viewport(cursor_bar: usize, viewport_start: usize, visible_bars: usize) -> usize {
    if visible_bars == 0 {
        return cursor_bar;
    }
    if cursor_bar < viewport_start {
        let behind = viewport_start.saturating_sub(cursor_bar);
        let pages = behind.div_ceil(visible_bars);
        return viewport_start.saturating_sub(pages.saturating_mul(visible_bars));
    }
    let ahead = cursor_bar.saturating_sub(viewport_start);
    if ahead < visible_bars {
        return viewport_start;
    }
    viewport_start.saturating_add((ahead / visible_bars).saturating_mul(visible_bars))
}

#[cfg(test)]
#[path = "navigation_test.rs"]
mod tests;
