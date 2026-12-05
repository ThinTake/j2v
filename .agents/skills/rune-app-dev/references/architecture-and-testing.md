# Hybrid Architecture, Explicit State Machines & Headless UI Testing

Deep reference combining `opencode-rune`'s decoupled kernel architecture with `hex`'s headless `cargo-nextest` verification pyramid and safe agent governance.

---

## 1. Decoupled Shell Kernel (`crates/app-kernel`)

To prevent parallel AI agents from conflicting on `app.rs`, `view.rs`, `keys.rs`, and `poll.rs`, isolate features behind four lightweight registries assembled once at startup (`KernelBuilder::build()`):

1. **`StateSlots` + static `Slot<T>`:**
   - Stores per-window feature state in `rune::Tracked<T>` cells indexed in O(1) by dense slot ID (no hashing, same tracked-read invalidation as fields on `struct App`).
   - Features declare `static FIND_STATE: Slot<FindState> = Slot::new();`, register `builder.register_slot(&FIND_STATE)`, and read via `s.kernel.slots.get(&FIND_STATE)`.
2. **`LifecycleScheduler` (4 Phases):**
   - Runs per-frame `poll` in deterministic phases: `Ingest -> Derive -> React -> Persist`.
   - Features register `builder.schedule(stage::DERIVE_SEARCH, "find.index", f).after("other")` and `KernelBuilder::build()` validates acyclicity and sorts via Kahn's algorithm with lexicographical tie-breaking (independent of registration order).
3. **`OverlayDispatcher` + `OverlayStack`:**
   - Features register modal dialogs/popovers with a visual layer (`POPOVER`, `DIALOG`, `TOAST`), key-dispatch band (`POPUP`, `MODAL`, `LOW`), Escape band, and dismiss handler.
   - `view.rs` simply calls `overlay_dispatcher.render_all(s, cx)` and `keys.rs`/`escape.rs` dispatch through the pre-sorted bands — adding a modal requires zero edits to core shell files.
4. **`CommandRegistry`:**
   - Registers palette/menu commands and default chords (`mod+k`, etc.), validated at startup for duplicate IDs or missing bindings.

### Non-Generic Feature Host Traits (`&mut dyn *Host`)
Keep feature crate entrypoints non-generic so editing `apps/desktop` does not re-monomorphize every feature crate:

```rust
// features/find/src/lib.rs
#![forbid(unsafe_code)]

pub trait FindHost: app_kernel::AppEnv {
    fn find(&self) -> &FindState;
    fn find_mut(&mut self) -> &mut FindState;
    fn active_document(&self) -> Option<&str>;
}

pub fn poll(host: &mut dyn FindHost, now: f64, tx: &mut rune::Tx) -> bool {
    // Compiled once inside features/find (.rlib)
    ...
}
```

Keep thin generic wrappers (`H: FindHost + 'static`) strictly at `rune::El` event-handler callback edges (`|s: &mut H, tx| ...`). Note that `El` itself is **non-generic** and `Cx<H>` carries `H`:

```rust
use rune::{Cx, El, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant};

pub fn view<H: FindHost + 'static>(host: &H, cx: &mut Cx<H>) -> El {
    let k = rune_theme_opencode::kit(cx.system_dark());
    let wide = cx.layout_size("find/bar").is_some_and(|[w, _]| w >= 420.0);
    row()
        .key("find/bar")
        .w_full()
        .center_y()
        .px(16.0)
        .gap(8.0)
        .fill(k.c.layer_01)
        .child(text(if wide { "Find in document" } else { "Find" }).font(k.ty.ui).color(k.c.text_base))
        .child(
            Button::new("Next")
                .variant(ButtonVariant::Primary)
                .on_press_tx(|h: &mut H, tx: &mut Tx| crate::next_match(h, tx))
                .build(k)
                .key("find/next"),
        )
}
```

---

## 2. Explicit State Machines (`rune::machine`)

Use `rune::machine::{Attempt, Effects, Seq}` for every modal, timed, async, drag, or connection flow. Never encode phases in clusters of `bool`s, `Option`s, and timestamps.

