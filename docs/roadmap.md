# Implementation Roadmap

This roadmap breaks down the development of `tabsplay-tui` into concrete, verifiable phases. The primary goal is delivering instant tab viewing and responsive, pop-free audio playback that solves the speed and convenience issues of Guitar Pro and the subprocess limitations of `gpcli`.

---

## Phase 0: Project Bootstrap & Dependencies

**Objective**: Create the Cargo project workspace, wire dependencies, and ensure headless build and test setups work.

- [x] **Project bootstrap, dependencies, and build tooling**:
  - Initialize Cargo package `tabsplay-tui` with 2024 edition.
  - Dependencies:
    - `tabslib` (path dependency `../tabslib` or git repo).
    - `ratatui` (v0.29+) with `crossterm` backend.
    - `crossterm` (v0.28+) for raw mode, event polling, terminal sizing.
    - `rodio` (v0.19+) for native audio output and custom in-memory `Source`.
    - `clap` (derive) for CLI argument parsing (`tabsplay-tui [file.gp] [--soundfont <path>]`).
    - `directories` or similar for default SoundFont discovery across OSes.
  - Set up `justfile` with standard recipes: `check`, `test`, `fmt`, `lint`, `run`.
  - Add smoke test loading a fixture `.gp` score via `tabslib`.

---

## Phase 1: Terminal UI Shell & Instant Navigation (No Audio)

**Objective**: Build the terminal interface and prove the non-negotiable constraint: navigation is instant, pure in-memory, and never blocks.

- [x] **Phase 1.1: Terminal runtime, event loop, and Action dispatch**:
  - Set up terminal alternate screen, raw mode, mouse/focus capture hooks, and panic hook cleanup (`src/main.rs`).
  - Define `Action` enum (`MoveBar(isize)`, `MoveTrack(isize)`, `NextSection`, `PrevSection`, `JumpToBar(usize)`, `Quit`, etc.) in `src/action.rs`.
  - Implement crossterm event mapper with tick-based event polling (20–60 Hz).
- [x] **Phase 1.2: In-memory AppState and pure navigation logic**:
  - `AppState`: holds parsed `tabslib::Document`, cursor position (`track_index`, `bar_index`), viewport window (`start_bar`, `visible_bars`), and active mode (`src/app.rs`).
  - Implement pure navigation helpers (`src/navigation.rs`):
    - Next / previous bar with bounds clamping.
    - Next / previous section marker using `doc.master_bars[].section`.
    - Next / previous track.
    - Direct jump (`g` prompt).
- [x] **Phase 1.3: ASCII TabView Ratatui widget with windowed bar rendering**:
  - Measure `visible_bars` on the cached track layout (`src/ui/tab_view/`).
  - Draw from `tabslib::format::ascii::layout_track`, cached per track, and stack as many systems as the pane holds.
  - Colour notes by technique, mark the cursor bar, and light the sounding beat and playhead column.
- [x] **Phase 1.4: Status bar, song metadata, and keybinding help overlay**:
  - Render title, tempo (BPM), time signature, active section, current bar / total bars, track name & tuning (`src/ui/status_bar.rs`).
  - Keybinding help popup (`?` overlay) in `src/ui/help.rs`.
  - Jump to bar number modal prompt (`g`).
- [ ] **Verification Gate 1**:
  - Open a 100+ bar `.gp` file.
  - Scrubbing with `←` / `→` and jumping with `[` / `]` must feel instantaneous (0 lag, 60 FPS redraw).

---

## Phase 2: In-Memory Audio Engine & Exact Timeline Mapping

**Objective**: Deliver low-latency, glitch-free audio playback and instant seeking using in-memory SoundFont synthesis.

- [x] **Phase 2.1: SoundFont discovery and background WAV synthesis worker**:
  - Implement SoundFont resolver (`src/playback/render_stream.rs`):
    1. CLI flag `--soundfont <path>`.
    2. Environment variable `SOUNDFONT_PATH` or `TABSPLAY_SOUNDFONT`.
    3. Common directory scan (`~/.local/share/soundfonts/`, `/usr/share/soundfonts/`, `@coderline/alphatab` cache).
  - Background synthesis job:
    - Spawn a worker thread running `tabslib::format::wav::render_pcm(&doc, &soundfont)`.
    - Strip 44-byte WAV header and extract raw interleaved `i16` stereo PCM into `Arc<[i16]>`.
    - UI displays non-blocking "Synthesizing audio..." status bar banner; UI navigation remains active during synthesis.
- [x] **Phase 2.2: Playback timeline indexing (O(1) bar <-> sample frame mapping)**:
  - Pre-calculate sample frame offset for every playback bar (`src/playback/timeline.rs`):
    - Parse `tabslib::inspect::playback_order(&doc)` (unrolling repeat bars and alternate endings).
    - Map each bar occurrence to exact starting sample frame based on tempo map and time signature.
    - Enable $O(1)$ bar $\leftrightarrow$ sample frame translation (`sample_at_bar(bar_idx) -> u64`, `bar_at_sample(sample_idx) -> usize`).
