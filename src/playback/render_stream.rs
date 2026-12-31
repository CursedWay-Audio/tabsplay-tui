//! SoundFont resolution and background synthesis that starts producing audio
//! immediately.
//!
//! [`RenderStream::spawn`] starts a worker that synthesizes the score from a
//! chosen frame and sends the PCM on in chunks, so a player can begin at the
//! bar the cursor is on after one chunk instead of after the whole song. The
//! worker stops on its own when the receiver is dropped, which is how a seek
//! or a mixer change cancels a run in flight.

use std::env;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use directories::BaseDirs;
use tabslib::Document;
use tabslib::format::wav::{PerformanceStream, Soundfont, compile_performance_events};
use thiserror::Error;

/// WAV sample rate produced by tabslib's renderer.
pub const SAMPLE_RATE: u32 = 44_100;
/// Channels in the rendered PCM.
pub const CHANNELS: u16 = 2;
/// Frames per chunk: a quarter second, short enough that the first one is
/// audible immediately and long enough that a run is a handful of messages
/// per second rather than hundreds.
const CHUNK_FRAMES: usize = SAMPLE_RATE as usize / 4;
const GPCLI_SOUNDFONT: &[&str] = &["node_modules/@coderline/alphatab/dist/soundfont/sonivox.sf2"];

/// Errors raised while locating a SoundFont or synthesizing a score.
#[derive(Debug, Error)]
pub enum RenderError {
    /// An explicitly requested path does not point to a regular file.
    #[error("soundfont path is not a file: {0}")]
    InvalidSoundfont(PathBuf),
    /// No SoundFont was found in the configured or conventional locations.
    #[error("no SoundFont found; pass --soundfont <path> or set SOUNDFONT_PATH")]
    SoundfontNotFound,
    /// tabslib rejected or failed to render the score.
    #[error("audio synthesis failed: {0}")]
    Synthesis(#[source] tabslib::Error),
}

/// One message from the synthesis worker.
#[derive(Debug)]
pub enum RenderUpdate {
    /// Interleaved stereo PCM continuing where the previous chunk stopped.
    Chunk(Arc<[i16]>),
    /// The run reached the end of the score; no more chunks follow.
    Finished,
    /// The run failed; no more chunks follow.
    Failed(RenderError),
}

/// A synthesis run in flight, producing PCM from [`RenderStream::start_frame`].
///
/// Dropping one cancels it: the worker's next chunk fails to send and it
/// returns. Nothing joins the thread, because a seek drops a run from the
/// event loop and waiting there for a chunk to finish would be a keypress
/// blocking on audio. A cancelled worker outlives its handle by at most one
/// chunk.
#[derive(Debug)]
pub struct RenderStream {
    updates: Receiver<RenderUpdate>,
    start_frame: u64,
}

impl RenderStream {
    /// Starts synthesizing `doc` from `start_frame` on a worker thread.
    #[must_use]
    pub fn spawn(doc: Document, soundfont: PathBuf, start_frame: u64) -> Self {
        let (sender, updates) = mpsc::channel();
        thread::spawn(move || {
            let result = render_into(&doc, &soundfont, start_frame, &sender);
            let _ = match result {
                Ok(()) => sender.send(RenderUpdate::Finished),
                Err(error) => sender.send(RenderUpdate::Failed(error)),
            };
        });
        Self {
            updates,
            start_frame,
        }
    }

    /// The frame the run's first chunk starts at.
    #[must_use]
    pub fn start_frame(&self) -> u64 {
        self.start_frame
    }

    /// Takes the next update, or `None` while the worker is still busy.
    ///
    /// A disconnected worker reports as [`RenderUpdate::Finished`]: it only
    /// disconnects after sending its last message, which the caller has by
    /// then already seen.
    pub fn try_recv(&self) -> Option<RenderUpdate> {
        match self.updates.try_recv() {
            Ok(update) => Some(update),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(RenderUpdate::Finished),
        }
    }
}

fn render_into(
    doc: &Document,
    soundfont: &Path,
    start_frame: u64,
    sender: &mpsc::Sender<RenderUpdate>,
) -> Result<(), RenderError> {
    let bank = Soundfont::load(soundfont).map_err(RenderError::Synthesis)?;
    let performance = compile_performance_events(doc).map_err(RenderError::Synthesis)?;
    let mut stream = PerformanceStream::new(&performance, &bank).map_err(RenderError::Synthesis)?;
    stream.seek(start_frame);
    let mut pcm = Vec::with_capacity(CHUNK_FRAMES * usize::from(CHANNELS));
    loop {
        pcm.clear();
        let frames = stream
            .render(CHUNK_FRAMES, &mut pcm)
            .map_err(RenderError::Synthesis)?;
        if frames == 0 {
            return Ok(());
        }
        if sender
            .send(RenderUpdate::Chunk(Arc::from(pcm.as_slice())))
            .is_err()
        {
            // The run was superseded; its audio is no longer wanted.
            return Ok(());
        }
    }
}

/// Resolves a SoundFont using explicit, environment, then conventional paths.
pub fn resolve_soundfont(cli_path: Option<&Path>) -> Result<PathBuf, RenderError> {
    if let Some(path) = cli_path {
        return validate_soundfont(path);
    }
    for variable in ["SOUNDFONT_PATH", "TABSPLAY_SOUNDFONT"] {
        if let Some(value) = env::var_os(variable) {
            return validate_soundfont(Path::new(&value));
        }
    }

    let candidates = conventional_soundfont_dirs();
    candidates
        .iter()
        .find_map(|directory| first_soundfont(directory))
        .or_else(gpcli_soundfont)
        .ok_or(RenderError::SoundfontNotFound)
}

fn validate_soundfont(path: &Path) -> Result<PathBuf, RenderError> {
    if path.is_file() {
        Ok(path.to_path_buf())
    } else {
        Err(RenderError::InvalidSoundfont(path.to_path_buf()))
    }
}

fn conventional_soundfont_dirs() -> Vec<PathBuf> {
    let mut directories = Vec::new();
    if let Some(base_dirs) = BaseDirs::new() {
        directories.push(base_dirs.home_dir().join(".local/share/soundfonts"));
        directories.push(base_dirs.cache_dir().join("@coderline/alphatab"));
    }
    directories.push(PathBuf::from("/usr/share/soundfonts"));
    directories
}

fn gpcli_soundfont() -> Option<PathBuf> {
    let current = env::current_dir().ok()?;
    gpcli_soundfont_candidates(&current)
        .into_iter()
        .find(|candidate| candidate.is_file())
}

fn gpcli_soundfont_candidates(current: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let mut directory = current;

    loop {
        for relative_path in GPCLI_SOUNDFONT {
            candidates.push(directory.join(relative_path));
        }

        let sibling = directory.join("gpcli");
        for relative_path in GPCLI_SOUNDFONT {
            candidates.push(sibling.join(relative_path));
        }

        let Some(parent) = directory.parent() else {
            break;
        };
        directory = parent;
    }

    candidates
}

fn first_soundfont(directory: &Path) -> Option<PathBuf> {
    let mut paths = std::fs::read_dir(directory)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "sf2"))
        .collect::<Vec<_>>();
    paths.sort();
    paths.into_iter().next()
}

#[cfg(test)]
#[path = "render_stream_test.rs"]
mod tests;
