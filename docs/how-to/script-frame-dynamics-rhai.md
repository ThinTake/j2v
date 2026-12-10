# How-To: Script Frame Dynamics with Rhai

This guide provides practical, step-by-step recipes for creating procedural motion, mathematical counters, spring physics, audio visualizers, and modular animation scripts using J2V's frame dynamics system.

---

## Overview: How Frame Dynamics Work

J2V evaluates dynamic animations in two phases to deliver native 120+ FPS rendering performance:

```
[Project Load] ➔ [DAG Timeline Resolution] ➔ [Frame Pre-Baking (Rhai VM)] ➔ [Parallel Skia Workers (O(1) Lookups)]
```

1. **Compilation**: Inline expressions (`={{ ... }}`) and `onFrame` scripts compile into Rhai ASTs at load time.
2. **Pre-Baking**: Once node start and end times are resolved by the timeline DAG, J2V evaluates scripts sequentially for each active frame, recording property patches into a lookup table (`BakedNodeFrames`).
3. **Lock-Free Parallel Rasterization**: Skia worker threads **never execute the Rhai VM**. They read pre-computed overrides via an $O(1)$ progress index lookup.

---

## Built-In Helper Functions

J2V exposes a standard library of deterministic math, easing, and formatting functions inside all frame expressions and `onFrame` scripts:

| Category | Functions | Example Usage |
| :--- | :--- | :--- |
| **Formatting** | `format_currency(val, sym, dec)`<br>`format_compact(val, dec)`<br>`format_number(val, dec)`<br>`format_percent(val, dec)`<br>`format_timer(secs, fmt)` | `format_currency(125000, "$", 0)` ➔ `"$125,000"`<br>`format_compact(48210, 1)` ➔ `"48.2k"`<br>`format_timer(92.5, "mm:ss")` ➔ `"01:32"` |
| **Interpolation** | `lerp(a, b, t)`<br>`clamp(val, min, max)`<br>`remap(v, in_min, in_max, out_min, out_max)`<br>`smoothstep(min, max, val)` | `lerp(0, 100, progress)`<br>`clamp(progress * 2.0, 0.0, 1.0)` |
| **Easing Presets** | `ease_in(t)`<br>`ease_out(t)`<br>`ease_in_out(t)`<br>`ease_out_cubic(t)`<br>`ease_out_back(t)`<br>`ease_out_elastic(t)`<br>`ease_out_bounce(t)` | `ease_out_cubic(progress)` |
| **Trigonometry & Math** | `sin(x)`, `cos(x)`, `tan(x)`<br>`round(val, decimals)`<br>`spring(t, mass, stiff, damp)` | `round(sin(t * 3.0) * 20.0, 2)` |
| **Objects & Maps** | `get(map, key, default)` | `get(props, "offset", 0.0)` |

---

## Recipe 1: Reactive Counter & Normalized Progress Bar

**Goal**: Build a financial metric card that counts up to a target number using an eased cubic curve while simultaneously animating a horizontal progress bar.

This recipe uses pure inline reactive expressions (`={{ ... }}`)—no `onFrame` script required.

### Project File (`project.json`)

```json
{
  "version": "1.0",
  "meta": {
    "title": "Plugin 01 - Reactive Counter",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#080c14"
  },
  "scenes": [
    {
      "id": "count",
      "duration": "4s",
      "background": "#080c14",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "display": "flex",
            "flexDirection": "column",
            "alignItems": "center",
            "justifyContent": "center",
            "gap": "12px",
            "width": "1920px",
            "height": "1080px"
          },
          "children": [
            {
              "tag": "span",
              "attrs": { "target": 250000 },
              "content": "={{ format_currency(lerp(0, props.target, ease_out_cubic(progress)), \"$\", 0) }}",
              "style": {
                "color": "#f8fafc",
                "fontSize": "96px",
                "fontWeight": 800,
                "fontVariantNumeric": "tabular-nums",
                "opacity": "={{ clamp(progress * 3.0, 0.0, 1.0) }}"
              }
            },
            {
              "tag": "span",
              "content": "TOTAL RAISED",
              "style": { "color": "#94a3b8", "fontSize": "22px", "fontWeight": 600 }
            },
            {
              "tag": "div",
              "style": {
                "width": "640px",
                "height": "12px",
                "backgroundColor": "#1e293b",
                "borderRadius": "999px",
                "marginTop": "12px"
              },
              "children": [
                {
                  "tag": "div",
                  "style": {
                    "width": "100%",
                    "height": "12px",
                    "backgroundColor": "#10b981",
                    "borderRadius": "999px",
                    "transformOrigin": "left center",
                    "transform": "={{ `scaleX(${clamp(progress, 0.001, 1.0)})` }}"
                  }
                }
              ]
            }
          ]
        }
      ]
    }
  ]
}
```

