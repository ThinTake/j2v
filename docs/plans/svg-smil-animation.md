# J2V-Rust Implementation Plan: SVG SMIL Declarative Animation (`<svg>` Node)

**Target Specification:** W3C Scalable Vector Graphics (SVG) 1.0 Candidate Recommendation (02 August 2000) — Chapter 19: Animation  
**Spec URL:** <https://www.w3.org/TR/2000/CR-SVG-20000802/animate.html>  
**Companion Normative Spec:** SMIL Animation (`[SMILANIM]`)

This plan is structured for autonomous, phase-by-phase execution by an AI coding agent or contributor. Every phase compiles, passes tests independently, preserves the workspace crate dependency graph, and links every feature and test case back to the exact W3C SVG 1.0 CR §19 section.

---

## 1. Architectural Strategy & Rationale

### Why Not `usvg` Alone or Skia `SkSVGDOM`?
- **`usvg` (`0.48`)** explicitly strips all SMIL animation elements (`<animate>`, `<set>`, `<animateMotion>`, `<animateColor>`, `<animateTransform>`, `<mpath>`) during parsing and lowers shapes into immutable `usvg::Path` trees.
- **Skia `SkSVGDOM`** does not implement SMIL timing, interpolation, or the sandwich model, and switching away from `usvg` would break J2V's existing `svg.rs` paint pipeline, `svg_filter.rs`, `SvgAnim` (`step`/`draw`/`highlightIds`), and `target.rs` sub-target bounds.
- **Zero New External Dependencies:** `roxmltree`, `svgtypes`, `kurbo`, and `skia-safe` are already present in `Cargo.lock` (transitive via `usvg`). Promoting `roxmltree` and `svgtypes` to `[workspace.dependencies]` adds zero new crates to the lockfile; XML serialization writes escaped XML directly into `Vec<u8>`.

### Recommended Architecture: Three-Tier Pure-Functional Engine

Replace `SvgCacheEntry.tree: Arc<usvg::Tree>` in `crates/j2v-render/src/svg.rs` with an immutable, `Send + Sync` `Arc<CompiledSvg>` that dispatches automatically:

| Tier | Representation | Trigger Condition | Per-Frame Cost | Spec Coverage |
| :--- | :--- | :--- | :--- | :--- |
| **Tier 0 (`Static`)** | `Arc<usvg::Tree>` | Fast byte scan detects no `<animate` or `<set` tags | **0 µs** (bit-identical to today) | Static SVG |
| **Tier 1 (`FastAnimated`)** | Single `Arc<usvg::Tree>` + compiled paint/transform tracks | Phase 4 optimization: all targets are leaf/group `transform`, `opacity`, `fill`, `stroke`, `stroke-width`, `stroke-dashoffset`, `visibility`, or `display` with no inheritance/defs coupling | **~20–50 µs** (zero re-parse) | Paint & transform subset |
| **Tier 2 (`DomAnimated`)** | Pre-parsed `SvgXmlDom` arena + compiled `SmilTimeline` → `usvg::Tree` at `t` | Default for any SMIL SVG (Phase 1+); handles geometry, path `d` morphing, `viewBox`, `<stop>`, `<fe*>`, `<use>`, `<clipPath>`, `<mask>`, `<text>`, CSS inheritance | **~0.2–1.5 ms** (with frozen/idle snapshot cache) | **100% of W3C §19.2** |

Building **Tier 2 first** guarantees full W3C spec correctness immediately and gives **Phase 4 (Tier 1)** a deterministic pixel-for-pixel reference oracle in CI.

---

## 2. Global Architectural Invariants (Read Before Every Phase)

1. **Pure Functional Evaluation (`frame = f(t)`)**: Never store mutable playback cursors across frames. Parallel workers in `crates/j2v-render/src/parallel.rs` render arbitrary frames out of order. Every `CompiledSvg` evaluation must be a pure, thread-safe function of `smil_time: f64`.
2. **Respect Workspace Crate Boundaries**:
   `j2v-types` → `j2v-timeline` → `j2v-animation` / `j2v-layout` / `j2v-template` → `j2v-render` → `j2v-cli` / `j2v-server`.
   All SMIL parsing, solving, and evaluation live in `crates/j2v-render/src/svg_smil/`. Reuse `j2v_animation::easing::Easing::CubicBezier` for `keySplines`.
3. **Zero Regression on Static SVGs & `SvgAnim`**:
   - Static SVGs (no `<animate*` / `<set` substrings) must stay on Tier 0 with zero extra XML parsing.
   - SMIL must compose cleanly with J2V's existing param-driven `SvgAnim` (`step`, `progress`, `draw`, `drawIds`, `visibleIds`, `highlightIds`, `dimOpacity`), `currentColor` injection, `object-fit`, `object-position`, and `border-radius`.
4. **Layout Cache Stability**: New `<svg>` playback attrs (`smil`, `speed`, `timeOffset`, `time`, `seek`) must be listed in **both** `j2v_render::svg::is_paint_only_svg_anim_attr` and `j2v_template::frame_baker::is_paint_only_anim_attr` so `onFrame` scrubbing never invalidates Taffy's `SceneLayoutCache`.
5. **Security Parity for Isolated Previews**: `crates/j2v-render/src/svg_export.rs` (`preview_svg` / `j2v svg-to-png`) must evaluate animated SVGs through `parse_svg_isolated` so external file `href` resolution stays blocked.
6. **Strict `camelCase` JSON Attrs**: Any new J2V node attributes (`timeOffset`, etc.) follow J2V's `camelCase` convention.

---

## 3. Complete W3C SVG 1.0 CR (§19) Specification Checklist

Reference base URL: `https://www.w3.org/TR/2000/CR-SVG-20000802/animate.html`

> **Scope Note on §19.3 & §19.4 (Scripting / SVG DOM):** J2V is a deterministic headless video renderer without an ECMAScript runtime. Declarative SMIL (§19.2) is implemented in full; interactive DOM event triggers (`click`, `mouseover`, `accessKey`), wallclock sync, and ECMAScript DOM interfaces (§19.3–§19.4) are explicitly non-goals for offline rendering and must degrade gracefully without failing parsing.

