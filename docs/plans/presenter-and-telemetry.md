# J2V-Rust Implementation Plan: Human Presenter Layer & Agent Layout Telemetry (Phases 1–6)

This plan is structured for autonomous execution by an AI coding agent. Every phase is self-contained, compiles and passes tests independently, and specifies exact crate boundaries, file paths, Rust types, edge cases, and verification commands.

---

## Global Architectural Invariants (Read Before Every Phase)

1. **Pure Functional Evaluation (`frame = f(t)`)**: Never store mutable animation state across frames. Every pointer position, micro-drift offset, and stroke prefix must be a pure, deterministic function of `(local_time, seed, resolved_actions, layout)`. Parallel Skia workers (`crates/j2v-render/src/parallel.rs`) render frames out of order.
2. **Respect Crate Dependency Direction**:
   `j2v-types` → `j2v-timeline` → `j2v-animation` / `j2v-layout` / `j2v-template` → `j2v-render` → `j2v-cli` / `j2v-server`.
   Never introduce reverse dependencies (e.g., `j2v-timeline` must not depend on `j2v-render`).
3. **Zero Regressions on Existing Nodes**: `<cursor>`, `<callout>`, and `<mark annotate="...">` must produce bit-identical or behavior-compatible output for all existing projects and tests.
4. **No Per-Frame Allocations Where Avoidable**: Pre-resolve timeline expressions once in `j2v-timeline`. Parse target selectors cleanly and avoid cloning whole `HashMap`s inside `painter.rs`.
5. **Strict `camelCase` JSON**: All new JSON attributes and schema fields use `#[serde(rename_all = "camelCase")]`.

---

## Phase 1: Nested Timeline Resolution (`@word:` Inside `attrs`)

### Goal
Allow `presenter.attrs.actions[*].at`, `presenter.attrs.actions[*].until`, and `cursor.attrs.waypoints[*].time` to accept full J2V timeline expressions (`"vo@word:latency"`, `"vo@phrase:\"api gateway\"~end + 0.1s"`, `"card@in:end"`, `"1.5s"`, `"45f"`) and resolve them to scene-relative `f64` seconds during timeline resolution.

### Files to Modify
1. `crates/j2v-timeline/src/types.rs`
2. `crates/j2v-timeline/src/resolver.rs`
3. `crates/j2v-types/src/validator/timeline_refs.rs`
4. `crates/j2v-render/src/cursor_node.rs`

### Architectural Decisions & Exact Signatures

1. **Store resolved nested timestamps on `ResolvedNode`** in `crates/j2v-timeline/src/types.rs`:
   Add a field to `ResolvedNode`:
   ```rust
   #[serde(default, skip_serializing_if = "HashMap::is_empty")]
   pub resolved_attr_times: HashMap<String, f64>,
   ```
   **Key convention** (exact dot-path keys, scene-relative seconds):
   - Cursor waypoints: `"waypoints.0.time"`, `"waypoints.1.time"`, ...
   - Presenter actions: `"actions.0.at"`, `"actions.0.until"`, ...

2. **Resolution Pass in `crates/j2v-timeline/src/resolver.rs`**:
   - Run this pass **after** all scene nodes have their `resolved_start` and `resolved_end` finalized (so forward references to narrators or other nodes work cleanly without complicating the main node DAG).
   - Write a helper `resolve_nested_attr_times(node: &mut ResolvedNode, scene_lookup: &..., fps: u32) -> Result<(), String>` that recurses into `node.children`.
   - For `tag == "cursor"`: iterate `node.node.attrs.get("waypoints")` array; for each element `i`, if `time` is a string or number:
     - Parse via `crate::parser::parse_time_value(...)`.
     - If `TimeValue::Absolute`, convert to seconds (`unit.to_seconds(val, fps)`) and **add `node.resolved_start`** so all values in `resolved_attr_times` are consistently **scene-relative seconds**.
     - If `TimeValue::Relative` (including `@word:`, `@phrase:`, `after:`), resolve using the existing relative-anchor solver against the scene's resolved nodes & narrator `WordTiming` tables.
     - Store in `node.resolved_attr_times.insert(format!("waypoints.{i}.time"), scene_secs)`.
   - For `tag == "presenter"`: iterate `node.node.attrs.get("actions")` array; resolve both `"at"` and optional `"until"` into `"actions.{i}.at"` and `"actions.{i}.until"`.