### Key Techniques
1. **Monotonic Easing**: `ease_out_cubic(progress)` decelerates smoothly as `progress` approaches `1.0`.
2. **Tabular Numerals**: Setting `"fontVariantNumeric": "tabular-nums"` prevents character jitter as digit widths fluctuate during counting.
3. **High-Performance Progress Bar**: Scaling `scaleX(...)` with `transformOrigin: "left center"` performs a GPU/Skia transform matrix operation without invalidating Taffy box layouts (unlike animating `width`).

### CLI Verification
```powershell
# Extract a frame halfway through the animation (at 2.0s)
j2v frame examples/plugins/01-reactive-counter/project.json -t 2.0s -o counter-preview.png
```

---

## Recipe 2: Spring Physics with Stateful Continuous Motion

**Goal**: Simulate physics-based motion with damped harmonic oscillators using persistent node state.

This recipe demonstrates three distinct physics profiles side-by-side: a soft underdamped spring, a stiff snappy spring, and an angular wobble oscillator.

### Project File (`project.json`)

```json
{
  "version": "1.0",
  "meta": {
    "title": "Plugin 02 - Spring Physics",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#080c14"
  },
  "scenes": [
    {
      "id": "spring",
      "duration": "4s",
      "background": "#080c14",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "display": "flex",
            "flexDirection": "row",
            "alignItems": "center",
            "justifyContent": "center",
            "gap": "80px",
            "width": "1920px",
            "height": "1080px"
          },
          "children": [
            {
              "tag": "div",
              "id": "soft",
              "onFrame": "if !state.contains(\"x\") { state.x = 0.0; state.v = 0.0; } let target = 120.0; let force = (target - state.x) * 40.0; state.v = (state.v + force * dt) * 0.94; state.x += state.v * dt; #{ style: #{ transform: `translateY(${round(state.x, 2)}px)` } }",
              "style": { "width": "120px", "height": "120px", "backgroundColor": "#38bdf8", "borderRadius": "28px" }
            },
            {
              "tag": "div",
              "id": "stiff",
              "onFrame": "if !state.contains(\"x\") { state.x = 0.0; state.v = 0.0; } let target = 120.0; let force = (target - state.x) * 220.0; state.v = (state.v + force * dt) * 0.86; state.x += state.v * dt; #{ style: #{ transform: `translateY(${round(state.x, 2)}px)` } }",
              "style": { "width": "120px", "height": "120px", "backgroundColor": "#f43f5e", "borderRadius": "999px" }
            },
            {
              "tag": "div",
              "id": "wobble",
              "onFrame": "if !state.contains(\"a\") { state.a = 0.0; } state.a += dt; #{ style: #{ transform: `translateY(${round(sin(state.a * 5.0) * 40.0, 2)}px) rotate(${round(sin(state.a * 2.5) * 12.0, 2)}deg)` } }",
              "style": { "width": "120px", "height": "120px", "backgroundColor": "#10b981", "borderRadius": "28px" }
            }
          ]
        }
      ]
    }
  ]
}
```

### Key Techniques
1. **Euler Spring Integration**:
   ```rust
   let force = (target - state.x) * stiffness;
   state.v = (state.v + force * dt) * friction;
   state.x += state.v * dt;
   ```
2. **Persistent `state` Across Frames**: The pre-baker runs in strict timeline order, persisting mutations in `state` to the next frame. When rendering, parallel Skia workers read the pre-computed points with zero synchronization overhead.
3. **Angular Oscillations**: The `wobble` node accumulates elapsed time into `state.a`, synchronizing vertical translation and rotational skew with harmonically linked sine frequencies.

### CLI Verification
```powershell
# Generate an 8-frame contact sheet showing spring settling progression
j2v strip examples/plugins/02-spring-physics/project.json -n 8 -c 4 -o springs-filmstrip.png
```