### 3.1 Target Identification (§19.2.4 – §19.2.5)
- [x] **Phase 1** — Implicit target element: parent element of the animation element (§19.2.4)
- [x] **Phase 1** — Explicit target element via `xlink:href="#id"` and SVG 2 `href="#id"` (§19.2.4)
- [x] **Phase 1** — `attributeName` resolution for XML attributes and CSS presentation properties (§19.2.5)
- [x] **Phase 1** — `attributeType="CSS | XML | auto"` with inline `style="..."` override handling so `style` properties do not shadow animated XML attributes (§19.2.5)
- [x] **Phase 2** — `attributeType="CSS"` vs `attributeType="XML"` disambiguation when an element has both inline `style` and XML presentation attribute, plus `<style>` stylesheet property override precedence (§19.2.5)
- [x] **Phase 2** — Inheritance propagation when animating inherited properties (e.g., `fill`, `stroke`, `font-size`, `visibility`, `opacity` group cascade) on `<g>` containers (§19.2.9)

### 3.2 Timing Model & Attributes (§19.2.6)
- [x] **Phase 1** — Clock-value grammar: `Full-clock-value` (`hh:mm:ss[.fff]`), `Partial-clock-value` (`mm:ss[.fff]`), `Timecount-value` (`h`, `min`, `s`, `ms`, and unitless seconds) (§19.2.6)
- [x] **Phase 1** — `begin` single & semicolon-separated offset values, including negative offsets (`begin="-1s"`) and `indefinite` (§19.2.6)
- [x] **Phase 1** — `dur` positive clock values, `indefinite`, and `media` (treated as indefinite for non-media elements) (§19.2.6)
- [x] **Phase 1** — `end` single & semicolon-separated offset values (§19.2.6)
- [x] **Phase 1** — `repeatCount` integer, fractional (e.g. `2.5`), and `indefinite` (§19.2.6)
- [x] **Phase 1** — `repeatDur` clock value and `indefinite` (§19.2.6)
- [x] **Phase 1** — `fill="remove | freeze"` post-active behavior (default `remove`) (§19.2.6)
- [x] **Phase 2** — Syncbase values: `id.begin`, `id.end`, `id.begin+offset`, `id.end-offset` with multi-pass DAG resolution and cycle protection (§19.2.6)
- [x] **Phase 2** — Multi-interval expansion from semicolon-separated `begin` and `end` lists (§19.2.6)
- [x] **Phase 2** — `min` and `max` active duration clamping (`min <= activeDur <= max`, ignoring `min > max`) (§19.2.6)
- [x] **Phase 2** — `restart="always | whenNotActive | never"` across multiple begin times (default `always`) (§19.2.6)
- [x] **Phase 2** — Graceful no-op handling for non-deterministic timing tokens (`event-value`, `repeat-value` on interactive triggers, `accessKey-value`, `wallclock-sync-value`, `media-marker-value`) — parsed cleanly and treated as unresolved/never-fired unless paired with a resolved offset/syncbase (§19.2.6)
- [x] **Phase 2** — `id.repeat(n)` syncbase trigger resolution when target repeats deterministically (§19.2.6)

### 3.3 Animation Values & Interpolation Modes (§19.2.7)
- [x] **Phase 1** — Value specification precedence: `values` overrides `from`/`to`/`by` (§19.2.7)
- [x] **Phase 1** — `from`–`to` animation (§19.2.7)
- [x] **Phase 1** — `from`–`by` animation (`to = from + by`) (§19.2.7)
- [x] **Phase 1** — `to`-only animation (smooth interpolation from current underlying value to `to`) (§19.2.7)
- [x] **Phase 1** — `by`-only animation (relative delta from underlying value; implies `additive="sum"`) (§19.2.7)
- [x] **Phase 1** — `values` semicolon-separated list (trimming whitespace; trailing `;` ignored per SVG/SMIL convention) (§19.2.7)
- [x] **Phase 1** — `calcMode="discrete"` (step jumps without interpolation; automatic fallback for non-interpolable types like strings/keywords) (§19.2.7)
- [x] **Phase 1** — `calcMode="linear"` (default for `<animate>`, `<animateColor>`, `<animateTransform>`) (§19.2.7)
- [x] **Phase 2** — `calcMode="paced"` (even pace via Euclidean / RGB / arc-length distance; ignores `keyTimes`/`keySplines`; default for `<animateMotion>`) (§19.2.7)
- [x] **Phase 2** — `calcMode="spline"` with `keyTimes` and `keySplines` cubic Bézier control points (`x1 y1 x2 y2` per interval, comma or space separated) (§19.2.7)
- [x] **Phase 2** — `keyTimes` for `linear`, `spline`, and `discrete` (enforcing `0` start, `1` end for `linear`/`spline`, monotonic non-decreasing validation, fallback on invalid list) (§19.2.7)

### 3.4 Additive & Cumulative Composition — Sandwich Model (§19.2.8)
- [x] **Phase 1** — Priority ordering of competing animations on the same `(element, attribute)`: latest `begin` time wins; ties broken by document order (§19.2.8, `[SMILANIM]`)
- [x] **Phase 1** — `additive="replace"` (default; overrides underlying value and lower-priority animations) (§19.2.8)
- [x] **Phase 2** — `additive="sum"` for numbers, lengths, colors (clamped to `[0, 255]`), lists, and transforms (matrix post-multiplication) (§19.2.8)
- [x] **Phase 2** — `accumulate="none | sum"` (default `none`; adds `floor(iteration) * last_value` for additive types; ignored for `to`-only animations and non-repeating animations) (§19.2.8)
- [x] **Phase 2** — Frozen animation interaction with active animations in the sandwich stack (§19.2.8)