3. **Update `cursor_node.rs` to prefer pre-resolved times**:
   - Pass `resolved_attr_times: Option<&HashMap<String, f64>>` (and `node_start: f64`) into `evaluate_cursor_with_bounds`.
   - When reading waypoint `i`'s time, check `resolved_attr_times.get(&format!("waypoints.{i}.time"))` first, subtracting `node_start` to obtain node-local seconds. Fall back to existing `parse_time_secs_value` when `None` (preserving all existing unit tests).

4. **Validator Parity (`crates/j2v-types/src/validator/timeline_refs.rs`)**:
   - Scan `cursor.attrs.waypoints[*].time` and `presenter.attrs.actions[*].{at, until}` using the same reference-checking logic used for `node.triggerBy` / `animations[*].triggerBy`, emitting exact RFC 6902 pointers like `/scenes/0/nodes/3/attrs/actions/1/at`.

### Pitfalls for the Implementing Agent
- Do **not** mutate `node.node.attrs` JSON strings in place; keep the AST clean and store resolved floats in `ResolvedNode::resolved_attr_times`.
- Existing `cursor` waypoints use **node-local time** for absolute values (e.g., `"1.5s"` means 1.5s after the cursor mounts), whereas `@word:` anchors are **scene-relative**. Converting both to scene-relative in `resolved_attr_times` and subtracting `node.resolved_start` at evaluation time keeps both modes consistent.

### Verification
```bash
cargo test -p j2v-timeline
cargo test -p j2v-types
cargo test -p j2v-render cursor_node
```
Add unit tests:
- `cursor` waypoint with `"time": "vo@word:deploy"` resolves to the narrator's word start timestamp.
- `presenter` action with `"at": "vo@word:start"` and `"until": "vo@word:end~end"` resolves both keys.
- Invalid `@word:nonexistent` inside `actions[0].at` produces a validation error with RFC 6902 path `/scenes/0/nodes/.../attrs/actions/0/at`.

---

## Phase 2: Reusable `StrokePath` Geometry Engine

### Goal
Extract hand-drawn polyline generation and arclength sampling out of `crates/j2v-render/src/annotate.rs` into a public `StrokePath` API so `<mark annotate="...">` and `<presenter>` share the exact same ink geometry, and `<presenter>` can lock its pen tip to the exact leading edge of any stroke.

### Files to Modify
1. `crates/j2v-render/src/annotate.rs`

### Architectural Decisions & Exact Signatures

1. **Define `StrokePath` in `crates/j2v-render/src/annotate.rs`**:
   ```rust
   #[derive(Debug, Clone)]
   pub struct StrokePath {
       /// Ordered stroke passes/segments (e.g., 2 overlapping circle loops, or 2 cross diagonals).
       pub groups: Vec<Vec<Point>>,
       /// Cumulative arclength per group, matching `groups[g].len()`.
       group_cum_lengths: Vec<Vec<f32>>,
       /// Total arclength across all groups.
       pub total_length: f32,
   }

   impl StrokePath {
       pub fn from_groups(groups: Vec<Vec<Point>>) -> Self { ... }

       /// Returns (tip_position, unit_tangent) at normalized progress in [0.0, 1.0].
       /// Uses arclength parameterization so the pen moves at constant speed regardless of point density.
       pub fn sample_at(&self, progress: f32) -> Option<(Point, (f32, f32))> { ... }

       /// Paints the prefix [0.0..=progress] of all groups in order using `paint`.
       pub fn paint_prefix(&self, canvas: &Canvas, progress: f32, paint: &Paint) { ... }
   }
   ```

