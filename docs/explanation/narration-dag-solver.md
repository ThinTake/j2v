# The Narration-First Timeline Paradigm & Directed Acyclic Graph (DAG) Solver

> [!NOTE]
> **Diátaxis Quadrant: Explanation**  
> This document explains the conceptual model, graph theory algorithms, and timeline mechanics behind J2V's declarative timeline engine. For authoring syntax examples, see the [Timeline Grammar Reference](../reference/timeline-grammar.md).

---

## 1. The Core Paradox of Programmatic Video Automation

In traditional timeline-based video editing (such as Adobe After Effects, Premiere Pro, or basic web-based video engines), visual keyframes are anchored to **absolute timestamps**:

```json
/* The Fragile Absolute Timestamp Model */
[
  { "id": "title", "start": "0.0s", "duration": "3.5s" },
  { "id": "voiceover_part1", "start": "0.5s", "duration": "3.0s" },
  { "id": "chart_reveal", "start": "3.5s", "duration": "4.0s" },
  { "id": "voiceover_part2", "start": "3.8s", "duration": "3.7s" }
]
```

### Why Absolute Timelines Fail in AI-Driven Workflows

When AI agents generate or iterate on video content, script changes are continuous:
- Rewriting a sentence for conciseness or tone alters spoken duration.
- Changing text-to-speech (TTS) voice models or speaking rates changes audio duration non-linearly.
- Translating narration into other languages (e.g., English to Hindi, Spanish, or Japanese) shifts speech length by 20% to 50%.

In an absolute timeline model, shifting a single voiceover sentence from `3.0s` to `4.2s` creates a cascade failure:
1. `chart_reveal` (hardcoded at `3.5s`) starts prematurely while `voiceover_part1` is still speaking.
2. `voiceover_part2` (hardcoded at `3.8s`) now collides with `voiceover_part1`, resulting in unintelligible simultaneous speech.
3. Every downstream element across the entire project must be recalculated and rewritten by hand.

```mermaid
flowchart TD
    subgraph AbsoluteProblem["Failure of Absolute Timelines"]
        direction TB
        V1_Old["Speech 1 (3.0s)"] --> V2_Old["Speech 2 (Starts at 3.5s)"]
        V1_New["Speech 1 (Expanded to 4.5s)"] -.->|Overlaps & Collides!| V2_Old
    end

    subgraph RelativeSolution["J2V Narration-First DAG Timeline"]
        direction TB
        V1["Narration Node (voice1)"]
        Visual1["Visual Card (until: voice1@end)"]
        V2["Narration Node (voice2: starts at voice1@end + 0.2s)"]
        Visual2["Chart (starts at voice2@start, duration: 4s)"]

        V1 -->|Anchor| Visual1
        V1 -->|Direct Edge| V2
        V2 -->|Anchor| Visual2
    end
```

---

## 2. The Narration-First Paradigm

J2V inverts the timeline hierarchy: **Narration is a first-class timeline anchor, not an afterthought.**

Instead of forcing voiceover to fit visual constraints, visuals dynamically anchor their lifecycle, entrance animations, and exit transitions to speech events:

```json
[
  {
    "tag": "narrator",
    "id": "intro_speech",
    "attrs": {
      "text": "Welcome to our architectural breakdown of the J2V engine.",
      "model": "supertonic-local:supertonic-3",
      "pace": 1.0
    }
  },
  {
    "tag": "callout",
    "id": "hero_title",
    "start": "intro_speech@start + 0.2s",
    "duration": "until:intro_speech@end|1.5s",
    "attrs": { "title": "High Performance Rendering" }
  },
  {
    "tag": "narrator",
    "id": "second_speech",
    "start": "intro_speech@end + 0.4s",
    "attrs": {
      "text": "Here you can see the topological DAG resolving all node lifetimes.",
      "model": "supertonic-local:supertonic-3"
    }
  }
]
```

When `intro_speech` expands or contracts due to script edits, voice changes, or localization:
- `hero_title` automatically adjusts its exit time.
- `second_speech` automatically shifts downstream without manual intervention.
- The parent scene automatically expands to accommodate the new duration.

---

## 3. Modeling the Timeline as a Directed Acyclic Graph (DAG)

Within `crates/j2v-timeline/src/resolver.rs`, J2V models every scene's nodes as vertices in a Directed Acyclic Graph (DAG). 

### Graph Topology & Dependency Edges

Each node defines dependencies across three primary timeline dimensions:
1. **Start Anchor (`node.start`)**: Absolute timestamp (`1.5s`) or relative anchor (`target@start + offset`, `target@end`, `target@50%`).
2. **Lifespan Bound (`node.duration` or `node.end`)**: Fixed duration, absolute end, or dynamic relative bound (`until:target@anchor|minDur`).
3. **Animation Triggers (`animation.triggerBy`)**: Array of relative anchors (`["speech1@end", "card@start + 0.5s"]`).

