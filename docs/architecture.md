# Architecture

## Purpose

A fast terminal viewer and player for `.gp` files: open a tab, navigate it
instantly, hear any bar on demand. The problem it solves is that Guitar Pro
is slow to open, slow to seek in, and heavyweight for the single job of
"show me this riff and let me hear it." This tool does one thing — playback
and navigation — and does it with no project-file overhead and no editing
model.

**Out of scope for v1**: generation, arrangement, assessment, AI critique,
harmony/status reports, file editing or saving. tabslib already exposes all
of that through `facade`; none of it is wired in here yet because it isn't
the problem this tool is solving. Adding it later is a new screen and a
`facade::generation` call, not an architecture change — see
[Deferred, not designed-against](#deferred-not-designed-against).

## Non-negotiable constraint

**Navigation must never wait on audio.** Moving the cursor is a pure,
in-memory operation (an ASCII-render call over a bar range); playback is a
separate subsystem the UI talks to over a channel. Even if the audio engine
is mid-render or mid-seek, arrow keys keep working. This is the whole reason
the tool exists — if browsing ever blocks, we've rebuilt Guitar Pro's problem
in a terminal.

## Component map

```
tabsplay-tui/
  src/
    main.rs                 terminal setup/teardown, arg parsing, event loop
    app.rs                  AppState: document, cursor, view, modal state, messages
    app/
      sync.rs                 forwards actions to the player; playhead, follow, end of song
      view.rs                 AppState + player phase -> ui::screen::Screen view model
      summary.rs              per-track kind/tuning and key label, computed once
    action.rs                Action enum + mode-aware crossterm-event -> Action mapping
    navigation.rs            cursor movement over Document (pure, no I/O)
    ui/
      mod.rs                  view-model types: Playhead, TrackSummary, KeyLabel, messages
      screen.rs               layout (degrades on small terminals) + draw
      theme.rs                colour palette, glyphs, clock/truncation helpers
      header.rs               song facts row + focused-track row
      song_map.rs             section strip + cursor/playhead/loop ruler
      tab_view/               tab pane drawn from format::ascii::layout_track
        mod.rs                  LayoutCache, visible_bars, the TabView widget
        plan.rs                 which systems fit the pane, and how tall each is
        draw.rs                 painting a planned system into the buffer
        style.rs                technique -> palette mapping for one note
      track_list.rs           track panel: colour, kind, tuning, M/S flags
      transport.rs            transport bar + hints/message/goto status line
      file_picker.rs          startup file browser (walks a root dir for .gp)
      help.rs                 grouped keybinding overlay
    playback/
      mod.rs
      engine.rs                owns the rodio output stream + Sink; play/pause/seek/loop
      timeline.rs              bar <-> sample-offset index (built once per document)
      render_stream.rs         background synthesis run, chunk by chunk, from a frame
  tests/
    fixtures.rs                tabslib::fixtures-based navigation/timeline tests
```

Everything under `playback/` only talks to `tabslib::format::wav` and
`tabslib::inspect`. Everything under `ui/` and `navigation.rs` only talks to
`tabslib::Document` and `tabslib::format::ascii`. Those two halves never call
into each other directly — they meet only in `app.rs`, over an explicit
message, which is what keeps the non-negotiable constraint enforceable
instead of just asserted.

## Data flow

```
                    ┌─────────────┐
   crossterm event  │   app.rs    │  AppState { doc, cursor, view, playback }
  ───────────────▶  │ (event loop)│
                    └──────┬──────┘
                           │ Action::MoveCursor / ::Play / ::ToggleMute(track) / ...
              ┌────────────┼─────────────────┐
              ▼                              ▼
    navigation.rs (pure)          playback::engine (background thread)
      cursor -> new bar/track       PlaybackMsg::{Play, Pause, Seek(bar), ToggleTrack}
              │                              │
              ▼                              ▼
    format::ascii::layout_track   render_stream (play, seek, or mixer change)
      -> cached character grid        tabslib PerformanceStream, seeked to the
              │                        frame asked for -> PCM chunks as they
              │                        are synthesized
              ▼                              │
        ratatui redraw                       ▼
                                    timeline.rs maps cursor bar -> sample offset
                                        -> rodio Sink.seek + play
```

Redraw after a navigation `Action` never touches `playback/`. Redraw after a
transport `Action` never touches `format::ascii`. The status bar reads
playback position from a shared `Arc<AtomicU64>` sample counter the engine
thread updates — the UI polls it on its own tick, it never blocks on the
engine.

## Tab rendering: reuse, don't rebuild

tabslib's `ascii` adapter places every bar, beat and note on a character grid
without drawing it, which is exactly what a colouring terminal renderer needs:

```rust
pub fn layout_track(doc: &Document, track: usize, start: usize, end: usize,
                    options: &LayoutOptions) -> Result<TrackLayout>;
pub fn wrap(layout: &TrackLayout, width: usize) -> Vec<Range<usize>>;
pub fn beat_at(bar: &BarLayout, onset: Fraction) -> Option<usize>;
```

`ui/tab_view/` owns no layout logic of its own. It caches one `TrackLayout` for
the active track (`LayoutCache`), plans which systems fit the pane (`plan.rs`,
the same packing `wrap` does, bounded by the rows available), paints them
(`draw.rs`) and colours each note from its techniques (`style.rs`). Bar widths,
beat columns, cell text, connectors, annotation marks, tuning labels and drum
lanes all come from the layout, so the pane lines up column for column with
tabslib's own `render_layout` reference output and cannot drift from what the
`gp` adapter read.

Three consequences matter for responsiveness:

- **Layout is cached, not per frame.** The cache key is the track, a document
  fingerprint and a revision the app bumps on mute/solo. A cursor move reuses
  the layout; only a track switch, a mute or a reload rebuilds it, and a
  rebuild of a 330-bar score measures about 1 ms.
- **Per-frame work is proportional to what is visible.** Planning and painting
  touch only the bars in the pane, never the whole score.
- **`visible_bars` is measured on the cached layout** with the same planner the
  pane draws with, so the app's viewport and the drawn systems always cover the
  same bars. The viewport turns whole pages rather than sliding one bar at a
  time, so the systems on screen keep their bars while the cursor crosses them.

Multi-track view (seeing guitar + bass + drums stacked for one bar range) is one
`layout_track` per visible track, stacked in the layout — v1 renders them as
separate panes rather than interleaving glyphs.

## Playback: synthesize from where the listener is

A whole-score render is the wrong unit for a player. Rendering the 181-second
score in `tab_data` takes 2.2 seconds before a single frame exists, and the
old design paid that before the first note and again on every mute or solo.
Synthesis runs about eighty times faster than playback, so the engine only
ever needs the next moment of audio:

```rust
pub const SAMPLE_RATE: u32 = 44_100; // format::wav
impl PerformanceStream {
    pub fn seek(&mut self, frame: u64);
    pub fn render(&mut self, frames: usize, output: &mut Vec<i16>) -> Result<usize>;
}
```

1. A **run** is one synthesis pass, started at the frame the listener asked
   for: the cursor bar on `Play`, the target bar on a seek, the playhead on a
   mixer change. `render_stream.rs` owns the worker; it sends quarter-second
   PCM chunks until the score ends, and stops on its own when its receiver is
   dropped, which is how a new run cancels the one it replaces.
2. The engine appends each chunk to a `PcmBuffer` that its source is already
   playing from. Asking for a frame the run has not reached is not an error:
   `StreamingPcm` emits silence and holds its position, so nothing is skipped.
   In practice that happens only in the first milliseconds of a run.
3. `timeline.rs` builds a `Vec<u64>` of sample offsets, one per playback-order
   step, from `tabslib::inspect::playback_order(&doc)` (bar sequence with
   repeats expanded) and per-bar duration derived from `bar_capacity` and the
   score's tempo map -- the same accumulation `compile_performance_events`
   does internally to place `PerformanceEvent.sample`, just indexed by bar.
   It is built from the document alone, so a seek is answerable before any
   audio exists.
4. Loop-range playback wraps the source's read frame back to the start of the
   range. A loop that begins before the current run simply starts a new run
   there.

**Track solo/mute** stays a re-render rather than a live mixing graph --
`format::wav::audible_tracks` reads `Track.mute` and `Track.solo` off the
`Document` -- but the re-render now starts at the playhead and is audible in
about 40 ms, so it behaves like a mixer without being one. Seeking backwards
past the start of the current run restarts synthesis there for the same
reason: it costs milliseconds, and it keeps one buffer rather than a cache of
fragments.

## Threading model

- **Main thread**: ratatui render loop, `crossterm` event polling with a
  tick interval (drives both input and the playback-position redraw).
- **Engine thread**: owns the `rodio::OutputStream` + `Sink`; receives
  `PlaybackMsg` over an `mpsc::Sender` from `app.rs`; publishes elapsed
  samples to an `Arc<AtomicU64>` the UI polls.
- **Render thread**: spawned per run (play, seek, or mixer change), sending
  PCM chunks over an `mpsc` channel as it synthesizes them; only one run is in
  flight at a time — a new one supersedes it, and dropping the receiver ends
  the old worker within a chunk rather than leaving it competing for the CPU.

No async runtime. Three plain threads and two channels cover this; pulling
in `tokio` would add a dependency and a mental model for no capability this
tool needs.

## File loading and errors

`main.rs` takes an optional path argument; with none, `ui::file_picker`
walks a root directory (default: cwd) for `*.gp` and lets the user filter/
select. Loading goes through `tabslib::load(&bytes)` so any compiled-in
adapter is recognized; a load error is shown in the status bar and the
picker stays open rather than the app exiting, since the whole point is to
flip through files quickly.

## Keybindings

| Key | Action |
|---|---|
| `←` / `→`, `h` / `l` | Previous / next bar |
| `PgUp` / `PgDn` | Back / forward one screen of bars |
| `Home` / `End` | First / last bar |
| `↑` / `↓`, `k` / `j` | Previous / next track |
| `[` / `]` | Previous / next section marker |
| `g`, or a digit `1`-`9` | Go-to-bar prompt (Enter jumps, Esc cancels) |
| `Space` | Play / pause (after the end, plays from the top) |
| `r` | Restart from bar 1, or the loop start, and play |
| `L` | Loop: first press sets start, second sets end, third clears |
| `m` / `s` | Toggle mute / solo on the focused track |
| `f` | Follow playback on / off |
| `t` | Show / hide the track list |
| `?` | Keybinding overlay (modal: only `?`/`Esc`/`q` act while open) |
| `q` / `Esc` | Quit / close overlay |

Follow-mode (tab view auto-scrolls to the playing bar) defaults on, and
manual navigation then seeks the engine to match — the "point at a spot, hear
it" use case. With follow off, browsing is decoupled: navigation moves only
the cursor and playback carries on where it is.

## Screen layout

`ui::screen::layout` splits the terminal top to bottom: a two-row header
(title, artist, key, tempo, meter, bar count, length; then the focused track
with its file colour, kind, tuning, mute/solo flags, section and cursor bar),
a two-row song map (sections as proportional segments; a ruler marking the
cursor, the playhead and the loop range), the tab view, the track list, the
transport bar (state badge, progress gauge, elapsed/total, bar, beat dots,
loop, follow) and a status line (key hints, a transient message, or the goto
prompt). On short terminals the song map and second header row drop out and
the track list moves beside the tab or hides; low-priority transport fields
and hints drop first on narrow ones. Audio errors replace the gauge with
their text, so they are never cut off.

Everything drawn comes from one view model, `ui::screen::Screen`, built by
`app::view`. Facts that need `tabslib::inspect` or `tabslib::pitch` (track
kind, tuning name, estimated key) are computed once at load in
`app::summary`; the playhead (`ui::Playhead`: source bar, frame offset and
bar length) is derived each tick in `app::sync` from the engine's sample
counter through the playback timeline and handed to `TabView::playhead`, which
resolves it to a beat with `ascii::beat_at` and lights that beat, plus the
column the audio has reached inside it. `ui/` still never touches `playback/`.

The tab pane itself stacks as many systems as fit its height. Each system is a
heading row (bar numbers, section names, repeat signs, alternate endings, meter
and tempo changes, double bar lines), one row per technique annotation present
in it (`PM`, `LR`, `~`, ...), and one staff row per string or drum lane,
labelled in the gutter with tuning note names (`e B G D A E`) or General MIDI
drum abbreviations. On a pane too short for a whole system the annotation rows
are dropped before any staff line, so a six-string tab still reads at 80x24.
`ui::screen::layout` sizes the pane; `AppState::update_viewport_area` refreshes
the cached layout and the bar window from it before `draw`.

## Deferred, not designed-against

tabslib's `facade` already has drum/bass/harmony generation, arrangement,
assessment, and `status`/`harmony` inspection. None of that is wired into this tool's v1 scope,
but nothing here forecloses it:

- A `status`/`harmony` overlay pane is a `facade::inspect` call plus a
  `ratatui` widget — same shape as `ui/tab_view/`.
- Generation would be a new mode that produces a modified `Document` and
  reuses the existing render/playback pipeline unchanged, since that
  pipeline only depends on `Document`, not on how it was produced.

The reason these are absent now isn't crate limitation, it's scope: the ask
was "playing tabs and easy navigation," and every dependency above earns its
place only when that's the ask.

## Dependencies

| crate | role |
|---|---|
| `tabslib` | document model, GP/format loading, ASCII rendering, PCM synthesis, timing primitives |
| `ratatui` | terminal UI framework |
| `crossterm` | terminal backend / input events |
| `rodio` | audio output device + custom `Source` playback |

No `tokio`, no `cpal` directly (rodio wraps `cpal`), no new format or
generation dependencies — this tool adds a UI and playback shell around
capabilities tabslib already has.