---

## Recipe 3: Multi-Node Sine Wave Motion

**Goal**: Coordinate multiple visual elements into a traveling wave using per-node attribute parameters.

In this recipe, five circular dots share the same wave equation but receive individual `phase`, `speed`, and `amp` values via `attrs`.

### Project File (`project.json`)

```json
{
  "version": "1.0",
  "meta": {
    "title": "Plugin 03 - Sine Motion",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#080c14"
  },
  "scenes": [
    {
      "id": "waves",
      "duration": "5s",
      "background": "#080c14",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "display": "flex",
            "flexDirection": "row",
            "alignItems": "center",
            "justifyContent": "center",
            "gap": "36px",
            "width": "1920px",
            "height": "1080px"
          },
          "children": [
            {
              "tag": "div",
              "attrs": { "phase": 0, "speed": 2.2, "amp": 46 },
              "style": {
                "width": "44px", "height": "44px", "backgroundColor": "#38bdf8", "borderRadius": "999px",
                "transform": "={{ `translateY(${round(sin(t * props.speed + props.phase * 0.9) * props.amp, 2)}px)` }}",
                "opacity": "={{ 0.45 + 0.55 * (0.5 + 0.5 * sin(t * props.speed + props.phase)) }}"
              }
            },
            {
              "tag": "div",
              "attrs": { "phase": 1, "speed": 2.6, "amp": 60 },
              "style": {
                "width": "44px", "height": "44px", "backgroundColor": "#818cf8", "borderRadius": "999px",
                "transform": "={{ `translateY(${round(sin(t * props.speed + props.phase * 0.9) * props.amp, 2)}px)` }}",
                "opacity": "={{ 0.45 + 0.55 * (0.5 + 0.5 * sin(t * props.speed + props.phase)) }}"
              }
            },
            {
              "tag": "div",
              "attrs": { "phase": 2, "speed": 3.0, "amp": 74 },
              "style": {
                "width": "44px", "height": "44px", "backgroundColor": "#a78bfa", "borderRadius": "999px",
                "transform": "={{ `translateY(${round(sin(t * props.speed + props.phase * 0.9) * props.amp, 2)}px)` }}",
                "opacity": "={{ 0.45 + 0.55 * (0.5 + 0.5 * sin(t * props.speed + props.phase)) }}"
              }
            },
            {
              "tag": "div",
              "attrs": { "phase": 3, "speed": 2.6, "amp": 60 },
              "style": {
                "width": "44px", "height": "44px", "backgroundColor": "#e879f9", "borderRadius": "999px",
                "transform": "={{ `translateY(${round(sin(t * props.speed + props.phase * 0.9) * props.amp, 2)}px)` }}",
                "opacity": "={{ 0.45 + 0.55 * (0.5 + 0.5 * sin(t * props.speed + props.phase)) }}"
              }
            },
            {
              "tag": "div",
              "attrs": { "phase": 4, "speed": 2.2, "amp": 46 },
              "style": {
                "width": "44px", "height": "44px", "backgroundColor": "#f43f5e", "borderRadius": "999px",
                "transform": "={{ `translateY(${round(sin(t * props.speed + props.phase * 0.9) * props.amp, 2)}px)` }}",
                "opacity": "={{ 0.45 + 0.55 * (0.5 + 0.5 * sin(t * props.speed + props.phase)) }}"
              }
            }
          ]
        }
      ]
    }
  ]
}
```

### Key Techniques
1. **Dynamic Parameter Injection**: Expressions reference `props.speed`, `props.phase`, and `props.amp` directly from each node's `attrs`.
2. **Coupled Opacity & Position**: Both vertical position (`translateY`) and visual opacity oscillate harmonically based on `t`.
3. **Paint-Only Performance**: Modifying `transform` and `opacity` avoids any Taffy layout recalculations.

### CLI Verification
```powershell
# Extract a snapshot at 1.5s
j2v frame examples/plugins/03-sine-motion/project.json -t 1.5s -o waves-preview.png
```

---

## Recipe 4: Audio-Reactive Pulse Orb and Spectrum Bars

**Goal**: Synchronize visual graphics with an audio track, combining an overall volume envelope (RMS/peak) with an 8-band frequency equalizer.