```mermaid
graph LR
    N1["narrator: intro_speech<br/>(Calculated: 0.0s – 3.2s)"]
    N2["callout: hero_title<br/>(Start: intro_speech@start + 0.2s<br/>Duration: until:intro_speech@end|1.5s)"]
    N3["narrator: second_speech<br/>(Start: intro_speech@end + 0.4s)"]
    N4["chart: metrics_chart<br/>(Start: second_speech@start<br/>Duration: 3.0s)"]

    N1 -->|Resolved Start: 0.2s| N2
    N1 -->|Resolved End: 3.2s| N2
    N1 -->|Resolved Start: 3.6s| N3
    N3 -->|Resolved Start: 3.6s| N4
```

### Topological Sorting & Cycle Detection Algorithm

To evaluate start and end times without temporal inconsistencies, the `SceneResolver` employs recursive DFS traversal with active-cycle detection.

```rust
// Internal cycle tracking in crates/j2v-timeline/src/resolver.rs
pub struct SceneResolver<'a> {
    scene_id: &'a str,
    fps: u32,
    nodes: HashMap<String, InternalNodeEntry>,
    resolved_starts: HashMap<String, f64>,
    resolved_ends: HashMap<String, f64>,
    computing: HashSet<String>, // Tracks active recursion stack
}
```

#### Cycle Detection Walkthrough

When resolving `resolve_start(id)`:
1. **Memoization Check**: If `id` already exists in `resolved_starts`, return the cached float seconds immediately.
2. **Cycle Check**: Form a unique computational key: `format!("{}:start", id)`.
   - If `computing.contains(&comp_key)`, a circular dependency has been detected (e.g., Node A depends on Node B, which depends on Node A).
   - The resolver aborts and returns a structured `TimelineError::CycleDetected { scene_id, node_id }`.
3. **Recursion Stack Push**: Insert `comp_key` into `computing`.
4. **Dependency Resolution**:
   - If `node.trigger_by` is present, recursively resolve all triggers and select $\max(t_i)$.
   - If `node.start` references another node (`ref_id@anchor + offset`), recursively resolve `ref_id`'s anchor.
   - If the node is a child node inside a container, default to `parent_id`'s start time.
5. **Recursion Stack Pop & Quantization**:
   - Remove `comp_key` from `computing`.
   - Quantize the resolved timestamp to microsecond precision (`(start * 1e6).round() / 1e6`) to eliminate IEEE 754 floating-point drift.
   - Insert into `resolved_starts` and return.

---

## 4. Two-Phase Speech Duration Resolution

Audio synthesis introduces a chicken-and-egg problem:
- Visual layout, scene duration estimation, and fast CLI inspections need timeline durations **immediately**, without waiting seconds for remote TTS API calls.
- High-fidelity video rendering requires **exact, sample-accurate** speech duration (to the individual audio frame) to ensure lip-sync and transition alignment.

J2V resolves this paradox via a **two-phase reconciliation lifecycle**:

```mermaid
sequenceDiagram
    participant CLI as CLI / MCP Tool
    participant Timeline as j2v-timeline (DAG Solver)
    participant TTS as j2v-audio (TTS Synthesis)
    participant Cache as AudioCache (WAV Store)

    Note over CLI, Timeline: Phase 1: Pre-Flight Estimation (Instant / Offline)
    CLI->>Timeline: resolve_project(&project)
    Timeline->>Timeline: estimate_narrator_duration(text, pace)
    Timeline-->>CLI: Fast Timeline DAG (WPM Heuristic)

    Note over CLI, Cache: Phase 2: Runtime Audio Synthesis & Reconciliation
    CLI->>TTS: synthesize_narrator_segments()
    TTS->>Cache: Check / Fetch Synthesized WAV
    Cache-->>TTS: Sample-Accurate WAV Header (frames / 48000)
    TTS->>Timeline: Patch node.attrs["_tts_duration"] = wav_duration
    Timeline->>Timeline: Re-run DAG Solver with Exact Seconds
    Timeline-->>CLI: Sample-Accurate ResolvedProject
```

### Phase 1: Pre-Flight WPM Heuristic Estimation

Before any network request or neural TTS model is invoked, `crates/j2v-timeline/src/narrator.rs` computes an offline estimate based on standard conversational human speech rates (~150 words per minute, or 2.5 words per second):

$$\text{base\_seconds} = \frac{\text{word\_count}}{2.5}$$

$$\text{duration} = \max\left(\frac{\text{base\_seconds}}{\text{pace\_factor}}, 0.6\text{s}\right)$$

- Clamped pace: `pace` is constrained to $[0.2, 5.0]$.
- Minimum speech floor: 0.6 seconds guarantees short utterances ("Yes", "OK") do not collapse visual lifespans.
- Execution speed: Runs in less than 50 microseconds for thousands of nodes. Commands like `j2v inspect` and `j2v duration` return instant feedback.

