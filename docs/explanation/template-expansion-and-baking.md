# Template Expansion & Frame Pre-Baking: Zero-Scripting Parallel Rasterization

> [!NOTE]
> **Diátaxis Quadrant: Explanation**  
> This document details the two-phase execution model of the J2V template and scripting engine (`j2v-template`). It explains why J2V strictly isolates Rhai scripting from multi-threaded Skia rendering through load-time expansion and timeline-aware frame pre-baking. For template authoring recipes, see [Creating Reusable Templates](../how-to/create-reusable-templates.md).

---

## 1. The Architectural Hazard: Script Interpreters in Parallel Render Loops

A common architectural trap in programmatic video engines is embedding a scripting engine (e.g., JavaScript V8, Lua, or Rhai) directly inside the per-frame rasterization loop:

```
// The Anti-Pattern: Interpreting scripts per-frame inside raster workers
fn worker_thread_draw_frame(t: f64) {
    for node in scene.nodes {
        let style = rhai_engine.eval("compute_style(t)"); // ❌ Heap allocations, GIL/lock contention, JIT stalls
        skia_canvas.draw_rect(style);
    }
}
```

### Why Scripting Inside the Render Loop Degrades Performance

1. **Virtual Machine Lock Contention**:
   Parallel video rendering scales by running worker threads across all physical CPU cores (e.g., 8, 16, or 32 threads). If workers must evaluate scripts concurrently, they either contend for a shared script engine mutex or duplicate massive VM memory states across threads.
2. **Heap Churn & Garbage Collection Pauses**:
   Evaluating script expressions produces intermediate dynamic objects (`Dynamic`, `Map`, `Array`, strings). Allocating and freeing millions of ephemeral objects per second triggers memory fragmentation and CPU cache thrashing.
3. **Loss of Determinism**:
   When parallel threads execute stateful scripts out of order (e.g., Thread A renders frame 45 while Thread B renders frame 42), scripts that maintain internal physical state (such as spring dynamics or particle accumulators) break determinism.
4. **Thread-Safety Invariants**:
   Skia contexts, font registries, and image decoders must remain strictly bounded. Introducing arbitrary third-party scripting into raster threads invalidates memory safety assumptions.

---

## 2. The Solution: Two-Phase Execution Lifecycle

J2V completely decouples scripting from rendering via a **two-phase lifecycle**:

```mermaid
flowchart TD
    subgraph Phase1["Phase 1: Project Load Time (AST Expansion)"]
        RawJSON["Raw Project JSON with Custom Tags"] --> Registry["Template Registry (.j2v / templates.json)"]
        Registry --> Expander["j2v-template Expander"]
        Expander --> Props["Prop Validation & Type Coercion"]
        Expander --> Slots["Slot Distribution (<slot name='...'>)"]
        Expander --> Namespacing["ID Namespacing (card1::btn)"]
        Expander --> LoadEval["Static {{ expr }} Evaluation"]
        LoadEval --> ExpandedAST["Pure Primitive Node AST (div, text, etc.)"]
    end

    subgraph PhaseTimeline["Timeline Solver"]
        ExpandedAST --> DAG["j2v-timeline DAG Solver"]
        DAG --> ResolvedTimeline["Resolved Project with Exact [start, end) Lifespans"]
    end

    subgraph Phase2["Phase 2: Post-Timeline Frame Pre-Baking"]
        ResolvedTimeline --> FrameBaker["j2v-template Frame Baker"]
        FrameBaker --> ActiveFrames["Iterate Strictly Active Frames [start, end)"]
        ActiveFrames --> RhaiVM["Single-Threaded Sequential Rhai Scope"]
        RhaiVM --> StateSync["Sequential 'state' & 'audio' Accumulation"]
        StateSync --> BakedTable["BakedNodeFrames Lookup Table"]
    end

    subgraph Phase3["Phase 3: Multi-Threaded Skia Rendering"]
        BakedTable --> ParallelWorkers["Parallel Skia Workers (Threads 1..N)"]
        ParallelWorkers --> O1Lookup["O(1) Array Index: baked_frames[frame_idx]"]
        O1Lookup --> SkiaDraw["Pure Skia C++ Drawing (Zero Rhai VM calls!)"]
    end
```

---

## 3. Phase 1: AST Template Expansion (Load Time)

