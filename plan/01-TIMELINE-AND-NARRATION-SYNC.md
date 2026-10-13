# Timeline Engine & Narration Synchronization Specification

## 1. Overview & Problem Definition

In typical video editors and programmatic rendering frameworks (like Remotion or fframes), all visual timings must be hardcoded as absolute timestamps (e.g., `frame: 120`). If an AI agent or voiceover actor alters the spoken script—making a phrase 1.5 seconds longer—all downstream timestamps break, requiring the agent to recalculate hundreds of frame numbers.

**J2V's core innovation is its relative temporal dependency graph (DAG).**
Visuals can anchor their entrance, duration, and exit to spoken sentences or other visual elements:
```json
{
  "id": "step1_card",
  "tag": "div",
  "start": "narrator_step1@start + 0.2s",
  "duration": "until:narrator_step2@start|2.5s",
  "animationIn": { "preset": "fadeInUp", "duration": "0.6s" }
}
```
If `narrator_step1` changes duration from 3.0s to 4.8s, `step1_card` and all following nodes dynamically reflow without human or agent intervention.

This specification details how this engine is implemented in native Rust with zero browser overhead.

---

## 2. Time Expression Grammar & Syntax

All time attributes (`start`, `duration`, `end`, animation `trigger`, `delay`) accept strings conforming to the following formal grammar:

### 2.1 EBNF Grammar

```ebnf
TimeExpression     ::= AbsoluteTime | RelativeTime ;
DurationExpression ::= TimeExpression | UntilExpression ;

AbsoluteTime       ::= Number, TimeUnit ;
TimeUnit           ::= "s" | "m" | "f" | "ms" ;

RelativeTime       ::= Identifier, [ "@", Anchor ], [ Whitespace, Sign, Whitespace, Number, TimeUnit ] ;
Anchor             ::= "start" | "end" | Percentage ;
Percentage         ::= Number, "%" ;
Sign               ::= "+" | "-" ;

UntilExpression    ::= "until:", Identifier, [ "@", Anchor ], [ Whitespace, Sign, Whitespace, Number, TimeUnit ], [ "|", AbsoluteTime ] ;

Identifier         ::= ( Letter | "_" ), { Letter | Digit | "_" | "-" } ;
```

### 2.2 Time Values Examples

| Syntax | Type | Meaning |
| :--- | :--- | :--- |
| `"2.5s"` | Absolute | 2.5 seconds |
| `"1.5m"` | Absolute | 90.0 seconds (1 minute 30 seconds) |
| `"45f"` | Absolute | 45 frames (at 30fps = 1.5s; at 60fps = 0.75s) |
| `"500ms"` | Absolute | 0.5 seconds |
| `"header@start"` | Relative | Exactly when `header` appears |
| `"voice1@end"` | Relative | Exactly when `voice1` finishes (default anchor if omitted) |
| `"voice1"` | Relative | Shorthand for `voice1@end` |
| `"card@start + 0.3s"` | Relative | 0.3 seconds after `card` appears |
| `"badge@50% - 10f"` | Relative | Midway through `badge`'s duration, minus 10 frames |
| `"until:step2@start"` | Until | Stays visible until `step2` begins |
| `"until:outro@start\|3s"` | Until | Visible until `outro` begins, with a minimum duration of 3s |

---

## 3. Rust Types & AST for Temporal Expressions

```rust
// crates/j2v-timeline/src/types.rs

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeUnit {
    Seconds,
    Minutes,
    Frames,
    Milliseconds,
}

impl TimeUnit {
    pub fn to_seconds(self, value: f64, fps: u32) -> f64 {
        match self {
            TimeUnit::Seconds => value,
            TimeUnit::Minutes => value * 60.0,
            TimeUnit::Frames => value / (fps as f64),
            TimeUnit::Milliseconds => value / 1000.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TimeAnchor {
    Start,
    End,
    Percent(f64), // 0.0 to 1.0 (parsed from e.g. "50%")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TimeValue {
    Absolute {
        value: f64,
        unit: TimeUnit,
    },
    Relative {
        reference_id: String,
        anchor: TimeAnchor,
        offset: f64,
        offset_unit: TimeUnit,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DurationValue {
    Value(TimeValue),
    Until {
        target_id: String,
        target_anchor: TimeAnchor,
        offset: f64,
        offset_unit: TimeUnit,
        min_duration: Option<TimeValue>,
    },
}
```

---

## 4. Parser Implementation (`nom` or `regex`)

Using `nom` for zero-allocation, sub-microsecond parsing:

```rust
// crates/j2v-timeline/src/parser.rs

use crate::types::{DurationValue, TimeAnchor, TimeUnit, TimeValue};
use nom::{
    branch::alt,
    bytes::complete::{tag, tag_no_case, take_while1},
    character::complete::{char, digit1, multispace0},
    combinator::{map, map_res, opt, recognize},
    sequence::{delimited, pair, preceded, tuple},
    IResult,
};

pub fn parse_time_value(input: &str) -> Result<TimeValue, String> {
    let input = input.trim();
    // 1. Try absolute parsing
    if let Ok((rem, val)) = parse_absolute(input) {
        if rem.is_empty() {
            return Ok(val);
        }
    }
    // 2. Try relative parsing
    if let Ok((rem, val)) = parse_relative(input) {
        if rem.is_empty() {
            return Ok(val);
        }
    }
    Err(format!("Invalid time value: '{}'", input))
}

pub fn parse_duration_value(input: &str) -> Result<DurationValue, String> {
    let input = input.trim();
    if input.starts_with("until:") {
        parse_until(input).map(|(_, v)| v).map_err(|e| e.to_string())
    } else {
        parse_time_value(input).map(DurationValue::Value)
    }
}
```

---

## 5. Narration Anchors & Speech Pace Estimation

Even when audio decoding/mixing is disabled or deferred, **visual timing must synchronize with spoken narration**. J2V achieves this through **narration anchor nodes**:

### 5.1 Narration Node Schema
```json
{
  "id": "narrator_intro",
  "tag": "narrator",
  "content": "Welcome to our product walkthrough. In the next few minutes, we will explore our core capabilities.",
  "attrs": {
    "pace": 1.0,
    "speed": 1.0
  }
}
```

### 5.2 Duration Estimation Algorithm
When a narration node has no explicit duration:
1. **Word Counting:** Split `content` (or `attrs.text`) on whitespace, filtering out punctuation.
2. **Standard Speaking Rate:** Natural English speech is approximately **2.5 words per second** (150 words per minute).
3. **Pace Modifier:** `pace` (or `speed`) scales the speaking rate:
   $$\text{duration} = \max\left(0.6, \frac{\text{word\_count}}{2.5 \times \text{pace}}\right)$$
4. **Rounding:** Quantize to 2 decimal places to prevent sub-millisecond jitter.

```rust
// crates/j2v-timeline/src/narrator.rs

pub fn estimate_narrator_duration(text: &str, pace: f64) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.6; // minimum default duration
    }

    let word_count = trimmed.split_whitespace().count() as f64;
    let base_seconds = word_count / 2.5; // 150 wpm
    let adjusted_seconds = (base_seconds / pace.max(0.2)).max(0.6);
    (adjusted_seconds * 100.0).round() / 100.0
}
```

This guarantees that any scene with a `narrator` cue establishes deterministic anchor timestamps for all synchronized visuals.

---

## 6. The Topological Dependency Graph (DAG)

Within each scene, nodes form a Directed Acyclic Graph (DAG) based on timing references.

```
       [scene_start = 0.0s]
                │
                ▼
       ┌─────────────────┐
       │ narrator_step1  │ (Duration = 3.6s)
       └────────┬────────┘
                │
         ┌──────┴──────────────────────────┐
         │ narrator_step1@start + 0.2s     │ narrator_step1@end
         ▼                                 ▼
┌──────────────────┐             ┌──────────────────┐
│   step1_card     │             │ narrator_step2   │ (Duration = 4.0s)
│ duration: until: │             └────────┬─────────┘
│ step2@start|2.5s │                      │
└──────────────────┘                      ▼
                                 ┌──────────────────┐
                                 │   step2_badge    │
                                 └──────────────────┘
```

### 6.1 Dependency Graph Construction
For each node $i$:
1. If $i.\text{start}$ is relative to node $j$, add directed edge $j \to i$.
2. If $i.\text{duration}$ is `until:k`, add directed edge $k \to i$.
3. If $i.\text{triggerBy}$ references $[r_1, r_2]$, add edges $r_1 \to i$ and $r_2 \to i$.
4. If $i$ has children, child node starts default to parent start unless explicitly overridden.

### 6.2 Cycle Detection (Tarjan's SCC Algorithm)
Before attempting evaluation, circular references must be caught with a clear diagnostic error:
```rust
// crates/j2v-timeline/src/dag.rs

#[derive(Error, Debug)]
pub enum TimelineError {
    #[error("Circular time reference detected in scene '{scene_id}': {cycle_path}")]
    CycleDetected {
        scene_id: String,
        cycle_path: String,
    },
    #[error("Unknown reference '{target_id}' referenced by node '{source_id}'")]
    UnknownReference {
        scene_id: String,
        source_id: String,
        target_id: String,
    },
}
```

