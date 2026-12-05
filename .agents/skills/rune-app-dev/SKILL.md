---
name: rune-app-dev
description: "Build, architect, and verify desktop Rust GUI applications with the anomalyco/rune framework across the full lifecycle—from project bootstrapping, Rune rev/[patch.crates-io] pinning, Cargo profiles, and repo docs (AGENTS.md, ARCHITECTURE.md, docs/design-system.md) to day-to-day UI features, rune::machine state machines, tokenized rune-kit views, headless --snap/--tree visual checks, and nextest UI invariants. Use this skill whenever the user is starting a Rune app, setting up a Rune repo for AI-assisted development, adding Rune screens/dialogs/components/scenes, writing Rune design systems or guardrails, or debugging Rune UI layout, accessibility, or redraw issues—even if they only mention 'Rune GUI', 'rune-kit', or building a native Rust desktop app on anomalyco/rune. Do not use for other Rust GUI frameworks (egui, iced, gpui, slint, tauri, dioxus) or for editing anomalyco/rune framework internals itself."
---

# Building Rust GUI Apps with Rune (`anomalyco/rune`)

Guide an AI coding agent to build fast, cohesive, native-feeling desktop Rust GUI apps with `anomalyco/rune` (macOS, Linux, Windows; optional web/mobile pointers). The workflow below distills proven patterns from `anomalyco/opencode-rune` and `anomalyco/hex` into a hybrid default: **decoupled kernel/crate architecture** (so features don't fight over central files or slow down Rust compiles) paired with **headless visual and behavioral verification** (so you can prove what the UI draws and does without guessing).

## Choose Your Entry Point

Load only the reference doc relevant to the current task:

| Task | Read Next |
| --- | --- |
| Bootstrapping a new repo, pinning `anomalyco/rune`, Cargo profiles, `clippy.toml`, `nextest.toml`, `scripts/check` | `references/project-setup.md` |
| Writing or updating `AGENTS.md`, `ARCHITECTURE.md`, or `docs/design-system.md` | `references/docs-and-design-system.md` |
| Designing workspace layers, kernel/Slots/`&mut dyn Host`, `rune::machine`, headless tests (`a11y`, idle frames, isolation, goldens), Labs gate, or `agent-policy` | `references/architecture-and-testing.md` |
| Adding code-shape enforcement or visual snapshot helpers to a repo | Copy & adapt `scripts/code-shape.py` and `scripts/snap-set.sh` |

---

## Core Lifecycle Workflow

### 1. Project Setup & Rune Pinning
Rune apps pin a commit SHA on `anomalyco/rune`'s fast-forward-only `dev` branch. Because Cargo does not inherit `[patch.crates-io]` from git dependencies, every Rune workspace needs Rune's vendored patches (`winit`, `sctk-adwaita`, `parley_engine`, `wgpu-hal`, `naga`, `accesskit_windows`, `accesskit_macos`, `accesskit_atspi_common`, `accesskit_unix`) pinned to the **exact same git URL and `rev`** as `rune`. Mismatched revs silently duplicate Rune or drop patches with `Patch ... was not used`.

When bootstrapping a project (see `references/project-setup.md`):
1. Scaffold with `rune new <name>` (via `rune-cli`) or create a lean workspace:
   - `crates/core` (`#![forbid(unsafe_code)]`, zero Rune deps): domain state, persistence, pure state machines.
   - `crates/ui` (`#![forbid(unsafe_code)]`): `Paint` theme wrapper over `rune-kit`, `METRICS`, `DialogSize`, shared components.
   - `crates/kernel` (`#![forbid(unsafe_code)]`): lightweight `StateSlots`, `OverlayDispatcher`, `CommandRegistry`, `LifecycleScheduler` so features register cleanly instead of editing central switchboards.
   - `features/*` (added as features grow): decoupled feature crates with zero cross-feature deps and `&mut dyn *Host` boundaries.
   - `apps/desktop`: thin Rune host shell (`AppSpec`, OS hosts, `Service::Live` vs `Service::Fixture`, named `SCENES`).
2. Configure fast Cargo profiles (`debug = "line-tables-only"`, deps at `debug = false` + `opt-level = 1`, frame-hot crates `rune`/`rune-text`/`rune-image`/`parley_engine` at `opt-level = 3`, plus `[profile.dev-fast]` and `[profile.perf]`) so dev builds stay fast and small while rendering at 120 Hz.
3. Add `clippy.toml` disallowing `std::env::var` and `std::time::SystemTime::now` (routing through an injected `AppEnv`/clock keeps `--snap`, fixtures, and tests deterministic), plus `.config/nextest.toml` with hung-test timeouts and a `gpu` concurrency group (`max-threads = 2`).
4. Wire `scripts/check` (`cargo fmt --check`, `scripts/code-shape.py --check`, `cargo clippy --all-targets -- -D warnings`, `cargo nextest run`) and `scripts/snap-set.sh`.

### 2. Repo Documentation & Design System
Agents work dramatically better when rules are short, high-signal, and backed by concrete token tables instead of prose walls. Create three documents early (templates in `references/docs-and-design-system.md`):
- **`AGENTS.md` (<80 lines):** Workflow commands, crate map, hard invariants, visual verification rule, and pointers to deep docs. Prefer mechanical enforcement (lints, `clippy.toml`, tests, `code-shape.py`) over adding more prose rules.
- **`ARCHITECTURE.md`:** Crate layering diagram, "Which file do I touch?" wiring table, kernel registration flow, and non-generic (`&mut dyn *Host`) boundary conventions.
- **`docs/design-system.md`:** Mandatory reading before editing any UI view. Defines `rune-kit` + theme tokens (`Paint`), the 4 pt spatial scale (`METRICS`, `MODAL`), concentric radii (`R_inner = R_outer - inset`), typography roles, single-primary-button hierarchy, sentence-case copy rules, and component helper mapping.

### 3. Implementing UI Features & State
Apply these engineering principles on every feature or bug fix (details in `references/architecture-and-testing.md`):

- **Explicit state machines (`rune::machine`):** Model any modal, timed, async, drag, connection, or multi-step flow as one `enum State` (variants hold only data valid in that state) and one pure `fn step(seq: &mut Seq, state: &mut State, event: Event) -> Effects<Effect>`. Fence timers and async responses with `Attempt` so stale completions become no-ops. Avoid flag clusters (`loading: bool`, `error: Option<..>`, `started_at: Option<..>`).
- **Decouple side effects behind a trait or `Service` enum:** Views and feature crates should never call filesystem, network, or OS APIs directly. Expose `Service::Live(...)` vs `Service::Fixture(Vec<Request>)` (or `&mut dyn *Host` + `AppEnv`) so headless scenes and tests exercise real UI flows hermetically.
- **Keep feature boundaries non-generic (`&mut dyn *Host`):** Deferring generics (`<H: Host>`) into `apps/desktop` forces LLVM to re-monomorphize every feature on desktop edits. Keep feature entrypoints concrete or `&mut dyn *Host`, reserving thin generic wrappers for `rune::El`/`Tx` callback edges.
- **Token-only styling & stable `.key(...)` IDs:** Compose `rune-kit` controls and your app's `Paint`/`METRICS`/`DialogSize` helpers; avoid raw color literals and ad-hoc dialog dimensions. Give every interactive control a scoped, stable `.key("pane/control")` and an accessible `.label(...)` (required for icon-only buttons). Stable keys power retained animations, `--tree` inspection, headless `tap()` tests, and accessibility automation.
- **Real Rune view & `rune-kit` API syntax (avoid Tailwind/generic-`El` guesses):**
  - `El` is **non-generic**; `Cx<S>` is generic over app/host state `S`: `fn view(s: &S, cx: &mut Cx<S>) -> El`.
  - Use free constructors `col()`, `row()`, `el()`, `text("...")` (never `El::col()`, `El::row()`, `El::text()`, or `El::empty()` — an empty node is `el()`).
  - Core builders: `.key("pane/id")`, `.w_full()`, `.h_full()`, `.size(w, h)`, `.min_h(0.0)`, `.grow(1.0)`, `.shrink()`, `.padding(p)`, `.px(x)`, `.py(y)`, `.gap(g)`, `.center()`, `.center_y()`, `.fill(color)`, `.radius(r)`, `.border(w, color)`, `.font(style)`, `.color(c)`, `.scroll(ScrollSpec { .. })`, `.virtual_rows(...)`, `.role("...")`, `.label("...")`, `.help("...")`, `.focusable(true)`, `.on_press(|s: &mut S| ...)`, `.on_press_tx(|s: &mut S, tx: &mut Tx| ...)`, `.child(...)` — avoid invented `.bg()`, `.p()`, `.flex_1()`, `.items_center()`, or `.style()`.
  - Context reads: `cx.system_dark()`, `cx.env()`, `cx.layout_size("key") -> Option<[f32; 2]>`, `cx.layout_with("key", |rect| ...)`.
  - `rune_kit` builders finish with `.build(kit) -> El`, e.g. `let k = rune_theme_opencode::kit(cx.system_dark()); Button::new("Save").variant(ButtonVariant::Primary).on_press(|s: &mut S| ...).build(k)` (`IconButton`, `Switch`, `Select`, `SegmentedControl`, `Badge`, `Card`, `Menu`).
- **Rune layout & performance fundamentals:**
  - Start slow work (network, indexing, trays) in `App::on_ready` after frame 1; land post-launch hydration via `tx.instant()` so startup stays still.
  - Bound scrolling flex columns with `.h(..)` / `.h_full()` on an ancestor and `.min_h(0.0)` on intermediate columns above `.scroll(..)`.
  - Use `El::virtual_rows` for large lists, `rune::memo` for stable subtrees, `Cx::layout_size` instead of whole rects during scroll, and `Tx::live_only()` for `Live<f32>` high-frequency motion.
  - Keep `poll` returning `true` only when visible state actually changed, and never do file I/O in the frame loop.
- **Code shape discipline:** Keep Rust source files under 800 non-test lines (1,500 hard cap, tracked via `scripts/code-shape.py`). Place tests in sibling `tests.rs` / `*_tests.rs` (<1,000 lines). Move 3+ `x_*.rs` prefix siblings into an `x/` folder.

### 4. Visual & Behavioral Verification Loop
Never stop at "it compiles" for a GUI change. Close the loop every time:

1. **Add or update a named `--scene`** in `AppSpec::scenes` representing the new screen, modal, empty state, error state, or interaction state (using fixture data that never touches user files).
2. **Render & visually inspect** light and dark themes plus the element/accessibility tree:
   ```sh
   OUT=/tmp/opencode/snaps TREE=1 scripts/snap-set.sh <scene-name>
   ```
   (On GPU-less Linux/containers, set `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json` or `RUNE_ALLOW_NO_GPU=1`.)
   Inspect the generated PNGs directly (using your image-reading tool) and inspect the `.json` tree for layout rects, clipping, alignment, contrast, and accessible names. For animations or transitions, use `--script <file> --strip strip.png` to inspect mid-flight frames.
3. **Run the unified check loop:**
   ```sh
   scripts/check              # fmt, code-shape, clippy (-D warnings), cargo-nextest
   scripts/check ui::         # targeted nextest run during iteration
   ```
   Ensure the four core headless UI invariant tests stay green:
   - `every_control_in_every_scene_has_a_name` (AccessKit tree completeness)
   - `every_scene_stops_asking_for_frames` (zero idle redraw loops + Reduce Motion)
   - `every_scene_render_leaves_the_data_folder_untouched` (hermetic fixtures)
   - Interactive headless flow tests (`tap`, `key`, `scroll_into_view`, `texts`, `sent`)
4. **Optional scaling checks:** Run `rune/scripts/app-audit .` to catch frame-loop anti-patterns, update Linux offscreen visual goldens (`UPDATE_GOLDENS=1`) when enabled, and gate risky/experimental features behind an off-by-default Labs flag.

---

## Strict Invariants vs. Flexible Choices

**Preserve strictly:**
- Exact single `anomalyco/rune` `dev` rev across every Rune dependency and `[patch.crates-io]` entry (`rune check --pins-only` clean).
- Explicit `rune::machine` state machines with `Attempt` fencing for modal/timed/async behaviors.
- Token-only UI styling (`Paint` / `METRICS` / `DialogSize`) and stable `.key(...)` + accessible labels on every control.
- Deterministic injected clock/env (`clippy.toml` bans direct `std::env::var` and `SystemTime::now`).
- 800-line target / 1,500-line hard cap on source files (`scripts/code-shape.py`).
- Visual `--snap` inspection (light + dark) and `scripts/check` before finishing UI changes.

**Adapt freely to the user's app:**
- Domain crate structure and whether to start with `crates/{core,ui,kernel}` + `apps/desktop` before splitting `features/*` crates.
- Visual aesthetic, palette, fonts, and branding (implemented as theme tokens rather than raw view literals).
- Optional layers: offscreen PNG golden snapshots, Labs off-by-default feature flags, deterministic `.github/agent-policy/check.ts` CI, `wasm32` web targets (`apps/web`), or `strobe` release perf benchmarks.
