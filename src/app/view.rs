//! Builds the UI view model ([`Screen`]) from app state and player phase.
//!
//! This is where playback facts become plain display values: the transport
//! badge from the [`PlayerPhase`], elapsed and total time from the timeline,
//! the beat from the playhead and the bar's meter. The UI never sees
//! `playback` types.

use crate::app::AppState;
use crate::playback::player::PlayerPhase;
use crate::ui::header::Header;
use crate::ui::screen::Screen;
use crate::ui::transport::{StatusLine, TransportBar, TransportState};

/// Default meter when a bar index is out of range.
const FALLBACK_METER: (u32, u32) = (4, 4);

fn transport_state<'a>(state: &AppState, phase: &'a PlayerPhase) -> TransportState<'a> {
    match phase {
        PlayerPhase::Error(message) => TransportState::Error(message),
        PlayerPhase::Synthesizing if state.is_playing => TransportState::Synthesizing,
        PlayerPhase::Idle | PlayerPhase::Synthesizing | PlayerPhase::Ready { .. } => {
            if state.is_playing {
                TransportState::Playing
            } else if state.ended {
                TransportState::Ended
            } else {
                TransportState::Paused
            }
        }
    }
}

impl AppState {
    /// Bar whose tempo and meter the header shows: the playhead while
    /// playing, the cursor otherwise.
    fn display_bar(&self) -> usize {
        match self.playhead {
            Some(head) if self.is_playing => head.bar,
            Some(_) | None => self.cursor_bar,
        }
    }

    fn meter_at(&self, bar: usize) -> (u32, u32) {
        self.doc
            .master_bars
            .get(bar)
            .map_or(FALLBACK_METER, |master| master.time)
    }

    fn tempo_at(&self, bar: usize) -> Option<f64> {
        self.doc
            .tempo_map
            .iter()
            .rfind(|change| change.at_bar <= bar)
            .map(|change| change.bpm)
    }

    /// Elapsed seconds: at the playhead when audio is positioned, else at the
    /// start of the cursor bar.
    fn elapsed_seconds(&self) -> f64 {
        let Some(timeline) = &self.timeline else {
            return 0.0;
        };
        let rate = f64::from(timeline.sample_rate().max(1));
        let frame = match (self.playback_frame, self.ended) {
            (_, true) => timeline.total_samples(),
            (Some(frame), false) => frame,
            (None, false) => timeline.sample_at_source_bar(self.cursor_bar).unwrap_or(0),
        };
        frame as f64 / rate
    }

    fn total_seconds(&self) -> Option<f64> {
        self.timeline.as_ref().map(|timeline| {
            timeline.total_samples() as f64 / f64::from(timeline.sample_rate().max(1))
        })
    }

    /// Builds the frame's view model.
    #[must_use]
    pub fn screen<'a>(&'a self, phase: &'a PlayerPhase, fallback_title: &'a str) -> Screen<'a> {
        let bar = self.display_bar();
        let approximate = self.doc.tempo_map.is_empty();
        let track = self.doc.tracks.get(self.cursor_track);
        let header = Header {
            title: self.score_title(fallback_title),
            artist: self.doc.artist.trim(),
            key: self.key.as_ref(),
            tempo: self.tempo_at(bar),
            meter: self.meter_at(bar),
            total: self.total_seconds(),
            approximate,
            total_bars: self.total_bars(),
            track_name: self.current_track_name(),
            track_number: self.cursor_track.saturating_add(1),
            total_tracks: self.total_tracks(),
            track_color: track.and_then(|track| track.color),
            summary: self.summaries.get(self.cursor_track),
            muted: track.is_some_and(|track| track.mute),
            soloed: track.is_some_and(|track| track.solo),
            section: self.active_section(),
            bar: self.cursor_bar.saturating_add(1),
        };
        let beat = self
            .playhead
            .map(|head| {
                let beats = self.meter_at(head.bar).0;
                (head.beat(beats), beats)
            })
            .filter(|_| self.is_playing);
        let transport = TransportBar {
            state: transport_state(self, phase),
            rendering: matches!(phase, PlayerPhase::Ready { rendering: true }),
            elapsed: self.elapsed_seconds(),
            total: self.total_seconds(),
            approximate,
            bar: bar.saturating_add(1),
            total_bars: self.total_bars(),
            beat,
            loop_range: self.loop_range(),
            loop_pending: self.loop_start_bar.filter(|_| self.loop_end_bar.is_none()),
            follow: self.follow_playback,
            tick: self.tick,
        };
        let status = StatusLine {
            goto_input: self.goto_input.as_deref(),
            total_bars: self.total_bars(),
            message: self.message(),
        };
        Screen {
            doc: &self.doc,
            layout: self.layout_cache.get(self.cursor_track),
            header,
            summaries: &self.summaries,
            cursor_track: self.cursor_track,
            cursor_bar: self.cursor_bar,
            viewport_start_bar: self.viewport_start_bar,
            playing: self.is_playing,
            playhead: self.playhead,
            loop_range: self.loop_range(),
            loop_pending: self.loop_start_bar.filter(|_| self.loop_end_bar.is_none()),
            transport,
            status,
            show_help: self.show_help,
        }
    }
}

#[cfg(test)]
#[path = "view_test.rs"]
mod tests;
