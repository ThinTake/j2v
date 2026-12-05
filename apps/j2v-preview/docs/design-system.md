# `j2v-preview` Design System

> Mandatory reading before modifying `src/view.rs`, `src/theme.rs`, or any UI control.

---

## 1. Token Source & `Paint` Wrapper

All colors, spacing, radii, and text styles come from `Paint` and `METRICS` in [`src/theme.rs`](../src/theme.rs), layered over `rune_theme_opencode::kit(cx.system_dark())`.

- **Rule:** Never put raw hex/RGB color literals or ad-hoc spacing numbers inside `src/view.rs`. Always read `p.*`, `p.k.*`, and `METRICS.*`.
- **Flat-First Aesthetic (ThinTake v1.1):** Depth is established via surface contrast and crisp `1px` `rune::rule(1.0, p.border)` / `.border(1.0, ...)` lines—no outer glows, backdrop blurs, or decorative gradients in UI chrome.

### Dark Studio Surface Palette (`Paint::resolve(true)`)

| Token | Hex | Role |
| :--- | :--- | :--- |
| `canvas_bg` | `#090D16` | Main viewport obsidian backdrop |
| `panel_bg` | `#111726` | Elevated header bar, transport dock, status cards |
| `surface_sub` | `#172033` | Recessed scene rail segments |
| `border` | `#1E293B` | `1px` structural dividers and viewport frame |
| `ink_primary` | `#FFFFFF` | Primary titles and labels |
| `ink_muted` | `#94A3B8` | Timecodes, frame counters, secondary descriptions |
| `accent` | `#F97316` | Saffron studio status indicator |

Light mode (`cx.system_dark() == false`) delegates surfaces, borders, and inks to `rune_theme_opencode::kit(false).c.*`.

---

## 2. Spatial Scale (4 pt Base)

`METRICS` defines the fixed layout grid:

| Token | Points | Usage |
| :--- | :--- | :--- |
| `gap_xs` | `4.0` | Heading-to-detail gap in status cards |
| `gap_sm` | `8.0` | Transport button spacing, dock row gap |
| `gap_md` | `12.0` | Header item gap, scrubber-to-timecode gap |
| `dock_pad_y` | `12.0` | Vertical padding of bottom transport dock |
| `dock_pad_x` / `viewport_pad` | `16.0` | Horizontal gutter and viewport margin |
| `header_h` | `44.0` | Fixed top bar height |
| `volume_w` | `112.0` | Compact audio volume slider width |

---

## 3. Radii & Typography

- **Radii:** `3.2` on the `8×8` Saffron squircle dot (`40%` corner radius), `2.0` on scene rail segments, `METRICS.radius_sm` (`6.0`) on the viewport canvas frame, `METRICS.radius_md` (`8.0`) on status cards.
- **Typography Roles (`Paint`):**
  - `p.title`: `13 pt` `ui_medium` (project title, status headings)
  - `p.label`: `12 pt` `small` (status descriptions)
  - `p.mono_num`: `12 pt` `mono` (timecode `mm:ss.ss`, frame index `fN/M`, volume `%`)

---

## 4. Action Hierarchy & Component Inventory

- **Single Primary Action:** Play/Pause uses `IconButtonVariant::Submit` at `ControlSize::Large`. Secondary transport buttons (`Prev Frame`, `Next Frame`) use `IconButtonVariant::Neutral` (`Regular`); `Mute` uses `IconButtonVariant::Ghost` (`Regular`).
- **Component Mapping:**

| UI Job | Component / Helper | Key Prefix |
| :--- | :--- | :--- |
| Quality switcher | `rune_kit::SegmentedControl` (`Auto`, `25%`, `50%`, `75%`, `100%`) | `header/quality` |
| Metadata pill | `rune_kit::Badge` (`BadgeVariant::Subtle`) | `header/meta` |
| Video canvas | `el().aspect_fit(...).pixels_fit(&app.pixels, SurfaceFit::Fit)` | `viewport/canvas` |
| Status / error card | `status_card(...)` in `src/view.rs` | `viewport/status` |
| Timeline scrubber | `rune_kit::Slider` (`0.0..=duration`) | `timeline/scrubber` |
| Transport buttons | `rune_kit::IconButton` (`&icons::PREV_FRAME`, `PLAY`/`PAUSE`, `NEXT_FRAME`) | `transport/*` |
| Audio controls | `rune_kit::IconButton` (`VOLUME_ON`/`VOLUME_MUTED`) + `Slider` | `audio/*` |

---

## 5. Copy & Accessibility Conventions

- Use **sentence case** for labels, tooltips, and status headings (`"Previous frame"`, `"Could not load project"`).
- Use single-character ellipsis (`…`) for active loading (`"Loading project.json…"`).
- Every interactive control **must** specify a stable `.key("...")` and an accessible `.label("...")` (verified automatically by `every_control_in_every_scene_has_a_name`).
- Sliders use `.hide_label()` + `.value_text(...)` for clean visual density while keeping full AccessKit semantics.

---

## 6. Visual Verification Commands

```sh
# List fixture scenes
cargo run --manifest-path apps/j2v-preview/Cargo.toml -- --list-scenes

# Render light & dark PNGs + JSON tree into .j2v/preview-snaps
OUT=../../.j2v/preview-snaps TREE=1 scripts/snap-set.sh ready playing-50 muted-25 loading error

# Run UI invariant tests & full check loop
scripts/check ui_tests::
scripts/check
```