### Phase 2: Runtime Audio Synthesis & DAG Reconciliation

When video rendering is requested (`j2v render` or `j2v frame`):
1. `j2v-audio` iterates over all narrator nodes.
2. The TTS engine checks the local SHA-256 disk cache (`TtsCache`). If absent, it synthesizes the speech with the resolved `service:model` driver.
3. The exact duration of the output WAV is extracted directly from the audio file header:

$$\text{exact\_duration} = \frac{\text{total\_pcm\_frames}}{\text{sample\_rate}}$$

4. The engine injects this exact duration into the node's internal attributes under `_tts_duration`.
5. The DAG resolver re-evaluates the scene. Every node downstream of the narrator shifts to match the synthesized audio with zero temporal drift.

---

## 5. Dynamic Duration Bounds: `until:id|minDur`

In real-world scenes, a visual card or code editor often needs to remain visible until the next visual element appears. However, if the next element's start is delayed or arrives unexpectedly early, hardcoding a duration will either leave an empty gap or cut off content.

J2V solves this with the `until:` duration syntax:

```
duration: "until:<targetId>@<targetAnchor>[+|-offset]|<minDuration>"
```

### Mathematical Evaluation

When `DurationValue::Until` is evaluated in `SceneResolver::resolve_end`:

$$\text{target\_time} = \text{resolve\_anchor}(targetId, targetAnchor) + \text{offset}$$

$$\text{effective\_duration} = \max(\text{target\_time} - \text{start}, \text{min\_duration})$$

$$\text{end} = \text{start} + \text{effective\_duration}$$

### Concrete Example: Preventing Visual Collapse

```json
{
  "tag": "card",
  "id": "step1_card",
  "start": "0.5s",
  "duration": "until:step2_card@start|2.0s"
}
```

- **Normal scenario**: `step2_card` starts at `4.0s`. `step1_card` duration evaluates to `4.0s - 0.5s = 3.5s`.
- **Early transition scenario**: Due to a voiceover edit, `step2_card` moves to `1.2s`. Without a bound, `step1_card` would flash for only 0.7s. Because `minDuration` is set to `2.0s`, `step1_card` is clamped to remain visible for at least 2.0s, preventing jarring visual blips.

---

## 6. Scene-Level Duration, Overlaps & Transitions

A J2V project contains a sequence of scenes. The DAG solver resolves not only node-local relationships, but also scene-to-scene boundaries and transition overlaps.

### 1. Natural Scene Duration
If a scene does not specify an explicit `"duration"`, its natural duration is computed automatically:

$$\text{scene\_duration} = \max_{n \in \text{nodes}}(\text{node\_end}_n)$$

If the scene has no nodes or only immediate nodes, it falls back to a minimum safe duration of 1.0 second.

### 2. Scene Entrance Overlap Clamping
When Scene B defines an entrance transition (e.g. `fade`, `wipe`, `slideLeft`), it must overlap the tail of Scene A. However, an excessively long transition could swallow Scene A entirely or rewind past earlier scenes.

To guarantee stability, `j2v-timeline` enforces an **overlap safety clamp**:

$$\text{overlap} = \min\left(\text{transition\_raw}, 0.5 \cdot \text{duration}(A), 0.5 \cdot \text{duration}(B)\right)$$

```mermaid
timeline
    title Scene Transition Overlap Timeline
    section Scene A
      Content Active : 0.0s, 4.0s
      Overlap Tail : 3.5s, 4.0s
    section Scene B
      Overlap Head : 3.5s, 4.0s
      Content Active : 4.0s, 8.0s
```

The global timeline cursor rewinds by `overlap`:

$$\text{start\_time}(B) = \text{start\_time}(A) + \text{duration}(A) - \text{overlap}$$

During this overlap window $[3.5\text{s}, 4.0\text{s}]$, the frame query engine marks **both** Scene A and Scene B as active, enabling the Skia transition shader to blend the two scene surfaces seamlessly.

---

## 7. Summary: Deterministic Temporal Guarantees

The J2V Narration DAG solver delivers four key architectural guarantees:
1. **Zero Temporal Breakage**: Modifying voiceover text or pacing never breaks downstream animation sync.
2. **Strict Cycle Detection**: Circular references (`A -> B -> A`) are caught during DAG compilation with exact node path errors rather than infinite recursion crashes.
3. **Microsecond Precision**: Start and end timestamps are rounded and quantized to $10^{-6}$ seconds, preventing frame-boundary rounding errors across 24, 30, and 60 fps encodings.
4. **Seamless Transition Overlaps**: Adjacent scenes blend with mathematically bounded overlap windows, guaranteeing that transitions cannot swallow short scenes.
