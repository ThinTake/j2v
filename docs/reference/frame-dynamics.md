# Frame Dynamics Reference: Reactive Expressions and Rhai Scripting

> **Agent summary:** `{{ }}` runs once at load (text/styles/ids/data loops), `={{ }}` runs every active frame (single prop: content/style.<p>/attrs.<p>, one level deep), `onFrame` (string or `file:`) for multi-property/stateful logic (returns `#{content,style,attrs}`/String/`()`). Animated `svg` diagrams use paint-only `attrs` (`step progress reveal draw drawIds visibleIds highlightIds dimOpacity smil speed timeOffset time seek`) — Rhai emits numbers, never rebuilt markup (for continuous intra-SVG vector motion/paths/colors without scripts, prefer declarative SVG SMIL). Phase table + gotchas: `j2v docs show agent/frame-dynamics`. Never nest `={{ }}`, never mix into strings, never animate `width` (use `scaleX` + `transformOrigin`), never `transition`/`animation` CSS keys. Banned on table internals — put dynamics on `'table'` or inner spans.

Frame dynamics enable procedural motion, mathematical counters, physics simulations, and audio-reactive visuals across the J2V video timeline. Rather than executing a scripting engine inside the per-frame render loop, J2V utilizes an ahead-of-time pre-baking architecture: scripts compile at project load time, pre-bake property overrides across each node's active lifespan after timeline resolution, and allow multi-threaded Skia render workers to look up pre-computed frame states in $O(1)$ time with zero locks.

---

## 1. Authoring Modalities

J2V provides two distinct mechanisms for defining frame-time logic: inline reactive expressions for scalar properties, and `onFrame` script hooks for multi-property stateful mutations.

### 1.1 Inline Reactive Expressions (`={{ ... }}`)

Inline reactive expressions use the prefix `={{` and closing delimiter `}}`. They allow single-line mathematical expressions to compute dynamic values for textual content, styles, or node attributes:

```json
{
  "tag": "span",
  "attrs": { "target": 250000, "prefix": "$" },
  "content": "={{ format_currency(lerp(0, props.target, ease_out_cubic(progress)), props.prefix, 0) }}",
  "style": {
    "opacity": "={{ clamp(progress * 3.0, 0.0, 1.0) }}",
    "transform": "={{ `translateY(${round(sin(t * 3.0) * 16.0, 2)}px)` }}"
  }
}
```

#### Supported Sites & Hoisting Mechanics
Inline expressions are supported exclusively at three specific targets:
1. `content`: Rewrites the node's textual body.
2. `style.<prop>`: Overrides any scalar style property (e.g., `transform`, `opacity`, `width`, `backgroundColor`).
3. `attrs.<prop>`: Overrides a top-level node attribute (e.g., `attrs.band`, `attrs.target`).

```mermaid
flowchart LR
    A["Raw AST: style.opacity = '={{ ... }}'"] --> B["AST Expansion: Hoist to frameExprs['style.opacity']"]
    B --> C["Typed Parsing: Serde validates clean Style struct"]
    C --> D["Pre-Baking: Evaluate into BakedNodeFrames"]
```

> [!NOTE]
> During template expansion, J2V runs an AST hoisting pass (`hoist_frame_exprs_deep`). It extracts any string starting with `={{` into a node-level `frameExprs` map (`"content"`, `"style.<prop>"`, or `"attrs.<prop>"`), removing the raw placeholder string from `style`. This ensures typed Serde parsers (such as `Option<f32>` for opacity) do not encounter schema validation errors.

#### Escape Syntax & Nested Restrictions
- **Escaping**: If a literal string must begin with `={{`, escape it with a backslash: `"content": "\\={{ literal text }}"`. The unescaping pass will strip the leading backslash and treat the value as static text.
- **Strictly One Level Deep**: Nested expressions inside composite attribute maps or lists (e.g., `"attrs": { "config": { "val": "={{ t * 2 }}" } }`) are rejected at load time with `TemplateError::Expression`:
  ```
  frame expressions (={{ ... }}) are supported on content, style.<prop>, and attrs.<prop> (one level deep). Move this logic into an onFrame hook or a template helper instead.
  ```

