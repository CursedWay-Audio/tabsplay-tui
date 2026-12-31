//! Rodio output thread and the growing in-memory PCM buffer it plays from.
//!
//! The public engine handle only sends commands. The output stream and sink
//! stay owned by a dedicated thread, while the source publishes its current
//! frame through an atomic counter for non-blocking UI polling.
//!
//! Audio arrives while it plays. [`PcmBuffer`] holds what a synthesis run has
//! produced so far, starting at the frame the run began at;
//! [`PlaybackMsg::Append`] extends it and [`StreamingPcm`] plays it. Asking
//! for a frame the run has not reached yet is not an error: the source emits
//! silence and holds its position until the audio arrives, which only happens
//! in the first moments of a run, because synthesis is far faster than
//! playback.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rodio::{OutputStream, Sink, Source};
use thiserror::Error;

/// Frames the source copies out of the shared buffer at a time, so playback
/// locks it once per window rather than once per sample.
const WINDOW_FRAMES: usize = 2_048;

/// Errors raised by the audio engine or its PCM source.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum EngineError {
    /// PCM metadata or frame bounds are invalid.
    #[error("invalid PCM source: {0}")]
    InvalidSource(&'static str),
    /// The output device could not be initialized.
    #[error("audio output unavailable: {0}")]
    Output(String),
    /// The engine thread is no longer accepting commands.
    #[error("audio engine is stopped")]
    Stopped,
}

/// Commands accepted by the dedicated audio thread.
#[derive(Debug, Clone)]
pub enum PlaybackMsg {
    /// Starts a new synthesis run: drops the audio held so far and expects
    /// the next [`PlaybackMsg::Append`] to begin at `start_frame`.
    Start {
        /// First frame the run will deliver.
        start_frame: u64,
        /// Frames in the whole song, which is where playback ends.
        total_frames: u64,
        /// Frames per second of the incoming PCM.
        sample_rate: u32,
        /// Interleaved channels of the incoming PCM.
        channels: u16,
    },
    /// Appends interleaved PCM continuing after what the buffer holds.
    Append(Arc<[i16]>),
    /// The run delivered its last chunk.
    Finished,
    /// Starts or resumes playback.
    Play,
    /// Pauses playback at the current frame.
    Pause,
    /// Sets or clears a repeated sample-frame range.
    SetLoopRange(Option<(u64, u64)>),
    /// Stops playback and terminates the engine thread.
    Stop,
}

/// What a synthesis run has produced, and where it started.
#[derive(Debug)]
pub struct PcmBuffer {
    pcm: Vec<i16>,
    base_frame: u64,
    total_frames: u64,
    channels: u16,
    complete: bool,
}

impl PcmBuffer {
    /// An empty buffer for a run starting at `base_frame`.
    #[must_use]
    pub fn new(base_frame: u64, total_frames: u64, channels: u16) -> Self {
        Self {
            pcm: Vec::new(),
            base_frame,
            total_frames,
            channels,
            complete: false,
        }
    }

    /// Frames the buffer holds.
    #[must_use]
    pub fn frames(&self) -> u64 {
        let channels = u64::from(self.channels).max(1);
        u64::try_from(self.pcm.len()).unwrap_or(u64::MAX) / channels
    }

    /// One past the last frame the buffer can play.
    #[must_use]
    pub fn end_frame(&self) -> u64 {
        self.base_frame.saturating_add(self.frames())
    }

    /// Appends interleaved PCM that continues the run.
    pub fn append(&mut self, pcm: &[i16]) {
        self.pcm.extend_from_slice(pcm);
    }

    /// Copies up to `frames` frames from `frame` into `window`.
    ///
    /// Returns how many frames were copied, which is zero when the run has
    /// not produced that part of the song yet.
    pub fn copy_into(&self, frame: u64, frames: usize, window: &mut Vec<i16>) -> usize {
        window.clear();
        if frame < self.base_frame {
            return 0;
        }
        let channels = usize::from(self.channels).max(1);
        let Ok(offset) = usize::try_from(frame - self.base_frame) else {
            return 0;
        };
        let Some(start) = offset.checked_mul(channels) else {
            return 0;
        };
        let available = self.pcm.len().saturating_sub(start) / channels;
        let count = available.min(frames);
        if count == 0 {
            return 0;
        }
        window.extend_from_slice(&self.pcm[start..start + count * channels]);
        count
    }
}