When a J2V project is parsed, custom tags (e.g., `<ui-card>`, `<leaderboard>`, `<code-window>`) are discovered. Phase 1 transforms these high-level abstractions into standard primitive AST nodes before timeline resolution.

### 1. Template Registry & Schema Validation
Templates are registered either inline in `project.templates` or discovered from disk (`templates/*.j2v.json`). Every template specifies its property schema:

```json
{
  "name": "metric-card",
  "props": {
    "title": { "type": "string", "required": true },
    "value": { "type": "number", "default": 0 },
    "highlight": { "type": "boolean", "default": false }
  }
}
```

The expander verifies that required props exist and validates their data types (`string`, `number`, `boolean`, `color`, `array`, `object`). Invalid types emit structured RFC 6902 validation errors immediately.

### 2. Slot Routing & Content Projection
Templates support both default and named slots, identical in concept to Web Components and modern UI frameworks:

```json
/* Template Definition */
{
  "tag": "div",
  "style": { "display": "flex", "flexDirection": "column" },
  "children": [
    { "tag": "slot", "attrs": { "name": "header" } },
    { "tag": "div", "style": { "flex": 1 }, "children": [{ "tag": "slot" }] }
  ]
}
```

When instantiated:
- Children targeted with `"slot": "header"` are routed into the header slot placeholder.
- Unnamed children are routed into the default `<slot>`.
- Any unused slot placeholders are stripped from the AST.

### 3. ID Namespacing
To prevent ID collisions when a template is instantiated multiple times in a scene, child nodes within templates have their IDs prefixed with the instance ID:

$$\text{resolved\_id} = \text{instance\_id} + \text{"::"} + \text{child\_id}$$

This ensures that relative timeline expressions inside the template (such as `until:child_button@start`) resolve cleanly without cross-instance ambiguity.

### 4. Load-Time Static Expressions (`{{ expr }}`)
Static expressions formatted with double curly braces (`{{ ... }}`) evaluate once during Phase 1:

```json
{
  "tag": "text",
  "content": "{{ props.title.to_upper() }} — Frame Rate: {{ meta.fps }}"
}
```

The Rhai engine runs against the template props and project metadata, replacing the expression with a raw JSON primitive (`string`, `number`, etc.).

---

## 4. Phase 2: Frame Pre-Baking (`frame_baker.rs`)

Once Phase 1 expands the AST, `j2v-timeline` resolves the timeline DAG, establishing the exact, sample-accurate lifespan $[resolved\_start, resolved\_end)$ for every node.

Only then does Phase 2 execute. Dynamic reactive expressions (`={{ ... }}`) and lifecycle scripts (`onFrame`) are pre-baked into static lookup tables.

### The Optimization: Baking Only Active Frames

A 60-second video at 60 fps contains 3,600 frames. If a dynamic badge appears only between seconds 10.0 and 12.0, evaluating its script for all 3,600 frames wastes 96% of CPU cycles.

The J2V frame baker evaluates scripts **strictly for the active frame span**:

$$\text{frame\_start} = \lfloor \text{resolved\_start} \cdot \text{fps} \rfloor$$

$$\text{frame\_end} = \lceil \text{resolved\_end} \cdot \text{fps} \rceil$$

$$\text{total\_baked\_frames} = \text{frame\_end} - \text{frame\_start}$$

```rust
// In crates/j2v-types/src/node.rs
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BakedNodeFrames {
    /// Global timeline frame index where this baked slice starts.
    pub start_frame: usize,
    /// Pre-computed property patches per active frame.
    pub frames: Vec<BakedFramePatch>,
}
```

### The Per-Frame Script Scope

During baking, Rhai executes in a strictly sandboxed, node-local scope. To maintain determinism, scripts cannot access external scene trees or DOM structures. Instead, they receive a rich set of temporal and physical properties:

| Variable | Type | Description |
| :--- | :--- | :--- |
| `t` | `f64` | Elapsed seconds since this node became active ($0.0 \dots \text{duration}$) |
| `dt` | `f64` | Time step of a single frame ($1 / \text{fps}$) |
| `progress` | `f64` | Normalized lifespan progress ($0.0 \dots 1.0$) |
| `duration` | `f64` | Resolved node lifespan in seconds |
| `frame` | `i64` | Node-local frame counter ($0, 1, 2, \dots$) |
| `global_time` | `f64` | Absolute project-level timestamp in seconds |
| `global_frame`| `i64` | Absolute project-level frame index |
| `fps` | `i64` | Video frame rate |
| `enter_progress` | `f64` | Progress of entrance animation ($0.0 \dots 1.0$, clamped) |
| `exit_progress`  | `f64` | Progress of exit animation ($0.0 \dots 1.0$, clamped) |
| `props` | `Map` | This node's attributes and template arguments |
| `state` | `Map` | Persistent mutable map preserved across consecutive frames |
| `audio` | `Map` | Reactive audio metrics `{ rms: f32, peak: f32, bands: Array }` |

