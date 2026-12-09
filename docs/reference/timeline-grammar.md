# Timeline Grammar & DAG Solver Reference

> **Agent summary:** never hardcode timestamps — `node@start|@end|@50%`, offsets (`+ 0.3s`), `until:target@start`, `triggerBy` (single or ALL-array). Word anchors: `vo@word:hello`, `#2`, `#last`, `word:12`, quoted phrases, `~end`/`~50%`; bare duplicates are errors. Scene duration defaults to longest node; transitions share time (overlap). Fast path: `j2v docs show agent/project-schema`. MCP: `search_docs {query:"word anchor"}`.

This document specifies the timeline grammar, expression syntax, Directed Acyclic Graph (DAG) resolution rules, and speech synchronization mechanisms of the J2V engine.

J2V eliminates manual absolute timestamp calculations by providing a declarative, relative timeline system. Visual elements, animations, and sound effects can anchor dynamically to narration milestones and neighboring nodes.

---

## 1. Time Units & Formats

J2V supports both absolute time formats and relative time expressions. All timeline parsers in `j2v-timeline` resolve values into fractional seconds (`f64`).

### Supported Units

| Unit | Suffix | Example | Seconds Conversion | Description |
| :--- | :--- | :--- | :--- | :--- |
| **Seconds** | `s` | `"2.5s"`, `"0.3s"` | `value` | Standard SI seconds. |
| **Milliseconds** | `ms` | `"500ms"`, `"150ms"` | `value / 1000.0` | Milliseconds. |
| **Frames** | `f` | `"30f"`, `"90f"` | `value / fps` | Frame count, resolved against project `meta.fps`. At 30 fps, `30f = 1.0s`. |
| **Minutes** | `m` | `"1m"`, `"1.5m"` | `value * 60.0` | Minutes. |
| **Bare Number** | *(none)* | `0`, `2.5` | `value` | Implicitly treated as seconds. |
| **SMPTE Timecode**| `:` | `"01:23.45"`, `"00:05.15"` | `mm * 60 + ss + (ff / fps)` | Minutes, seconds, and frame/subsecond timecodes. |

---

## 2. Relative Time Grammar

Relative time expressions anchor a node's start time, end time, or animation triggers to the lifecycle of another node within the same scene.

### Grammar Specification (EBNF)

```ebnf
RelativeExpr     ::= TargetId [ "@" Anchor ] [ OffsetExpr ]
TargetId         ::= [a-zA-Z0-9_\-]+
Anchor           ::= "start" | "end" | "in:end" | "out:start" | Percentage
Percentage       ::= [0-9]+ ( "." [0-9]+ )? "%"
OffsetExpr       ::= ( "+" | "-" ) Duration
Duration         ::= Number TimeUnit
TimeUnit         ::= "s" | "ms" | "f" | "m"
```

### Reference Anchors (`@`)

If the `@<anchor>` modifier is omitted, the reference **defaults to `@end`** with zero offset (`+ 0s`).