2. **Add public builder functions for arbitrary `Rect`s and connectors**:
   ```rust
   pub fn build_rect_stroke_path(
       kind: AnnotationType,
       rect: Rect,
       spec: &AnnotationSpec,
   ) -> StrokePath

   /// Curved hand-drawn connector arrow from `from` to `to` (curve > 0 bows left of vector, < 0 bows right).
   /// Returns 2 groups: [shaft_polyline, arrowhead_polyline] so the pen draws the shaft, then the tip.
   pub fn build_connector_stroke_path(
       from: Point,
       to: Point,
       curve: f32,
       roughness: f32,
       seed: u64,
   ) -> StrokePath
   ```

3. **Refactor existing `paint_annotation` in `annotate.rs`**:
   - For stroke-based kinds (`Underline`, `StrikeThrough`, `Box`, `Circle`, `CrossedOff`, `Bracket`), delegate to `build_rect_stroke_path` + `StrokePath::paint_prefix`.
   - Keep `AnnotationType::Highlight` using its existing wavy filled band polygon, **plus** add a `highlight_centerline_path(rect, spec) -> StrokePath` helper so `<presenter>` can move a highlighter tip along the leading edge of a highlight wipe.

### Pitfalls for the Implementing Agent
- **Arclength vs. index sampling**: The existing `annotate.rs` reveals polylines by point-index prefix. Because `StrokePath::sample_at` uses cumulative Euclidean arclength, ensure `paint_prefix` **also** interpolates the final fractional segment by arclength so the painted ink tip and `sample_at(progress)` match to `< 0.1px` on every frame.
- Keep `Mulberry32` seeding deterministic: `let mut rng = Mulberry32::new(spec.seed);`.

### Verification
```bash
cargo test -p j2v-render annotate
```
Add unit tests:
- `StrokePath::sample_at(0.0)` equals the first point of `groups[0]`; `sample_at(1.0)` equals the last point of the last non-empty group.
- `sample_at(0.5)` on a straight 2-point horizontal line `(0, 0) -> (100, 0)` returns `(50.0, 0.0)` with tangent `(1.0, 0.0)`.
- `build_connector_stroke_path` produces non-empty shaft and arrowhead groups, and identical seeds produce bit-identical points.

---

## Phase 3: Shared Sub-Element Target Resolver (`#id:subtarget`)

### Goal
Create a single, shared target-rect resolver in `j2v-render` so `<presenter>`, `<cursor>`, and `<callout>` can target not just whole nodes (`#card`), but also specific lines of code (`#code:line(4)`), line ranges (`#code:lines(4..6)`), text substrings (`#heading:text("latency")`), table rows/cells (`#tbl:row(2)`, `#tbl:cell(2,1)`), and SVG sub-elements (`#diagram:#db_node`).

### Files to Create / Modify
1. **Create** `crates/j2v-render/src/target.rs`
2. **Modify** `crates/j2v-render/src/lib.rs` (export `pub mod target;`)
3. **Modify** `crates/j2v-render/src/code_node.rs` (extract `pub fn code_line_rect(...) -> Option<KurboRect>`)
4. **Modify** `crates/j2v-render/src/cursor_node.rs` and `crates/j2v-render/src/callout_node.rs` (delegate anchor/target resolution to `crate::target`)

### Architectural Decisions & Exact Signatures