If node `A` references `B@end` and `B` references `A@start`, the solver returns:
`Circular time reference detected in scene 'scene_1': A -> B -> A`.

---

## 7. Resolution Algorithm

The solver resolves absolute start and end times in two memoized phases per scene:

```rust
// crates/j2v-timeline/src/resolver.rs

use std::collections::{HashMap, HashSet};
use crate::types::*;
use crate::dag::TimelineError;

pub struct SceneTimeResolver<'a> {
    scene_id: &'a str,
    fps: u32,
    nodes: &'a HashMap<String, NodeData>,
    resolved_starts: HashMap<String, f64>,
    resolved_ends: HashMap<String, f64>,
    computing: HashSet<String>,
}

impl<'a> SceneTimeResolver<'a> {
    pub fn resolve_node_start(&mut self, id: &str) -> Result<f64, TimelineError> {
        if let Some(&start) = self.resolved_starts.get(id) {
            return Ok(start);
        }

        let comp_key = format!("{}:start", id);
        if self.computing.contains(&comp_key) {
            return Err(TimelineError::CycleDetected {
                scene_id: self.scene_id.to_string(),
                cycle_path: id.to_string(),
            });
        }
        self.computing.insert(comp_key.clone());

        let node = self.nodes.get(id).ok_or_else(|| TimelineError::UnknownReference {
            scene_id: self.scene_id.to_string(),
            source_id: id.to_string(),
            target_id: id.to_string(),
        })?;

        let start = match &node.start {
            Some(TimeValue::Absolute { value, unit }) => unit.to_seconds(*value, self.fps),
            Some(TimeValue::Relative { reference_id, anchor, offset, offset_unit }) => {
                let ref_time = self.resolve_anchor(reference_id, anchor)?;
                ref_time + offset_unit.to_seconds(*offset, self.fps)
            }
            None => {
                if let Some(parent_id) = &node.parent_id {
                    self.resolve_node_start(parent_id)?
                } else {
                    0.0
                }
            }
        };

        self.computing.remove(&comp_key);
        self.resolved_starts.insert(id.to_string(), start);
        Ok(start)
    }

    pub fn resolve_node_end(&mut self, id: &str, scene_duration: Option<f64>) -> Result<f64, TimelineError> {
        if let Some(&end) = self.resolved_ends.get(id) {
            return Ok(end);
        }

        let comp_key = format!("{}:end", id);
        if self.computing.contains(&comp_key) {
            return Err(TimelineError::CycleDetected {
                scene_id: self.scene_id.to_string(),
                cycle_path: id.to_string(),
            });
        }
        self.computing.insert(comp_key.clone());

        let start = self.resolve_node_start(id)?;
        let node = self.nodes.get(id).unwrap();

        let end = match &node.duration {
            Some(DurationValue::Value(time_val)) => {
                let dur = match time_val {
                    TimeValue::Absolute { value, unit } => unit.to_seconds(*value, self.fps),
                    TimeValue::Relative { reference_id, anchor, offset, offset_unit } => {
                        let ref_time = self.resolve_anchor(reference_id, anchor)?;
                        (ref_time + offset_unit.to_seconds(*offset, self.fps) - start).max(0.0)
                    }
                };
                start + dur
            }
            Some(DurationValue::Until { target_id, target_anchor, offset, offset_unit, min_duration }) => {
                let target_time = self.resolve_anchor(target_id, target_anchor)?
                    + offset_unit.to_seconds(*offset, self.fps);
                let min_dur = min_duration.as_ref()
                    .map(|d| match d {
                        TimeValue::Absolute { value, unit } => unit.to_seconds(*value, self.fps),
                        _ => 0.0,
                    })
                    .unwrap_or(0.0);
                start + (target_time - start).max(min_dur)
            }
            None => {
                // Auto-extension semantics:
                // 1. Narrator nodes use calculated word-count duration
                if node.tag == "narrator" {
                    let pace = node.attrs.get("pace").and_then(|v| v.as_f64()).unwrap_or(1.0);
                    let dur = estimate_narrator_duration(&node.content, pace);
                    start + dur
                } else if let Some(explicit_end) = &node.end {
                    match explicit_end {
                        TimeValue::Absolute { value, unit } => unit.to_seconds(*value, self.fps),
                        TimeValue::Relative { reference_id, anchor, offset, offset_unit } => {
                            self.resolve_anchor(reference_id, anchor)? + offset_unit.to_seconds(*offset, self.fps)
                        }
                    }
                } else if let Some(parent_id) = &node.parent_id {
                    self.resolve_node_end(parent_id, scene_duration)?
                } else if let Some(scene_dur) = scene_duration {
                    scene_dur
                } else {
                    start + 1.0 // fallback default
                }
            }
        };

        self.computing.remove(&comp_key);
        self.resolved_ends.insert(id.to_string(), end);
        Ok(end)
    }

    fn resolve_anchor(&mut self, id: &str, anchor: &TimeAnchor) -> Result<f64, TimelineError> {
        match anchor {
            TimeAnchor::Start => self.resolve_node_start(id),
            TimeAnchor::End => self.resolve_node_end(id, None),
            TimeAnchor::Percent(pct) => {
                let start = self.resolve_node_start(id)?;
                let end = self.resolve_node_end(id, None)?;
                Ok(start + (end - start) * pct)
            }
        }
    }
}
```