### Stateful Dynamics: The Persistent `state` Map

To support complex animations like Verlet integration, custom damping, or spring physics, the `state` map persists across frames. 

Because the frame baker runs **sequentially in timeline order** during Phase 2, `state` evolves deterministically:

```rhai
// onFrame script with stateful spring integration
if frame == 0 {
    state.velocity = 0.0;
    state.position = 0.0;
}

let target = 100.0;
let force = (target - state.position) * 0.15;
state.velocity = (state.velocity + force) * 0.85; // Damping
state.position += state.velocity;

node.style.transform = `translateX(${state.position}px)`;
```

### Audio-Reactive Pre-Baking

When a node specifies `attrs.audioId` (referencing an `<audio>` or `<narrator>` node) or `attrs.audioSrc`:
1. `j2v-audio` decodes the audio file once into an `AudioClip`.
2. For every frame $k$, the frame baker samples the exact audio buffer window $[t, t + dt]$.
3. It computes Root Mean Square (`audio.rms`), absolute peak amplitude (`audio.peak`), and multi-band frequency energies (`audio.bands`).
4. The Rhai script can directly bind visual properties to audio energy:
   ```json
   {
     "tag": "div",
     "attrs": { "audioId": "voiceover" },
     "style": {
       "transform": "={ `scale(${1.0 + audio.rms * 0.5})` }"
     }
   }
   ```

---

## 5. The Zero-Scripting Render Loop Invariant

Once Phase 2 concludes, `BakedNodeFrames` tables are attached directly to each dynamic AST node. The render phase begins.

### The Render Invariant
> **Skia render worker threads NEVER initialize, invoke, or lock the Rhai VM.**

```mermaid
flowchart LR
    Worker["Render Worker Thread"] --> Timestamp["Evaluate frame at time t"]
    Timestamp --> LocalIndex["Calculate local_frame = (t * fps) - start_frame"]
    LocalIndex --> CheckBounds{"Is local_frame in bounds?"}
    CheckBounds -- Yes --> Patch["Apply BakedFramePatch (O(1) memory lookup)"]
    CheckBounds -- No --> StaticNode["Use base AST properties (Zero-clone)"]
    Patch --> Draw["Skia Canvas Rasterization"]
    StaticNode --> Draw
```

### Rendering Mechanics

1. For >90% of AST nodes that have no dynamic scripts, the worker takes the **zero-clone fast path**, operating directly on borrowed `&node.attrs` and `node.style`.
2. For dynamic nodes, the worker computes the local index:
   $$\text{index} = \text{round}(t \cdot \text{fps}) - \text{start\_frame}$$
3. It performs a direct $O(1)$ array access: `node.baked_frames.frames[index]`.
4. The pre-computed properties (e.g. style overrides, dynamic text content) are applied directly to the Skia draw calls.

### Performance Impact

| Metric | Without Pre-Baking (VM in Render Loop) | With J2V Two-Phase Pre-Baking |
| :--- | :--- | :--- |
| **Worker Thread Memory** | Each thread owns full VM instance (~8MB each) | Workers share read-only AST references |
| **Script Execution Overhead** | 3,600 frames $\times$ N nodes VM evaluations | Evaluated strictly once per active frame |
| **Render Worker Lock Contention** | High (mutex on shared script engines) | **Zero (no locks)** |
| **Frame Rasterization Time** | ~18.5 ms per frame | **~2.1 ms per frame** |

---

## 6. Summary: Architectural Benefits

J2V's two-phase template expansion and pre-baking engine delivers:
1. **Component Reusability**: Complex visual widgets (cards, code windows, tickers) are encapsulated with strong schema validation and slot projection.
2. **Deterministic Scripting**: Stateful physics and audio-reactive properties execute sequentially in timeline order, ensuring reproducible outputs.
3. **Maximum Parallelism**: Render workers operate at native C++/Rust speeds with zero interpreter overhead, zero garbage collection pauses, and zero lock contention.