---

### 1.2 Node-Level `onFrame` Hooks

For multi-property updates, conditional branching, or stateful physics simulations, define an `onFrame` script hook.

```json
{
  "tag": "div",
  "style": {
    "width": "120px",
    "height": "120px",
    "backgroundColor": "#38bdf8",
    "borderRadius": "28px"
  },
  "onFrame": "if !state.contains(\"x\") { state.x = 0.0; state.v = 0.0; } let target = 120.0; let force = (target - state.x) * 40.0; state.v = (state.v + force * dt) * 0.94; state.x += state.v * dt; #{ style: #{ transform: `translateY(${round(state.x, 2)}px)` } }"
}
```

#### Hook Return Shapes
An `onFrame` script must return one of three types:

| Return Type | Syntax Example | Behavior |
| :--- | :--- | :--- |
| **Object Map** | `#{ content: "...", style: #{ ... }, attrs: #{ ... } }` | Updates any combination of `content`, `style`, and `attrs`. Unspecified keys remain unchanged. |
| **Plain String** | `"Current frame: " + frame` | Equivalent to returning `#{ content: "..." }`. Directly updates the node's text content. |
| **Unit (`()`)** | `()` or implicit block end with no value | Leaves the node unmodified for that specific frame. |

> [!CAUTION]
> If an `onFrame` hook returns a map containing keys other than `content`, `style`, or `attrs`, the pre-baker rejects it with a bake error:
> `onFrame returned unknown key '<key>' (use content, style, attrs)`.

---

## 2. External `.rhai` Script Files

Inline script strings can become unreadable when authoring complex physics or logic. J2V allows delegating the hook implementation to external `.rhai` files using the `file:` prefix.

```json
{
  "tag": "div",
  "attrs": { "audioSrc": "assets/waveform-groove.wav", "phase_offset": 2.4 },
  "onFrame": "file:hooks/pulse.rhai",
  "style": {
    "width": "110px",
    "height": "110px",
    "backgroundColor": "#fb7185",
    "borderRadius": "999px"
  }
}
```

### 2.1 File Evaluation & In-File Functions
When `file:<path>.rhai` is specified:
1. The **entire file** is treated as the `onFrame` hook body and evaluated once per active frame within the node's local frame scope.
2. Helper functions (`fn ...`) can be defined directly at the top of the file. In Rhai, local functions are parsed alongside the script and can be called throughout the hook body:

```rust
// hooks/pulse.rhai
fn heartbeat(t, rate) {
    0.5 + 0.5 * sin(t * rate)
}

let offset = get(props, "phase_offset", 0.0);
state.phase = if state.contains("phase") { state.phase + dt * 2.0 } else { offset };
let pulse = 0.82 + 0.34 * heartbeat(t + offset, 5.2) * (0.35 + 0.65 * ease_out_cubic(progress));

#{
    style: #{
        transform: `scale(${round(pulse * (1.0 + 0.05 * sin(state.phase)), 4)})`,
        opacity: `${clamp(0.35 + 0.65 * progress, 0.0, 1.0)}`
    }
}
```

### 2.2 Path Resolution & Sandboxing
- **Scene-Level Invocations**: Paths specified in scene nodes (and within caller-provided template slots) resolve relative to the **project root directory** (where `project.json` resides).
- **Template-Level Invocations**: Paths declared within a template definition (in `templates/`) resolve relative to that **template's directory**.
- **Directory Traversal Protection**: Paths attempting to escape the base directory via parent directory traversal (`..`) are strictly rejected at load time:
  ```
  TemplateError::InvalidDefinition: onFrame file 'hooks/../../secret.rhai' escapes its directory
  ```