1. **Target Selector Syntax & Parser (`crates/j2v-render/src/target.rs`)**:
   ```rust
   #[derive(Debug, Clone, PartialEq, Eq)]
   pub enum SubTarget {
       Whole,
       /// 1-based line number: `#code:line(4)`
       Line(usize),
       /// 1-based inclusive line range: `#code:lines(4..6)`
       Lines(usize, usize),
       /// First case-insensitive substring match in a text node: `#copy:text("0.48ms")`
       Text(String),
       /// 1-based table row (0 = header): `#tbl:row(2)`
       Row(usize),
       /// 1-based (row, col): `#tbl:cell(2,1)`
       Cell(usize, usize),
       /// Nested SVG element ID: `#arch:#db_node`
       SvgId(String),
   }

   #[derive(Debug, Clone, PartialEq, Eq)]
   pub struct TargetSelector {
       pub node_id: String,
       pub sub: SubTarget,
   }

   pub fn parse_target_selector(raw: &str) -> TargetSelector
   ```

2. **Resolution Context & Function**:
   ```rust
   pub struct TargetResolveContext<'a> {
       pub scene_nodes: &'a [&'a ResolvedNode],
       pub abs_bounds: &'a HashMap<String, KurboRect>,
       pub font_registry: &'a FontRegistry,
       pub svg_cache: &'a SvgCache,
       pub paragraph_cache: Option<&'a crate::text::ParagraphCache>,
       pub local_times: Option<&'a HashMap<String, f64>>, // for scrolled code_node
   }

   pub fn resolve_target_rect(
       raw_target: &str,
       ctx: &TargetResolveContext<'_>,
   ) -> Option<KurboRect>

   pub fn resolve_anchor_point(rect: &KurboRect, anchor: &str) -> (f32, f32)
   ```

3. **Sub-Target Geometry Implementations**:
   - `SubTarget::Whole`: `ctx.abs_bounds.get(&sel.node_id).copied()`.
   - `SubTarget::Line(n)` / `SubTarget::Lines(a, b)`: Look up the `ResolvedNode` by `node_id`. If `tag` is `"code"` or `"rich-code"`, call `code_node::code_line_rect(node, node_abs_rect, a, b, local_time)`. Use the exact same `line_height = font_size * 1.55`, header chrome height, padding, and scroll offset math already in `code_node.rs`.
   - `SubTarget::Text(needle)`: Look up the `ResolvedNode`. If it is a text-bearing tag (`p`, `h1`–`h6`, `span`, `div`, `li`), shape its paragraph using `text::create_paragraph` at `node_abs_rect.width()`, find the byte/UTF-16 range of `needle`, call `paragraph.get_rects_for_range(...)`, union the returned rects, and offset by `(node_abs_rect.x0, node_abs_rect.y0)`.
   - `SubTarget::SvgId(svg_id)`: Look up the `svg` node, fetch its parsed `usvg::Tree` from `svg_cache`, call `tree.node_by_id(svg_id)` → `.abs_bounding_box()`, and map from SVG `viewBox` space into `node_abs_rect` using the node's `ObjectFit` transform.
   - `SubTarget::Row(r)` / `SubTarget::Cell(r, c)`: Compute row/cell offsets from `table` attrs + `node_abs_rect` in a helper `table_node::table_cell_rect(...)`.

### Pitfalls for the Implementing Agent
- **1-based indexing for humans/agents**: `:line(1)` is the first line of code (index `0` in Rust). Clamp or return `None` cleanly on `0` or out-of-bounds.
- **Strip leading `#`**: Both `"#api-code:line(4)"` and `"api-code:line(4)"` must parse identically to `node_id = "api-code"`.
- **Fallback safety**: If a sub-target cannot be resolved (e.g., SVG ID missing at runtime), return `None` rather than panicking; callers gracefully fall back or skip.

### Verification
```bash
cargo test -p j2v-render target
```
Add unit tests for:
- Parsing all 7 `SubTarget` variants (with and without leading `#`).
- Resolving `#code:line(1)` vs `#code:line(3)` verifies `y0` increases by `2 * line_height`.
- Resolving `#p:text("world")` on `"Hello world"` returns a rect strictly inside the right half of the paragraph rect.
- Resolving `#diagram:#box1` on an inline `<svg viewBox="0 0 200 100"><rect id="box1" x="100" y="20" width="50" height="40"/></svg>` maps accurately to the rendered rect.

