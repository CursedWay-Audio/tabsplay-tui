# tabsplay-tui

A terminal viewer and player for `.gp` files, built on
[`guitar-tabs`](https://github.com/CursedWay-Audio/guitar-tabs-rs), imported as `tabslib`.
Read the instructions in each directory along the path to your changes:
[src/](src/AGENTS.md), [tests/](tests/AGENTS.md), [docs/](docs/AGENTS.md).

## Commands

| Command | Action |
|---|---|
| `just check` | fmt, clippy, tests, docs, source gates: the full local gate |
| `just test` / `fmt` / `lint` / `doc` | The individual steps |
| `just run [args]` | Release build and run |
| `just new <branch>` | Fresh worktree and branch off `origin/main` |

## Changes

- Branch from `origin/main` and open a pull request.
- Use conventional commits: `type(scope): summary`, imperative, under 72 characters.
- Update module docs and `docs/` in the same change as the behaviour.
- Never commit credentials, `.env`, or absolute developer-machine paths.