| Anchor Expression | Meaning | Evaluation Formula |
| :--- | :--- | :--- |
| `node_id@start` | Start of target node | `target.start` |
| `node_id@end` | End of target node | `target.end` |
| `node_id@50%` | Halfway point of target node | `target.start + (target.end - target.start) * 0.5` |
| `node_id@25%` | Milestone at 25% duration | `target.start + (target.end - target.start) * 0.25` |
| `node_id` | Shorthand for `@end` | `target.end` |
| `vo@word:hello` | Start of the word `hello` in narrator `vo` (defaults to instance #1 if repeated) | `vo.start + word.start` |
| `vo@phrase:"our code"` | Start of exact contiguous phrase match | `vo.start + phrase.start` |
| `vo@after:prev_node@word:code` | First occurrence of `code` chronologically following `prev_node` | `vo.start + word.start` (after `prev_node`) |
| `vo@word:engine#2~end +0.2s` | 0.2s after the 2nd `engine` ends | `vo.start + word.end + 0.2` |
| `card@in:end` | End of `card`'s entrance animation (`animationIn.delay + animationIn.duration` after `card@start`); falls back to `card@start` with a validation warning when `animationIn` is absent | `card.start + delay + duration` |
| `card@out:start` | Start of `card`'s exit animation (`animationOut.duration` before `card@end`); falls back to `card@end` with a validation warning when `animationOut` is absent | `card.end - duration` |

### Animation-Event Anchors (`@in:end` & `@out:start`)

Entrance/exit choreography without re-stating animation timing. Offsets compose (`card@in:end + 0.15s`), and the anchors work in `start`, `duration` (`until:card@in:end | 0.4s`), and `triggerBy`:

```json
{ "tag": "audio", "start": "card@in:end", "attrs": { "sfx": "pop", "volume": 0.45 } }
{ "tag": "audio", "start": "card@out:start", "attrs": { "sfx": "click", "volume": 0.4 } }
```

The resolver reads the target's own `animationIn` (`delay` defaults to `0`) / `animationOut` fields, so lengthening the animation moves the SFX with it — one clock, no drift. Missing animations fall back (`@start` / `@end`) and `j2v validate` warns with the resolved time; unknown node ids are errors as usual.

### Word-Level Anchors (`@word:` & `@phrase:`)

A `'narrator'` node can drive sync at word granularity while narrating one
continuous sentence — no mid-sentence splitting required:

```ebnf
WordAnchor   ::= TargetId ( "@word:" WordSelector | "@phrase:" QuotedPhrase | "@after:" AfterTarget "@word:" WordSelector ) [ "~" WordSub ]
WordSelector ::= Word | Word "#" Occurrence | Index | QuotedPhrase [ "#" Occurrence ]
Occurrence   ::= [0-9]+ | "last"
WordSub      ::= "start" | "end" | Percentage
```

| Selector | Meaning |
| :--- | :--- |
| `vo@word:hello` | The word `hello` — when repeated, defaults to instance `#1` and emits an informative notice with suggestions (`#2`, `phrase:`, `after:`) |
| `vo@word:hello#2` | 2nd occurrence (1-based) |
| `vo@word:hello#last` | Final occurrence |
| `vo@phrase:"new engine"` | Contiguous multi-word phrase anchor |
| `vo@after:prev@word:code`| Chronological anchor: first `code` occurring after `prev` node timestamp |
| `vo@word:12` | 12th whitespace token (stable for numbers/symbols the aligner drops) |
| `vo@word:engine~end` | End of the word (default sub-anchor is start) |
| `vo@word:engine~50%` | Midpoint (useful for karaoke-style wipes) |

Tokenization splits narration text on whitespace (`split_whitespace()`), and matching normalizes each token by trimming only leading and trailing non-alphanumeric characters and lowercasing (`trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()`, so `"Hello,"` matches `hello`). Internal hyphens and apostrophes stay intact as a single token (`"sixty-seven,"` matches `sixty-seven`; `"don't"` matches `don't`); pure punctuation tokens have no alphanumeric core and are only addressable by 1-based index (`vo@word:12`). Offsets work as usual and clamp to the
narrator interval. Quote multi-word selectors, and quote words containing
`+`/`-` followed by a duration (e.g. `word:"cost+1.2s"`), so the offset splitter doesn't consume
them.

Word anchors work everywhere a time expression is accepted: `start`, `end`,
`duration` (`until:vo@word:"that's all"~end | 0.4s`), `triggerBy`, and
animation `trigger`s (resolved to node-local seconds). Procedural SFX ride
the same anchors — a click exactly on a spoken word needs no audio file:

```json
{ "tag": "audio", "start": "vo@word:launch", "attrs": { "sfx": "whoosh", "volume": 0.55 } }
{ "tag": "audio", "start": "vo@word:pop", "attrs": { "sfx": "pop", "volume": 0.45 } }
```

> [!TIP]
> **Disambiguating Repeated Words**: When a spoken word repeats in narration, an unqualified bare anchor (`vo@word:code`) automatically resolves to instance `#1` and logs an informational hint. For explicit and future-proof targeting, prefer indexed occurrences (`vo@word:code#2`), scoped phrases (`vo@phrase:"our code runs"`), or sequential chronological anchors (`vo@after:badge@word:code`).

> [!NOTE]
> **Timing source**: word tables come from the alignment pipeline
> (sidecar cache → HTTP aligner → proportional estimator). Run
> `j2v inspect --timings` to see the exact table a project resolved with;
> `estimated: true` spans come from the heuristic, not measurement.

### Offset Expressions (`+` / `-`)

Offsets allow padding or leading triggers relative to an anchor:

```json
"start": "hero_title@start + 0.3s"
```

```json
"start": "voiceover@end - 200ms"
```

```json
"start": "chart_anim@50% + 15f"
```

> [!NOTE]
> **Hyphenated IDs**: The J2V Nom time grammar parses hyphenated node IDs (such as `card-1`, `hero-title`, `narrator-en`) safely. The parser splits offsets from right to left, preventing hyphens within node names from colliding with minus operators.

---

## 3. Triggers & Dependency Chains (`triggerBy`)

The `triggerBy` property specifies when a node begins rendering. It accepts either a single relative reference or an array of references:

### Single Trigger

```json
{
  "id": "feature_card",
  "tag": "callout",
  "triggerBy": "narrator@start + 0.2s"
}
```

### Multiple Triggers (Synchronizing Parallel Branches)

When multiple triggers are provided, J2V calculates the **maximum** timestamp across all satisfied dependencies (`max(trigger_1, trigger_2, ...)`). The node waits until all prerequisite events have completed:

```json
{
  "id": "summary_card",
  "tag": "ui-card",
  "triggerBy": [
    "narrator_part1@end",
    "chart_animation@end + 0.5s",
    "network_call_simulation@end"
  ]
}
```

### In-Node Animation Triggers

`animations[].trigger` and `animations[].triggerBy` follow the exact same grammar. When resolved, the engine automatically rebases the absolute scene timestamp to a **node-local timestamp** (`local_time = target_time - node.start`).

If an animation's `trigger` is omitted, it automatically sequences after the previous keyframed animation's end time.

---

## 4. Dynamic Duration Bounds (`until:`)

The `until:` expression dynamically binds a node's duration so it stays on screen until another node arrives or concludes.

### Grammar

```ebnf
UntilExpr        ::= "until:" TargetId [ "@" Anchor ] [ OffsetExpr ] [ "|" MinDuration ]
MinDuration      ::= Number TimeUnit | Number
```

### Clamping Formula
```
target_timestamp = resolve(TargetId, Anchor) + offset
node.end = node.start + max(target_timestamp - node.start, min_duration)
```

### Usage Examples

#### 1. Hold Until Target Starts
Remains visible until the next node starts rendering:
```json
{
  "id": "step_one_card",
  "start": "0s",
  "duration": "until:step_two_card@start"
}
```

#### 2. Synchronize to Narration Lifespan
Matches the exact duration of a narration track:
```json
{
  "id": "active_speaker_indicator",
  "triggerBy": "narrator@start",
  "duration": "until:narrator@end"
}
```

#### 3. Fallback Minimum Duration (`|minDuration`)
If the downstream target begins prematurely or speech finishes faster than expected, the fallback clamp ensures the element stays on screen for a readable duration:
```json
{
  "id": "warning_badge",
  "triggerBy": "auth_error@start",
  "duration": "until:retry_button@start|2.5s"
}
```
*Even if `retry_button` appears after 0.5s, `warning_badge` remains visible for at least 2.5 seconds.*

---

## 5. Topological DAG Solver & Cycle Detection

The `j2v-timeline` crate evaluates the scene hierarchy as a Directed Acyclic Graph (DAG) using `SceneResolver`.

### Resolution Pipeline

```mermaid
flowchart TD
    RawNodes["Scene Nodes & Children"] --> Indexer["Index Nodes (Assign fallback IDs)"]
    Indexer --> TopoStart["Resolve Starts (triggerBy / start)"]
    TopoStart --> TopoEnd["Resolve Ends (until: / duration / narrator)"]
    TopoEnd --> AnimRebase["Rebase In-Node Animation Triggers"]
    AnimRebase --> SceneClamp["Compute Scene Duration & Overlap"]
    SceneClamp --> FrameQuery["Ready for FrameState Queries"]
```

### Cycle Detection Algorithm

Recursive timeline evaluation tracks active nodes in a recursion set `computing`:
1. When resolving `node_a.start`, `SceneResolver` inserts `"node_a:start"` into `computing`.
2. If `node_a` references `node_b@end`, resolution shifts to `node_b`.
3. If `node_b` references `node_a@start`, the solver encounters `"node_a:start"` while already present in `computing`.
4. The solver aborts immediately and emits `TimelineError::CycleDetected`:
   ```
   Circular time reference detected in scene 'scene_1': dependency cycle involving node 'node_a'
   ```

### Scene Duration & Transition Clamping

Scene boundaries are resolved deterministically:
1. **Natural Scene Duration**: Evaluated as `max(node_end_0, node_end_1, ..., 1.0s)`.
2. **Explicit Scene Duration**: When `scene.duration` is declared, it overrides the natural duration.
3. **Transition Overlap Clamping**: Transition overlap windows between adjacent scenes are clamped to protect scene contents:
   $$\text{overlap} = \min(\text{transition.duration},\ 0.5 \times \text{prev\_scene.duration},\ 0.5 \times \text{curr\_scene.duration})$$
   This guarantees that an aggressive transition can never swallow an entire short scene or rewind backwards into earlier scenes.

---

## 6. Narration Synchronization Engine

Narration is a first-class timeline anchor in J2V. Visuals do not hardcode absolute timings for script lines; instead, visual timings adapt to spoken speech.

```mermaid
flowchart LR
    Script["Script Text & Pace"] --> BranchA{"Mode"}
    BranchA -->|Offline Pre-flight| PaceEst["Reading Pace Estimator (150 WPM)"]
    BranchA -->|Render Pipeline| WavSynth["TTS Synthesizer (Sarvam / Supertonic)"]
    WavSynth --> WavHeader["Read Sample-Accurate WAV Header"]
    PaceEst --> InjectDAG["Inject Exact Seconds into _tts_duration"]
    WavHeader --> InjectDAG
    InjectDAG --> ShiftDownstream["Downstream Nodes Automatically Shift in DAG"]
```

### 1. Pre-Flight Reading Pace Estimation
When running offline duration checks (`j2v duration` or `j2v validate`), J2V estimates speech duration using standard conversational pace:
- **Baseline**: 150 words per minute (2.5 words per second).
- **Formula**:
  $$\text{duration} = \max\left(0.6,\ \frac{\text{word\_count}}{2.5 \times \text{clamp}(\text{pace}, 0.2, 5.0)}\right)$$

### 2. Runtime WAV Audio Reconciliation
When rendering or running TTS synthesis:
1. J2V synthesizes or loads cached PCM audio from the TTS cache dir (OS cache `j2v/tts` by default; override via `J2V_TTS_CACHE_DIR` or `tts.cacheDir`).
2. `read_wav_file_duration` inspects the WAV format header and sample frame count:
   $$\text{duration} = \frac{\text{total\_pcm\_samples}}{\text{sample\_rate}}$$
3. The sample-accurate duration is injected into `node.attrs["_tts_duration"]` and `node.duration`.
4. The DAG solver executes with the exact audio duration. Downstream nodes (`voice@end + 0.3s`, `until:voice@end`) automatically re-anchor with millisecond accuracy.

---

## 7. Concrete Grammar Examples

### Example 1: Sequential Feature Callouts
Three cards appearing sequentially after a narrator introduces them:

```json
[
  {
    "id": "voice",
    "tag": "narrator",
    "start": "0s",
    "attrs": {
      "text": "First, explore our dashboard. Next, check analytics. Finally, configure settings.",
      "model": "supertonic-local:supertonic-3",
      "lang": "en"
    }
  },
  {
    "id": "card_1",
    "tag": "callout",
    "triggerBy": "voice@start + 0.2s",
    "duration": "until:card_2@start|1.5s",
    "attrs": { "title": "Dashboard" }
  },
  {
    "id": "card_2",
    "tag": "callout",
    "triggerBy": "voice@35%",
    "duration": "until:card_3@start|1.5s",
    "attrs": { "title": "Analytics" }
  },
  {
    "id": "card_3",
    "tag": "callout",
    "triggerBy": "voice@70%",
    "duration": "until:voice@end + 1.0s",
    "attrs": { "title": "Settings" }
  }
]
```

### Example 2: Synchronized Waveform & Captions
Visualizer and subtitles tied directly to narration:

```json
[
  {
    "id": "speaker",
    "tag": "narrator",
    "start": "0.5s",
    "attrs": {
      "text": "Native Skia rasterization guarantees sub-millisecond frame rendering.",
      "lang": "en",
      "model": "supertonic-local:supertonic-3",
      "voice": "M1"
    }
  },
  {
    "id": "wave_vis",
    "tag": "waveform",
    "triggerBy": "speaker@start",
    "duration": "until:speaker@end",
    "attrs": {
      "audioId": "speaker",
      "bars": 40,
      "color": "#38bdf8"
    }
  },
  {
    "id": "subtitles",
    "tag": "captions",
    "triggerBy": "speaker@start",
    "duration": "until:speaker@end",
    "attrs": {
      "audioId": "speaker",
      "highlightColor": "#f59e0b"
    }
  }
]
```

---

## 8. Scene Beats Choreography (`beats[]`)

Beats are scene-level fallback defaults applied in array order before natural-duration computation. They lower to the same fields as hand-written timing, so precedence matches `resolve_start` (`triggerBy` > `start` > parent > `0.0`) and `resolve_end` (`end` > `duration` > narrator/pinning):

1. `at` is parsed once via `parse_time_value`. `show` offsets use `base + stagger_secs * idx` (e.g. `vo@word:pipeline + 0.2s` with `80ms` stagger → `0.7s`, `0.78s`); `hide` uses `(base + 0.3s).max(start)`. No string concatenation.
2. `show` sets `start` only when `start` and `triggerBy` are absent. `at: "0s"` sets nothing (top-level already `0.0`; nested children keep parent inheritance) and injects no `animationIn` so Frame 0 stays opaque.
3. `show` injects `animationIn: { preset: beat.preset ?? "popIn", duration: "0.45s" }` only when absent.
4. `hide` sets `end` only when `end` and `duration` are absent, clamped `>= start`; it always ensures `animationOut: { preset: "fadeOut", duration: "0.3s" }`.
5. `dim` appends `{ trigger: (base - node_start).max(0), duration: "0.35s", opacity: { to: 0.4 } }` with no `from`.
6. Targets accept `"#id"` or `"id"` and resolve recursively into `children`. Unknown ids are validator errors (resolution skips them); explicit-timing conflicts are validator warnings.
7. `beats[*].at` is scanned by `project_uses_word_refs`, and `beats[*].show` ids are exempt from the faded-spoiler choreography lint (except `at: "0s"`).

## 9. Project-Level Overlay Node Anchoring

Overlay nodes declared in root `overlays: []` operate in **global video timeline seconds** rather than scene-local seconds.

### Resolution Invariants
1. **Untimed Overlays**: When `start`, `duration`, and `end` are omitted, the node starts at `0.0s` and automatically spans the entire project duration (`total_duration`).
2. **Scene Anchors**: Overlay nodes can reference scene identifiers (`sceneId@start`, `sceneId@end`, `sceneId@50%`) to bind their lifecycle to specific scenes:
   ```json
   {
     "tag": "div",
     "id": "speaker_lower_third",
     "start": "scene_interview@start + 0.5s",
     "duration": "until:scene_interview@end - 0.5s"
   }
   ```
3. **Cross-Overlay Anchors**: Overlay nodes can also reference other overlay nodes on the global timeline:
   ```json
   {
     "tag": "span",
     "id": "badge_subtitle",
     "start": "speaker_lower_third@start + 0.2s",
     "duration": "until:speaker_lower_third@end"
   }
   ```

