# Guides & Templates: `AGENTS.md`, `ARCHITECTURE.md`, and `docs/design-system.md`

High-performing Rune repos keep root instructions ultra-lean and push detailed contracts into dedicated reference documents that agents read on demand.

---

## 1. Writing `AGENTS.md` (Target: <80 Lines)

### Principles
- Keep `AGENTS.md` short enough to scan in seconds (both `opencode-rune` and `hex` stay under 70 lines).
- Put only **universal workflow commands**, **repo map**, **non-negotiable cross-cutting invariants**, and **links** to `ARCHITECTURE.md` and `docs/design-system.md`.
- Whenever an agent repeats a mistake, prefer encoding the rule as a compiler lint, `clippy.toml` entry, guardrail script, or test rather than growing `AGENTS.md`.

### Template (`AGENTS.md`)

```markdown
# <App Name> Agent Guide

## Workflow
- Work on feature branches from `dev`; keep PRs focused (<= 600 changed lines).
- Before finishing any change, run `scripts/check` (fmt, code-shape, clippy `-D warnings`, nextest).
- Any change to what the window draws must be visually inspected in light and dark mode via `OUT=/tmp/opencode/snaps TREE=1 scripts/snap-set.sh <scene>` (read the rendered PNGs). Update goldens in the same PR when enabled.
- Keep all `anomalyco/rune` dependencies and `[patch.crates-io]` entries pinned to one `dev` rev (`rune check --pins-only`). Report Rune bugs upstream rather than working around them.

## Repo Map & Deep Docs
- [`ARCHITECTURE.md`](ARCHITECTURE.md): crate DAG, kernel registration, and "Which file do I touch?" guide.
- [`docs/design-system.md`](docs/design-system.md): **mandatory reading before touching any view, dialog, or control** (tokens, spacing, radii, typography, copy).
- `crates/app-core` (`#![forbid(unsafe_code)]`, zero Rune deps): domain models, pure state machines, persistence.
- `crates/app-ui` (`#![forbid(unsafe_code)]`): `Paint` theme wrapper, `METRICS`, `DialogSize`, shared components over `rune-kit`.
- `crates/app-kernel` (`#![forbid(unsafe_code)]`): `StateSlots`, `OverlayDispatcher`, `LifecycleScheduler`, `CommandRegistry`.
- `features/*` (`#![forbid(unsafe_code)]`): decoupled feature crates, zero cross-feature deps, `&mut dyn *Host` boundaries.
- `apps/desktop`: thin Rune host shell, OS integration, `Service::Live` / `Service::Fixture`, and `SCENES`.

## Hard Invariants
- **Explicit state machines (`rune::machine`):** Model every modal, timed, drag, or async flow as one `enum State` + pure `fn step(&mut State, Event) -> Effects` with `Attempt` fencing. Never encode phases in boolean/Option/timestamp clusters.
- **Code shape:** Keep source files under 800 non-test lines (1,500 hard cap via `scripts/code-shape.py`). Put tests in sibling `tests.rs` or `*_tests.rs` (<1,000 lines). Move 3+ `x_*.rs` siblings into `x/`.
- **Tokens & accessibility:** Use `Paint` / `METRICS` / `DialogSize` tokens only (no raw color literals or ad-hoc modal pixel widths). Give every interactive element a stable `.key("pane/control")` and an accessible label (`every_control_in_every_scene_has_a_name`).
- **Performance & determinism:** Start slow work in `App::on_ready`; land post-launch state with `tx.instant()`; no file I/O in the frame loop; `poll` returns `true` only when visible state changed (`every_scene_stops_asking_for_frames`). Use injected `AppEnv`/clock (never `std::env::var` or `SystemTime::now`).
- **Hygiene:** Keep personal paths, secrets, tailnet hostnames, and raw dumps out of commits, fixtures, and screenshots.