---

## Phase 4: `<presenter>` Node & Human Kinematics

### Goal
Implement the `<presenter>` node (`crates/j2v-render/src/presenter_node.rs`) so agents can direct human-style explanations (pointing, tracing lines, circling/underlining/boxing elements with tip-locked ink, connecting two elements, and resting out of the way).

### Files to Create / Modify
1. **Create** `crates/j2v-render/src/presenter_node.rs`
2. **Modify** `crates/j2v-render/src/lib.rs` (export `pub mod presenter_node;`)
3. **Modify** `crates/j2v-render/src/painter.rs` (dispatch `"presenter"` alongside `"cursor"` and `"callout"`)
4. **Modify** `crates/j2v-types/src/validator/nodes.rs` (register `"presenter"` tag and validate its `attrs`)
5. **Modify** `crates/j2v-types/src/schema_spec.rs` (add `"presenter"` to the schema spec returned by `list_nodes` / `get_project_schema`)

### JSON Schema for `<presenter>`

```json
{
  "tag": "presenter",
  "start": "0s",
  "duration": "until:vo@end + 0.5s",
  "attrs": {
    "tool": "pencil",           // "pencil" | "pointer" | "default" | "laser" | "highlighter" | "none"
    "color": "#F97316",         // primary ink & laser color
    "pointerColor": "#FFFFFF",  // optional override for Bibata cursor body fill
    "pointerBorder": "#0F172A", // optional override for Bibata cursor outline
    "size": 36,                 // pointer glyph size in px (default 34)
    "strokeWidth": 3.5,         // ink stroke width in px (default 3.5)
    "roughness": 1.4,           // hand-drawn wobble (0.0 = clean, default 1.4)
    "humanize": 0.6,            // organic drift & arc intensity 0.0..1.0 (default 0.5)
    "seed": 42,                 // deterministic PRNG seed (default 42)
    "autoHide": "1.5s",         // fade pointer out after idle hold > autoHide (optional)
    "actions": [
      {
        "at": "vo@word:latency",
        "until": "vo@word:spikes~end", // optional; overrides duration
        "duration": "0.7s",            // default varies by verb (see below)
        "do": "circle",                // verb: point | trace | circle | box | underline | bracket | cross | connect | tap | rest
        "target": "#kpi-latency",      // supports #id:subtarget
        "anchor": "center",            // for point/tap (default "center" or "bottom-right")
        "offset": [0, 0],              // [dx, dy] px offset
        "from": "#kpi-latency",        // for connect
        "to": "#p99-chart",            // for connect
        "ink": "underline",            // for trace: "none" | "underline" | "highlight" (default "none")
        "color": "#EF4444",            // per-action ink color override
        "keepInk": true,               // keep drawn ink on screen after action ends (default true for ink verbs)
        "fadeAfter": "4s",             // optional seconds after action end to fade ink out
        "padding": 8,                  // outset around target rect in px
        "curve": 0.25                  // arc curvature for connect or travel
      }
    ]
  }
}
```

### Architectural Decisions & Motion Math

1. **Verb Default Durations & Behavior**:
   - `point`: default `duration = 0.0s` (stays hovering until next action departs).
   - `tap`: default `duration = 0.35s` (click dip `scale 1.0 -> 0.85 -> 1.0` + ripple).
   - `trace`: sweeps pointer tip horizontally across `target` from `(rect.left(), rect.bottom() + 4)` to `(rect.right(), rect.bottom() + 4)` (or vertical midline if `ink == "highlight"`) over `[at, until]`. Default duration if `until` omitted: `1.0s`.
   - `circle`, `box`, `underline`, `bracket`, `cross`: builds `StrokePath` via `annotate::build_rect_stroke_path` with `rect.with_outset((padding, padding))`. Default `duration = 0.75s`. Tip locks to `stroke.sample_at(eased_p)`.
   - `connect`: builds `StrokePath` via `annotate::build_connector_stroke_path` from the closest edge of `from` rect to the closest edge of `to` rect. Default `duration = 0.65s`. Tip locks to `stroke.sample_at(eased_p)`.
   - `rest`: glides smoothly toward `(canvas_w - 60, canvas_h - 60)` and fades pointer opacity to `0.0` over `0.45s` (existing `keepInk` strokes remain visible).