### 3.5 Animation Elements (§19.2.10 – §19.2.14)
- [x] **Phase 1** — `<animate>` element (§19.2.10)
- [x] **Phase 1** — `<set>` element (`to`, timing attrs, `fill`; ignores `additive`/`accumulate`) (§19.2.11)
- [x] **Phase 1** — `<animateColor>` element (`from`/`to`/`by`/`values`, sRGB interpolation + channel clamping `[0..255]`; optional `color-interpolation="linearRGB"` in Phase 2) (§19.2.13)
- [x] **Phase 1** — `<animateTransform>` element with `type="translate | scale | rotate | skewX | skewY"` and 1-, 2-, or 3-argument forms (`rotate(angle [cx cy])`, `scale(sx [sy])`, `translate(tx [ty])`) (§19.2.14)
- [x] **Phase 2** — `<animateMotion>` element:
  - [x] Motion path source precedence: `<mpath xlink:href="#id"/>` > `path="..."` > `values` > `from`/`to`/`by` coordinate pairs (§19.2.12)
  - [x] Full SVG path data commands (`M/m`, `L/l`, `H/h`, `V/v`, `C/c`, `S/s`, `Q/q`, `T/t`, `A/a`, `Z/z`) via `svgtypes::PathParser` → `skia_safe::Path` (§19.2.12)
  - [x] `keyPoints` semicolon-separated distance progress `[0..1]` mapped against `keyTimes` / `keySplines` (§19.2.12)
  - [x] `rotate="auto | auto-reverse | <angle>"` tangent sampling via `skia_safe::PathMeasure::pos_tan` (§19.2.12)
  - [x] `origin="default"` attribute acceptance (§19.2.12)
  - [x] Supplemental transform composition: applies after base `transform` and `<animateTransform>` (§19.2.12)
  - [x] Additive `<animateMotion additive="sum">` and `accumulate="sum"` (§19.2.12)

### 3.6 Animatable Data Types (§19.2.15)
- [x] **Phase 1** — `<number>` / `<integer>` (additive, linear/paced/spline)
- [x] **Phase 1** — `<length>` / `<coordinate>` (unit-preserving when units match, e.g. `px`, `%`, `em`, `cm`, `mm`, `pt`, `in`; px-normalized conversion for absolute CSS units when mixed; additive)
- [x] **Phase 1** — `<color>` / `<paint>` (`#rgb`, `#rrggbb`, `rgb(r,g,b)`, `rgb(r%,g%,b%)`, all 147 SVG named colors, `currentColor`, `none` / `url(#id)` via discrete fallback; additive with `[0,255]` clamp)
- [x] **Phase 1** — `<angle>` (`deg`, `rad`, `grad`, unitless degrees; additive)
- [x] **Phase 1** — Keywords / enums / booleans / `<string>` / `<uri>` (discrete only: `visibility`, `display`, `fill-rule`, `stroke-linecap`, `font-style`, `href`, etc.)
- [x] **Phase 1** — `<transform-list>` via `<animateTransform>` (post-multiplied when `additive="sum"`)
- [x] **Phase 2** — `<list-of-numbers>` / `<list-of-lengths>` / `<points>` / `viewBox` (element-wise interpolation when list lengths match; discrete fallback otherwise; additive)
- [x] **Phase 2** — `<path-data>` (`d` attribute morphing): parse into normalized absolute commands, interpolate matching command signatures (same verb sequence, including `L`/`C`/`Q`/`A` parameters), discrete fallback when topologies differ (§19.2.15)
- [x] **Phase 2** — `<opacity-value>` clamped to `[0.0, 1.0]` and `stop-offset` (`0%..100%` or `0..1`) (§19.2.15)

### 3.7 J2V Engine Integration & Performance (Phases 1–4)
- [x] **Phase 1** — `SvgCache` `CompiledSvg` enum with Tier-0 static zero-overhead fast path
- [x] **Phase 1** — `painter.rs` wiring for both `"svg"` and `"img"`/`"image"` (when `is_svg_source`) driven by `active_state.local_time`
- [x] **Phase 2** — `target.rs` (`svg_sub_rect`) evaluates SMIL at current `local_time` so `<presenter>`, `<callout>`, and `<cursor>` track moving `#svgId:#elemId` / `#svgId:elemId` targets
- [ ] **Phase 3** — J2V `<svg>` playback control attributes: `smil` (bool, default `true`), `speed` (f64, default `1.0`), `timeOffset` (f64, default `0.0`), `time` / `seek` (explicit override, bakeable via `onFrame`)
- [ ] **Phase 3** — Paint-only attribute registration in both `j2v-render/src/svg.rs` and `j2v-template/src/frame_baker.rs`
- [ ] **Phase 3** — Frozen/idle frame snapshot caching (avoid re-parsing `usvg::Tree` when the evaluated override map hash is unchanged from the previous sample, e.g. before first `begin`, between discrete steps, or after all `fill="freeze"` intervals finish)
- [ ] **Phase 3** — CLI `j2v svg-to-png --time <secs>` and MCP `preview_svg` `time` parameter (`SvgPngOptions.time: Option<f64>`)
- `Send + Sync` Cache Invariant (`sendcheck.rs`): `SvgCache` MUST remain `Send + Sync`. `skia_safe::Path` is NOT `Sync`, so never store `skia_safe::Path` inside `CompiledSvg`/`AnimatedSvg`; store path `d` strings or pure-Rust data and construct `skia_safe::Path::from_svg(...)` + `skia_safe::PathMeasure::pos_tan(...)` at evaluation time. Keep `SvgCacheInner.content` (used by `<icon>`) as `Arc<usvg::Tree>` so icon grids incur zero SMIL overhead.
- [ ] **Phase 3** — Documentation updates (`docs/reference/nodes/graphics-and-fx.md`, `crates/j2v-types/src/schema_spec.rs`, validator checks if needed)
- [ ] **Phase 4** — Tier-1 `FastAnimatedSvg` single-parse `usvg::Tree` render-time override engine + pixel-parity CI test suite against Tier 2

---

## 4. Detailed Module & Data Structure Design

