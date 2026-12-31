//! The tablature pane: stacked systems of the active track, in colour.
//!
//! All layout comes from [`tabslib::format::ascii::layout_track`]; this module
//! decides only what is on screen and how it is coloured. [`LayoutCache`] holds
//! one laid-out track so a frame never re-lays out the score: it is rebuilt
//! when the track, the document or its revision changes, and nothing else.
//! [`visible_bars`] measures the bar window on that same cached layout, using
//! the same packing the drawing pass uses, so the app's viewport and what is
//! drawn cannot disagree.
//!
//! [`TabView`] draws as many systems as fit the pane, starting at the viewport
//! bar: a heading row with bar numbers, sections, repeats, alternate endings
//! and meter or tempo changes; technique annotation rows; and one staff row per
//! string or drum lane, labelled with tuning note names. The cursor bar is
//! marked, notes are coloured by technique, and [`TabView::playhead`] marks the
//! sounding beat and, while audio runs, the column it has reached.

mod draw;
mod plan;
mod style;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph, Widget};
use tabslib::Document;
use tabslib::format::ascii::{self, LayoutOptions, TrackLayout};
use tabslib::inspect::Fraction;

use super::Playhead;
use super::theme;

/// Subdivisions of a whole note used to turn a playhead fraction into an exact
/// onset. 3840 covers every rhythm tabslib writes, tuplets included.
const TICKS_PER_WHOLE: u64 = 3840;

/// Spacing for a terminal pane.
///
/// Proportional, so a quarter note reads twice as wide as an eighth, but with a
/// tighter ratio cap than tabslib's default. A bar's spacing unit follows its
/// shortest beat, so a single very short note stretches every other beat of
/// that bar by the cap; on a terminal that costs whole bars off the right edge.
/// Four units still separates a quarter from a sixteenth.
fn layout_options() -> LayoutOptions {
    LayoutOptions {
        max_ratio: 4,
        ..LayoutOptions::default()
    }
}

/// One laid-out track, kept across frames.
///
/// Laying out a long score costs milliseconds; doing it per frame would make
/// drawing scale with the score rather than with what is visible. The key is
/// the track, a cheap document fingerprint and a caller-supplied revision, so
/// a reload, a track change or a mute rebuilds and nothing else does.
#[derive(Debug, Default)]
pub struct LayoutCache {
    key: Option<(usize, usize, usize, u64)>,
    layout: Option<TrackLayout>,
    error: Option<String>,
}

impl LayoutCache {
    /// Returns the layout for `track`, building it if the key changed.
    ///
    /// A layout failure is kept for [`LayoutCache::take_error`] rather than
    /// dropped, and reported once per rebuild.
    pub fn ensure(&mut self, doc: &Document, track: usize, revision: u64) -> Option<&TrackLayout> {
        let key = (track, doc.tracks.len(), doc.master_bars.len(), revision);
        if self.key != Some(key) {
            self.key = Some(key);
            self.error = None;
            self.layout = match doc.master_bars.len().checked_sub(1) {
                None => None,
                Some(last) => match ascii::layout_track(doc, track, 0, last, &layout_options()) {
                    Ok(layout) => Some(layout),
                    Err(error) => {
                        self.error = Some(format!("cannot lay out this track: {error}"));
                        None
                    }
                },
            };
        }
        self.layout.as_ref()
    }

    /// The cached layout for `track`, without building one.
    #[must_use]
    pub fn get(&self, track: usize) -> Option<&TrackLayout> {
        self.key
            .filter(|(cached, _, _, _)| *cached == track)
            .and(self.layout.as_ref())
    }

    /// Takes the failure from the last rebuild, so it is reported once.
    pub fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }
}

/// Bars that fit a `width` by `height` tab pane starting at `start_bar`.
///
/// Measured with the same packing [`TabView`] draws with, so the app's window
/// is exactly what the pane shows. At least one bar is always reported.
#[must_use]
pub fn visible_bars(layout: &TrackLayout, start_bar: usize, width: u16, height: u16) -> usize {
    let Some(start) = layout.position_of(start_bar) else {
        return 1;
    };
    plan::bars_shown(&plan::plan_systems(layout, start, width, height))
}

/// Exact onset of a playhead fraction inside a bar, in whole notes.
fn onset_of(fraction: f64, capacity: Fraction) -> Fraction {
    let ticks = if !fraction.is_finite() || fraction <= 0.0 {
        0
    } else {
        let scaled = (fraction * f64_of(TICKS_PER_WHOLE)).round();
        if scaled >= f64_of(TICKS_PER_WHOLE) {
            TICKS_PER_WHOLE
        } else {
            // Clamped to `0..=TICKS_PER_WHOLE` above, so this never truncates.
            scaled as u64
        }
    };
    Fraction::new(
        ticks.saturating_mul(capacity.numerator),
        TICKS_PER_WHOLE.saturating_mul(capacity.denominator.max(1)),
    )
}