### Project File (`project.json`)

```json
{
  "version": "1.0",
  "meta": {
    "title": "Plugin 04 - Audio Reactive",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#080c14"
  },
  "scenes": [
    {
      "id": "groove",
      "duration": "6s",
      "background": "#080c14",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "display": "flex",
            "flexDirection": "column",
            "alignItems": "center",
            "justifyContent": "center",
            "gap": "36px",
            "width": "1920px",
            "height": "1080px"
          },
          "children": [
            {
              "tag": "div",
              "id": "pulse",
              "attrs": { "audioSrc": "../../assets/waveform-groove.wav" },
              "onFrame": "#{ style: #{ transform: `scale(${1.0 + audio.rms * 0.35})`, opacity: `${0.75 + audio.peak * 0.25}` } }",
              "style": {
                "width": "120px",
                "height": "120px",
                "backgroundColor": "#a78bfa",
                "borderRadius": "999px"
              }
            },
            {
              "tag": "div",
              "style": {
                "display": "flex",
                "flexDirection": "row",
                "alignItems": "flex-end",
                "gap": "14px",
                "height": "220px"
              },
              "children": [
                {
                  "tag": "div",
                  "attrs": { "audioSrc": "../../assets/waveform-groove.wav", "band": 0 },
                  "style": { "width": "48px", "height": "200px", "backgroundColor": "#38bdf8", "borderRadius": "12px", "transformOrigin": "center bottom", "transform": "={{ `scaleY(${clamp(0.12 + audio.bands[props.band] * 1.1, 0.12, 1.2)})` }}" }
                },
                {
                  "tag": "div",
                  "attrs": { "audioSrc": "../../assets/waveform-groove.wav", "band": 1 },
                  "style": { "width": "48px", "height": "200px", "backgroundColor": "#38bdf8", "borderRadius": "12px", "transformOrigin": "center bottom", "transform": "={{ `scaleY(${clamp(0.12 + audio.bands[props.band] * 1.1, 0.12, 1.2)})` }}" }
                },
                {
                  "tag": "div",
                  "attrs": { "audioSrc": "../../assets/waveform-groove.wav", "band": 2 },
                  "style": { "width": "48px", "height": "200px", "backgroundColor": "#818cf8", "borderRadius": "12px", "transformOrigin": "center bottom", "transform": "={{ `scaleY(${clamp(0.12 + audio.bands[props.band] * 1.1, 0.12, 1.2)})` }}" }
                },
                {
                  "tag": "div",
                  "attrs": { "audioSrc": "../../assets/waveform-groove.wav", "band": 3 },
                  "style": { "width": "48px", "height": "200px", "backgroundColor": "#818cf8", "borderRadius": "12px", "transformOrigin": "center bottom", "transform": "={{ `scaleY(${clamp(0.12 + audio.bands[props.band] * 1.1, 0.12, 1.2)})` }}" }
                },
                {
                  "tag": "div",
                  "attrs": { "audioSrc": "../../assets/waveform-groove.wav", "band": 4 },
                  "style": { "width": "48px", "height": "200px", "backgroundColor": "#a78bfa", "borderRadius": "12px", "transformOrigin": "center bottom", "transform": "={{ `scaleY(${clamp(0.12 + audio.bands[props.band] * 1.1, 0.12, 1.2)})` }}" }
                },
                {
                  "tag": "div",
                  "attrs": { "audioSrc": "../../assets/waveform-groove.wav", "band": 5 },
                  "style": { "width": "48px", "height": "200px", "backgroundColor": "#a78bfa", "borderRadius": "12px", "transformOrigin": "center bottom", "transform": "={{ `scaleY(${clamp(0.12 + audio.bands[props.band] * 1.1, 0.12, 1.2)})` }}" }
                },
                {
                  "tag": "div",
                  "attrs": { "audioSrc": "../../assets/waveform-groove.wav", "band": 6 },
                  "style": { "width": "48px", "height": "200px", "backgroundColor": "#e879f9", "borderRadius": "12px", "transformOrigin": "center bottom", "transform": "={{ `scaleY(${clamp(0.12 + audio.bands[props.band] * 1.1, 0.12, 1.2)})` }}" }
                },
                {
                  "tag": "div",
                  "attrs": { "audioSrc": "../../assets/waveform-groove.wav", "band": 7 },
                  "style": { "width": "48px", "height": "200px", "backgroundColor": "#e879f9", "borderRadius": "12px", "transformOrigin": "center bottom", "transform": "={{ `scaleY(${clamp(0.12 + audio.bands[props.band] * 1.1, 0.12, 1.2)})` }}" }
                }
              ]
            },
            {
              "tag": "span",
              "content": "AUDIO REACTIVE  •  RMS PULSE + 8-BAND SPECTRUM",
              "style": { "color": "#64748b", "fontSize": "20px", "fontWeight": 600 }
            }
          ]
        }
      ]
    }
  ]
}
```