### 4.1 Workspace Dependencies (`Cargo.toml` & `crates/j2v-render/Cargo.toml`)
Promote already-locked transitive crates to `[workspace.dependencies]` in root `Cargo.toml` (matching exact versions in `Cargo.lock`):
```toml
roxmltree = "0.21" # 0.21.1 in Cargo.lock
svgtypes = "0.16"  # 0.16.1 in Cargo.lock
```
Add `roxmltree.workspace = true` and `svgtypes.workspace = true` to `crates/j2v-render/Cargo.toml`. Write escaped XML directly into `Vec<u8>` during DOM serialization (avoiding unused workspace dependencies).

### 4.2 New Module Tree: `crates/j2v-render/src/svg_smil/`

```
crates/j2v-render/src/svg_smil/
├── mod.rs        # Public API: has_smil_markup, CompiledSvg, AnimatedSvg, SmilEvalOptions
├── dom.rs        # Owned XML arena (SvgXmlDom), inline style parser/merger, fast serializer
├── timing.rs     # Clock parser, syncbase DAG solver, ActiveInterval computation & O(log n) sampler
├── values.rs     # Typed SmilValue enum, parsers, distance metrics, interpolation, addition
├── motion.rs     # <animateMotion> / <mpath> Skia Path builder, PathMeasure pos+tangent sampler
├── eval.rs       # Sandwich compositor, attribute/style override builder, AnimatedSvg::tree_at(t)
├── fast_path.rs  # Phase 4: Tier-1 eligibility classifier, synthetic-id injector, runtime overrides
└── tests.rs      # Full W3C CR-SVG-20000802 §19 unit + Skia pixel render conformance tests
```

### 4.3 Core Rust Types

```rust
// crates/j2v-render/src/svg_smil/mod.rs
pub enum CompiledSvg {
    /// Tier 0: No SMIL elements present. Zero per-frame cost.
    Static(Arc<usvg::Tree>),
    /// Tier 1 (Phase 4): Single-parse usvg::Tree + runtime node-id overrides.
    FastAnimated(Arc<FastAnimatedSvg>),
    /// Tier 2 (Phase 1): Pre-parsed XML DOM + compiled SMIL tracks -> usvg::Tree at t.
    DomAnimated(Arc<AnimatedSvg>),
}

/// Fast O(n) pre-check before touching roxmltree.
pub fn has_smil_markup(bytes: &[u8]) -> bool {
    // Byte-level substring search for b"<animate" or b"<set" (plus optional namespace prefix like b":animate" / b":set")
    // Handles "<animate ", "<animate>", "<animateColor", "<animateMotion", "<animateTransform", "<set ", "<set/"
}
```

```rust
// crates/j2v-render/src/svg_smil/dom.rs
pub type XmlNodeId = usize;

pub struct SvgXmlDom {
    pub nodes: Vec<XmlNode>,
    pub root: XmlNodeId,
    pub id_map: HashMap<String, XmlNodeId>,
    /// Preserved raw `d` strings of `<path id="...">` elements (including inside `<defs>`)
    /// so `<animateMotion><mpath xlink:href="#id"/></animateMotion>` can resolve them directly.
    pub path_defs: HashMap<String, String>,
}

pub struct XmlNode {
    pub tag: String,
    pub ns_prefix: Option<String>,
    pub attrs: Vec<(String, String)>,        // excludes SMIL elements
    pub inline_style: Vec<(String, String)>, // parsed from `style="..."`
    pub text: Option<String>,
    pub children: Vec<XmlNodeId>,
    pub is_smil_stripped: bool,
}
```

```rust
// crates/j2v-render/src/svg_smil/timing.rs
#[derive(Debug, Clone)]
pub struct ActiveInterval {
    pub begin: f64,
    pub simple_dur: f64,        // f64::INFINITY for dur="indefinite"
    pub active_end: f64,        // f64::INFINITY for indefinite repeat
    pub freeze: bool,
    pub repeat_count: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
pub struct SmilSample {
    pub active: bool,
    pub frozen: bool,
    pub iteration: u32,
    /// Normalized progress in [0.0, 1.0] within the current simple duration.
    pub simple_progress: f64,
    /// The begin time of the winning interval (used by sandwich priority ordering).
    pub interval_begin: f64,
}
```

```rust
// crates/j2v-render/src/svg_smil/values.rs
#[derive(Debug, Clone, PartialEq)]
pub enum SmilValue {
    Number(f64),
    Length(f64, LengthUnit),
    Color(f64, f64, f64), // sRGB 0.0..=255.0 (unclamped during sum, clamped on emit)
    Angle(f64),           // degrees
    NumberList(Vec<f64>),
    Transform(TransformKind, Vec<f64>),
    MotionTransform { tx: f64, ty: f64, angle_deg: Option<f64> },
    PathData(Vec<NormalizedPathCmd>),
    Keyword(String),
}
```

---

## 5. Phased Implementation Plan

### Phase 1: MVP DOM-Patch SMIL Engine (`<animate>`, `<set>`, `<animateColor>`, `<animateTransform>`)

#### Goal
Deliver working, thread-safe SMIL animation inside `<svg>` and `<img>` (SVG source) nodes driven by `active_state.local_time`, covering the core 80% of real-world animated SVGs while preserving 0 µs overhead on static SVGs.

#### Files to Create / Modify
1. **Modify** `Cargo.toml` & `crates/j2v-render/Cargo.toml` (promote `roxmltree` and `svgtypes` to workspace deps).
2. **Create** `crates/j2v-render/src/svg_smil/mod.rs`
3. **Create** `crates/j2v-render/src/svg_smil/dom.rs`
4. **Create** `crates/j2v-render/src/svg_smil/timing.rs`
5. **Create** `crates/j2v-render/src/svg_smil/values.rs`
6. **Create** `crates/j2v-render/src/svg_smil/eval.rs`
7. **Modify** `crates/j2v-render/src/lib.rs` (declare `pub mod svg_smil;`).
8. **Modify** `crates/j2v-render/src/svg.rs`:
   - Store `Arc<CompiledSvg>` inside `SvgCacheEntry`.
   - Keep `get_or_parse` / `get_or_load` backward-compatible (returning `Arc<usvg::Tree>` at `t = 0.0`) and add `get_or_parse_compiled` / `get_or_load_compiled` returning `Arc<CompiledSvg>`.
   - Add `CompiledSvg::tree_at(&self, time_secs: f64, isolated: bool) -> Result<Arc<usvg::Tree>, String>`.
