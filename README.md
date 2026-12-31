# tabsplay-tui

A fast terminal viewer and player for `.gp` files, built on
[`guitar-tabs`](https://github.com/CursedWay-Audio/guitar-tabs-rs)
(imported as `tabslib`). Open a tab,
navigate it instantly, hear any bar on demand — no project-file overhead,
no editing model. See [`docs/architecture.md`](docs/architecture.md) for the
design.

v1 scope is playback and navigation only. Generation, arrangement,
assessment, and AI workflows already exist in `tabslib::facade` and are
deliberately not wired into this tool yet.

## Status

Phases 1-3 are in: instant bar/section/track navigation, in-memory playback
with follow mode, looping, mute/solo re-renders and a startup file picker. The
player chrome shows a song header (key, tempo, meter, length), a section map
with cursor/playhead/loop markers, a track list, and a transport bar with
progress, time and beat. Press `?` in the app for keys. SoundFont lookup:
`--soundfont <path>`, `SOUNDFONT_PATH`, gpcli's bundled alphaTab `sonivox.sf2`,
or the conventional directories. See
[`docs/roadmap.md`](docs/roadmap.md).

## Development

`just check` runs the full gate (fmt, clippy, tests, docs). Contributor and agent
conventions are in [`AGENTS.md`](AGENTS.md).

## License

MIT, see [`LICENSE`](LICENSE).