### Key Techniques
1. **Source Declaration**: Nodes declare `"audioSrc": "../../assets/waveform-groove.wav"`. J2V decodes and resamples the audio file once to 48kHz stereo, caching it across all nodes.
2. **RMS vs. Frequency Bands**:
   - `audio.rms`: Overall volume level across the 50ms window.
   - `audio.peak`: Instantaneous peak amplitude for flash/opacity spikes.
   - `audio.bands[0..7]`: 8 frequency bands (`0` = Sub-bass up to `7` = Highs).
3. **Equalizer Anchor**: Bars use `"transformOrigin": "center bottom"` so vertical scaling expands upwards from the floor.

### CLI Verification
```powershell
# Extract a frame at 3.0s to verify frequency bar displacement
j2v frame examples/plugins/04-audio-reactive/project.json -t 3.0s -o audio-preview.png
```

---

## Recipe 5: Modular File Hooks with Shared Rhai Scripts

**Goal**: Organize non-trivial animation algorithms into standalone `.rhai` files, sharing the script between multiple nodes while keeping persistent state isolated per node.

### Directory Structure
```
examples/plugins/05-file-hooks/
├── hooks/
│   └── pulse.rhai
└── project.json
```

### Hook Script (`hooks/pulse.rhai`)

```rust
// Shared pulse hook: scales the node with a sine heartbeat.
// Loaded via `"onFrame": "file:hooks/pulse.rhai"` — the whole file is the
// hook body, evaluated once per active frame with the node frame scope
// (t, dt, progress, props, state, audio, ...).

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

### Project File (`project.json`)

```json
{
  "version": "1.0",
  "meta": {
    "title": "Plugin 05 - File Hooks",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#080c14"
  },
  "scenes": [
    {
      "id": "hooks",
      "duration": "4s",
      "background": "#080c14",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "display": "flex",
            "flexDirection": "row",
            "alignItems": "center",
            "justifyContent": "center",
            "gap": "60px",
            "width": "1920px",
            "height": "1080px"
          },
          "children": [
            {
              "tag": "div",
              "id": "heart_a",
              "onFrame": "file:hooks/pulse.rhai",
              "style": { "width": "110px", "height": "110px", "backgroundColor": "#f43f5e", "borderRadius": "999px" }
            },
            {
              "tag": "div",
              "id": "heart_b",
              "attrs": { "phase_offset": 2.4 },
              "onFrame": "file:hooks/pulse.rhai",
              "style": { "width": "110px", "height": "110px", "backgroundColor": "#fb7185", "borderRadius": "999px" }
            },
            {
              "tag": "span",
              "attrs": { "target": 100 },
              "content": "={{ `${round(lerp(0, props.target, ease_out_cubic(progress)), 1)}% synced` }}",
              "style": { "color": "#f8fafc", "fontSize": "44px", "fontWeight": 800 }
            }
          ]
        }
      ]
    }
  ]
}
```

### Key Techniques
1. **Clean Project JSON**: Eliminates long escaped inline strings in `project.json` by offloading logic to `file:hooks/pulse.rhai`.
2. **In-File Functions**: The `heartbeat` helper function is declared directly within `pulse.rhai`.
3. **Independent Node State**: `heart_a` and `heart_b` evaluate the same file, but each maintains an isolated `state.phase` accumulator. `heart_b` adjusts its timing via `"attrs": { "phase_offset": 2.4 }`.

### CLI Verification
```powershell
# Verify synchronization at 2.5s
j2v frame examples/plugins/05-file-hooks/project.json -t 2.5s -o file-hook-preview.png
```

---

## Recipe 6: Combining Dynamics with Reusable Templates

**Goal**: Package frame dynamics inside a reusable template component (`<spring-counter>`) and instantiate it across multiple video scenes.

### 1. Template Definition (`templates/spring-counter.json`)

```json
{
  "name": "spring-counter",
  "description": "Currency counter that counts up with easing while its scale settles with a stateful spring.",
  "props": {
    "target": { "type": "number", "required": true },
    "prefix": { "type": "string", "default": "$" },
    "label": { "type": "string", "default": "" }
  },
  "root": {
    "tag": "div",
    "id": "wrap",
    "style": { "display": "flex", "flexDirection": "column", "alignItems": "center", "gap": "8px" },
    "onFrame": "if !state.contains(\"s\") { state.s = 1.0; state.v = 0.0; } let target = 1.0 + 0.06 * sin(progress * 6.2831 * 2.0); let force = (target - state.s) * 120.0; state.v = (state.v + force * dt) * 0.90; state.s += state.v * dt; #{ style: #{ transform: `scale(${round(state.s, 4)})` } }",
    "children": [
      {
        "tag": "span",
        "attrs": { "target": "{{ props.target }}", "prefix": "{{ props.prefix }}" },
        "content": "={{ format_currency(lerp(0, props.target, ease_out_cubic(progress)), props.prefix, 0) }}",
        "style": { "color": "#f8fafc", "fontSize": "72px", "fontWeight": 800, "fontVariantNumeric": "tabular-nums" }
      },
      {
        "tag": "span",
        "content": "{{ props.label }}",
        "style": { "color": "#94a3b8", "fontSize": "22px", "fontWeight": 600 }
      }
    ]
  }
}
```

### 2. Multi-Scene Project (`project.json`)

```json
{
  "version": "1.0",
  "meta": { "width": 1920, "height": 1080, "fps": 30 },
  "templates": {
    "spring-counter": "templates/spring-counter.json"
  },
  "scenes": [
    {
      "id": "spring-scene",
      "duration": "4s",
      "nodes": [
        {
          "tag": "spring-counter",
          "id": "rev",
          "attrs": { "target": 250000, "prefix": "$", "label": "TOTAL RAISED" }
        }
      ]
    }
  ]
}
```

### Two-Phase Expansion in Templates
1. **Phase 1 (Load Time)**: The template engine resolves `{{ props.target }}` into `"target": 250000` and creates unique namespaced IDs.
2. **Phase 2 (Pre-Baking)**: The inner `'span'` pre-bakes its currency count-up, while the outer wrapper pre-bakes its spring scale bounce.

---

## Recipe 7: Animated SVG Diagrams (Steps, Draw-On, Map Markers)

> [!TIP]
> **When to use SMIL vs. Rhai `onFrame`:**
> - **Use native SVG SMIL** (`<animate>`, `<set>`, `<animateColor>`, `<animateTransform>`, `<animateMotion>` / `<mpath>`) when the vector motion is self-contained (spinning gears, curved orbital travel, `stroke-dashoffset` loops, spline easing, syncbase chains, `<path d>` morphs) — zero Rhai needed (`examples/svg-smil-showcase.json`).
> - **Use Rhai `onFrame` + paint-only `attrs` below** when reveals or highlights must synchronize with narration (`word.index`), audio analysis (`audio.*`), or multi-node state machines. Both can compose on the same `<svg>` (`smil`, `speed`, `timeOffset`, `time`).

**Goal**: Build incremental diagrams from a single inline `<svg>` — groups mount step by step, a route traces itself, and a marker travels waypoints — with Rhai emitting numbers only (one parse, zero re-layout).

Wrap each diagram step in a top-level `<g id="...">`. These paint-only attrs animate it:

```json
{
  "tag": "svg",
  "id": "arch",
  "attrs": { "drawIds": "link", "reveal": "fade" },
  "style": { "width": "1200px", "height": "440px" },
  "content": "<svg viewBox='0 0 300 110' xmlns='http://www.w3.org/2000/svg'><g id='base'><rect x='5' y='5' width='85' height='60' rx='10' fill='#38bdf8'/></g><g id='s1'><rect x='108' y='5' width='85' height='60' rx='10' fill='#f43f5e'/></g><g id='s2'><rect x='210' y='5' width='85' height='60' rx='10' fill='#a855f7'/></g><path id='link' d='M47 82 L150 82 L252 82' stroke='#e2e8f0' stroke-width='5' stroke-linecap='round' fill='none'/></svg>",
  "onFrame": "#{ attrs: #{ step: 1 + floor(progress * 2.99), draw: clamp((progress - 0.5) * 2.0, 0.0, 1.0) } }"
}
```

| Technique | `onFrame` shape | Notes |
| :--- | :--- | :--- |
| Discrete steps | `#{ attrs: #{ step: 1 + floor(progress * 2.99) } }` | `step` = visible top-level group count. |
| Smooth sweep | `#{ attrs: #{ progress: progress } }` | Add static `"reveal": "fade"` for soft edges. |
| Branching order | `#{ attrs: #{ visibleIds: ids } }` | Build `ids` string in Rhai (`"base"`, then `ids = ids + ",s2"`). Overrides `step`. |
| Draw-on | `#{ attrs: #{ draw: progress } }` | Static `drawIds: "link"` scopes tracing; others render whole. |
| Focus tour | `#{ attrs: #{ step: 3, highlight: pick } }` | Static `dimOpacity: 0.15`; Rhai picks `pick` per third. |