9. **Modify** `crates/j2v-render/src/painter.rs` (lines ~1605 and ~1635):
   - In `"svg"` and `"img"`/`"image"` (when `is_svg_source`), load `CompiledSvg` and evaluate `compiled.tree_at(active_state.local_time.max(0.0), false)`.
   - Pass the resulting `usvg::Tree` into `render_usvg_tree_in_box_anim` unchanged.

#### Key Implementation Details (Phase 1)
- **Inline `style=""` Override Rule (§19.2.5):** Whenever an animation writes a CSS presentation property (`fill`, `stroke`, `opacity`, `fill-opacity`, `stroke-opacity`, `stroke-width`, `stroke-dashoffset`, `visibility`, `display`, `font-size`, etc.), update/replace any matching key in `XmlNode.inline_style` (or remove it if writing the XML attr) so `usvg`'s CSS cascade never lets the static inline `style` win over the animated value.
- **Frozen Last-Value Calculation (§19.2.6):** When `fill="freeze"` and `t >= active_end`, compute `frozen_time = active_end - interval.begin`. If `frozen_time` is an exact positive integer multiple `k` of `simple_dur` (within `1e-9`), the frozen state is `(iteration = k - 1, simple_progress = 1.0)` — **not** `(iteration = k, simple_progress = 0.0)`! (Classic SMIL off-by-one bug.)
- **Transform Stacking (§19.2.14):** Base element `transform="..."` is preserved unless overridden by an `additive="replace"` `<animateTransform>`.

#### Verification (Phase 1)
```bash
cargo test -p j2v-render svg_smil
cargo test -p j2v-render svg
```

---

### Phase 2: Full W3C SVG 1.0 CR Parity (`<animateMotion>`, Syncbase, Splines, Paced, Additive/Accumulate, Path Morphing, Target Tracking)

#### Goal
Reach complete spec parity with W3C SVG 1.0 CR §19.2, including motion paths, chained syncbase timelines, cubic Bézier splines, additive/cumulative composition, path `d` morphing, and live sub-target tracking.

#### Files to Create / Modify
1. **Create** `crates/j2v-render/src/svg_smil/motion.rs`
2. **Modify** `crates/j2v-render/src/svg_smil/timing.rs` (syncbase DAG solver, `min`/`max`, `restart`, multi-interval lists, `id.repeat(n)`).
3. **Modify** `crates/j2v-render/src/svg_smil/values.rs` (`calcMode="paced"`, `calcMode="spline"` using `j2v_animation::easing::Easing::CubicBezier`, `keyTimes`, `keySplines`, `additive="sum"`, `accumulate="sum"`, number-list & path `d` morphing, `color-interpolation="linearRGB"`).
4. **Modify** `crates/j2v-render/src/svg_smil/eval.rs` (full sandwich stack per `(XmlNodeId, attr)`, supplemental `<animateMotion>` matrix placement).
5. **Modify** `crates/j2v-render/src/target.rs` (`svg_sub_rect` / `resolve_svg_sub_target`, line ~649):
   - Read the node's `local_time` from `TargetResolveContext.local_times` and evaluate `compiled.tree_at(t, false)` before calling `tree.node_by_id(svg_id)`.

#### Key Implementation Details (Phase 2)
- **`<animateMotion>` Engine (`motion.rs`, §19.2.12):**
  - Path resolution priority: child `<mpath xlink:href="#id"/>` → `path="..."` attr → `values` pairs → `from`/`to`/`by` pairs.
  - Store path `d` strings or pure-Rust data inside `AnimatedSvg` (`Send + Sync`); construct `skia_safe::Path` at evaluation time via `skia_safe::Path::from_svg` / `svgtypes::PathParser` (converting elliptical arcs `A/a` via `kurbo::SvgArc::to_cubic_beziers` or `skia_safe::PathBuilder::arc_to_rotated` so arc-length sampling is exact).
  - Precompute total length across all contours via `skia_safe::PathMeasure::new(&path, false, None)` (iterate `next_contour()` for multi-subpath motion paths).
  - **Default `calcMode` is `"paced"`** (unlike `<animate>` which defaults to `"linear"`).
  - For `keyPoints` + `keyTimes` + `keySplines`: map `simple_progress` through `keyTimes`/`keySplines` into `distance_fraction ∈ [0, 1]`, then sample `(pos, tangent)` via `PathMeasure::pos_tan(distance_fraction * total_len)`.
  - Rotation angle:
    - `rotate="auto"` → `tangent.y.atan2(tangent.x).to_degrees()`
    - `rotate="auto-reverse"` → `tangent.y.atan2(tangent.x).to_degrees() + 180.0`
    - `rotate="<angle>"` → fixed degrees
  - Emit supplemental transform `translate(pos.x, pos.y) rotate(angle)` **after** the target element's base `transform` and any `<animateTransform>` results.
- **Syncbase DAG Resolution (§19.2.6):**
  - Parse `begin`/`end` tokens into `TimeSpec::{Offset(f64), Syncbase { id, event: Begin|End|Repeat(u32), offset: f64 }, Indefinite, UnresolvedEvent}`.
  - Run fixed-point iterative resolution (capped at `N + 1` iterations where `N` is animation count) so arbitrary forward/backward chains (`a → b → c`) resolve deterministically while cycles terminate safely.
  - For `restart="whenNotActive"`, ignore any candidate begin time that falls strictly inside `[active_begin, active_end)`. For `restart="never"`, keep only the first valid interval.
- **Path `d` Morphing (§19.2.15):**
  - Normalize both endpoints to absolute commands (`M`, `L`, `C`, `Q`, `A`, `Z`, expanding `H`/`V`/`S`/`T` to `L`/`C`/`Q` where helpful so compatible curves morph cleanly).
  - If command verb sequences match, linearly interpolate all numeric arguments (keeping arc flags `large_arc`/`sweep` discrete at `t >= 0.5`). If command signatures differ, fall back to `calcMode="discrete"`.