/// A source over a [`PcmBuffer`] that is still being filled.
#[derive(Debug)]
pub struct StreamingPcm {
    buffer: Arc<Mutex<PcmBuffer>>,
    progress: Arc<AtomicU64>,
    loop_range: Option<(u64, u64)>,
    window: Vec<i16>,
    position: usize,
    frame: u64,
    channels: u16,
    sample_rate: u32,
}

impl StreamingPcm {
    /// Plays `buffer` from `frame`, reporting progress through `progress`.
    #[must_use]
    pub fn new(
        buffer: Arc<Mutex<PcmBuffer>>,
        progress: Arc<AtomicU64>,
        frame: u64,
        loop_range: Option<(u64, u64)>,
        sample_rate: u32,
        channels: u16,
    ) -> Self {
        Self {
            buffer,
            progress,
            loop_range,
            window: Vec::with_capacity(WINDOW_FRAMES * usize::from(channels.max(1))),
            position: 0,
            frame,
            channels: channels.max(1),
            sample_rate: sample_rate.max(1),
        }
    }

    /// Refills the window, or reports that the song ended.
    ///
    /// `false` means the source is done; an empty window means the audio for
    /// this frame has not been synthesized yet.
    fn refill(&mut self) -> bool {
        if let Some((start, end)) = self.loop_range {
            if self.frame >= end {
                self.frame = start;
            }
        }
        let Ok(buffer) = self.buffer.lock() else {
            return false;
        };
        if self.loop_range.is_none() && self.frame >= buffer.total_frames {
            return false;
        }
        let mut wanted = WINDOW_FRAMES;
        if let Some((_, end)) = self.loop_range {
            wanted = wanted.min(usize::try_from(end.saturating_sub(self.frame)).unwrap_or(wanted));
        }
        let copied = buffer.copy_into(self.frame, wanted.max(1), &mut self.window);
        self.position = 0;
        if copied == 0 && buffer.complete {
            // The song is over. Synthesis and the timeline can round the last
            // frame differently, so report the timeline's end rather than the
            // last frame rendered: the app decides that playback finished by
            // comparing this counter with the timeline.
            self.frame = self.frame.max(buffer.total_frames);
            self.progress.store(self.frame, Ordering::Release);
            return false;
        }
        // An empty window with a run still going means the synthesizer has
        // not reached this frame yet.
        true
    }
}

impl Iterator for StreamingPcm {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.position >= self.window.len() {
            if !self.refill() {
                return None;
            }
            if self.window.is_empty() {
                // The run has not reached this frame yet: hold the position
                // and play silence rather than skipping over the music.
                return Some(0.0);
            }
        }
        let sample = *self.window.get(self.position)?;
        self.position += 1;
        if self.position % usize::from(self.channels) == 0 {
            self.frame = self.frame.saturating_add(1);
            self.progress.store(self.frame, Ordering::Release);
        }
        Some(f32::from(sample) / f32::from(i16::MAX))
    }
}

