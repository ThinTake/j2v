# `j2v-preview` Agent Guide

## Workflow
- Keep PRs focused; work strictly inside `apps/j2v-preview/` for UI changes (`crates/j2v-live-core` owns playback/audio/render logic with zero Rune deps).
- On Windows PowerShell, always set short paths before Cargo:
  `$env:CARGO_TARGET_DIR = "C:\rust\target"; $env:CARGO_HOME = "C:\rust\cargo_home"`
- Before finishing any change, run `scripts/check` (fmt, code-shape, clippy `-D warnings`, tests).
- Any visual change must be inspected in dark and light modes via `OUT=../../.j2v/preview-snaps TREE=1 scripts/snap-set.sh ready loading error` (read the rendered PNGs).
- Keep all `anomalyco/rune` dependencies and `[patch.crates-io]` entries pinned to one `dev` rev (`0aa42b774902e805e58e28fd271782c110689f20`).

## Repo Map & Deep Docs
- [`ARCHITECTURE.md`](ARCHITECTURE.md): module layers, "Which file do I touch?" table, and service boundaries.
- [`docs/design-system.md`](docs/design-system.md): **mandatory reading before touching any UI view or control** (tokens, spacing, radii, typography, a11y).
- `src/theme.rs`: `Paint` and `METRICS` tokens over `rune-theme-opencode`.
- `src/machine.rs`: pure `rune::machine` state machines (`LoadState`, `ScrubState`).
- `src/backend.rs`: `PreviewService::Live` vs `PreviewService::Fixture`.
- `src/app.rs` & `src/view.rs`: `PreviewApp`, `setup`/`poll`/`on_key`, and declarative Rune views.
- `src/scenes.rs` & `src/ui_tests.rs`: named `--scene` fixtures and headless `rune::Runtime` UI invariants.

## Hard Invariants
- **No unsafe code:** `#![forbid(unsafe_code)]` in `src/main.rs`.
- **Explicit state machines (`rune::machine`):** Model async/drag flows as `enum State` + pure `fn step(...) -> Effects` with `Attempt` fencing.
- **Code shape:** Keep source files under 800 non-test lines (1,500 hard cap via `scripts/code-shape.py`).
- **Tokens & accessibility:** Use `Paint` / `METRICS` tokens only (no raw color literals in `view.rs`). Every interactive control must have a stable `.key("...")` and accessible `.label("...")`.
- **Zero idle redraws & determinism:** `poll` returns `true` only when visible state changed; `clippy.toml` bans `std::env::var` and `SystemTime::now`.

## Commands
```sh
scripts/check                                      # fmt, code-shape, clippy, tests
scripts/check ui_tests::                           # targeted UI invariant tests
OUT=../../.j2v/preview-snaps TREE=1 scripts/snap-set.sh ready
```
