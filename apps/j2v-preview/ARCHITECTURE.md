# `j2v-preview` Architecture

## 1. Crate & Module Layering

`apps/j2v-preview` is a standalone Cargo workspace excluded from the root `j2v-rust` workspace so `anomalyco/rune`'s `[patch.crates-io]` overrides stay isolated from `crates/j2v-3d` (`vendor/kiss3d`) and headless `j2v` / `j2v-server` builds carry zero GUI dependencies.

```mermaid
flowchart TD
    Main["main.rs (CLI args, AppSpec, SCENES)"]
    View["view.rs (Pure declarative Rune UI)"]
    App["app.rs (PreviewApp, setup, poll, on_key)"]
    Theme["theme.rs (Paint & METRICS tokens)"]
    Icons["icons.rs (Inline vector Rune icons)"]
    Machine["machine.rs (LoadState, ScrubState via rune::machine)"]
    Backend["backend.rs (PreviewService::Live | Fixture)"]
    LiveCore["../../crates/j2v-live-core (Zero Rune deps)"]

    Main --> App
    Main --> View
    Main --> Scenes["scenes.rs (Fixture SCENES)"]
    View --> Theme
    View --> Icons
    View --> App
    App --> Machine
    App --> Backend
    Backend --> LiveCore
    Scenes --> App
```

---

## 2. "Which File Do I Touch?" Wiring Table

| Adding or modifying… | Where it lives | How it wires in |
| :--- | :--- | :--- |
| **Colors, spacing, radii, typography** | `src/theme.rs` | Define tokens on `Paint` / `METRICS`; reference `p.*` and `METRICS.*` in `src/view.rs`. |
| **Vector transport/audio icons** | `src/icons.rs` | Add `pub static ICON: rune::Icon`; render via `IconButton::new(&icons::ICON)`. |
| **Async / drag state transitions** | `src/machine.rs` | Add pure `enum State`, `Event`, `Effect`, `step(...)`, and unit tests in `src/ui_tests.rs`. |
| **Transport / audio / quality UI** | `src/view.rs` | Compose `rune` + `rune_kit` controls with `.key("area/control")` and `.label(...)`. |
| **Keyboard shortcut or event drain** | `src/app.rs` | Handle in `on_key` or `apply_engine_event` (keep `poll` returning `true` only on visible change). |
| **Engine command / playback / audio** | `../../crates/j2v-live-core` | Extend `EngineCommand` / `EngineEvent` and handle in `coordinator.rs` (zero Rune imports). |
| **Snapshot fixture / UI test** | `src/scenes.rs` & `src/ui_tests.rs` | Add `("scene-name", ...)` to `SCENES` using `PreviewService::Fixture`. |

---

## 3. Boundary Conventions

- **Strict GUI/Engine Split:** All Skia rendering (`RenderPool`), frame LRU caching, project loading, and 48 kHz `cpal` audio playback live in `crates/j2v-live-core`. `j2v-preview` communicates solely via `EngineCommand` / `EngineEvent` channels and receives zero-copy `Arc<[u8]>` RGBA frames via `rune::Pixels::set_shared`.
- **Hermetic Fixtures (`PreviewService`):** Views and state transitions never perform direct disk I/O or spawn audio streams. `PreviewService::Live` connects to `EngineCoordinator`; `PreviewService::Fixture` records emitted `EngineCommand`s and supplies synthetic frames so `--snap`, `--tree`, and all `ui_tests` run deterministically.
- **No Idle Redraws:** `EngineCoordinator` invokes Rune's `Waker` only when a new frame or state update is emitted; `poll` drains queued events and returns `false` when idle.
