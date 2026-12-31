# tests

Tests are **co-located** in a sibling `_test.rs` file, never inline
`#[cfg(test)] mod tests { … }`:

```rust
#[cfg(test)]
#[path = "navigation_test.rs"]
mod tests;
```

Each `_test.rs` opens with `use super::*;`. Black-box tests live in `tests/`.

**No test reads a file from disk or needs an audio device.** Use
`tabslib::fixtures` for documents; keep pure logic (navigation, timeline
mapping) free of I/O so it is testable that way.

**The assertion rule.** State what the test would report if the feature under
test were silently dropped. If the answer is "pass", the test is wrong — a bar
count stays correct while the cursor lands on the wrong bar. Assert the thing
that changes.

**Every code change ships with tests**; if genuinely untestable, say why in the
PR body. Docs update in the same PR as the behaviour, never a follow-up.

**Automated checks are not evidence for what a human judges.** For UI
responsiveness and audio quality, the PR needs a `## Verification evidence`
section with numbered manual steps and what was observed (e.g. the Gate 1 and
Gate 2 checks in `docs/roadmap.md`). A test-count summary is not evidence.

Commands are in the [guide](../AGENTS.md).