## Commands
```sh
scripts/check                       # fmt, code-shape, clippy, cargo-nextest
scripts/check ui::                  # fmt, code-shape, filtered nextest cases
OUT=/tmp/opencode/snaps TREE=1 scripts/snap-set.sh home settings
rune dev                            # local dev loop (hot patching / watch-restart)
```
```

---

## 2. Writing `ARCHITECTURE.md`

### What Makes `ARCHITECTURE.md` Useful to Agents
Agents fail when they have to guess where new state, overlays, shortcuts, or background polls belong. Structure `ARCHITECTURE.md` around three sections:
1. **Strict Downward Crate Layers:** A short table + Mermaid/ASCII diagram showing which crates may depend on which (`apps/* -> features/* -> crates/*`, zero cross-feature deps, `app-core` has zero Rune deps).
2. **"Which File Do I Touch?" Wiring Table:** Exact registration recipes for common tasks:

| Adding… | Where it lives | How it wires into the shell |
| --- | --- | --- |
| **Modal dialog / popover** | `features/<id>/` using `DialogSize` preset | `Feature::register` calls `builder.register_overlay(...)` with layer, key band, and dismiss callback. Zero edits to `view.rs`, `keys.rs`, or `escape.rs`. |
| **Per-window feature state** | `static MY_STATE: Slot<MyState> = Slot::new()` in feature adapter | `builder.register_slot(&MY_STATE)`; read/write via `s.kernel.slots.get(&MY_STATE)`. Never bloat `struct App`. |
| **Per-frame poll / lifecycle hook** | Pure poll fn in `features/<id>/` | `builder.schedule(stage::<STAGE>, "feature.name", ...)` in phases `Ingest -> Derive -> React -> Persist` with `.after("dep")` edges. |
| **Command / shortcut** | Command handler in `features/<id>/` | `builder.add_command(CommandEntry::new(...).keybind("mod+..."))` validated at startup. |
| **New view / state fixture** | `apps/desktop/src/scenes.rs` | Add `("scene-name", |app| ...)` to `SCENES` using `Service::Fixture`. Automatically covered by a11y, idle-frame, and isolation tests. |

3. **Non-Generic (`&mut dyn *Host`) Boundary Rule:** Explain that `features/*` entrypoints take concrete types or `&dyn *Host` / `&mut dyn *Host` (leaving thin `H: *Host + 'static` wrappers only at `rune::El`/`Tx` callback edges) so leaf crates compile once and stay cached.

---

## 3. Writing `docs/design-system.md`

AI agents produce inconsistent UI when spacing, radii, typography, and copy are left implicit. Define a crisp, finite visual grammar before building screens (modeled on `hex/docs/design-system.md`):

### Essential Sections to Include

1. **Token Source & `Paint` Wrapper:**
   - Name your theme foundation (`rune-theme-opencode` or custom `app-theme` crate) and your `Paint` shorthand struct in `crates/app-ui`.
   - Rule: views reference `p.k.c.*` colors, `p.k.ty.*` typography, `p.k.radius.*`, `p.k.elevation.*`, `p.k.motion.*`, and `METRICS`/`DialogSize` — never raw hex literals or magic spacing constants.
2. **Spatial Scale (4 pt Base):**
   - Allowed steps: **2** (title-to-description, tight row gap), **4, 8, 12, 16, 24, 32, 48**.
   - Define fixed horizontal rails (e.g., card edge = `16`, text/control rail = `32`) and named `METRICS` tokens (`gutter`, `row_px`, `section_gap`, `label_gap`, `header_h`, `row_h`, `row_h_described`, `sidebar_w`, `detail_pad`).
   - Define named modal/dialog presets (`DialogSize::{Normal, Large, XLarge}` or `ModalWidth::{Narrow, Medium, Wide}`) so dialogs never invent custom pixel sizes.
3. **Concentric Radius System:**
   - Enforce `R_inner = R_outer - inset` whenever a nested element sits closer to a corner than `R_outer` (compile-time `const` assert where applicable).
   - Map shapes explicitly: badge (`radius.xs` = 2), small control/sidebar item (`radius.sm` = 4), button/input/select (`radius.md` = 6), card/panel (`radius.lg` = 8), modal (`radius.xl` = 10), floating capsule (`14`).
4. **Typography by Role:**
   - Limit to 5–6 sizes (e.g. `22` headline, `18` display, `14` body/title, `13` UI/row, `12` description/mono, `11` meta/tag).
   - Step size or color to create hierarchy rather than placing two identical sizes side-by-side.
   - Use tabular numerals (`'tnum' 1`) for live counters, timers, and aligned columns; reserve monospace for code, paths, and commands.
5. **Action Hierarchy & Motion Rules:**
   - **At most one `ButtonKind::Primary` accent button per screen** (the primary action the user came to perform). Ongoing states use `Secondary` + a status dot; destructive actions use `Danger` + two-step confirmation.
   - **Instant hover set once at window root** (`.hover_motion_within(Anim::INSTANT, Anim::INSTANT)`); never put custom `hover_motion` on individual controls.
   - Reserve `.default_button()` for recoverable dialog confirmations, never irreversible destructive actions.
6. **Component Inventory Table:**
   - Map every UI job ("settings section card", "toggle row", "modal shell", "list + detail", "empty state", "error banner") to the exact helper function in `crates/app-ui` so agents never invent duplicate helpers.
7. **Copy & Accessibility Conventions:**
   - Sentence case for labels, titles, and buttons (proper nouns keep capitals; native macOS menus follow title case).
   - Single-character ellipsis (`…`) for progress ("Saving…") and actions opening a further choice ("Choose file…").
   - Concise one-line control descriptions without trailing periods (two sentences keep periods).
   - Icon-only buttons must specify `.label(...)` (or `.help(...)`) for AccessKit.
8. **Visual Verification Commands:**
   - Include the exact `scripts/snap-set.sh`, `--list-scenes`, `scripts/check ui::`, and golden update commands right at the bottom of `docs/design-system.md`.