```rust
use rune::machine::{Attempt, Effects, Seq};

pub enum State {
    Idle,
    Saving { attempt: Attempt, due: f64 },
    Failed { message: String },
}

pub enum Event {
    Save { now: f64 },
    Saved { attempt: Attempt },
    TimedOut { attempt: Attempt, now: f64 },
    Dismiss,
}

pub enum Effect {
    StartSave { attempt: Attempt },
    WakeAt(f64),
}

pub fn step(seq: &mut Seq, state: &mut State, event: Event) -> Effects<Effect> {
    match (&*state, event) {
        (State::Idle | State::Failed { .. }, Event::Save { now }) => {
            let attempt = seq.next();
            let due = now + 5.0;
            *state = State::Saving { attempt, due };
            Effects::two(Effect::StartSave { attempt }, Effect::WakeAt(due))
        }
        (State::Saving { attempt, .. }, Event::Saved { attempt: a }) if *attempt == a => {
            *state = State::Idle;
            Effects::none()
        }
        (State::Saving { attempt, due }, Event::TimedOut { attempt: a, now })
            if *attempt == a && now >= *due =>
        {
            *state = State::Failed { message: "Save timed out".into() };
            Effects::none()
        }
        (_, Event::Dismiss) => {
            *state = State::Idle;
            Effects::none()
        }
        _ => Effects::none(), // Stale attempts and invalid events are safe no-ops
    }
}
```

The caller runs `for effect in step(...)` and turns `Effect::WakeAt(due)` into `tx.wake_at(due)`, feeding due timers back into `step` inside `poll`. Because `step` is pure data-in / data-out, unit-testing every transition requires zero mocks or GPU contexts.

---

## 3. Named Fixture Scenes (`AppSpec::scenes`)

Isolate external side effects behind a swappable backend (e.g., `Service::Live(Box<Backend>)` vs `Service::Fixture(Vec<Request>)`). Register a named `SCENES` slice covering every pane, modal, empty state, error state, and locale:

```rust
pub type Scene = (&'static str, fn(&mut App));

pub const SCENES: &[Scene] = &[
    ("home", |app| *app = App::fixture_home()),
    ("home-empty", |app| *app = App::fixture_empty()),
    ("settings", |app| {
        *app = App::fixture_home();
        app.route = Route::Settings;
    }),
    ("confirm-delete", |app| {
        *app = App::fixture_home();
        app.open_modal(Modal::ConfirmDelete);
    }),
];
```

Wired into `AppSpec { scenes: SCENES, ..AppSpec::new(...) }`, every scene immediately works with:
- `--list-scenes`
- `--snap out.png --scene <name> --theme dark|light --size 980x760 --scale 2`
- `--tree out.json --scene <name>`
- `--script demo.json --frames 24 --every 3 --strip strip.png`

---

## 4. The 4 Essential Headless UI Invariant Tests

Create a small headless harness (`apps/desktop/src/ui_tests.rs`) using `rune::Runtime` and `rune::text::TextSystem`. These four tests catch the most common AI-generated GUI bugs automatically:

### Harness Helpers
```rust
fn runtime(scene: &str, dark: bool, size: (f32, f32)) -> rune::Runtime<App> {
    let mut state = App::fixture_default();
    let (_, apply) = SCENES.iter().find(|(n, _)| *n == scene).expect("scene exists");
    apply(&mut state);
    let env = rune::Env { system_dark: dark, scale: 2.0 };
    let text = rune::text::TextSystem::new(rune_theme_opencode::FONTS, rune_theme_opencode::FAMILIES);
    let mut rt = rune::Runtime::with_text(state, view, size, env, text);
    rt.set_srgb_blend(true);
    rt.poll = Some(poll);
    rt.on_key = Some(on_key);
    rt.settle_all();
    rt.frame(0.0);
    rt
}

fn tap(rt: &mut rune::Runtime<App>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element keyed {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    for _ in 0..90 { rt.frame(1.0 / 30.0); }
    rt.settle_all();
    rt.frame(0.0);
}
```