2. **Fitts's-Law Travel Scheduling (Pure `f(t)`)**:
   - Sort actions by resolved `at` time.
   - For action `k` starting at `t_k` with entry point `P_k_start` and previous action `k - 1` ending at `t_prev_end` with exit point `P_prev_end`:
     - Compute Euclidean distance `d = hypot(P_k_start - P_prev_end)`.
     - Desired travel time: `dt = (0.22 + 0.00035 * d).clamp(0.25, 0.75)`.
     - Available gap: `gap = (t_k - t_prev_end).max(0.0)`.
     - Actual travel window: `[t_k - dt.min(gap), t_k]`.
     - Travel easing: `cubic-bezier(0.22, 1.0, 0.36, 1.0)` along a quadratic bezier whose control point is offset perpendicularly by `sign * (d * 0.12).clamp(8.0, 55.0) * humanize` (where `sign` alternates deterministically from `(seed + k)`).
   - Before action 0: if `t < t_0 - 0.45`, pointer is hidden (`opacity = 0`); during `[t_0 - 0.45, t_0]`, pointer enters from the nearest canvas edge with fade-in `0 -> 1`.

3. **Deterministic Micro-Drift (`humanize`)**:
   - During `point` holds, add smooth 2D drift:
     ```rust
     fn micro_drift(t: f64, seed: u64, humanize: f32) -> (f32, f32) {
         if humanize <= 0.001 { return (0.0, 0.0); }
         let p1 = (seed % 997) as f64 * 0.01;
         let p2 = ((seed / 7) % 991) as f64 * 0.01;
         let amp = 2.5 * humanize;
         let dx = ((t * 1.3 + p1).sin() * 0.65 + (t * 2.9 + p2).cos() * 0.35) as f32 * amp;
         let dy = ((t * 1.1 + p2).cos() * 0.65 + (t * 2.3 + p1).sin() * 0.35) as f32 * amp;
         (dx, dy)
     }
     ```

4. **Laser Pointer Tool (`tool: "laser"`)**:
   - Renders a glowing colored core (`radius = size * 0.18`), outer soft halo (`radius = size * 0.45`, alpha `0.28`), and a 6-sample fading trail by evaluating the pointer position at `t - k * 0.018` for `k in 1..=6` with quadratically decaying radius and opacity.

5. **Paint Order Inside `render_presenter_node`**:
   1. Paint all **completed** (`keepInk: true`) and **currently drawing** ink strokes (accounting for `fadeAfter` opacity decay).
   2. Paint click/tap ripples if active.
   3. Paint the pointer tool (`laser`, Bibata `pencil`/`pointer`/`default`, or tilted `highlighter` nib) at the evaluated `(x, y)` hotspot with `pointer_opacity`.

### Pitfalls for the Implementing Agent
- **Scene-origin offset**: Subtract `scene_origin` `(ox, oy)` from scene-space target coordinates so `<presenter>` works even if nested inside a padded container.
- **Zero-size guard**: Do not clip `<presenter>` to a `0x0` box—ensure `presenter` renders across the scene overlay just like `cursor`/`callout`.

### Verification
```bash
cargo test -p j2v-render presenter_node
cargo test -p j2v-types validator
```
Add unit tests:
- Evaluate a 3-action sequence (`point` → `circle` → `rest`) at 5 timestamps; assert pointer tip matches `StrokePath::sample_at(0.5)` mid-circle, ink remains visible during `rest`, and pointer opacity drops to `0.0` after `rest`.
- Render a small synthetic scene with `<presenter>` to an offscreen Skia surface and assert non-zero ink pixels around the target rect.