impl Source for StreamingPcm {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        self.channels
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// Handle for the dedicated output thread.
pub struct AudioEngine {
    sender: mpsc::Sender<PlaybackMsg>,
    progress: Arc<AtomicU64>,
    worker: Option<JoinHandle<()>>,
}

impl AudioEngine {
    /// Starts an output stream and its command-processing thread.
    pub fn start() -> Result<Self, EngineError> {
        let (sender, receiver) = mpsc::channel();
        let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
        let progress = Arc::new(AtomicU64::new(0));
        let thread_progress = Arc::clone(&progress);
        let worker = thread::spawn(move || {
            let (stream, handle) = match OutputStream::try_default() {
                Ok(output) => output,
                Err(error) => {
                    let _ = ready_sender.send(Err(format!("{error:?}")));
                    return;
                }
            };
            let sink = match Sink::try_new(&handle) {
                Ok(sink) => sink,
                Err(error) => {
                    let _ = ready_sender.send(Err(format!("{error:?}")));
                    return;
                }
            };
            if ready_sender.send(Ok(())).is_err() {
                return;
            }
            run_engine(stream, sink, receiver, thread_progress);
        });
        match ready_receiver.recv() {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                let _ = worker.join();
                return Err(EngineError::Output(error));
            }
            Err(_) => {
                let _ = worker.join();
                return Err(EngineError::Output(
                    "audio worker exited during startup".into(),
                ));
            }
        }
        Ok(Self {
            sender,
            progress,
            worker: Some(worker),
        })
    }

    /// Sends a command without waiting for the audio device.
    pub fn send(&self, message: PlaybackMsg) -> Result<(), EngineError> {
        self.sender.send(message).map_err(|_| EngineError::Stopped)
    }

    /// Returns the latest played sample frame without blocking.
    #[must_use]
    pub fn current_frame(&self) -> u64 {
        self.progress.load(Ordering::Acquire)
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        let _ = self.sender.send(PlaybackMsg::Stop);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// The state the engine thread keeps between commands.
struct EngineState {
    buffer: Arc<Mutex<PcmBuffer>>,
    sample_rate: u32,
    channels: u16,
    loop_range: Option<(u64, u64)>,
    playing: bool,
}

fn run_engine(
    _stream: OutputStream,
    sink: Sink,
    receiver: mpsc::Receiver<PlaybackMsg>,
    progress: Arc<AtomicU64>,
) {
    let mut state = EngineState {
        buffer: Arc::new(Mutex::new(PcmBuffer::new(0, 0, 2))),
        sample_rate: 44_100,
        channels: 2,
        loop_range: None,
        playing: false,
    };
    while let Ok(message) = receiver.recv() {
        match message {
            PlaybackMsg::Start {
                start_frame,
                total_frames,
                sample_rate,
                channels,
            } => {
                sink.stop();
                state.buffer = Arc::new(Mutex::new(PcmBuffer::new(
                    start_frame,
                    total_frames,
                    channels,
                )));
                state.sample_rate = sample_rate;
                state.channels = channels;
                progress.store(start_frame, Ordering::Release);
                if state.playing {
                    attach(&sink, &state, &progress, start_frame);
                    sink.play();
                }
            }
            PlaybackMsg::Append(pcm) => {
                if let Ok(mut buffer) = state.buffer.lock() {
                    buffer.append(&pcm);
                }
            }
            PlaybackMsg::Finished => {
                if let Ok(mut buffer) = state.buffer.lock() {
                    buffer.complete = true;
                }
            }
            PlaybackMsg::Play => {
                // A paused sink still holds its source, so resuming keeps the
                // frame it stopped on; only a stopped one needs a new source.
                if sink.empty() {
                    attach(&sink, &state, &progress, progress.load(Ordering::Acquire));
                }
                sink.play();
                state.playing = true;
            }
            PlaybackMsg::Pause => {
                sink.pause();
                state.playing = false;
            }
            PlaybackMsg::SetLoopRange(range) => {
                state.loop_range = range;
                if state.playing {
                    sink.stop();
                    attach(&sink, &state, &progress, progress.load(Ordering::Acquire));
                    sink.play();
                }
            }
            PlaybackMsg::Stop => break,
        }
    }
}

fn attach(sink: &Sink, state: &EngineState, progress: &Arc<AtomicU64>, frame: u64) {
    let frame = match state.loop_range {
        Some((start, end)) if !(start..end).contains(&frame) => start,
        _ => frame,
    };
    progress.store(frame, Ordering::Release);
    sink.append(StreamingPcm::new(
        Arc::clone(&state.buffer),
        Arc::clone(progress),
        frame,
        state.loop_range,
        state.sample_rate,
        state.channels,
    ));
}

#[cfg(test)]
#[path = "engine_test.rs"]
mod tests;
