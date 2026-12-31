//! Painting planned systems of a laid-out track into a ratatui buffer.
//!
//! Every column used here comes from [`tabslib::format::ascii`]: bar widths and
//! beat columns are the layout's, so a drawn system lines up with tabslib's
//! own `render_layout` output column for column. This module adds only colour,
//! the cursor-bar marking and the playhead.
//!
//! A system is drawn top down: the heading row (bar numbers, sections,
//! repeats, endings, meter and tempo changes), then one row per technique
//! annotation, then one row per staff line. Background emphasis is applied
//! afterwards, cursor bar first, then the sounding beat, then the playhead
//! column, so the narrower mark always wins.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use tabslib::format::ascii::{Annotation, BarLayout, TrackLayout};

use super::plan::SystemPlan;
use super::style;
use crate::ui::theme;

/// Which beat of which bar the audio is in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sounding {
    /// Position of the bar in [`TrackLayout::bars`].
    pub position: usize,
    /// Index of the beat within that bar.
    pub beat: usize,
    /// How far into the beat the audio is, in `[0, 1]`.
    pub progress: f64,
}

/// Everything the drawing pass needs beyond the layout itself.
pub struct Context<'a> {
    /// The cached track layout.
    pub layout: &'a TrackLayout,
    /// Position of the cursor bar in [`TrackLayout::bars`], when laid out.
    pub cursor: Option<usize>,
    /// Where the audio is, when it is positioned.
    pub sounding: Option<Sounding>,
    /// Whether audio is running, which is when the playhead column is drawn.
    pub playing: bool,
}

/// Where one bar of a system sits in the buffer.
struct BarColumns {
    /// Position in [`TrackLayout::bars`].
    position: usize,
    /// Buffer column the bar's content starts at.
    x: u16,
    /// Content columns, excluding the closing bar line.
    width: u16,
}

/// Writes `text` at `(x, y)`, clipped to `area`, and returns the next column.
fn put(buffer: &mut Buffer, area: Rect, x: u16, y: u16, text: &str, style: Style) -> u16 {
    if y < area.y || y >= area.bottom() || x >= area.right() {
        return x.saturating_add(u16::try_from(text.chars().count()).unwrap_or(u16::MAX));
    }
    let room = area.right().saturating_sub(x);
    let (next, _) = buffer.set_stringn(x, y, text, usize::from(room), style);
    next
}

/// Places the bars of `system` across `area`.
fn bar_columns(layout: &TrackLayout, area: Rect, system: &SystemPlan) -> Vec<BarColumns> {
    let gutter = u16::try_from(layout.label_width()).unwrap_or(0);
    let mut x = area.x.saturating_add(gutter).saturating_add(1);
    let mut columns = Vec::with_capacity(system.bars.len());
    for position in system.bars.clone() {
        let Some(bar) = layout.bars.get(position) else {
            continue;
        };
        let width = u16::try_from(bar.width).unwrap_or(u16::MAX);
        columns.push(BarColumns { position, x, width });
        x = x.saturating_add(width).saturating_add(1);
    }
    columns
}

/// The pieces of a bar heading, each with the style that names what it is.
fn heading(bar: &BarLayout, is_cursor: bool) -> Vec<(String, Style)> {
    let number = (bar.index.saturating_add(1)).to_string();
    let number_style = if is_cursor {
        theme::badge(theme::WARN)
    } else {
        theme::fg(theme::DIM)
    };
    let mut parts = vec![(number, number_style)];
    if bar.repeat_start {
        parts.push(("|:".to_string(), theme::bold(theme::LOOP)));
    }
    if !bar.alternate_endings.is_empty() {
        let endings = bar
            .alternate_endings
            .iter()
            .map(|ending| format!("{ending}."))
            .collect::<String>();
        parts.push((endings, theme::bold(theme::LOOP)));
    }
    if bar.time_changed {
        parts.push((
            format!("{}/{}", bar.time.0, bar.time.1),
            theme::bold(theme::ACCENT),
        ));
    }
    if let Some(tempo) = bar.tempo_change {
        parts.push((format!("q={}", tempo.bpm.round()), theme::fg(theme::OK)));
    }
    if let Some(section) = &bar.section {
        parts.push((format!("[{section}]"), theme::bold(theme::ACCENT)));
    }
    if let Some(direction) = &bar.direction {
        parts.push((direction.clone(), theme::bold(theme::ACCENT)));
    }
    if let Some(count) = bar.repeat_end {
        parts.push((format!(":|x{count}"), theme::bold(theme::LOOP)));
    }
    if bar.double_bar {
        parts.push(("||".to_string(), theme::fg(theme::TEXT)));
    }
    parts
}