---

## Phase 5: Deterministic Layout Telemetry (`inspect_layout`)

### Goal
Expose a deterministic JSON layout audit engine that catches visual defects **before** an agent inspects PNGs: sibling overlaps, wrapped pills/headlines, canvas overflows, screen occupancy / dead zones, and WCAG text contrast failures.

### Files to Create / Modify
1. **Create** `crates/j2v-render/src/layout_audit.rs`
2. **Modify** `crates/j2v-render/src/lib.rs` (export `pub mod layout_audit;`)
3. **Modify** `crates/j2v-cli/src/main.rs` (add `inspect --layout` flag)
4. **Modify** `crates/j2v-cli/src/mcp/server.rs`, `handlers.rs`, `types.rs` (expose `inspect_layout` MCP tool)
5. **Modify** `crates/j2v-server/src/mcp_tools.rs` (mirror `inspect_layout` MCP tool on `j2v-server`)

### Architectural Decisions & Exact Output Schema

1. **Core Rust API (`crates/j2v-render/src/layout_audit.rs`)**:
   ```rust
   #[derive(Debug, Clone, Serialize)]
   #[serde(rename_all = "camelCase")]
   pub struct LayoutAuditReport {
       pub scene_id: String,
       pub timestamp: f64,
       pub canvas: [f32; 2],
       pub occupancy_ratio: f32,               // union area of active visible leaf nodes / canvas area
       pub empty_zones: Vec<String>,           // e.g. "bottom 420px empty (y > 660)"
       pub overlaps: Vec<OverlapIssue>,        // non-ancestor visible sibling intersections > 16px^2
       pub text_metrics: Vec<TextAuditItem>,   // nodeId, lineCount, clipped, wrappedPillWarning
       pub contrast_issues: Vec<ContrastIssue>,// nodeId, fg, bg, ratio, threshold
   }

   pub fn audit_scene_layout(
       project: &ResolvedProject,
       scene_idx: usize,
       time_secs: f64,
       font_registry: &FontRegistry,
       layout_cache: &SceneLayoutCache,
   ) -> LayoutAuditReport
   ```

2. **Exact Audit Rules (Keep False Positives Near Zero)**:
   - **Active-node filtering**: Only audit nodes active at `time_secs` (via `j2v_timeline::query::query_active_nodes`) with effective `opacity > 0.05`.
   - **Overlap detection**: Compare pairs `(A, B)` of active visual nodes where:
     - Neither is an ancestor of the other.
     - Neither has tag in `["narrator", "audio", "camera", "particles", "presenter", "cursor", "script"]`.
     - Neither has `allowOverlap: true`.
     - Intersection area is `> 16.0` px² AND `> 5%` of `min(area(A), area(B))`.
   - **Wrapped pill / headline detection**:
     - For every active text node, shape its SkParagraph and call `paragraph.line_number()`.
     - Flag `wrapped_pill: true` if `line_count > 1` and the node has `borderRadius` + `padding` + `word_count <= 4`.
   - **Screen occupancy & dead zones**:
     - Compute bounding union of active non-background content nodes on a coarse 16×9 bitgrid to get `occupancy_ratio`.
     - Report if `max_y < canvas_h * 0.65` (`"bottom {}px empty"`).
   - **WCAG contrast check**:
     - Resolve text `color` and walk ancestors for the nearest opaque `backgroundColor` (falling back to scene `background` if solid color).
     - Compute WCAG 2.1 relative luminance ratio; warn if `< 4.5` for `fontSize < 24px` or `< 3.0` for `fontSize >= 24px`.

3. **CLI & MCP Surface**:
   - CLI: `j2v inspect project.json --layout --time "scene_id@75%" --json`
   - MCP tool: `inspect_layout({ projectPath | projectId, scene?, time? })` (defaults to `scene@75%` if `time` omitted).

