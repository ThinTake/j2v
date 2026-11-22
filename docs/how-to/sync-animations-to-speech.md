# How-To: Synchronize Visual Animations to Speech

This guide explains how to anchor visual elements (titles, badges, code cards, callouts) to spoken narration milestones using J2V's declarative relative timeline grammar and dynamic `until:` bounds.

---

## Problem Overview

Hardcoded timestamps (e.g. `"start": "3.5s"`, `"duration": "2.1s"`) create fragile video projects:
- Changing the narration script alters spoken audio duration.
- Switching TTS services, voices, or languages shifts syllable pacing.
- Updating audio speed (`pace`) causes visual cues to fall out of sync.

J2V solves this by solving timeline dependencies as a Directed Acyclic Graph (DAG), calculating durations dynamically from synthesized or pre-recorded audio.

---

## 1. The Relative Time Grammar

You can anchor any node's `start`, `end`, or `triggerBy` property to a target node using the following syntax:

```
<target_id>@<anchor> [+- <offset><unit>]
```

### Supported Anchors:
- `@start`: Timestamp when the target node becomes active.
- `@end`: Timestamp when the target node concludes.
- `@<percentage>%`: Percentage into the target's lifespan (e.g., `@25%`, `@50%`, `@75%`).
- `@word:<selector>[~<sub>]`: Word-level anchor into a `'narrator'` — e.g. `vo@word:engine#2~end +0.2s`. Duplicate words automatically default to instance `#1` with an informative notice.
- `@phrase:"<phrase>"`: Phrase-level anchor matching a multi-word sequence — e.g. `vo@phrase:"our code runs"`.
- `@after:<node_id>@word:<selector>`: Chronological anchor matching the first word occurrence after `node_id` — e.g. `vo@after:step1@word:frames`. See [Timeline Grammar](../reference/timeline-grammar.md#word-level-anchors-word) and [Word-Level Timing](../reference/audio-and-tts.md#10-word-level-timing-pluggable-forced-alignment).

### Supported Offset Units:
- `s` (seconds): e.g. `+ 0.5s`, `- 1.2s`
- `ms` (milliseconds): e.g. `+ 300ms`, `- 150ms`
- `f` (frames): e.g. `+ 15f`, `- 30f`
- `m` (minutes): e.g. `+ 1m`

### Shorthand Notation:
If `@anchor` is omitted, the engine defaults to `@end`:
```json
"triggerBy": "step1 + 0.5s" // Equivalent to "step1@end + 0.5s"
```

---

## 2. Dynamic Duration Bounds (`until:`)

Instead of estimating how long a visual element should remain on screen, tell the engine which event signals its departure using the `until:` syntax in `duration`:

```
until:<target_id>@<anchor> [+- offset] [|<min_duration>]
```

### Examples:
- `"duration": "until:voiceover@end"`: Node stays visible until speech finishes.
- `"duration": "until:next_card@start"`: Node stays visible until the next card enters.
- `"duration": "until:voiceover@end + 0.5s"`: Node holds for an extra 500ms after speech ends.
- `"duration": "until:next_card@start|2s"`: Node stays until `next_card` enters, but is guaranteed a minimum lifespan of `2s` even if `next_card` arrives earlier.

---

## 3. Practical Recipe: Multi-Stage Explainer Scene

Here is a complete, production-ready scene where visual elements synchronize strictly to speech milestones:

```json
{
  "version": "1.0",
  "meta": {
    "title": "Speech Synchronization Recipe",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#0b0f19"
  },
  "scenes": [
    {
      "id": "explainer-scene",
      "background": "#0b0f19",
      "nodes": [
        {
          "tag": "narrator",
          "id": "step-narration",
          "start": "0.5s",
          "attrs": {
            "text": "First, we initialize the native graphics context. Next, we resolve the timeline dependencies. Finally, the parallel raster workers stream frames directly to the video encoder.",
            "lang": "en",
            "model": "supertonic-local:supertonic-3",
            "voice": "M1",
            "pace": 1.0
          }
        },
        {
          "tag": "text",
          "id": "stage1-badge",
          "triggerBy": "step-narration@start",
          "duration": "until:stage2-badge@start",
          "animationIn": { "preset": "fadeInLeft", "duration": "0.4s" },
          "animationOut": { "preset": "fadeOutLeft", "duration": "0.3s" },
          "content": "PHASE 1: GRAPHICS INITIALIZATION",
          "style": {
            "left": "120px",
            "top": "160px",
            "fontSize": "32px",
            "fontWeight": 700,
            "color": "#38bdf8"
          }
        },
        {
          "tag": "text",
          "id": "stage2-badge",
          "triggerBy": "step-narration@35%",
          "duration": "until:stage3-badge@start",
          "animationIn": { "preset": "fadeInLeft", "duration": "0.4s" },
          "animationOut": { "preset": "fadeOutLeft", "duration": "0.3s" },
          "content": "PHASE 2: TIMELINE DAG RESOLUTION",
          "style": {
            "left": "120px",
            "top": "160px",
            "fontSize": "32px",
            "fontWeight": 700,
            "color": "#a855f7"
          }
        },
        {
          "tag": "text",
          "id": "stage3-badge",
          "triggerBy": "step-narration@70%",
          "duration": "until:step-narration@end + 1.0s",
          "animationIn": { "preset": "fadeInLeft", "duration": "0.4s" },
          "content": "PHASE 3: ZERO-COPY PARALLEL STREAMING",
          "style": {
            "left": "120px",
            "top": "160px",
            "fontSize": "32px",
            "fontWeight": 700,
            "color": "#22c55e"
          }
        },
        {
          "tag": "waveform",
          "id": "audio-meter",
          "triggerBy": "step-narration@start",
          "duration": "until:step-narration@end",
          "attrs": {
            "audioId": "step-narration",
            "mode": "wave",
            "color": "#38bdf8"
          },
          "style": {
            "left": "120px",
            "top": "240px",
            "width": "600px",
            "height": "80px"
          }
        }
      ]
    }
  ]
}
```

---

## 4. Verification Workflow

### 1. Validate the DAG
Ensure that references resolve and there are no circular dependencies:
```bash
j2v validate project.json
```

### 2. Inspect Timeline Math
View the calculated start time, end time, and duration of each speech-dependent node:
```bash
j2v inspect project.json
```

### 3. Extract Milestones Directly
You can use relative time selectors directly on the CLI to test individual frames:
```bash
# Capture frame exactly when stage 2 begins
j2v frame project.json -t "step-narration@35%" -o phase2.png

# Capture frame when speech finishes
j2v frame project.json -t "step-narration@end" -o speech-end.png
```

---

## Best Practices & Gotchas

1. **Circular Dependency Errors**:
   - `node_a` cannot reference `node_b` if `node_b` references `node_a`.
   - The CLI validator checks for cycles and reports the exact dependency loop path.
2. **Leave Transition Handles**:
   - When anchoring exit animations (`animationOut`) or scene cuts to `@end`, leave a 0.3s to 0.5s buffer (`step-narration@end + 0.5s`) so the final syllable does not overlap an abrupt visual cut.
3. **Pace Adjustments**:
   - To make speech faster or slower, tune `"attrs": { "pace": 1.2 }` on the `'narrator'` node. All dependent visual timings scale automatically.
4. **Word-Synced SVG Diagrams**:
   - Reveal diagram steps per spoken word with one `svg` node (`#{ attrs: #{ step: word.index + 1 } }`, `attrs.audioId` on the narrator) or stacked `triggerBy: "vo@word:<token>"` layers — see `examples/svg-animations-demo.json` scenes 09/11.
   - Without an aligner/TTS service, add `"tts": { "align": { "mode": "estimate" } }` so `@word:` anchors resolve from transcript pacing (previews only — render with the aligner for exact sync).