/// Draws the heading row, letting a long heading run past its bar rather than
/// overwriting the next one.
fn draw_heading(
    buffer: &mut Buffer,
    area: Rect,
    context: &Context<'_>,
    columns: &[BarColumns],
    y: u16,
) {
    let mut cursor_x = area.x;
    for column in columns {
        let Some(bar) = context.layout.bars.get(column.position) else {
            continue;
        };
        let mut x = column.x.max(cursor_x);
        for (text, style) in heading(bar, context.cursor == Some(column.position)) {
            x = put(buffer, area, x, y, &text, style);
            x = x.saturating_add(1);
        }
        cursor_x = x;
    }
}

/// Fill characters for an annotation row: the mark at a beat, and what carries
/// it on to the next beat.
fn annotation_marks(kind: Annotation) -> (char, char) {
    match kind {
        Annotation::Vibrato => ('~', '~'),
        Annotation::PalmMute
        | Annotation::LetRing
        | Annotation::Tapped
        | Annotation::Accent
        | Annotation::Staccato
        | Annotation::Harmonic(_) => ('*', '-'),
    }
}

/// Draws one annotation row: its label in the gutter, then its marks.
fn draw_annotation(
    buffer: &mut Buffer,
    area: Rect,
    context: &Context<'_>,
    columns: &[BarColumns],
    kind: Annotation,
    y: u16,
) {
    let style = theme::fg(theme::ANNOTATION);
    put(buffer, area, area.x, y, kind.label(), style);
    let (mark, fill) = annotation_marks(kind);
    for column in columns {
        let Some(bar) = context.layout.bars.get(column.position) else {
            continue;
        };
        let mut content = vec![' '; bar.width];
        for (index, beat) in bar.beats.iter().enumerate() {
            if !beat.annotations.contains(&kind) {
                continue;
            }
            if let Some(slot) = content.get_mut(beat.column) {
                *slot = mark;
            }
            let continues = bar
                .beats
                .get(index.saturating_add(1))
                .is_some_and(|next| next.annotations.contains(&kind));
            if continues {
                for slot in content
                    .iter_mut()
                    .skip(beat.column.saturating_add(1))
                    .take(beat.width.saturating_sub(1))
                {
                    *slot = fill;
                }
            }
        }
        let text: String = content.into_iter().collect();
        put(buffer, area, column.x, y, &text, style);
    }
}

/// Draws one staff line: its label in the gutter, the bar lines, and the notes.
fn draw_staff(
    buffer: &mut Buffer,
    area: Rect,
    context: &Context<'_>,
    columns: &[BarColumns],
    line: usize,
    y: u16,
) {
    let layout = context.layout;
    let label = layout.labels.get(line).map(String::as_str).unwrap_or("");
    put(buffer, area, area.x, y, label, theme::fg(theme::DIM));

    let gutter = u16::try_from(layout.label_width()).unwrap_or(0);
    let opening = area.x.saturating_add(gutter);
    let is_cursor = |column: &BarColumns| context.cursor == Some(column.position);
    put(
        buffer,
        area,
        opening,
        y,
        "|",
        rule_style(columns.first().is_some_and(&is_cursor)),
    );

    for (index, column) in columns.iter().enumerate() {
        let Some(bar) = layout.bars.get(column.position) else {
            continue;
        };
        // A bar line belongs to both bars it separates, so it is highlighted
        // when either of them is the cursor bar.
        let touches_cursor =
            is_cursor(column) || columns.get(index.saturating_add(1)).is_some_and(&is_cursor);
        let dashes = "-".repeat(bar.width);
        put(buffer, area, column.x, y, &dashes, style::staff_style());
        for beat in &bar.beats {
            let Some(Some(cell)) = beat.cells.get(line) else {
                continue;
            };
            let at = column
                .x
                .saturating_add(u16::try_from(beat.column).unwrap_or(0));
            let next = put(buffer, area, at, y, &cell.text, style::cell_style(cell));
            if let Some(connector) = cell.connector {
                if cell.width() < beat.width {
                    let mark = connector.symbol().to_string();
                    put(buffer, area, next, y, &mark, style::connector_style());
                }
            }
        }
        let closing = column.x.saturating_add(column.width);
        put(buffer, area, closing, y, "|", rule_style(touches_cursor));
    }
}