- [x] **Phase 2.3: In-memory Rodio audio engine and PcmSlice source**:
  - Implement `PcmSliceSource: rodio::Source` (`src/playback/engine.rs`):
    - Reads from `Arc<[i16]>`.
    - Holds sample position atomically or via thread-safe cursor.
    - Supports bounds: `[start_sample, end_sample)` for looping.
  - Engine thread management:
    - Dedicated audio thread owning `rodio::OutputStream` and `rodio::Sink`.
    - MPSC channel receiving `PlaybackMsg`:
      - `Play`
      - `Pause`
      - `SeekSample(u64)`
      - `SetLoopRange(Option<(u64, u64)>)`
      - `Stop`
    - Lock-free progress publishing: engine continuously writes current played sample to `Arc<AtomicU64>`.
- [ ] **Verification Gate 2**:
  - Hit `Space` to play audio through system speakers with clean SoundFont rendering.
  - Seeking to any bar must jump immediately without audio pops, glitches, or subprocess respawn delays.

---

## Phase 3: Player Integration & Interactive UX

**Objective**: Connect the UI to the playback engine for seamless follow-mode, scrubbing, and section looping.

- [x] **Phase 3.1: Interactive player integration: follow-mode, live scrubbing, and looping**:
  - Status bar shows playback time (`01:24 / 03:45`), bar position, and audio state (`PLAYING`, `PAUSED`, `SYNTHESIZING`).
  - Follow-mode (default on): UI viewport automatically scrolls as playback progresses across bars.
  - Interactive scrubbing:
    - Pressing `←` / `→` while playing immediately seeks the audio engine to that bar and continues playing smoothly.
    - Decoupled browsing: pressing `f` toggles follow-mode on/off to let user inspect distant bars while audio plays in the background.
  - Looping support (`l` key):
    - First press: set loop start bar.
    - Second press: set loop end bar.
    - Third press: clear loop.
    - Audio engine loops seamlessly between boundary sample offsets.
- [x] **Phase 3.2: Track solo/mute hot-reloading and startup file picker**:
  - Toggle mute/solo on currently focused track (`s` / `m`).
  - Modifies `Track.mute` / `Track.solo` on in-memory `Document` clone.
  - Dispatches background `render_pcm` job; hot-swaps the PCM buffer seamlessly once rendered, retaining active playback bar.
  - Startup file picker (`src/ui/file_picker.rs`):
    - If launched without arguments (`tabsplay-tui`), open interactive fuzzy file picker for `.gp` files in cwd/subdirectories.
    - Gracefully display corrupted file / unreadable format errors without crashing.

---

## Phase 4: Polish, Performance & Extensibility

**Objective**: Optimize rendering, multi-track views, and terminal robustness.

- [x] **4.0 Player chrome polish**:
  - Colour theme; compact header with key, tempo, meter, bar count and length; focused-track row with file colour, kind, tuning and mute/solo flags.
  - Song map (sections, cursor, playhead, loop range), toggleable track list (`t`), transport bar (badge, gauge, time, bar, beat dots, loop, follow), status line (hints, messages, goto prompt), grouped help overlay.
  - gpcli-parity keys: `r` restart, `Home`/`End`, `PgUp`/`PgDn`, `g`/digit goto; audio errors surfaced in the transport bar; first play starts at the cursor; re-renders keep position; clean end-of-song state.
  - Playhead (source bar + offset within bar) passed to `TabView` for the tab-rendering rewrite.
- [x] **4.0.1 Streaming synthesis**:
  - Audio starts at the frame the listener asked for and plays while the rest is synthesized behind it: 35 ms from `Space` to the first note on a 3:00 score, against 2182 ms for the whole-score render it replaced.
  - Mute, solo and seek restart synthesis at the playhead instead of at bar 1, and are audible in about 40 ms.
  - Dependencies are optimized in debug builds, so `cargo run` renders at release speed.

- [ ] **4.1 Multi-Track Stacked View**:
  - View multiple tracks simultaneously (e.g. Lead Guitar + Bass + Drums) in vertical split panes.
  - Synchronize bar column alignment across stacked track paragraphs.
- [ ] **4.2 Playback Speed Control**:
  - Dynamic tempo scaling (e.g. `50%`, `75%`, `100%`, `120%`) for practice/play-along using sample rate scaling or sinc resampling.
- [ ] **4.3 Metronome & Pre-roll**:
  - Optional metronome click track synthesized on beat boundaries.
- [ ] **4.4 Packaging & Distribution**:
  - Standalone binary builds via Cargo release.
  - Shell completions and man pages.