#### Verification (Phase 2)
```bash
cargo test -p j2v-render svg_smil
cargo test -p j2v-render target
```

---

### Phase 3: Playback Controls, Caching, CLI/MCP Preview & Documentation

#### Goal
Give video authors and AI agents ergonomic controls over SMIL playback, prevent redundant re-parsing on static/frozen spans, and expose `--time` inspection in `j2v svg-to-png` and MCP `preview_svg`.

#### Files to Modify
1. `crates/j2v-render/src/svg.rs` — add `smil`, `speed`, `timeOffset`, `time`, `seek` to `is_paint_only_svg_anim_attr` and helper `resolve_smil_time(attrs, local_time) -> Option<f64>`.
2. `crates/j2v-template/src/frame_baker.rs` (line ~643) — mirror the 5 new keys in `is_paint_only_anim_attr`.
3. `crates/j2v-render/src/painter.rs` — use `resolve_smil_time(attrs, active_state.local_time)` on both `"svg"` and `"img"`/`"image"` SVG branches.
4. `crates/j2v-render/src/svg_smil/eval.rs` — add a small lock-free or `Mutex` bounded snapshot cache inside `AnimatedSvg` keyed by `u64` hash of the evaluated override map (LRU of 8 entries). When a frame lands in a pre-begin, discrete-hold, or post-freeze plateau, `tree_at(t)` hits the cached `Arc<usvg::Tree>` with **0 re-parses**.
5. `crates/j2v-render/src/svg_export.rs`:
   - Add `pub time: Option<f64>` (default `None`, meaning `0.0s`) to `SvgPngOptions`.
   - Compile via `CompiledSvg::from_bytes_isolated` and call `compiled.tree_at(options.time.unwrap_or(0.0), true)`.
6. `crates/j2v-cli/src/main.rs`, `crates/j2v-cli/src/commands/svg.rs`, `crates/j2v-cli/src/mcp/types.rs`, `crates/j2v-cli/src/mcp/handlers.rs`, `crates/j2v-server/src/mcp_tools.rs`:
   - Add `--time <seconds>` to `j2v svg-to-png` and `time: Option<f64>` to `PreviewSvgParams` (`crates/j2v-cli/src/mcp/types.rs`).
7. `crates/j2v-types/src/schema_spec.rs` & `docs/reference/nodes/graphics-and-fx.md` — document native SMIL support and playback attributes (`smil`, `speed`, `timeOffset`, `time`).

#### Node JSON API (Phase 3)
```json
{
  "tag": "svg",
  "id": "orbit",
  "src": "assets/orbit-smil.svg",
  "attrs": {
    "smil": true,
    "speed": 1.0,
    "timeOffset": 0.0
  }
}
```
- When `attrs.time` (or `attrs.seek`) is provided (e.g. driven by `onFrame` or property animation), it overrides `local_time * speed + timeOffset` directly.
- When `attrs.smil == false`, renders static base document (`t = 0` without SMIL overrides).

#### Verification (Phase 3)
```bash
cargo test -p j2v-render svg_export
cargo test -p j2v-cli svg_to_png
cargo test -p j2v-server preview_svg
cargo test -p j2v-template frame_baker
```

---

### Phase 4: Tier-1 Single-Parse Paint/Transform Fast Path

#### Goal
Eliminate per-frame XML serialization + `usvg` re-parsing for the most common animated SVGs (rotating/translating icons, pulsing opacity/fill/stroke, dash-offset loops) while guaranteeing bit/pixel parity with Tier 2.

#### Files to Create / Modify
1. **Create** `crates/j2v-render/src/svg_smil/fast_path.rs`
2. **Modify** `crates/j2v-render/src/svg_smil/mod.rs` (promote eligible SVGs to `CompiledSvg::FastAnimated`).
3. **Modify** `crates/j2v-render/src/svg.rs` (`render_group`, `render_path`, `render_node_anim`):
   - Accept optional `smil_overrides: Option<&HashMap<String, FastNodeOverride>>`.
   - Apply per-node `extra_transform: Option<Matrix>`, `opacity_override: Option<f32>`, `visibility: Option<bool>`, `fill_color: Option<Color4f>`, `stroke_color: Option<Color4f>`, `stroke_width: Option<f32>`, `stroke_dashoffset: Option<f32>`.

#### Tier-1 Eligibility Criteria (Conservative — Fall Back to Tier 2 Otherwise)
An animated SVG qualifies for `CompiledSvg::FastAnimated` **only if all** of the following hold:
1. Every animation element targets one of: `transform`, `<animateMotion>`, `opacity`, `fill`, `stroke`, `stroke-opacity`, `fill-opacity`, `stroke-width`, `stroke-dashoffset`, `visibility`, `display`.
2. Target elements are never inside `<defs>`, `<clipPath>`, `<mask>`, `<pattern>`, `<filter>`, `<linearGradient>`, `<radialGradient>`, or referenced by `<use>`.
3. No animated `fill`/`stroke`/`visibility` targets a `<g>` that has children relying on CSS inheritance overrides (i.e., `fill`/`stroke` only on leaf shapes `<path>`, `<rect>`, `<circle>`, `<ellipse>`, `<line>`, `<polyline>`, `<polygon>`; `transform`, `opacity`, `visibility`, `display` allowed on both `<g>` and leaf shapes).
4. Elements without an existing `id` receive a unique synthetic id (`__j2v_smil_0`, …) injected once before the single `usvg::Tree` parse.
5. Note on `usvg` group flattening: ensure any targeted `<g>` is not collapsed by `usvg` (preserve `id` on `<g>`, which `usvg` retains on `usvg::Group::id()`).

#### Verification (Phase 4)
- Automated parity test renders 15 timestamps across representative Tier-1 SVGs through **both** `FastAnimated` and forced `DomAnimated`, asserting max per-channel pixel diff `<= 1` (anti-aliasing tolerance) and benchmarking frame time `< 100 µs`.

---

## 6. Official W3C Spec Conformance Test Suite