/// A fraction as a float, for progress ratios only.
fn f64_of(value: u64) -> f64 {
    // Values here are bar subdivisions, far inside f64's exact integer range.
    value as f64
}

fn ratio(value: Fraction) -> f64 {
    f64_of(value.numerator) / f64_of(value.denominator.max(1))
}

/// Where the audio is, as a bar position, beat and progress into that beat.
fn sounding(layout: &TrackLayout, head: Playhead) -> Option<draw::Sounding> {
    let position = layout.position_of(head.bar)?;
    let bar = layout.bars.get(position)?;
    let onset = onset_of(head.fraction(), bar.capacity);
    let beat = ascii::beat_at(bar, onset).or_else(|| bar.beats.len().checked_sub(1))?;
    let found = bar.beats.get(beat)?;
    let span = ratio(found.duration);
    let progress = if span > 0.0 {
        ((ratio(onset) - ratio(found.onset)) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some(draw::Sounding {
        position,
        beat,
        progress,
    })
}

/// Ratatui widget that draws the active track from a cached layout.
pub struct TabView<'a> {
    doc: &'a Document,
    layout: Option<&'a TrackLayout>,
    track: usize,
    start_bar: usize,
    cursor_bar: usize,
    playhead: Option<Playhead>,
    playing: bool,
}

impl<'a> TabView<'a> {
    /// Creates a tab view over `layout`, starting at `start_bar`.
    #[must_use]
    pub fn new(
        doc: &'a Document,
        layout: Option<&'a TrackLayout>,
        track: usize,
        start_bar: usize,
        cursor_bar: usize,
    ) -> Self {
        Self {
            doc,
            layout,
            track,
            start_bar,
            cursor_bar,
            playhead: None,
            playing: false,
        }
    }

    /// Sets the playback position to draw; `None` while nothing is positioned.
    ///
    /// The bar is a source master-bar index (repeats already resolved), and
    /// [`Playhead::fraction`] gives the position inside it.
    #[must_use]
    pub fn playhead(mut self, playhead: Option<Playhead>) -> Self {
        self.playhead = playhead;
        self
    }

    /// Marks audio as running, which is when the playhead column is drawn.
    #[must_use]
    pub fn playing(mut self, playing: bool) -> Self {
        self.playing = playing;
        self
    }

    fn block(&self, window: Option<(usize, usize)>) -> Block<'static> {
        let track = self.doc.tracks.get(self.track);
        let color = theme::track_color(track.and_then(|track| track.color));
        let name = track.map_or("Tab", |track| track.name.as_str());
        let total = self.doc.master_bars.len();
        let title = match window {
            Some((start, end)) => format!(
                " bars {}{}{} of {total} ",
                start.saturating_add(1),
                theme::DASH,
                end.saturating_add(1)
            ),
            None => " no bars ".to_string(),
        };
        Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(theme::fg(theme::DIM))
            .title(Span::styled(format!(" {name} "), theme::bold(color)))
            .title(Line::from(Span::styled(title, theme::fg(theme::DIM))).right_aligned())
    }

    fn empty(self, message: &str, area: Rect, buffer: &mut Buffer) {
        Paragraph::new(Span::styled(message.to_string(), theme::fg(theme::DIM)))
            .block(self.block(None))
            .render(area, buffer);
    }
}

impl Widget for TabView<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let inner = Block::bordered().inner(area);
        let Some(layout) = self.layout else {
            self.empty("No bars to display", area, buffer);
            return;
        };
        let Some(start) = layout.position_of(self.start_bar).or(Some(0)) else {
            self.empty("No bars to display", area, buffer);
            return;
        };
        let plans = plan::plan_systems(layout, start, inner.width, inner.height);
        let window = plans.first().zip(plans.last()).and_then(|(first, last)| {
            let from = layout.bars.get(first.bars.start)?;
            let to = layout.bars.get(last.bars.end.saturating_sub(1))?;
            Some((from.index, to.index))
        });
        let context = draw::Context {
            layout,
            cursor: layout.position_of(self.cursor_bar),
            sounding: self.playhead.and_then(|head| sounding(layout, head)),
            playing: self.playing,
        };
        let block = self.block(window);
        block.render(area, buffer);
        draw::systems(buffer, inner, &context, &plans);
    }
}

#[cfg(test)]
#[path = "mod_test.rs"]
mod tests;
