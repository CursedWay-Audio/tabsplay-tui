//! UI-facing orchestration for synthesis runs, the timeline, and transport.
//!
//! [`PlayerRuntime`] never blocks: it starts a [`RenderStream`], forwards its
//! chunks to the engine thread as they arrive, and sends transport commands.
//! It reports its [`PlayerPhase`] and the [`PlaybackPosition`] (the bar
//! occurrence being heard and the offset inside it) for the UI to show. A
//! failure is kept as an error the UI displays until a later action succeeds;
//! nothing is dropped silently.
//!
//! Audio always starts at the frame the listener asked for. Play starts a run
//! at the cursor bar, a seek starts one at the target bar, and a mixer change
//! starts one at the frame being heard, so a mute takes effect where the
//! playhead is instead of after re-rendering the song. The engine plays each
//! run as it arrives, which is why none of these wait for synthesis to
//! finish.

use std::path::PathBuf;

use super::engine::{AudioEngine, PlaybackMsg};
use super::render_stream::{
    CHANNELS, RenderError, RenderStream, RenderUpdate, SAMPLE_RATE, resolve_soundfont,
};
use super::timeline::Timeline;
use tabslib::Document;

/// Polls a seek target is trusted over a lagging engine counter.
const SEEK_GRACE_POLLS: u8 = 10;

/// Coarse state of the audio side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerPhase {
    /// Nothing rendered yet and nothing requested.
    Idle,
    /// A run has started and has not produced any audio yet.
    Synthesizing,
    /// Audio is playing or ready; `rendering` says whether the run is still
    /// filling in the rest of the song behind the playhead.
    Ready {
        /// Whether synthesis is still running.
        rendering: bool,
    },
    /// The last audio action failed; the text says why.
    Error(String),
}

/// Where playback is, in timeline terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaybackPosition {
    /// Zero-based index in the expanded playback order.
    pub playback_index: usize,
    /// Zero-based source master bar of that occurrence.
    pub source_bar: usize,
    /// First frame of the occurrence.
    pub bar_start: u64,
    /// One past the last frame of the occurrence.
    pub bar_end: u64,
    /// Current frame.
    pub frame: u64,
    /// Frames in the whole song.
    pub total_frames: u64,
    /// Frames per second.
    pub sample_rate: u32,
}

