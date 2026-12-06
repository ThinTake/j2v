# J2V-Rust Implementation Plan: Authoring Ergonomics & High-Craft Motion (Phases 7–13)

Continuation of [`presenter-and-telemetry.md`](./presenter-and-telemetry.md). Each phase below is self-contained, respects the workspace crate dependency graph, and can be implemented and verified independently by an AI coding agent.

---

## Phase 7: Declarative `<diagram>` / `<flow>` Node

### Goal
Eliminate raw SVG coordinate math for architecture diagrams and flowcharts. Agents declare topology (`nodes`, `edges`, `steps`), and Rust computes a clean, collision-free layered layout, renders it in Skia, and registers every sub-node and edge in the target resolver so `<presenter>` can circle `#arch:api` or trace `#arch:api->db`.

### Files to Create / Modify
1. **Create** `crates/j2v-render/src/diagram_node.rs`
2. **Modify** `crates/j2v-render/src/lib.rs` (export `pub mod diagram_node;`)
3. **Modify** `crates/j2v-render/src/painter.rs` (dispatch `"diagram"` and alias `"flow"`)
4. **Modify** `crates/j2v-render/src/target.rs` (add `SubTarget::DiagramNode(String)` and `SubTarget::DiagramEdge(String, String)`)
5. **Modify** `crates/j2v-timeline/src/resolver.rs` (resolve `diagram.attrs.steps[*].at` into `resolved_attr_times` using Phase 1's mechanism)
6. **Modify** `crates/j2v-types/src/validator/nodes.rs` and `schema_spec.rs`

### JSON Schema
```json
{
  "tag": "diagram",
  "id": "arch",
  "style": { "width": "100%", "height": "540px" },
  "attrs": {
    "direction": "LR",              // "LR" | "TB" (default "LR")
    "nodeGap": 48,                  // spacing between nodes in the same rank
    "layerGap": 96,                 // spacing between ranks/columns
    "edgeStyle": "curved",          // "curved" | "orthogonal" | "straight"
    "theme": "card",                // "card" | "minimal" | "pill"
    "nodes": [
      { "id": "client", "label": "Client App", "sublabel": "HTTPS", "icon": "lucide:smartphone", "color": "#2563EB" },
      { "id": "api", "label": "API Gateway", "icon": "lucide:server" },
      { "id": "db", "label": "Postgres", "icon": "lucide:database", "color": "#10B981" }
    ],
    "edges": [
      { "from": "client", "to": "api", "label": "REST" },
      { "from": "api", "to": "db", "label": "SQL", "dashed": false }
    ],
    "steps": [
      { "at": "vo@word:client", "reveal": ["client"] },
      { "at": "vo@word:gateway", "reveal": ["client->api", "api"] },
      { "at": "vo@word:database", "reveal": ["api->db", "db"], "highlight": ["db"] }
    ]
  }
}
```

### Architectural Decisions
- **Deterministic Layered Layout (Simple Sugiyama)**:
  1. **Rank assignment**: Longest-path topological layering (break cycles by reversing back-edges during ranking only).
  2. **Ordering within rank**: Barycenter heuristic (2 passes) to minimize edge crossings.
  3. **Coordinate assignment**: Measure each node box from its label/sublabel text width (clamped to `[140px, 280px]`, height `64–88px`), center each rank within the `<diagram>` container rect, and scale down uniformly if total bounds exceed the container rect so it never overflows.
- **Memoized Pure Layout**: Extract `pub fn compute_diagram_layout(attrs, rect, font_registry) -> DiagramLayout` so both `render_diagram_node` and `target.rs` compute identical coordinates.
- **Step Animation**: Each node/edge checks the earliest `step.at` that reveals it:
  - Nodes animate in over `0.35s` (`scale 0.88 -> 1.0`, `opacity 0 -> 1`, `easeOutCubic`).
  - Edges animate in over `0.45s` by drawing a prefix of their cubic-bezier/orthogonal polyline (`StrokePath` from Phase 2) plus fading in the arrowhead and edge label.
- **Target Integration**: `#arch:api` resolves to `layout.node_rects["api"]` offset by `diagram_abs_rect.origin()`.

### Pitfalls for the Implementing Agent
- Do **not** pull in a heavy external graph layout crate; a ~200-line deterministic topological ranker + barycenter sorter in `diagram_node.rs` is sufficient for 3–15 node video diagrams and keeps compile times fast.
- If `steps` is omitted or empty, render all nodes and edges immediately at `t = 0`.

### Verification
```bash
cargo test -p j2v-render diagram_node
cargo test -p j2v-types validator
```
Add tests: cyclic graph does not infinite-loop; 5-node LR graph stays inside `rect` with zero overlapping node boxes; step reveal at `t < step.at` hides the node and at `t >= step.at + 0.5` shows it.

---

## Phase 8: First-Class `beats` Choreography & Timeline Safety

### Goal
Let agents author progressive scene reveals using a compact scene-level `beats` array that lowers cleanly into node timing and property animations during timeline resolution—without clobbering explicit node `start`/`duration`/`end` overrides, breaking compound time offsets, or missing word-alignment scans. Also verify that stateful nodes (`terminal`, `counter`, `progress`) without `duration`/`end` stay pinned until scene end even when beat-managed.

### Files to Modify
1. `crates/j2v-types/src/scene.rs` (add `SceneBeat` struct and optional `beats: Vec<SceneBeat>` to `Scene`)
2. `crates/j2v-timeline/src/scan.rs` (update `project_uses_word_refs` to scan `scene.beats[*].at` so TTS word alignment triggers when `@word:` refs live only in `beats`)
3. `crates/j2v-timeline/src/resolver.rs` (apply `scene.beats` using parsed `TimeValue` math inside `SceneResolver`—not string concatenation—respecting explicit node timing and parent inheritance; add regression tests for stateful node pinning)
4. `crates/j2v-types/src/validator/structural.rs` & `timeline_refs.rs` (validate `beats[*].at`, `beats[*].stagger`, and target IDs recursively including `#id` normalization; warn when a beat targets a node whose explicit `start`/`triggerBy`/`duration`/`end` overrides or conflicts with the beat)
5. `crates/j2v-types/src/validator/choreography.rs` (recognize beat-managed nodes referenced by `beats[*].show` so they aren't falsely flagged)

### JSON Schema
```json
{
  "id": "scene-pipeline",
  "beats": [
    { "at": "0s", "show": ["#hero"] },
    { "at": "vo@word:pipeline", "show": ["#diagram", "#card-1"], "preset": "fadeInUp", "stagger": "80ms" },
    { "at": "vo@word:latency", "dim": ["#card-1"], "show": ["#card-2"] },
    { "at": "vo@word:summary", "hide": ["#card-1", "#card-2"], "show": ["#takeaway"] }
  ],
  "nodes": [ ... ]
}
```

### Architectural Decisions
- **Apply `beats` via Parsed `TimeValue` Math, Never String Concatenation**:
  - `parse_time_value` rejects `"0s + 0.08s"` (`try_parse_absolute` has no `+`), `"intro@end + 0.2s + 0.08s"` (`parse_relative_components` splits on the first `+`/`-`), and `"vo@word:x + 0.2s + 0.08s"` (`split_word_offset` splits right-to-left once).
  - Do **not** build strings like `format!("{} + {}s", beat.at, offset)`. Parse `beat.at` into `TimeValue` once and add `stagger * idx` (or `hide` exit duration) numerically—either as beat fallback times inside `SceneResolver` (`InternalNodeEntry`) or by merging into `TimeValue::Absolute`/`Relative` offsets converted via `fps`.
- **Preserve Precedence: Explicit `start`, `triggerBy`, `duration`, `end`, and Parent Inheritance Win**:
  - In `SceneResolver::resolve_start`, `triggerBy` overrides `start`, and in `resolve_end`, `end` overrides `duration`. Therefore, beats must act as **fallback defaults**, never silently clobbering node-level timing:
  - `show: ["#a", "#b"]` with `stagger: "80ms"`:
    - Only sets node start to `resolve_time_value(&parsed_at) + stagger_secs * idx` when the node has **neither** `triggerBy` **nor** `start`.
    - When `beat.at` resolves to `0.0s` (with `stagger * idx == 0.0`), inject **no** `animationIn` (so Frame 0 stays opaque) and, for child nodes nested under a parent, do **not** override parent `resolve_start(pid)` inheritance with `"0s"`.
    - Only injects `animationIn: { preset: beat.preset.unwrap_or("popIn"), duration: "0.45s" }` when `node.animation_in.is_none()`.
  - `dim: ["#a"]`:
    - Appends a `PropertyAnimation` starting at `beat.at`, `duration: "0.35s"`, interpolating `opacity` to `0.4` (leaving `from` unset so it interpolates smoothly from the node's resolved opacity rather than snapping to `1.0`).
  - `hide: ["#a"]`:
    - Only sets end timing when the node has **neither** explicit `end` **nor** explicit `duration` (if explicit timing exists, preserve it and emit a validator warning).
    - Adds `animationOut: { preset: "fadeOut", duration: "0.3s" }` only when `node.animation_out.is_none()`, resolves the exit end arithmetically as `(beat_time + out_dur).max(resolved_start)` (or `beat_time.max(resolved_start)` consistently—pick one and clamp `>= resolved_start` so `resolved_end < resolved_start` never silently hides the node prematurely).
- **Stateful Node Pinning Verification (`terminal`, `counter`, `progress`)**:
  - `build_resolved_nodes` in `j2v-timeline/src/resolver.rs` already clamps nodes without explicit `end`/`duration` to `end.max(scene_duration)` (and children to parent `end`). Do **not** query `scene_duration` inside `SceneResolver::resolve_end` (which would be circular when `scene.duration` is omitted and `natural_duration` depends on `resolve_end`). Instead, ensure `beats` expansion does not inject artificial `duration`/`end` on stateful nodes except via explicit `hide`, so they remain pinned until scene end.

### Pitfalls for the Implementing Agent
- Normalize beat IDs (`"#card-1"` and `"card-1"`) and search recursively into `node.children`, since cards usually live inside layout `div`s.
- Update `j2v_timeline::project_uses_word_refs` in `crates/j2v-timeline/src/scan.rs` to inspect `scene.beats[*].at`; otherwise `@word:` cues used only in `beats` will skip audio alignment in `j2v-cli` and fail during `resolve_project`.
- Remember that `validate_scene_choreography` and `validate_scene_timeline_and_refs` inspect the raw JSON `Value` before `resolve_project` runs, so both validators must read `scene.beats` directly.

### Verification
```bash
cargo test -p j2v-timeline
cargo test -p j2v-types
```
Add tests: `beats` with `stagger` on both `"0s"` and offset refs (`"vo@word:pipeline + 0.2s"`) produces offset `resolved_start`s without parse errors; explicit `start`/`duration`/`end`/`animationIn` on a node are preserved over beat defaults; `project_uses_word_refs` returns `true` when `@word:` appears only in `scene.beats[*].at`; `at: "0s"` does not inject `animationIn`; `terminal` without `duration` stays active until scene end.

---

## Phase 9: First-Class Brand & Design System Packs (`theme` / `brand.json`)

### Goal
Allow projects to reference a reusable `theme` object or external `brand.json` defining color tokens, surfaces, typography roles, spacing scale, and contrast rules—so agents write `"role": "headline"`, `"surface": "dark"` instead of repeating 10 CSS properties per node.

### Files to Create / Modify
1. **Create** `crates/j2v-types/src/theme.rs`
2. **Modify** `crates/j2v-types/src/project.rs` (add `theme: Option<ThemeSource>` to `Project`)
3. **Modify** `crates/j2v-types/src/node.rs` (add `role: Option<String>` and `surface: Option<String>` to `Node`)
4. **Modify** `crates/j2v-types/src/computed.rs` (inject theme styles before inline `node.style` so inline styles always win)
5. **Modify** `crates/j2v-cli/src/project_load.rs` (load external `theme: { "$ref": "brand.json" }` relative to `project.json`)
6. **Modify** `crates/j2v-types/src/validator/style.rs` (enforce optional `guardrails` defined in the theme)

### JSON Schema (`brand.json`)
```json
{
  "name": "studio-flat",
  "colors": {
    "primary": "#2563EB",
    "secondary": "#F97316",
    "surfaceLight": "#FFFFFF",
    "surfaceDark": "#090D16",
    "inkPrimary": "#0F172A",
    "inkInverse": "#FFFFFF",
    "borderLight": "#E2E8F0",
    "borderDark": "#1E293B"
  },
  "surfaces": {
    "light": { "backgroundColor": "${colors.surfaceLight}", "color": "${colors.inkPrimary}", "borderColor": "${colors.borderLight}" },
    "dark": { "backgroundColor": "${colors.surfaceDark}", "color": "${colors.inkInverse}", "borderColor": "${colors.borderDark}" }
  },
  "roles": {
    "display": { "fontFamily": "Plus Jakarta Sans", "fontSize": "72px", "fontWeight": 700, "letterSpacing": "-1.5px" },
    "headline": { "fontFamily": "Plus Jakarta Sans", "fontSize": "48px", "fontWeight": 700 },
    "body": { "fontFamily": "Inter", "fontSize": "26px", "lineHeight": 1.5 },
    "mono": { "fontFamily": "JetBrains Mono", "fontSize": "22px", "fontVariantNumeric": "tabular-nums" }
  },
  "guardrails": {
    "flatFirst": true,
    "forbiddenPairs": [
      { "fg": "#2563EB", "bg": "#090D16", "reason": "Use #FFFFFF or #F97316 on dark surfaces" }
    ]
  }
}
```

### Architectural Decisions
- **Cascade Precedence**: `UA defaults` < `theme.surfaces[node.surface]` < `theme.roles[node.role]` < `CSS stylesheet` < `node.style`.
- **Variable Exposure**: Automatically populate `project.variables` with `theme.colors.*` (prefixed `theme.*` or top-level if unset) so inline `<svg>` and `attrs.color` can use `${theme.primary}`.
- **Validator Guardrails**: When `guardrails.flatFirst == true`, emit a warning if a node sets `boxShadow` or `linear-gradient`. When `forbiddenPairs` matches a node's resolved `color` + ancestor `backgroundColor`, emit a validation warning with the custom `reason`.

### Pitfalls for the Implementing Agent
- Keep `ThemeSource` supporting inline objects (`"theme": { ... }`), file refs (`"theme": { "$ref": "brand.json" }`), and built-in genre presets (`"theme": "editorial-paper"`, `"theme": "chalkboard"`, `"theme": "broadcast"`).

### Verification
```bash
cargo test -p j2v-types theme
cargo test -p j2v-cli
```
Add tests: `role: "headline"` applies font/size while inline `style.fontSize` overrides it; `forbiddenPairs` triggers a warning with exact RFC 6902 pointer.

---

## Phase 10: Scene-Level Narrative Templates

### Goal
Ship 6–8 production-grade scene templates in `templates/` so agents can compose full multi-scene videos in ~150 lines of JSON using `list_templates` / `get_template` rather than hand-building flex shells every time.

### Files to Create / Modify
1. **Create** in `templates/`:
   - `scene-split-explainer.json` (40% copy + kicker + 60% visual slot)
   - `scene-metric-monument.json` (giant animated `<counter>` + context sublabel + bottom proof strip)
   - `scene-code-walkthrough.json` (`<rich-code>` + pinned `<terminal>` + `<presenter>` slot)
   - `scene-comparison-cards.json` (2- or 3-column comparative cards with icons & badges)
   - `scene-news-chyron.json` (full-bleed `<camera>` photo + two-tier lower-third chyron + `PHOTO:` credit)
   - `scene-quote-proof.json` (editorial pull-quote + attribution + side visual)
2. **Modify** `crates/j2v-template/src/registry.rs` (register under category `"scenes"` so `list_templates --category scenes` surfaces them)
3. **Modify** `docs/agent/templates.md` (add the `"scenes"` catalog table)

### Architectural Decisions
- Every template uses `boxSizing: "border-box"`, full `width: "100%"`, `height: "100%"`, safe-zone padding (`72px 112px`), and exposes clean named `<slot>`s (`visual`, `copy`, `footer`) plus props (`kicker`, `title`, `accent`).
- Keep each template readable, modular, and easy to inspect and override with clean formatting (no artificial line-count cap that sacrifices visual craft).

### Verification
```bash
cargo test -p j2v-template
cargo run -p j2v-cli -- templates list --category scenes
```
Render a smoke-test `strip` for each new scene template to verify zero overflow warnings.

---

## Phase 11: Shared-Element "Magic Move" (`morphId`)

### Goal
Automatically animate any element that shares a `morphId` across adjacent scenes by interpolating its resolved Taffy bounding box (`x`, `y`, `width`, `height`), `borderRadius`, and `backgroundColor`/`color`—eliminating manual `translate(...) scale(...)` guesses.

### Files to Modify
1. `crates/j2v-types/src/node.rs` (add `#[serde(default, skip_serializing_if = "Option::is_none")] pub morph_id: Option<String>` to `Node`)
2. `crates/j2v-render/src/transition_blend.rs` (add `MagicMove` transition path)
3. `crates/j2v-render/src/renderer.rs` (when rendering a transition frame between `scene_a` and `scene_b`, pass both `ComputedSceneLayout`s and match nodes by `morph_id`)

### Architectural Decisions
- **How a `morphId` Transition Works at Transition Progress `p` in `[0, 1]`**:
  1. Collect all nodes in `scene_a` with `morph_id = Some(id)` and all nodes in `scene_b` with the same `id`.
  2. **Non-matched nodes**: render using the scene's normal transition (`fade` / `dissolve`, default crossfade over `0.5s`), **skipping** matched `morph_id` nodes in both scene A and scene B passes so they aren't double-drawn.
  3. **Matched pairs `(node_a, node_b)`**:
     - Compute eased progress `e = cubic_bezier(0.22, 1.0, 0.36, 1.0)(p)`.
     - Interpolate bounding rect: `lerp_rect(abs_bounds_a, abs_bounds_b, e)`.
     - Interpolate `borderRadius` and `backgroundColor` (via existing `j2v_animation::color` Oklab lerp).
     - Crossfade the inner content (rendered into offscreen Skia surfaces for `node_a` at `1 - e` and `node_b` at `e`, scaled cleanly into the interpolated rect) and composite on top.
- **Triggering**: Trigger automatically whenever `scene_b.transition.preset == "morph"` (or whenever two adjacent scenes share any `morphId` and transition duration `> 0`).

### Pitfalls for the Implementing Agent
- Skip `morph_id` nodes during the base `scene_a` / `scene_b` transition rasterization by passing an `Option<&HashSet<String>>` skip-list into `painter.rs`; do not mutate the AST.
- Ensure duplicate `morphId`s inside the *same* scene emit a validation warning in `j2v-types/src/validator/structural.rs`.

### Verification
```bash
cargo test -p j2v-render transition_blend
```
Add a 2-scene test where `#hero` (`morphId: "title"`) moves from center `(600, 400)` in Scene 1 to top-left `(112, 72)` in Scene 2; verify at transition midpoint `p = 0.5` the rendered pixels lie near the interpolated midpoint without ghosting at the start/end corners.

---

## Phase 12: Auto-Foley / Motion-Linked Micro-SFX

### Goal
Automatically schedule subtle, tactile procedural SFX on key visual events (`popIn` mounts, `camera` push-ins, `presenter`/`cursor` clicks, and `annotate`/`presenter` pen strokes) using `j2v-audio`'s existing synth engine—eliminating manual `<audio>` boilerplate.

### Files to Modify
1. `crates/j2v-types/src/project.rs` (add optional `auto_sfx: Option<AutoSfxConfig>` on `Project` / `AudioConfig`)
2. `crates/j2v-audio/src/sfx/schedule.rs` (add `collect_auto_sfx_events(project: &ResolvedProject, cfg: &AutoSfxConfig) -> Vec<SfxEvent>`)
3. `crates/j2v-audio/src/sfx/synth.rs` (ensure soft presets exist: `soft_pop`, `pen_scratch`, `subtle_whoosh`, `soft_click`)
4. `crates/j2v-audio/src/mix.rs` (merge auto-SFX events into the 48 kHz mix bus with automatic ducking beneath `narrator` speech)

### JSON Schema
```json
{
  "autoSfx": {
    "enabled": true,
    "style": "subtle-editorial", // "subtle-editorial" | "crisp-tech" | "minimal"
    "gainDb": -18.0,             // default -18 dB (stays under narration)
    "minGapMs": 180              // debounce rapid staggers so audio never turns into machine-gun clicks
  }
}
```

### Architectural Decisions
- **Event Extraction Rules**:
  - Node with `animationIn` (`popIn`, `scaleIn`, `fadeInUp`) at `t > 0.05s` → `soft_pop` at `node.global_start`.
  - `cursor` or `presenter` `click` / `tap` action → `soft_click`.
  - `presenter` `circle` / `underline` / `box` / `connect` or `<mark annotate>` → `pen_scratch` stretched to `min(action.duration, 0.5s)`.
  - `camera` zoom delta `> 0.12` or scene transition → `subtle_whoosh`.
- **Debounce & Pitch Variation**: Sort all auto-SFX events chronologically; drop any event within `minGapMs` of the previous event of the same type; apply a deterministic ±4% pitch jitter seeded by event index so repeated pops don't sound synthetic.
- **Voice-Safe Mixing**: Apply `-6 dB` ducking whenever a `narrator` is active at that timestamp.

### Verification
```bash
cargo test -p j2v-audio sfx
```
Add tests: 5 staggered cards 60ms apart with `minGapMs: 180` emit 2 debounced cues (not 5); `enabled: false` emits 0 cues; mixed buffer peaks stay below `-12 dBFS`.

---

## Phase 13: Fast Draft Mode (`--draft`) & Selective Motion Blur

### Goal
1. Give agents and humans a 5–10× faster `--draft` preview render flag (720p, 15fps, `ultrafast` x264, `alignMode: "estimate"`).
2. Add optional shutter-angle temporal motion blur for high-craft final renders on fast `camera` pans and transitions.

### Files to Modify
1. `crates/j2v-cli/src/main.rs` (add `--draft` flag on `render` and `--motion-blur <samples>` / `meta.motionBlur`)
2. `crates/j2v-types/src/project.rs` (add optional `motion_blur: Option<MotionBlurConfig>` to `ProjectMeta`: `{ samples: u8, shutterAngle: f32 }`)
3. `crates/j2v-render/src/parallel.rs` (sub-frame accumulation loop when `samples > 1`)
4. `crates/j2v-cli/src/mcp/handlers.rs` & `crates/j2v-server/src/mcp_tools.rs` (add `draft: Option<bool>` to `start_render`)

### Architectural Decisions
- **`--draft` Preset Behavior**:
  - Scales output resolution to max `1280×720` (preserving aspect ratio, ensuring even dimensions for YUV420).
  - Overrides `fps = 15`, `encoder_preset = "ultrafast"`, `crf = 28`, `align_mode = "estimate"`, and forces `motion_blur.samples = 1`.
  - Skips expensive multi-pass filters (e.g., caps Gaussian blur radius) while keeping layout and timing identical.
- **Selective Temporal Motion Blur**:
  - Only activate when `samples > 1` (clamped `2..=4`) **and** the current frame timestamp falls inside an active `camera` animation, fast `transform` tween, or scene transition (zero overhead on calm frames).
  - For frame `i` at timestamp `t`, evaluate `N` sub-frames across `[t - (shutter / (360 * fps)) * 0.5, t + (shutter / (360 * fps)) * 0.5]` (default `shutterAngle = 180.0`) and average RGBA channels in a reusable `Vec<u16>` accumulator buffer per worker thread (zero per-frame heap allocation).

### Verification
```bash
cargo test -p j2v-render parallel
cargo run -p j2v-cli -- render examples/presenter-explainer-demo.json --draft -o .j2v/draft.mp4
```
Verify `--draft` outputs a valid 15fps 720p MP4 and that `samples = 1` vs `samples = 3` on a moving camera produces visibly softened motion edges without changing static frames.

---

## Execution Order Summary (Phases 7–13)

| Phase | Feature | Primary Crate(s) | Complexity | Depends On |
| :--- | :--- | :--- | :--- | :--- |
| **Phase 7** | Declarative `<diagram>` / `<flow>` Node | `j2v-render`, `j2v-timeline`, `j2v-types` | High | Phases 1, 2, 3 |
| **Phase 8** | First-Class `beats` Choreography & Timeline Safety | `j2v-types`, `j2v-timeline` | Medium | None |
| **Phase 9** | Brand & Design System Packs (`theme`) | `j2v-types`, `j2v-cli` | Medium | None |
| **Phase 10** | Scene-Level Narrative Templates | `templates/`, `j2v-template`, `docs/` | Low | Phase 8 (optional) |
| **Phase 11** | Shared-Element Magic Move (`morphId`) | `j2v-types`, `j2v-render` | High | None |
| **Phase 12** | Auto-Foley / Motion-Linked Micro-SFX | `j2v-types`, `j2v-audio` | Medium | Phase 4 (for presenter hooks) |
| **Phase 13** | `--draft` Mode & Selective Motion Blur | `j2v-cli`, `j2v-render`, `j2v-server` | Medium | None |

*(Phases 8, 9, 11, and 13 have zero coupling to each other and can be executed in any order or in parallel branches after Phases 1–6.)*