### Pitfalls for the Implementing Agent
- **Ignore full-bleed background layers** when computing `occupancy_ratio` and `overlaps` (any node covering `>= 95%` of the canvas with `zIndex <= 0` or `position: absolute` backdrop).
- **Lock fonts properly**: Use the existing `fonts::font_lock` / `create_paragraph` helpers from `text.rs`.

### Verification
```bash
cargo test -p j2v-render layout_audit
cargo test -p j2v-cli mcp_tests
```
Add unit tests:
- Two overlapping `div` cards at `t = 1.0s` produce 1 `OverlapIssue`; if card 2 mounts at `t = 3.0s`, auditing at `t = 1.0s` produces 0 overlaps.
- Low-contrast text on dark background triggers a `ContrastIssue`.
- A 2-word bordered badge wrapping onto 2 lines triggers `wrapped_pill: true`.

---

## Phase 6: Inspect Overlay, Embedded Docs & End-to-End Showcase

### Goal
Make `<presenter>` and `inspect_layout` discoverable and auditable by agents out of the box.

### Files to Create / Modify
1. `crates/j2v-render/src/inspect.rs` (render `<presenter>` dashed paths and numbered action markers when `--inspect-overlay` is enabled)
2. `docs/reference/nodes/interactive-and-cues.md` (document `<presenter>` attributes, verbs, and `#id:subtarget` syntax)
3. `docs/agent/nodes/interactive-and-cues.md` (concise agent cheatsheet + "2–4 gestures per scene" rule)
4. `docs/agent/review-and-qa.md` (add `inspect_layout` as Step 1.5 before `capture_strip`)
5. **Create** `examples/presenter-explainer-demo.json` (a complete 10–12s demo showing `point`, `circle` on a KPI card, `trace` with underline on `#code:line(4)`, `connect` arrow to a chart, and `rest`, synced to a `narrator`).

### Architectural Decisions
- `crates/j2v-docs/build.rs` embeds `docs/` into the binary at compile time. Editing the markdown files above automatically updates `search_docs`, `get_doc`, and `j2v docs show` upon rebuild.
- In `inspect.rs`, draw each resolved presenter action's target rect with a dashed `#F97316` outline and a small numbered badge (`1: point`, `2: circle`, `3: trace`) so agents viewing `--inspect-overlay` PNGs can verify placement in one frame.

### Final End-to-End Verification Checklist
Run all commands from `/home/gem/workspace/j2v-rust`:
```bash
cargo test --workspace
cargo run -p j2v-cli -- validate examples/presenter-explainer-demo.json --align-mode estimate --json
cargo run -p j2v-cli -- inspect examples/presenter-explainer-demo.json --layout --time "0@75%" --json
cargo run -p j2v-cli -- strip examples/presenter-explainer-demo.json -n 6 -c 3 -o .j2v/presenter-strip.png
cargo run -p j2v-cli -- frame examples/presenter-explainer-demo.json -t "0@60%" --inspect-overlay -o .j2v/presenter-inspect.png
```

---

## Execution Order Summary (Phases 1–6)

| Phase | Crate(s) | Estimated Complexity | Unblocks |
| :--- | :--- | :--- | :--- |
| **Phase 1** | `j2v-timeline`, `j2v-types`, `j2v-render` | Medium | `@word:` sync on `cursor` & `presenter` |
| **Phase 2** | `j2v-render` (`annotate.rs`) | Medium | Tip-locked hand-drawn ink paths |
| **Phase 3** | `j2v-render` (`target.rs`, `code_node.rs`) | Medium | `#id:line(n)`, `:text("...")`, `:#svg_id` |
| **Phase 4** | `j2v-render`, `j2v-types` | High | `<presenter>` node & human kinematics |
| **Phase 5** | `j2v-render`, `j2v-cli`, `j2v-server` | Medium | `inspect_layout` deterministic QA |
| **Phase 6** | `j2v-render`, `docs/`, `examples/` | Low | Agent discoverability & visual QA |
