# src

A fast terminal viewer and player for `.gp` files, built on `tabslib`. Open a
tab, navigate it instantly, hear any bar on demand. v1 is playback and
navigation only: no editing, generation, arrangement or assessment. See
`docs/architecture.md` for the design and `docs/roadmap.md` for the phases.

**Non-negotiable: navigation never waits on audio.** Cursor movement is a pure
in-memory operation; playback is a separate subsystem reached over a channel.
`ui/` and `navigation.rs` touch only `tabslib::Document` and `format::ascii`;
`playback/` touches only `format::wav` and `inspect`. The two halves meet in
`app.rs` over explicit messages and never call each other. A change that makes a
keypress block on the engine is a regression, whatever else it fixes.

Reuse `tabslib` rather than rebuilding it: no custom tab layout, no format
knowledge, no music logic here. If the tool needs something tabslib lacks, file
it against tabslib.

No async runtime; plain threads and channels (see `docs/architecture.md`).

- **Indent** 4 spaces, **line length** 100 (`rustfmt.toml`), edition 2024.
- **Imports** grouped std → external → local, blank-line separated. No wildcard
  imports except `use super::*;` in tests.
- **Module docs.** Every `.rs` under `src/` opens with a `//!` block saying what
  the module does; update it in any PR that changes the module's behaviour.
  Public items get doc comments; CI builds docs with warnings denied.
- **No emoji or non-ASCII** in source, except in tests exercising encoding.
- **Errors.** `thiserror` for typed errors. No `unwrap`/`expect` outside tests
  and one-time startup. Never swallow a failure: a load error is surfaced in the
  status bar, not defaulted away. `let _ = …` only for genuinely best-effort work.
- **Exhaustive `match`** on our own enums (`Action`, `PlaybackMsg`): no `_ =>`
  arm, so a new variant breaks the build at every site that must handle it.
- **Bounds-checked access.** `.get(i)` for indices not provably in range; no
  truncating `as` casts on data (use `try_into()`). Cursor and sample math is
  where off-by-ones hide.
- **The terminal must be restored** on every exit path, including panics.
- **No `dbg!`, stray `println!`, or commented-out code** in committed changes.
- **Files stay under 700 lines.** Past that, split into a module directory —
  never raise the limit or dump into a generic `utils`.
- CI enforces the 700-line limit on changed production Rust modules and requires
  the sibling `_test.rs` in the same change. `just fast-test` should finish
  within 10 minutes on a warmed build cache.

Commands are in the [guide](../AGENTS.md).