- **Missing Files**: If a referenced file does not exist, project loading halts immediately with an explicit I/O error (`TemplateError::Io`).

### 2.3 Independent Node State
When multiple nodes reference the exact same `file:<path>.rhai` file, each node maintains its own independent `state` map and local frame parameters:
- Node A and Node B do **not** share memory, accumulators, or variables.
- Per-node parameterization flows into the script via `attrs` / `props` (e.g., `props.phase_offset`).

---

## 3. The Per-Frame Scope

Every `={{ ... }}` expression and `onFrame` script executes within an isolated, node-local scope. Scripts can never access sibling nodes, parent scenes, or the global AST.

### 3.1 Scope Variable Reference

| Variable | Type | Description |
| :--- | :--- | :--- |
| `t` | `f64` | Elapsed time in seconds since this node became active (`scene_time - resolved_start`). |
| `dt` | `f64` | Time delta per frame in seconds (`1.0 / fps`). |
| `progress` | `f64` | Normalized lifespan progress of the node from `0.0` (start) to `1.0` (end). |
| `duration` | `f64` | Total resolved duration of this node in seconds (`resolved_end - resolved_start`). |
| `frame` | `i64` | Zero-indexed local frame counter for this node (`0, 1, 2, ...`). |
| `global_time` | `f64` | Absolute video playback time in seconds (`scene_start + scene_time`). Used for audio tracking. |
| `global_frame` | `i64` | Absolute video frame counter across all scenes. |
| `scene_time` | `f64` | Scene-local elapsed seconds. |
| `scene_frame` | `i64` | Scene-local 0-based frame index. |
| `scene_duration` | `f64` | Current scene duration in seconds. |
| `total_duration` | `f64` | Whole project duration in seconds. |
| `total_frames` | `i64` | Whole project frame count. |
| `fps` | `f64` | Project frame rate (e.g., `30.0` or `60.0`). |
| `enter_progress` | `f32` | Normalized progress of `animationIn` (`0.0` to `1.0`). Defaults to `1.0` if no entrance animation exists. |
| `exit_progress` | `f32` | Normalized progress of `animationOut` (`0.0` to `1.0`). Defaults to `0.0` if no exit animation exists. |
| `props` | `Map` | Read-only map of the node's static attributes (`node.attrs`), including resolved template parameters. |
| `state` | `Map` | Mutable dictionary persisted across sequential frames of this node during pre-baking. |
| `audio` | `Map` | Audio analysis metrics (`audio.rms`, `audio.peak`, `audio.bands`). Zeroed unless opted in. |
| `word` | `Map` | Active narrator word (`word.index`, `word.text`, `word.start/end`, `word.progress`, `word.since`, `word.count`, `word.next`). Inactive when unbound. |

> [!TIP]
> **Attribute Ingestion**: Any key in `props` that is a valid Rhai identifier and does not collide with reserved frame keywords is automatically bound as a top-level scope variable. For instance, if `attrs: { "target": 500 }`, you can access `target` directly instead of writing `props.target`.

### 3.2 Persistent `state` Mechanics & Determinism

The `state` dictionary enables continuous physics calculations, such as springs, velocity accumulators, and damped oscillators.

```mermaid
sequenceDiagram
    participant B as Post-DAG Frame Baker
    participant S as Node State Map
    participant O as BakedNodeFrames
    participant W as Skia Render Workers (Threads 1..N)

    Note over B,S: Frame Pre-Baking Phase (Sequential)
    B->>S: Frame 0: state.x = 0.0, state.v = 0.0
    S-->>B: Compute force, advance velocity
    B->>O: Store FrameOverride[0]
    B->>S: Frame 1: Read state.x, state.v from Frame 0
    S-->>B: Advance velocity and position
    B->>O: Store FrameOverride[1]
    
    Note over O,W: Rasterization Phase (Parallel)
    W->>O: Worker 3 requests Frame 45 -> O(1) Lookup
    W->>O: Worker 1 requests Frame 2 -> O(1) Lookup
```

