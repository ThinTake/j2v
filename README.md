# J2V Native (Rust + Google Skia)

High-performance native JSON-to-Video renderer implemented in pure Rust, eliminating the browser/Chromium dependency while supporting declarative JSON projects with familiar CSS properties and narration synchronization.

---

## 1. Architecture Overview

The native engine is structured into 7 modular workspace crates:

| Crate | Responsibility |
| :--- | :--- |
| **`j2v-types`** | Serde AST data model (`Project`, `Scene`, `Node`, `Style`), CSS camelCase deserializers, length/color parsers, variable substitution (`${var}`). |
| **`j2v-timeline`** | Nom-based grammar parser, topological DAG solver, cycle detection, narration word-count pace estimator, frame query engine (`get_frame_state`). |
| **`j2v-animation`** | Cubic-bezier and spring easing curves, entrance/exit presets (`fadeIn`, `fadeInUp`, `slideIn`, `zoomIn`, `bounceIn`), CSS transform decomposition, Oklab color interpolation, scene-cut math (eased progress, deterministic procedural masks/slices/drops). |
| **`j2v-layout`** | Style-to-Taffy converter, Flexbox/Grid computation, bounding box flattening into world coordinates. |
| **`j2v-render`** | Google Skia surface context (`RenderContext`), SkParagraph HarfBuzz/ICU typography, inline styled text (`<b>`, `<i>`), typewriter effect, image decoder with `object-fit`, shapes, drop shadows, borders. |
| **`j2v-encoder`** | In-memory RGBA to PNG image encoder, contact-sheet filmstrip generator (`create_filmstrip`). |
| **`j2v-audio`** | Symphonia decode-once cache, rubato single-resample to 48 kHz, equal-power-pan offline mixer (`audio` nodes, `video` audio, project `audio[]` tracks). |
| **`j2v-cli`** | Standalone unified CLI (`j2v`) with commands for timeline inspection, single-frame PNG rendering, filmstrip generation, and streaming MP4 video rendering. |

---

## 2. CLI Usage

The engine compiles to a single standalone executable: `j2v` (23MB unstripped).

### Subcommands

```bash
# 1. Timeline Duration & DAG Inspection (< 1ms)
./target/release/j2v duration project.json [--json]
./target/release/j2v inspect project.json [--json]

# 2. Render Single Frame to PNG
./target/release/j2v frame project.json --time 1.5s -o frame.png

# 3. Generate Contact Sheet / Filmstrip
./target/release/j2v strip project.json -n 6 --columns 3 -o strip.png

# 4. Stream Render Full MP4 Video
./target/release/j2v render project.json -o output.mp4 [--fps 30] [--no-audio] [--audio-codec aac] [--audio-bitrate 320k] [--audio-rate 48000]
```

---

## 3. Core Features Implemented

- **Narration Synchronization:**
  - Relative start/end references (e.g. `speech@start + 0.2s`, `speech@end + 0.5s`, `voice@50%`).
  - Dynamic `until:target|minDur` expressions (e.g. `until:outro@start + 0.5s|2s`).
  - Speech duration estimation from word count at configurable reading pace (WPM).
  - Topological cycle detection preventing infinite dependency loops.
- **Taffy Flexbox Layout Bridge:**
  - Automatic intrinsic text measurement using HarfBuzz glyph shaping without browser reflow.
  - Full support for Flex direction (row, column), alignment, justification, gap, padding, and margin.
- **Skia Visual Painter:**
  - Box styling: background color, linear/radial gradients, border radius, borders, and soft drop shadows.
  - Typography: multiline text wrapping, custom fonts, weights, alignments, inline markup spans (`<b>`, `<i>`, `<br>`), and typewriter effect.
  - Image rendering: local and remote assets with `object-fit` (`contain`, `cover`, `fill`).
  - Shapes: circles, ovals, rectangles, lines, and SVG paths (`<path d="...">`).
- **High-Performance In-Memory Pipeline:**
  - Zero-intermediate-disk-IO MP4 rendering by piping raw RGBA buffers directly into FFmpeg stdin.
  - Sub-millisecond timeline DAG evaluation.
- **Scene Transitions (one cut, one effect):**
  - `scene.transition = {"preset", "duration", "easing"?, params?}` governs the cut from the previous scene into this one (first scene arrives from the project background); optional project-level `outro` fades the video end into the background. Cut time is shared (overlap), clamped to half of the shorter adjacent scene; `cut` is a hard cut with no overlap.
  - Basics: `cut`, `fade`, `dissolve`, `fadeToBlack`, `slideLeft/Right/Up/Down`, `wipeLeft/Right/Up/Down`, `zoomIn`, `zoomOut`.
  - Wipe family: `diagonalWipe` (`angle` deg, `feather` 0..1 soft edge).
  - `blinds` (`count` slats, `direction: horizontal|vertical`, staggered).
  - `pixelate` (block-mosaic dissolve), `paintBrush` (procedural brush-stroke reveal, `count` strokes), `liquidStreaks` (`intensity`), `liquidDrops` (`count`).
  - `glitch` (RGB-split slice displacement, ends with a punch), `glitchReveal` (resolves clean), `pageTurn` (2D corner curl with shadow + backface).
  - During a cut both scenes render to reused scratch surfaces and composite once; steady-state frames keep the direct-draw fast path. All procedural noise is seeded (`seed` param, default hashes the scene id) so renders are reproducible. See `examples/transition-showcase.json` (all presets) and `examples/transition-demo.json` + `examples/assets/transition-demo.mp4` (45s demo covering every preset and option, labeled on screen).- **Lossless-until-encode Audio:**
  - `audio` nodes + `video` audio streams + project-level `audio[]` tracks, each with `start`, `duration`, `volume`, `loop`, `offset`, `pan`, `muted` (`playbackRate` on nodes).
  - Symphonia decode-once (WAV/MP3/AAC/OGG/FLAC/ALAC), single rubato FFT resample to 48 kHz, `f32` mix bus with equal-power panning, one final AAC encode (`-b:a 320k` default, `-c:v copy` so video is untouched by the audio mux).