All tests below belong in `crates/j2v-render/src/svg_smil/tests.rs` and map directly to normative examples and edge cases from <https://www.w3.org/TR/2000/CR-SVG-20000802/animate.html>.

### 6.1 W3C Official Example Tests (End-to-End DOM + Skia Pixel Assertions)

| Test ID | Spec Section | W3C Example / Fixture | Sample Timestamps & Assertions |
| :--- | :--- | :--- | :--- |
| **`test_w3c_anim01_all_five_elements`** | §19.2.3 (`Example anim01`) | Full 800×300 SVG combining: (1) `<rect>` `<animate>` on `x` (`300→0`), `y` (`100→0`), `width` (`300→800`), `height` (`100→300`) `0s..9s` `fill="freeze"`; (2) `<g transform="translate(100,100)"><text visibility="hidden">It's alive!` with `<set visibility="visible" begin="3s" dur="6s" fill="freeze"/>`, `<animateMotion path="M 0 0 L 100 100" begin="3s" dur="6s" fill="freeze"/>`, `<animateColor attributeName="fill" from="rgb(0,0,255)" to="rgb(128,0,0)" begin="3s" dur="6s" fill="freeze"/>`, `<animateTransform type="rotate" from="-30" to="0" begin="3s" dur="6s" fill="freeze"/>`, `<animateTransform type="scale" from="1" to="3" additive="sum" begin="3s" dur="6s" fill="freeze"/>`. | **t = 0s:** rect at `(300,100,300,100)`, text hidden (zero text pixels).<br>**t = 3s:** rect at `(200,66.67,466.67,166.67)`, text visible in blue `rgb(0,0,255)` at `-30°`, scale `1`.<br>**t = 6s:** rect at `(100,33.33,633.33,233.33)`, text at motion `(50,50)`, color `rgb(64,0,128)`, rotate `-15°`, scale `2`.<br>**t = 9s & t = 12s (frozen):** rect fills `(0,0,800,300)`, text frozen at motion `(100,100)`, color `rgb(128,0,0)`, rotate `0°`, scale `3`. |
| **`test_w3c_clock_values`** | §19.2.6 (`Clock values`) | Official clock-value examples from §19.2.6. | `02:30:03 == 9003.0`, `50:00:10.25 == 180010.25`, `02:33 == 153.0`, `00:10.5 == 10.5`, `3.2h == 11520.0`, `45min == 2700.0`, `30s == 30.0`, `5ms == 0.005`, `12.467 == 12.467`. |
| **`test_w3c_value_modes_from_to_by_values`** | §19.2.7 (`values`, `from`/`to`, `from`/`by`, `by`) | Four official `<rect>` width examples (10s):<br>1. `values="40; 100; 40"`<br>2. `from="50" to="100"`<br>3. `from="50" by="25"`<br>4. base `width="40"`, `by="30"` | **1:** `t=0→40`, `t=5→100`, `t=10→40`.<br>**2:** `t=0→50`, `t=5→75`, `t=10→100`.<br>**3:** `t=0→50`, `t=5→62.5`, `t=10→75`.<br>**4:** `t=0→40`, `t=5→55`, `t=10→70`. |
| **`test_w3c_discrete_string_font_style`** | §19.2.7 (`calcMode` fallback for strings) | `<text>` animating `font-style` with `values="normal; italic"` over `dur="10s"` (omitting `calcMode`). | Automatically degrades to `discrete`: `t ∈ [0, 5)` → `"normal"`, `t ∈ [5, 10)` → `"italic"`. |
| **`test_w3c_keysplines_table`** | §19.2.7 (`Example keySplines01` – 4-curve table) | `from="10" to="20" dur="4s" calcMode="spline" keyTimes="0;1"` across all 4 official W3C `keySplines` strings:<br>• `"0 0 1 1"`<br>• `".5 0 .5 1"`<br>• `"0 .75 .25 1"`<br>• `"1 0 .25 .25"` | Match W3C normative table within `±0.15`:<br>• `0 0 1 1`: `10.0, 12.5, 15.0, 17.5, 20.0`<br>• `.5 0 .5 1`: `10.0, 11.0, 15.0, 19.0, 20.0`<br>• `0 .75 .25 1`: `10.0, 18.0, 19.3, 19.8, 20.0`<br>• `1 0 .25 .25`: `10.0, 10.1, 10.6, 16.9, 20.0` |
| **`test_w3c_additive_accumulate_rect`** | §19.2.8 (`additive="sum"` + `accumulate="sum"`) | `<rect width="20">` with `<animate attributeName="width" from="0" to="10" dur="10s" repeatCount="5" additive="sum" accumulate="sum" fill="freeze"/>`. | `t=0s→20`, `t=5s→25`, `t=9.999s→30` (end rep 1), `t=19.999s→40` (end rep 2), `t=50s (frozen)→70` (end rep 5). Also verify `accumulate="sum"` is ignored on `to`-only animation. |
| **`test_w3c_animmotion01_mpath_auto_rotate`** | §19.2.12 (`Example animMotion01`) | `<path id="path1" d="M100,250 C 100,50 400,50 400,250"/>` + triangle `<path d="M-25,-12.5 L25,-12.5 L 0,-87.5 z"/>` + `<animateMotion dur="6s" repeatCount="indefinite" rotate="auto"><mpath xlink:href="#path1"/></animateMotion>`. | **t = 0s:** origin at `(100,250)`, tangent straight up (`-90°`).<br>**t = 3s:** apex at `(250,100)` (symmetric cubic midpoint), tangent horizontal right (`0°`).<br>**t = 6s:** wraps cleanly back to `(100,250)` due to `repeatCount="indefinite"`.<br>Verify `rotate="auto-reverse"` adds `180°` and fixed `rotate="45"` stays constant. |

### 6.2 Edge-Case & Regression Tests