---

## 8. Scene Transitions & Global Timeline Mapping

Once intra-scene node timings are computed, scenes are mapped onto the **Global Timeline**. One cut carries exactly one effect: `scene.transition` on the incoming scene governs the cut.

1. **Sequential concatenation:**
   $$T_{\text{scene\_start}}[0] = 0.0$$
   $$T_{\text{scene\_start}}[i] = T_{\text{scene\_end}}[i-1] - \text{transition\_overlap}[i]$$
2. **Transition Overlap (shared time, clamped):**
   When scene $A$ transitions into scene $B$ via `fade` with duration 1.0s, scene $B$ begins 1.0s before scene $A$ ends. The overlap is clamped to half of the shorter adjacent scene so a long cut can never swallow a whole scene or rewind into earlier scenes; `cut` produces no overlap at all.
   $$\text{overlap}[i] = \min(\text{duration}[i],\, 0.5 \cdot \text{dur}[i-1],\, 0.5 \cdot \text{dur}[i])$$
   Transition time is **shared, not added**: the last `overlap` seconds of $A$ play underneath the incoming $B$. Authors should leave expendable handles at scene boundaries. Total duration:
3. **Total Video Duration:**
   $$\text{Duration}_{\text{total}} = T_{\text{scene\_start}}[N-1] + \text{Duration}[N-1]$$
4. **Edges:** scene 0's `transition` (if any, and not `cut`) plays from the project background over its head — no timeline shift. `Project.outro` (if any) shares the last scene's tail, dissolving into the project background — total duration unchanged.

---

## 9. Frame-State Query Engine

During video rendering, for any global frame $F$ and timestamp $t = F / \text{fps}$:

```rust
// crates/j2v-timeline/src/state.rs

pub struct FrameState<'a> {
    pub global_time: f64,
    pub frame_index: u64,
    pub active_scenes: Vec<ActiveSceneState<'a>>,
    /// Live cut between two scenes (governing spec from the incoming scene).
    pub overlap: Option<OverlapState<'a>>,
    /// First-scene entrance (background -> scene), if live.
    pub entrance: Option<EdgeState<'a>>,
    /// Project outro (scene -> background), if live.
    pub outro: Option<EdgeState<'a>>,
}

pub struct OverlapState<'a> {
    pub out_index: usize,
    pub in_index: usize,
    pub spec: &'a ResolvedTransition, // resolved preset + clamped duration + easing/params
    pub progress: f32,                // raw 0..1 cut progress (easing applied at blend time)
}

pub struct EdgeState<'a> {
    pub scene_index: usize,
    pub spec: &'a ResolvedTransition,
    pub progress: f32,
}

pub struct ActiveSceneState<'a> {
    pub scene: &'a ResolvedScene,
    pub local_time: f64,
    pub active_nodes: Vec<ActiveNodeState<'a>>,
}

pub struct ActiveNodeState<'a> {
    pub node: &'a ResolvedNode,
    pub local_time: f64,         // t_scene - resolvedStart
    pub enter_progress: f32,     // 0.0 to 1.0 (animationIn progress)
    pub exit_progress: f32,      // 0.0 to 1.0 (animationOut progress)
    pub active_animations: Vec<ActiveAnimationTrack>,
}
```

### Active Node Filter:
A node is active if and only if:
$$\text{resolvedStart} \le t_{\text{scene}} < \text{resolvedEnd}$$

This query executes in $O(M)$ where $M$ is the number of active nodes per frame (typically 5–50 nodes), providing a zero-allocation snapshot passed directly into the Taffy layout pass.