fn rule_style(is_cursor: bool) -> Style {
    if is_cursor {
        style::cursor_rule_style()
    } else {
        style::staff_style()
    }
}

/// The rows one drawn system occupies.
struct Extent {
    /// First row of the system: its heading.
    top: u16,
    /// Rows from the heading to the last staff line.
    rows: u16,
    /// First staff row, past the heading and annotation rows.
    staff_top: u16,
    /// Staff rows, one per string or drum lane.
    staff_rows: u16,
}

/// Applies `style` to a rectangle clipped to `area`.
fn tint(buffer: &mut Buffer, area: Rect, x: u16, y: u16, width: u16, height: u16, style: Style) {
    let rect = Rect {
        x,
        y,
        width,
        height,
    }
    .intersection(area);
    if rect.width > 0 && rect.height > 0 {
        buffer.set_style(rect, style);
    }
}

/// Paints the cursor bar, the sounding beat and the playhead column.
fn emphasise(
    buffer: &mut Buffer,
    area: Rect,
    context: &Context<'_>,
    columns: &[BarColumns],
    extent: &Extent,
) {
    let Extent {
        top,
        rows,
        staff_top,
        staff_rows,
    } = *extent;
    for column in columns {
        if context.cursor == Some(column.position) {
            tint(
                buffer,
                area,
                column.x,
                top,
                column.width,
                rows,
                theme::bg(theme::CURSOR_BAR_BG),
            );
        }
    }
    let Some(sounding) = context.sounding else {
        return;
    };
    let Some(column) = columns
        .iter()
        .find(|column| column.position == sounding.position)
    else {
        return;
    };
    let Some(bar) = context.layout.bars.get(column.position) else {
        return;
    };
    let Some(beat) = bar.beats.get(sounding.beat) else {
        return;
    };
    let start = column
        .x
        .saturating_add(u16::try_from(beat.column).unwrap_or(0));
    let width = u16::try_from(beat.width).unwrap_or(1).max(1);
    tint(
        buffer,
        area,
        start,
        staff_top,
        width,
        staff_rows,
        theme::bg(theme::BEAT_BG),
    );
    if !context.playing {
        return;
    }
    let advance = offset_in(beat.width, sounding.progress);
    tint(
        buffer,
        area,
        start.saturating_add(advance),
        staff_top,
        1,
        staff_rows,
        theme::bg(theme::PLAYHEAD_BG),
    );
}

/// Column inside a beat the playhead has reached, clamped to the beat.
fn offset_in(width: usize, progress: f64) -> u16 {
    let last = u16::try_from(width.saturating_sub(1)).unwrap_or(0);
    if !progress.is_finite() || progress <= 0.0 {
        return 0;
    }
    let scaled = (progress * f64::from(last.saturating_add(1))).floor();
    if scaled >= f64::from(last) {
        return last;
    }
    // Bounded above by `last` and below by zero, so this never truncates.
    scaled as u16
}

/// Draws the planned systems into `area`, returning the first unused row.
pub fn systems(
    buffer: &mut Buffer,
    area: Rect,
    context: &Context<'_>,
    plans: &[SystemPlan],
) -> u16 {
    let mut y = area.y;
    for (index, plan) in plans.iter().enumerate() {
        if index > 0 {
            y = y.saturating_add(1);
        }
        if y >= area.bottom() {
            break;
        }
        let columns = bar_columns(context.layout, area, plan);
        let top = y;
        draw_heading(buffer, area, context, &columns, y);
        y = y.saturating_add(1);
        for kind in &plan.annotations {
            draw_annotation(buffer, area, context, &columns, *kind, y);
            y = y.saturating_add(1);
        }
        let staff_top = y;
        for line in 0..context.layout.lines.len() {
            draw_staff(buffer, area, context, &columns, line, y);
            y = y.saturating_add(1);
        }
        let extent = Extent {
            top,
            rows: y.saturating_sub(top),
            staff_top,
            staff_rows: y.saturating_sub(staff_top),
        };
        emphasise(buffer, area, context, &columns, &extent);
    }
    y
}

#[cfg(test)]
#[path = "draw_test.rs"]
mod tests;