| Test ID | Spec Section | What It Verifies |
| :--- | :--- | :--- |
| `test_syncbase_chain_and_cycle_safety` | §19.2.6 | `a` (`0s..2s`) → `b` (`a.end+0.5s`, `dur="2s"`) → `c` (`b.begin+1s`, `dur="1s"`) resolves to `a:[0,2]`, `b:[2.5,4.5]`, `c:[3.5,4.5]`; cyclic `x.begin="y.end"`, `y.begin="x.end"` terminates without panic. |
| `test_restart_modes_and_min_max` | §19.2.6 | `begin="0s; 1s; 5s" dur="3s"` under `restart="always"` (restarts at 1s), `whenNotActive` (ignores 1s, restarts at 5s), and `never` (single `[0,3]` interval); `min="4s"` extends `dur="2s"` with freeze/hold; `max="2s"` truncates `dur="5s"`. |
| `test_negative_begin_and_fractional_repeat` | §19.2.6 | `begin="-1s" dur="4s"` evaluates at `0.25` at `t=0`; `repeatCount="2.5"` ends at `2.5 * dur` and freezes at `0.5` progress. |
| `test_inline_style_override_precedence` | §19.2.5 | `<rect style="fill: #0000ff; opacity: 1" />` animated with `<animate attributeName="fill" to="#ff0000"/>` renders red (not shadowed by inline `style`). |
| `test_xlink_href_external_target` | §19.2.4 | Animation placed outside target element referencing `xlink:href="#targetRect"` mutates `#targetRect`. |
| `test_inheritance_on_group` | §19.2.9 | Animating `fill` on `<g>` cascades to child `<rect>` without explicit fill while preserving child with explicit `fill`. |
| `test_paced_vs_linear_vs_keypoints` | §19.2.7, §19.2.12 | Non-uniform `values="0; 10; 100"` produces constant velocity `50` at `t=50%` under `calcMode="paced"` vs `10` at `t=50%` under `calcMode="linear"`; `<animateMotion keyPoints="0; 0.2; 1" keyTimes="0; 0.5; 1" calcMode="linear">` hits 20% arc length at midpoint. |
| `test_path_d_morph_and_incompatible_fallback` | §19.2.15 | Compatible `M L L Z` morphs smoothly at `t=0.5`; mismatched command counts (`M L Z` → `M C C Z`) degrade cleanly to discrete step without error. |
| `test_color_clamping_and_linear_rgb` | §19.2.13, §19.2.15 | Additive `rgb(200,0,0) + rgb(100,0,0)` clamps to `rgb(255,0,0)` (no overflow wrap); `color-interpolation="linearRGB"` produces brighter mid-gray than sRGB between `#000` and `#fff`. |
| `test_sandwich_priority_and_transform_postmultiply` | §19.2.8, §19.2.14 | Two overlapping `<animateTransform>` (rotate + scale `additive="sum"`) compose in document/begin order; later `begin` with `additive="replace"` supersedes earlier animation while active, then yields on `fill="remove"`. |
| `test_static_svg_tier0_zero_overhead` | J2V Invariant | Static SVG compiles to `CompiledSvg::Static`, `has_smil_markup` returns `false`, and `SvgCache` returns identical `Arc::ptr_eq` across timestamps. |
| `test_parallel_render_determinism` | J2V Invariant | Rendering timestamps `[0.0, 1.5, 3.0, 4.5, 6.0]` concurrently across 8 threads produces byte-identical RGBA buffers to sequential rendering. |
| `test_svg_anim_and_smil_composition` | J2V Invariant | Combining SMIL `<animateTransform>` with J2V `attrs: { draw: 0.5, highlightIds: ["a"] }` applies both cleanly. |
| `test_target_resolver_tracks_smil_motion` | Phase 2 | `resolve_svg_sub_target` for `#mySvg:dot` at `t=0s` vs `t=2s` returns updated translated `KurboRect`. |
| `test_svg_export_time_and_isolation` | Phase 3 | `render_svg_to_png` with `time: Some(3.0)` renders mid-animation pixels and still blocks external `<image href="/etc/passwd"/>`. |
| `test_tier1_vs_tier2_pixel_parity` | Phase 4 | Representative Tier-1 SVGs produce max channel delta `<= 1` against forced Tier-2 DOM evaluation across 15 timestamps. |

---

## 7. Pitfalls for the Implementing Agent

1. **Do NOT use `j2v_animation::color::lerp_color_oklab` for SVG SMIL colors:** SVG 1.0 §19.2.13 / §19.2.15 specifies sRGB channel interpolation (or `linearRGB` when `color-interpolation="linearRGB"` is set). Using Oklab will diverge from browser and W3C test expectations.
2. **Exact-end `fill="freeze"` Off-by-One:** For `dur="2s" repeatCount="3" fill="freeze"`, at `t = 6.0s` (and `t = 10.0s`), `(t - begin) % dur == 0.0`. Do **not** wrap to `simple_progress = 0.0` at the exact end of an active interval; clamp to `iteration = 2, simple_progress = 1.0`.
3. **Semicolon Parsing Gotcha:** Many real-world SVGs end `values="0; 50; 100;"` with a trailing semicolon. Strip a trailing empty segment after trimming whitespace so `values` has 3 entries instead of 4.
4. **Arc Commands in `<animateMotion>`:** Do not drop `A/a` elliptical arc segments when converting `path` into `skia_safe::Path`; use `skia_safe::PathBuilder::arc_to_rotated` (or `kurbo::SvgArc`) so circular orbits work out of the box.
5. **Preserve `currentColor`:** When `style.color` is set on the J2V `<svg>` node, inject `style="color: ..."` into the root `<svg>` before compiling (or pass it as a root override during DOM serialization) so `<animateColor to="currentColor"/>` resolves properly.
6. **Keep `frame_baker.rs` in Sync:** Remember `crates/j2v-template/src/frame_baker.rs:643` duplicates `is_paint_only_svg_anim_attr` to avoid depending on Skia. Update both files in Phase 3 and add a unit test keeping them aligned.
7. **Deterministic Float Formatting:** Format patched numeric values with clean precision (e.g. avoid NaN/Inf, clamp non-negative attributes like `width`, `height`, `r`, `rx`, `ry`, `stroke-width` to `>= 0.0`, and `opacity` to `[0.0, 1.0]`) so `usvg` never rejects an out-of-range interpolated attribute.