1. **Chronological Pre-Baking**: During project pre-baking, frames are evaluated strictly in sequential timeline order ($0 \dots N-1$). The `state` mutated in frame $i$ is cloned and passed into frame $i+1$.
2. **Lock-Free Parallel Rasterization**: Because state is resolved into explicit property overrides during the pre-bake phase, multi-threaded Skia render workers can rasterize frames completely out-of-order without locks, mutexes, or race conditions.

---

## 4. Pre-Baking Mechanics & Render Loop Integration

### 4.1 Temporal Active Window
Frame dynamics are evaluated **only** during the node's resolved active timeline interval:
$$\text{Active Window} = [\text{resolved\_start}, \text{resolved\_end})$$

$$\text{Active Frame Count} = \lceil \text{resolved\_end} \times \text{fps} \rceil - \lfloor \text{resolved\_start} \times \text{fps} \rfloor$$

For example, a node active for 2.0 seconds in a 60-second video at 30 fps bakes exactly 60 frames, **not** 1800 frames. Nodes outside their active window consume zero memory and zero compute cycles.

### 4.2 Internal Data Model (`BakedNodeFrames`)
Pre-baking populates the node's `baked_frames` field, represented by two Rust structs in `j2v-types`:

```rust
pub struct FrameOverride {
    pub content: Option<String>,
    pub style_patches: HashMap<String, serde_json::Value>,
    pub attr_patches: HashMap<String, serde_json::Value>,
}

pub struct BakedNodeFrames {
    pub start_frame: u64,
    pub frames: Vec<FrameOverride>,
    pub affects_layout: bool,
}
```

- `frames`: Contiguous array of pre-baked overrides.
- `affects_layout`: Set to `true` if any site or hook alters layout-affecting properties (e.g., `width`, `fontSize`, `content`).

### 4.3 $O(1)$ Skia Worker Table Lookup
During rasterization, Skia render threads query the baked overrides using the node's normalized progress or elapsed local time:

```rust
// Progress-quantized O(1) lookup
pub fn for_progress(&self, progress: f64) -> Option<&FrameOverride> {
    if self.frames.is_empty() { return None; }
    let len = self.frames.len();
    let idx = (progress.clamp(0.0, 1.0) * (len.saturating_sub(1) as f64)).round() as usize;
    self.frames.get(idx.min(len.saturating_sub(1)))
}
```

Skia render workers execute **zero Rhai bytecode** and make **zero heap allocations** for frame dynamics.

---

### 3.3 Runtime Clock Functions & Element Bounds Helpers

Callable from `={{ }}`, `onFrame`, `file:` hooks, and template/script `fn`
helpers (return zero / `()` outside baking):

- **Clock:** `current_time()` / `current_frame()` return the **global** video
  time/frame (`global_time` / `global_frame`); `node_time()` / `node_frame()`
  return node-local values; `scene_time()` / `scene_frame()` /
  `scene_duration()`; `global_time()` / `global_frame()` / `total_duration()`
  / `total_frames()`; `progress()` / `duration()` / `fps()` / `dt()`; and
  `clock()` returning a map with all fields (`time`, `frame`, `node_time`,
  `node_frame`, `dt`, `progress`, `duration`, `scene_time`, `scene_frame`,
  `scene_duration`, `global_time`, `global_frame`, `total_duration`,
  `total_frames`, `fps`).
- **Bounds:** `bounds(selector)` (layout box), `visual_bounds(selector)`
  (post-transform AABB), `self_bounds()`, `parent_bounds()`,
  `bounds_or(selector, fallback)`. Returns `#{ x, y, left, top, right,
  bottom, width, height, cx, cy, local_x, local_y }` or `()`. Supports
  `#id:subtarget` selectors (`#code:line(2)`) and overlay -> active scene
  fallback.

### 3.4 Declarative CSS Clock Variables & `el()` Helpers