### Invariant 1: Every Control Has an Accessible Name
Walks `rt.accessibility_json()` across every scene and fails if any interactive role (`button`, `switch`, `text-input`, `combo-box`, `slider`, `tab`, `menu-item`, `link`, `list-item`, etc.) or element advertising `"click"` / `"focus"` actions has an empty `name`. Guarantees screen-reader usability and reliable automation selectors.

### Invariant 2: Zero Idle Redraw Loops & Reduce Motion Compliance
```rust
#[test]
fn every_scene_stops_asking_for_frames() {
    let wants_frame = |rt: &mut rune::Runtime<App>| {
        rt.frame(1.0 / 60.0) || rt.has_pending_input() || rt.live_pending()
    };
    for (scene, _) in SCENES {
        let mut rt = runtime(scene, true, (980.0, 760.0));
        for _ in 0..150 { rt.frame(1.0 / 30.0); } // settle 5 s
        rt.set_system_reduced_motion(true);
        for _ in 0..30 { rt.frame(1.0 / 30.0); }
        assert!(
            !(0..30).any(|_| wants_frame(&mut rt)),
            "scene {scene} kept asking for frames under Reduce Motion"
        );
    }
}
```
Catches runaway `poll` loops returning `true` unconditionally, stuck springs, and unguarded infinite animations.

### Invariant 3: Hermetic Fixture Isolation
Create a temp directory with dummy user settings, point env vars (`HOME`, `XDG_*`, `APP_DATA_DIR`) at it, snapshot all file bytes and mtimes, initialize every scene via `rune::tooling::initial_state(&spec, Some(scene))`, and assert the directory snapshot is byte-for-byte unchanged. Guarantees `--snap` and tests never mutate developer data.

### Invariant 4: End-to-End Interactive UI Flows
Drive real clicks (`tap(&mut rt, "nav-settings")`), keyboard input (`rt.key(...)`), and wheel scrolling on `Runtime<App>` and assert on:
- Rendered text via `rt.elements().into_iter().filter_map(|e| e.text)`
- Accessibility state/value via `rt.accessibility_json()`
- Recorded side-effect requests in `Service::Fixture(Vec<Request>)`

---

## 5. Optional Scaling Patterns (Adopt As the App Grows)

- **Offscreen Visual Golden Tests (from `hex/src/rune_ui/offscreen.rs`):** Render scenes with `rune::render::{Gpu, Offscreen, Renderer}` into RGBA buffers and compare against checked-in `tests/golden/*.png` with a small driver tolerance (`CHANNEL_TOLERANCE = 12`, max `0.2%` mismatched pixels). Run on Linux CI using software Vulkan (`VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`) and regenerate intentional updates with `UPDATE_GOLDENS=1`.
- **Labs Feature Gate (from `hex/src/labs/feature.rs`):** Land experimental or agent-contributed features off-by-default under Labs, gated where background work/threads start (not only in UI), with explicit `Everyone` vs `Dev` audiences.
- **Deterministic Agent Policy CI (from `hex/.github/agent-policy/check.ts`):** For autonomous `agent/*` PRs, run a ~120-line zero-AI diff checker from the **base branch SHA** (so PRs cannot weaken their own policy) that flags diffs `> 600` lines or `> 25` files, or additions containing `unsafe`, `Command::new`, network APIs, new URLs/deps, `Cargo.toml`/`build.rs`/`AGENTS.md` edits, or release/signing scripts.
- **Rune Performance Audit:** Periodically run `anomalyco/rune`'s `scripts/app-audit <repo>` to catch `.virtualize` over pre-built rows, blocking I/O in `view`/`poll`, `.window_layout()` reads, and missing `live_only()` calls.
- **Release Performance Benchmarks (`strobe`):** Once core screens stabilize, add `strobe.json` + `perf/*.bench.ts` driving isolated release builds through Rune's AccessKit `.key(...)` `AutomationId`s (zero test hooks needed in release binaries).