Word-sync the same node by binding the narrator (`"attrs": { "audioId": "vo" }`)
and deriving from the `word` map: `#{ attrs: #{ step: word.index + 1 } }`.
Offline, add `"tts": { "align": { "mode": "estimate" } }` so `@word:` anchors
resolve from transcript pacing.

**Moving marker (map / route progress):** drive a separate dot node with
waypoint lerps while the route draws underneath:

```json
{
  "tag": "div",
  "id": "marker",
  "style": { "position": "absolute", "left": "0px", "top": "0px", "width": "34px", "height": "34px", "borderRadius": "17px", "backgroundColor": "#22c55e", "border": "3px solid #ffffff" },
  "onFrame": "let seg = progress * 4.0; let x = if seg < 1.0 { 150.0 + 270.0 * seg } else if seg < 2.0 { 420.0 + 240.0 * (seg - 1.0) } else if seg < 3.0 { 660.0 + 240.0 * (seg - 2.0) } else { 900.0 + 190.0 * (seg - 3.0) }; let y = if seg < 1.0 { 520.0 - 100.0 * seg } else if seg < 2.0 { 420.0 + 40.0 * (seg - 1.0) } else if seg < 3.0 { 460.0 - 160.0 * (seg - 2.0) } else { 300.0 - 120.0 * (seg - 3.0) }; #{ style: #{ transform: `translate(${x - 17.0}px, ${y - 17.0}px)` } }"
}
```

