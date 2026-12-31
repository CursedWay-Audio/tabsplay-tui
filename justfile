# tabsplay-tui — see AGENTS.md for conventions.

default:
    @just --list

# The full local gate. Run it rather than reasoning about whether a change was safe.
check: fmt-check lint test doc source-gates

# Fast local gate: library unit tests should finish within 10 minutes warm.
fast-test:
    cargo test --lib

test-fast: fast-test

source-gates:
    #!/usr/bin/env bash
    set -euo pipefail
    git diff --name-only origin/main...HEAD | python3 scripts/check-source-gates.py

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

lint:
    cargo clippy --all-targets --all-features -- -D warnings

test:
    @if command -v cargo-nextest >/dev/null 2>&1; then \
        cargo nextest run --all-features; \
    else \
        cargo test --all-features; \
    fi

doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features

run *args:
    cargo run --release -- {{args}}

release:
    cargo build --release && cp target/release/tabsplay-tui target/release/tabsplay

# Fresh worktree on a branch off origin/main, as a sibling of this checkout.
new name:
    #!/usr/bin/env bash
    set -euo pipefail
    git fetch origin
    root="$(cd "$(git rev-parse --show-toplevel)/.." && pwd)/tabsplay-tui-worktrees"
    mkdir -p "$root"
    git worktree add "$root/$(echo '{{name}}' | tr / -)" -b '{{name}}' origin/main
    echo "cd $root/$(echo '{{name}}' | tr / -)"

clean:
    cargo clean