`var(--j2v-time)` / `var(--j2v-frame)` default to the **global** clock.
Explicit vars: `--j2v-node-time`, `--j2v-node-frame`, `--j2v-dt`,
`--j2v-progress`, `--j2v-duration`, `--j2v-scene-time`, `--j2v-scene-frame`,
`--j2v-scene-duration`, `--j2v-global-time`, `--j2v-global-frame`,
`--j2v-total-duration`, `--j2v-total-frames`, `--j2v-fps`.

`el(id, prop[, fallback])` (layout box) and `el-visual(id, prop[, fallback])`
(post-transform AABB) accept `x`, `left`, `y`, `top`, `right`, `bottom`,
`width`, `w`, `height`, `h`, `cx`, `center-x`, `centerx`, `cy`, `center-y`,
`centery`, `local-x`, `localx`, `local-y`, `localy`. Works in styles,
`calc()`, `@keyframes`, and `animations[].properties.*.from|to`.
Layout-affecting `el(...)` cycles error with the cycle path.

## 5. Opt-In Audio Reactivity

Audio reactivity enables dynamic visual elements to synchronize with music, voiceovers, or sound effects.

### 5.1 Source Declaration
Nodes opt into audio analysis by declaring either `audioId` or `audioSrc` in their `attrs`:

```json
{
  "tag": "div",
  "attrs": { "audioId": "narrator-voice" },
  "style": { "transform": "={{ `scale(${1.0 + audio.rms * 0.4})` }}" }
}
```

- `attrs.audioId`: References the string `id` of an `'audio'`, `'narrator'`, or `'video'` node defined elsewhere in the project.
- `attrs.audioSrc`: Specifies an audio asset file path (e.g., `"assets/music.mp3"`), resolved relative to the project directory.

> [!NOTE]
> If a node specifies neither `audioId` nor `audioSrc`, the engine injects zeroed audio structures (`rms = 0.0`, `peak = 0.0`, `bands = [0.0; 8]`) without performing audio decoding.

### 5.2 Word Scope (`audioId` + Narrator Timings)