**Key Techniques**
- One parse: `step`/`progress`/`draw`/`visibleIds`/`highlightIds` filter at draw time — the content-hash `SvgCache` entry is reused every frame (LRU-capped at 32 for `src` rewrites).
- Paint-only: these attrs never set `affects_layout`, so the Taffy layout cache stays hot.
- Prefer param-driven over per-frame `src` string rebuilds (64KB string budget, re-parse per frame).

### CLI Verification
```powershell
j2v validate examples/svg-animations-demo.json --json
j2v frame examples/svg-animations-demo.json -t "s8-combined@50%" -o .j2v/spot.png
j2v strip examples/svg-animations-demo.json -n 12 -c 4 -o .j2v/strip.png
```

---

## Verifying & Debugging Dynamics

### 1. Validate Syntax and AST Hoisting
Run `j2v validate` to ensure your expressions parse without syntax or schema errors:
```powershell
j2v validate examples/plugins/01-reactive-counter/project.json --json
```

### 2. Inspect Timeline and Frame Counts
Check the resolved durations and frame counts before rendering:
```powershell
j2v inspect examples/plugins/01-reactive-counter/project.json
```

### 3. Render a Multi-Frame Filmstrip
Contact sheets provide immediate visual verification of motion smoothness, spring dampening, and easing curves:
```powershell
j2v strip examples/plugins/02-spring-physics/project.json -n 8 -c 4 -o springs-filmstrip.png
```

### 4. Full Video Render
To render the final MP4 video using parallel Skia workers:
```powershell
j2v render examples/plugins/01-reactive-counter/project.json -o counter.mp4
```
