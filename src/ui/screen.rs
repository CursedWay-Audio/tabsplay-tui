//! Whole-screen layout and drawing from one view model.
//!
//! [`layout`] splits the terminal into header, song map, tab view, optional
//! track list, transport bar and status line, degrading on small terminals:
//! the track list sits below the tab (keeping the tab's full width), moves
//! beside it when the terminal is too short but wide, and hides otherwise; the
//! song map and second header row drop out when short. [`draw`]
//! renders a [`Screen`] into those areas. Nothing here mutates app state; the
//! caller reads [`Areas::tab`] to refresh the cached layout and the bar window
//! before drawing.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use tabslib::Document;
use tabslib::format::ascii::TrackLayout;

use super::header::Header;
use super::help::HelpOverlay;
use super::song_map::SongMap;
use super::tab_view::TabView;
use super::track_list::TrackList;
use super::transport::{StatusLine, TransportBar};
use super::{Playhead, TrackSummary};

/// Terminal width from which a short terminal puts the track list beside the tab.
pub const SIDE_PANEL_MIN_WIDTH: u16 = 110;
/// Width of the track list when beside the tab.
pub const SIDE_PANEL_WIDTH: u16 = 46;
/// Height below which the song map is dropped.
const MAP_MIN_HEIGHT: u16 = 16;
/// Height below which the header shows only its first row.
const FULL_HEADER_MIN_HEIGHT: u16 = 12;
/// Rows the tab view needs for a six-string track (strings, label, frame).
const TAB_MIN_ROWS: u16 = 9;

/// Screen regions produced by [`layout`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Areas {
    /// Header rows.
    pub header: Rect,
    /// Song map, when there is room.
    pub map: Option<Rect>,
    /// Tab view.
    pub tab: Rect,
    /// Track list, when shown and there is room.
    pub tracks: Option<Rect>,
    /// Transport bar.
    pub transport: Rect,
    /// Status line (hints, messages, goto prompt).
    pub status: Rect,
}

/// Splits `area` into screen regions.
#[must_use]
pub fn layout(area: Rect, show_tracks: bool, track_count: usize) -> Areas {
    let header_rows = if area.height >= FULL_HEADER_MIN_HEIGHT {
        2
    } else {
        1
    };
    let map_rows = if area.height >= MAP_MIN_HEIGHT { 2 } else { 0 };
    let [header, map, body, transport, status] = Layout::vertical([
        Constraint::Length(header_rows),
        Constraint::Length(map_rows),
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(area);
    let map = (map_rows > 0).then_some(map);

    let wanted = TrackList::wanted_height(track_count);
    let (tab, tracks) = if !show_tracks || track_count == 0 {
        (body, None)
    } else if body.height >= TAB_MIN_ROWS.saturating_add(3) {
        // Below the tab first: the tab keeps its full width (more bars).
        let panel = wanted.min(body.height.saturating_sub(TAB_MIN_ROWS));
        let [tab, below] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(panel)]).areas(body);
        (tab, Some(below))
    } else if area.width >= SIDE_PANEL_MIN_WIDTH {
        let [tab, side] =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(SIDE_PANEL_WIDTH)])
                .areas(body);
        let side_height = wanted.min(side.height);
        (
            tab,
            Some(Rect {
                height: side_height,
                ..side
            }),
        )
    } else {
        (body, None)
    };
    Areas {
        header,
        map,
        tab,
        tracks,
        transport,
        status,
    }
}

/// Everything drawn in one frame.
pub struct Screen<'a> {
    /// Loaded score.
    pub doc: &'a Document,
    /// Cached layout of the active track, when one could be built.
    pub layout: Option<&'a TrackLayout>,
    /// Header row contents.
    pub header: Header<'a>,
    /// Per-track facts.
    pub summaries: &'a [TrackSummary],
    /// Zero-based focused track.
    pub cursor_track: usize,
    /// Zero-based cursor bar.
    pub cursor_bar: usize,
    /// First bar of the tab window.
    pub viewport_start_bar: usize,
    /// Whether audio is running, which is when the playhead column is drawn.
    pub playing: bool,
    /// Playback position, when audio is positioned.
    pub playhead: Option<Playhead>,
    /// Inclusive loop range.
    pub loop_range: Option<(usize, usize)>,
    /// Loop start waiting for its end.
    pub loop_pending: Option<usize>,
    /// Transport row contents.
    pub transport: TransportBar<'a>,
    /// Status row contents.
    pub status: StatusLine<'a>,
    /// Whether the help overlay is open.
    pub show_help: bool,
}

/// Draws `screen` into `areas` (from [`layout`] over `frame.area()`).
pub fn draw(frame: &mut Frame<'_>, areas: &Areas, screen: Screen<'_>) {
    frame.render_widget(screen.header, areas.header);
    if let Some(map) = areas.map {
        frame.render_widget(
            SongMap {
                doc: screen.doc,
                cursor_bar: screen.cursor_bar,
                playhead: screen.playhead,
                loop_range: screen.loop_range,
                loop_pending: screen.loop_pending,
            },
            map,
        );
    }
    frame.render_widget(
        TabView::new(
            screen.doc,
            screen.layout,
            screen.cursor_track,
            screen.viewport_start_bar,
            screen.cursor_bar,
        )
        .playhead(screen.playhead)
        .playing(screen.playing),
        areas.tab,
    );
    if let Some(tracks) = areas.tracks {
        frame.render_widget(
            TrackList {
                doc: screen.doc,
                summaries: screen.summaries,
                focused: screen.cursor_track,
            },
            tracks,
        );
    }
    frame.render_widget(screen.transport, areas.transport);
    frame.render_widget(screen.status, areas.status);
    if screen.show_help {
        let area = frame.area();
        frame.render_widget(HelpOverlay, HelpOverlay::area(area));
    }
}

#[cfg(test)]
#[path = "screen_test.rs"]
mod tests;