impl PlaybackPosition {
    /// Resolves `frame` against `timeline`; `None` past the end or when empty.
    #[must_use]
    pub fn at(timeline: &Timeline, frame: u64) -> Option<Self> {
        let index = timeline.bar_at_sample(frame)?;
        let occurrence = timeline.occurrence(index)?;
        Some(Self {
            playback_index: index,
            source_bar: occurrence.source_bar,
            bar_start: occurrence.sample_start,
            bar_end: occurrence.sample_end,
            frame,
            total_frames: timeline.total_samples(),
            sample_rate: timeline.sample_rate(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingSeek {
    frame: u64,
    polls_left: u8,
}

/// Picks the frame to report after a seek: the target until the engine's
/// counter lands within one second after it, or the grace period runs out.
fn reconcile(engine_frame: u64, pending: Option<PendingSeek>, sample_rate: u32) -> u64 {
    match pending {
        Some(seek)
            if seek.polls_left > 0
                && !(seek.frame..=seek.frame.saturating_add(u64::from(sample_rate)))
                    .contains(&engine_frame) =>
        {
            seek.frame
        }
        Some(_) | None => engine_frame,
    }
}

/// Non-blocking playback coordinator used by the event loop.
pub struct PlayerRuntime {
    soundfont: Option<PathBuf>,
    resolved_soundfont: Option<PathBuf>,
    render: Option<RenderStream>,
    engine: Option<AudioEngine>,
    timeline: Option<Timeline>,
    error: Option<String>,
    pending_seek: Option<PendingSeek>,
    heard_audio: bool,
}

impl PlayerRuntime {
    /// Creates a coordinator. SoundFont resolution is deferred until playback
    /// is requested so opening a score never requires an audio asset.
    #[must_use]
    pub fn new(soundfont: Option<PathBuf>) -> Self {
        Self {
            soundfont,
            resolved_soundfont: None,
            render: None,
            engine: None,
            timeline: None,
            error: None,
            pending_seek: None,
            heard_audio: false,
        }
    }

    /// Returns the coarse audio state for the transport badge.
    #[must_use]
    pub fn phase(&self) -> PlayerPhase {
        if let Some(error) = &self.error {
            return PlayerPhase::Error(error.clone());
        }
        match (self.heard_audio, &self.render) {
            (true, render) => PlayerPhase::Ready {
                rendering: render.is_some(),
            },
            (false, Some(_)) => PlayerPhase::Synthesizing,
            (false, None) => PlayerPhase::Idle,
        }
    }

    /// Starts audio at the cursor, or sends play/pause to a running engine.
    pub fn toggle(&mut self, doc: &Document, playing: bool, cursor_bar: usize) {
        self.error = None;
        if !playing {
            self.send(PlaybackMsg::Pause);
            return;
        }
        if self.render.is_none() && !self.heard_audio {
            let frame = self
                .timeline_for(doc)
                .and_then(|timeline| timeline.sample_at_source_bar(cursor_bar))
                .unwrap_or(0);
            self.start_run(doc, frame);
        }
        self.send(PlaybackMsg::Play);
    }

    /// Restarts synthesis after a mixer change, at the frame being heard.
    ///
    /// Before anything has played there is nothing to restart: the next run
    /// already reads the current mute and solo flags.
    pub fn reload(&mut self, doc: &Document) {
        if self.render.is_none() && !self.heard_audio {
            return;
        }
        let frame = self.current_frame();
        self.start_run(doc, frame);
    }

    /// Seeks to the first occurrence of a source bar, starting a run there.
    pub fn seek_bar(&mut self, doc: &Document, source_bar: usize) {
        let Some(frame) = self
            .timeline_for(doc)
            .and_then(|timeline| timeline.sample_at_source_bar(source_bar))
        else {
            return;
        };
        if self.render.is_none() && !self.heard_audio {
            return;
        }
        self.pending_seek = Some(PendingSeek {
            frame,
            polls_left: SEEK_GRACE_POLLS,
        });
        self.start_run(doc, frame);
    }

    /// Updates the engine loop range from source-bar indices.
    pub fn set_loop(&mut self, doc: &Document, range: Option<(usize, usize)>) {
        let Some(timeline) = self.timeline_for(doc) else {
            return;
        };
        let samples =
            range.and_then(|(start, end)| timeline.sample_range_for_source_bars(start, end));
        if self.engine.is_none() {
            return;
        }
        self.send(PlaybackMsg::SetLoopRange(samples));
        // A loop that starts before the run does has no audio to repeat, so
        // the run restarts at the top of the loop.
        if let Some((start, _)) = samples {
            let before_run = self
                .render
                .as_ref()
                .is_none_or(|render| start < render.start_frame());
            if before_run {
                self.start_run(doc, start);
            }
        }
    }

    /// Polls the synthesis worker and hands its audio to the engine.
    pub fn poll(&mut self, _doc: &Document) {
        if let Some(seek) = &mut self.pending_seek {
            seek.polls_left = seek.polls_left.saturating_sub(1);
        }
        let Some(render) = &self.render else {
            return;
        };
        let mut chunks = Vec::new();
        let mut finished = false;
        let mut failure = None;
        while let Some(update) = render.try_recv() {
            match update {
                RenderUpdate::Chunk(pcm) => chunks.push(pcm),
                RenderUpdate::Finished => {
                    finished = true;
                    break;
                }
                RenderUpdate::Failed(error) => {
                    failure = Some(render_error_text(&error));
                    break;
                }
            }
        }
        for pcm in chunks {
            self.heard_audio = true;
            self.send(PlaybackMsg::Append(pcm));
        }
        if finished || failure.is_some() {
            self.render = None;
            self.send(PlaybackMsg::Finished);
        }
        if let Some(text) = failure {
            self.error = Some(text);
        }
    }

    /// Returns the playback position, if audio is loaded and not past the end.
    #[must_use]
    pub fn position(&self) -> Option<PlaybackPosition> {
        let timeline = self.timeline.as_ref()?;
        self.engine.as_ref()?;
        PlaybackPosition::at(timeline, self.current_frame())
    }

    /// Whether loaded audio has played through to its last frame.
    #[must_use]
    pub fn at_end(&self) -> bool {
        match (&self.engine, &self.timeline) {
            (Some(_), Some(timeline)) => {
                !timeline.is_empty() && self.current_frame() >= timeline.total_samples()
            }
            _ => false,
        }
    }

    fn current_frame(&self) -> u64 {
        let sample_rate = self
            .timeline
            .as_ref()
            .map_or(SAMPLE_RATE, Timeline::sample_rate);
        let engine_frame = self
            .engine
            .as_ref()
            .map_or(0, |engine| engine.current_frame());
        reconcile(engine_frame, self.pending_seek, sample_rate)
    }

    /// Builds the timeline once, so a seek can be answered before any audio
    /// exists.
    fn timeline_for(&mut self, doc: &Document) -> Option<&Timeline> {
        if self.timeline.is_none() {
            match Timeline::build(doc, SAMPLE_RATE) {
                Ok(timeline) => self.timeline = Some(timeline),
                Err(error) => {
                    self.error = Some(format!("timeline error: {error}"));
                    return None;
                }
            }
        }
        self.timeline.as_ref()
    }

    /// Starts synthesis at `frame`, superseding any run in flight.
    fn start_run(&mut self, doc: &Document, frame: u64) {
        // Resolving scans the filesystem, and a run starts on every seek, so
        // the answer is kept once found: the event loop must not walk
        // directories on a cursor key.
        let soundfont = match self.resolved_soundfont.clone() {
            Some(path) => path,
            None => match resolve_soundfont(self.soundfont.as_deref()) {
                Ok(path) => {
                    self.resolved_soundfont = Some(path.clone());
                    path
                }
                Err(error) => {
                    self.error = Some(render_error_text(&error));
                    return;
                }
            },
        };
        if self.engine.is_none() {
            match AudioEngine::start() {
                Ok(engine) => self.engine = Some(engine),
                Err(error) => {
                    self.error = Some(format!("audio output unavailable: {error}"));
                    return;
                }
            }
        }
        let total_frames = self
            .timeline_for(doc)
            .map_or(0, |timeline| timeline.total_samples());
        self.error = None;
        // Dropping the old run first stops it competing for the CPU with the
        // one that replaces it.
        self.render = None;
        self.send(PlaybackMsg::Start {
            start_frame: frame,
            total_frames,
            sample_rate: SAMPLE_RATE,
            channels: CHANNELS,
        });
        self.render = Some(RenderStream::spawn(doc.clone(), soundfont, frame));
    }

    fn send(&mut self, message: PlaybackMsg) {
        let failed = self
            .engine
            .as_ref()
            .is_some_and(|engine| engine.send(message).is_err());
        if failed {
            self.error = Some("audio engine stopped".to_string());
        }
    }
}

fn render_error_text(error: &RenderError) -> String {
    error.to_string()
}

#[cfg(test)]
#[path = "player_test.rs"]
mod tests;