When `audioId` points at a `'narrator'` carrying word timings (see
[Word-Level Timing](audio-and-tts.md#10-word-level-timing-pluggable-forced-alignment)),
the frame scope gains a `word` map for the active word at each frame:

```json
{
  "tag": "div",
  "id": "caption-card",
  "attrs": { "audioId": "vo" },
  "style": {
    "opacity": "={{ if word.index >= 0 { 1.0 } else { 0.0 } }}",
    "transform": "={{ `translateY(${(1.0 - word.progress) * 12.0}px)` }}"
  }
}
```

| Field | Meaning |
| :--- | :--- |
| `word.index` | 0-based index into the narrator's word table, `-1` when no word is active (gaps, lead-in/out) |
| `word.count` | Total words (`0` when unbound) |
| `word.text` | Active word text (`""` when inactive) |
| `word.start` / `word.end` | Narrator-local span in seconds |
| `word.progress` | `0..1` within the active word |
| `word.since` | Seconds since the word started (or since the previous word ended in gaps) |
| `word.next` | Upcoming word text (`""` at the end) |

### 5.2 Signal Processing Pipeline
When audio reactivity is enabled, audio buffers are processed through the J2V audio pipeline:

```mermaid
flowchart LR
    A["Raw Audio File (WAV/MP3/OGG)"] --> B["Resample to 48kHz Stereo (Rubato FFT)"]
    B --> C["50ms Sliding RMS Window centered at global_time"]
    C --> D["Silence Gate (< 0.005 -> 0.0)"]
    D --> E["Perceptual Scaling: (rms * 4.2)^0.75"]
    E --> F["Expose audio.rms, peak, bands[0..7]"]
```

1. **Sliding RMS Window**: Analyzes a 50ms window ($0.05 \times \text{sample\_rate}$) centered at `global_time`.
2. **Silence Gate**: Any RMS amplitude below `0.005` is clamped to `0.0` to eliminate low-level background noise.
3. **Non-Linear Perceptual Scaling**: Amplitudes are scaled to match human auditory loudness perception:
   $$\text{scaled} = \text{clamp}\left((RMS \times 4.2)^{0.75}, 0.0, 1.0\right)$$
4. **8 Spectrum Frequency Bands**: The analysis window is divided into 8 frequency bins (`audio.bands[0]` through `audio.bands[7]`), allowing frequency-specific visualizers (bass, mids, highs).

---

## 6. Limits, Restrictions & Serialization

### 6.1 Table Internals Restriction
Table-internal elements **strictly reject** `frameExprs` and `onFrame` hooks:
```
tr, th, td, thead, tbody, tfoot, caption, colgroup, col
```

#### Why are table internals restricted?
The CSS table formatting algorithm requires static cell measurement to calculate column widths and table bounds across the entire table structure. Evaluating per-frame dynamics on individual cells would invalidate the table geometry on every frame, causing prohibitive performance degradation.

Attempting to place frame logic on a table cell triggers a load-time rejection:
```
TemplateError::Bake: frame scripts (frameExprs/onFrame) are not supported on table-internal 'td' nodes. Use load-time {{ ... }}/fragment() for cell content, or put dynamics on the 'table' node or surrounding containers.
```

#### Recommended Table Workarounds
- **Dynamics on `'table'`**: Place `onFrame` or `={{ ... }}` directly on the `'table'` element (e.g., to scale, slide, or fade the entire table).
- **Nest Dynamic Elements**: Place standard elements (`'span'`, `'div'`, `'counter'`) *inside* table cells, and attach dynamics to those children:
  ```json
  {
    "tag": "td",
    "children": [
      {
        "tag": "span",
        "attrs": { "val": 4200 },
        "content": "={{ format_currency(lerp(0, props.val, progress), \"$\", 0) }}"
      }
    ]
  }
  ```

---

### 6.2 Layout-Affecting vs. Paint-Only Properties

Modifying node styles at frame time affects rendering performance depending on whether the property alters the box model:

| Property Category | Properties | Engine Impact |
| :--- | :--- | :--- |
| **Paint-Only** *(Fast)* | `transform`, `opacity`, `backgroundColor`, `color`, `boxShadow`, `filter`, `zIndex`, `visibility`, `math` `mathState`/`mathTransition`, SVG `step`, `progress`, `reveal`, `draw`/`drawProgress`, `drawIds`/`drawId`, `visibleIds`, `highlightIds`/`highlight`, `dimOpacity`, `smil`, `speed`, `timeOffset`, `time`/`seek` | Reuses cached Taffy layout. Workers blit directly to Skia surfaces in sub-milliseconds. SVG diagram & SMIL playback attrs filter/scrub without re-layouting. |
| **Layout-Affecting** *(Slow)* | `width`, `height`, `margin*`, `padding*`, `gap`, `top`, `left`, `fontSize`, `lineHeight`, `display`, `flexDirection`, `content` | Sets `affects_layout = true`. Forces Taffy to recompute layout geometry and HarfBuzz text shaping for that frame. |

> [!TIP]
> Prefer `transform: "translateY(...) scale(...)"` over animating `top`, `left`, `width`, or `height`. Paint-only dynamics execute at 120+ FPS on 4K canvases, whereas layout-affecting dynamics require re-running layout passes.

---

### 6.3 Serialization Rules

To keep serialized project representations lightweight and readable:
- `baked_frames`: Annotated with `#[serde(skip_serializing)]`. Pre-baked lookup tables are never written to disk or output in `j2v inspect --json`. They are re-derived deterministically upon loading.
- `frame_exprs` and `on_frame`: Retained and serialized cleanly. Bundled projects (`j2v bundle`) preserve all frame dynamics logic so receiving engines can re-bake frames with bit-for-bit parity.
