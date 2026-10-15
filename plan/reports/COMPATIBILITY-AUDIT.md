# HTML/CSS & Node Compatibility Audit — `j2v-rs` vs. the TypeScript Engine

**Date:** 2026-10-14
**Scope:** `rust/crates/*` (9 crates) compared against `packages/core` + `packages/nodes-extended`
**Baseline commit:** `e53aa1f` (`rust: add <qrcode> node via qrcode-generator`)
**Method:** static analysis + empirical probes against the compiled crates + usage census of 2 099 nodes / 11 234 style declarations across all 72 project files in the repo
**Nature of this document:** read-only assessment. No source files were modified.

> **Note on the baseline.** All findings are stated against commit `e53aa1f`, where the `Style`
> struct has 118 fields. Uncommitted work titled *"Phase 6: Vector Clipping & Advanced Masking"*
> was in progress in this workspace during the audit — it adds six fields to `Style`
> (`clipPath`, `mask`, `maskImage`, `maskSize`, `maskPosition`, `maskRepeat`) and extends
> `gradient.rs`. Those fields are **not** reflected in the counts below and the six new ones are
> **not** yet wired to a renderer, so they should be treated as declared-but-unread alongside
> `zIndex` and `transformStyle` until that work lands.

---

## 1. Executive Summary

The Rust engine is **substantially feature-complete on the declarative surface** — the part an
LLM writes — and **substantially incomplete on the motion surface** — the part that makes a
declarative video look designed rather than merely correct.

Three findings dominate everything else in this report:

1. **The declarative surface is in good shape.** 99.1 % of all CSS declarations actually used
   anywhere in this repository map onto a field the Rust `Style` struct understands. 95.2 % of
   nodes render. The `<qrcode>` node, most recently added, is at full parity.

2. **Two silent correctness defects break a large share of custom animation.** Both were
   confirmed by executing the real crates, not by reading code:
   - A tween written with the TypeScript dot-path syntax (`"style.opacity"`) is **ignored
     entirely**. The Rust interpolation layer strips only `attrs.` / `attr.`, never `style.`.
   - When a tween's two endpoints are both integers, the interpolated value is **rounded to an
     integer** (`interpolate.rs:135`). `opacity: 0 → 1` therefore renders as a hard cut at the
     midpoint rather than a fade.

   These fail silently. There is no warning, no error, and no visual artefact that distinguishes
   "the animation ran and looked like this" from "the animation never ran".

3. **Twelve of the sixteen easing curves named in the TS schema degrade to `easeOut`**, as do eight
   of the twenty `animationIn` / `animationOut` presets — including `typewriter` and `typing`,
   which are among the most-used presets in the repo (10 uses).

**Distance to parity:** the node and style surface is roughly one focused sprint away. The motion
system needs the integer-rounding and dot-path fixes first (both are one-to-three-line changes with
an outsized effect), then the missing easings, then the missing presets.

A framing note that matters for planning: the TypeScript engine paints through a real DOM
(`packages/core/src/renderer/scene.ts:18` calls `document.createElement`) and composites with
Canvas2D. It does not implement CSS — it **inherits** the browser's CSS engine, so its property
coverage is effectively unbounded and always current. The Rust engine hand-implements a 118-field
subset. "99 % parity with the TS engine" is therefore not a claim of 99 % parity with CSS; it means
the subset that this codebase in practice exercises is 99 % covered. That is the correct target,
and it is a tractable one.

---

## 2. Scorecard

| Area | Status | Measured |
|---|---|---|
| CSS declarations supported (usage-weighted) | 🟢 | **99.1 %** — 11 129 / 11 234 decls |
| CSS properties declared but never read | 🟡 | 2 of 118 (`zIndex`, `transformStyle`) |
| Nodes rendered | 🟢 | **95.2 %** — 1 999 / 2 099 nodes |
| Nodes with tag dispatched but no renderer | 🔴 | 91 nodes (4.3 %) across 10 tags |
| `content` silently dropped | 🔴 | 88 of 1 153 content-bearing nodes (7.6 %) |
| Animation dot-path keys honoured | 🔴 | **0 %** — 6 / 6 probed keys ignored |
| Numeric tween precision | 🔴 | Rounds to integer when both endpoints integral |
| `animationIn` / `animationOut` presets | 🟡 | 12 of 20 work; 8 silently no-op |
| Easing curves | 🔴 | 4 of 16 correct; 12 degrade to `easeOut` |
| Project/node schema validation | 🔴 | **Absent entirely** |
| Throughput (1080p) | 🔴 | 6.9 – 12.2 fps vs. 60 – 100 fps target |
| Peak RSS | 🔴 | 469 MB vs. 30 – 50 MB target |
| Binary size | 🟡 | 81 MB vs. 35 MB target |

---

## 3. CSS Property Compatibility

### 3.1 What each engine actually is

| | TypeScript engine | Rust engine |
|---|---|---|
| Layout | Browser CSS (Flexbox + Grid + `float` + table + …) | Taffy (Flexbox + Grid, `style.rs` → `converter.rs`) |
| Paint | DOM + Canvas2D | Skia `Canvas` primitives |
| Property coverage | Whole CSS spec, inherited | Hand-written `Style` struct, **118 fields** (`j2v-types/src/style.rs:6-153`) |
| Unknown property | Ignored by the browser | Silently dropped by serde (no `deny_unknown_fields`) |

### 3.2 Coverage measured against real usage

`fontSize` (1 165 uses) and `color` (1 142) dominate; the tail is long and shallow. Coverage by
usage weight is far more informative than a raw property count:

| Metric | Value |
|---|---|
| Distinct properties used in the repo | 122 |
| Of those, supported by the Rust `Style` struct | 117 |
| Declaration-weighted coverage | **99.1 %** |
| Declaration-weighted gaps | **0.9 %** — 105 declarations |

### 3.3 Properties used in real projects that Rust silently discards

`Style` has no `#[serde(deny_unknown_fields)]`, so all five of these parse without complaint and
have no effect.

| Property | Uses in repo | Why it matters | Fix |
|---|---|---|---|
| `flex` | 42 | Shorthand for `flexGrow` / `flexShrink` / `flexBasis`. All 42 declarations are no-ops. | Expand shorthand in a `deserialize_with` |
| `x` / `y` | 27 each | Not CSS, but every in-repo example that uses them (`code-node-demo.json`, `showcase-mega.json`) positions nothing. The values are silently discarded. | Either map to `left`/`top` with `position: absolute`, or reject loudly |
| `boxSizing` | 6 | Taffy is always border-box; `content-box` is ignored | Accept and warn, or implement |
| `borderCollapse` | 3 | No table renderer exists, so this is moot until tables land | Blocked on tables |

`x` / `y` is the sharpest of these: it is not a typo, it is a convention the repo's own examples
rely on, and it fails without any signal at all.

### 3.4 Declared in the `Style` struct but never read anywhere

Verified by repo-wide grep — these appear in `style.rs` and nowhere else in `rust/crates/`:

| Field | Line | Consequence |
|---|---|---|
| `z_index` | `style.rs:55` | **No stacking context.** Overlapping siblings always composite in tree order. Any design relying on explicit z-ordering renders wrong. |
| `transform_style` | `style.rs:145` | `preserve-3d` is parsed then discarded; 3D transforms are flattened per-node. 12 uses in repo. |

Plus six from the in-flight Phase 6 work (`clipPath`, `mask`, `maskImage`, `maskSize`,
`maskPosition`, `maskRepeat`) that parse but are not yet read by any renderer.

Both are worse than absent fields: they parse cleanly, so a project that depends on them produces
plausible-looking output that is silently incorrect.

### 3.5 Properties that parse but only partially work

| Property | Limitation |
|---|---|
| `display` | `Display` is `Flex \| Grid \| None` only (`style.rs:158`). **`display: "block"` is a deserialization error, not a fallback** — the whole project fails to load. |
| `overflow` | Only `Hidden` clips. `Visible` and `Clip` are no-ops. No scroll containers. |
| `backgroundClip` | Only `Text` is special-cased. `border-box` / `padding-box` / `content-box` all behave as the default. |
| `borderStyle` | `Double` renders two sub-strokes only when `width >= 3.0` (`borders.rs:354+`). |
| `whiteSpace` | Only `nowrap` is branched on. `pre` is accidentally correct; `pre-wrap` / `pre-line` collapsing semantics are absent. |
| `fontVariantNumeric` | `normal` and `stacked-fractions` (`sfrac`) are no-ops. |
| Color values | `Color` accepts `#hex`, `rgb()`, `rgba()` and 13 named colours only. `hsl()`, `oklch()`, `color-mix()` fail to parse — note that the *animation* colour-lerp path (`interpolate.rs:97-115`) explicitly looks for `hsl` / `okl`, so those strings are recognised for lerping but rejected at parse time. |
| `lineHeight` | Multiplier semantics only (`1.4` = 140 %). A `px` length is not honoured. |
| Baseline alignment | Taffy `AlignItems::Baseline` passes through, but text nodes measure height only, so baseline offsets are never computed. |

### 3.6 Two text-rendering defects worth calling out

| Defect | Evidence | Effect |
|---|---|---|
| **Measure/paint font-family mismatch** | `layout_bridge.rs` defaults `font_family` to `"sans-serif"`; `painter.rs` defaults to `"Google Sans"` | Text is measured against one typeface and painted with another. Wrapping and centring drift whenever the default is in play. |
| **`ParagraphCache` key omits `direction` and `textDecoration*`** | `text.rs` — hashed inputs exclude both | An LTR and an RTL paragraph sharing a text key collide and reuse each other's cache entry; decoration-only edits miss the cache. |

### 3.7 Animation interoperability is structurally broken

The TS schema defines custom animation properties as **dot-paths**
(`packages/core/src/schema/animation.ts:68-75`), and the TS engine strips that prefix explicitly in
four places (`animation/engine.ts:121-122, 253-254, 301-302`, plus `:118` and `:291`).

The Rust engine strips only `attrs.` and `attr.` (`interpolate.rs:226`). Measured behaviour, running
a real `0 → 1` tween at its midpoint against the compiled crate:

| Key | Result |
|---|---|
| `style.opacity` | **IGNORED** |
| `style.backgroundColor` | **IGNORED** |
| `style.borderColor` | **IGNORED** |
| `style.borderRadius` | **IGNORED** |
| `style.transform` | **IGNORED** |
| `style.boxShadow` | **IGNORED** |
| `opacity`, `backgroundColor`, `borderColor`, `borderRadius`, `transform` (bare) | applied |

Every TS-authored keyframe using the documented dot-path syntax is a silent no-op. This repo's own
projects contain **21 such usages** (`style.transform` ×9, `style.backgroundColor` ×6,
`style.borderColor` ×3, `style.boxShadow` ×3).

This is the single highest-value one-line fix in the codebase: strip `style.` in the same `match`
arm that already strips `attrs.`.

### 3.8 Numeric tween precision is quantised to integers

`interpolate.rs:135`:

```rust
if (n1.fract()).abs() < 1e-4 && (n2.fract()).abs() < 1e-4 {
    res.push_str(&format!("{}", v.round() as i64));   // ← rounds the midpoint
}
```

When both endpoints are integral, the interpolated result is rounded. `format_num` immediately
below it handles fractional values correctly — it is simply never reached on this path.

| Tween | Midpoint should be | Rust produces |
|---|---|---|
| `0 → 100` | 50 | 50 ✅ (integral by luck) |
| `0 → 1` | 0.5 | **1** |
| `0 → 3` | 1.5 | **2** |
| `0 → 5` | 2.5 | **3** |
| `1 → 2` | 1.5 | **2** |

Sweeping a full `opacity: 0 → 1` tween over 1 s:

| t | opacity |
|---|---|
| 0.00 | 0.0 |
| 0.25 | 0.0 |
| 0.50 | **1.0** |
| 0.75 | 1.0 |
| 0.99 | 1.0 |

A one-second fade renders as a hard cut. The same defect silently rounds every sub-pixel
translation. Removing the `v.round()` branch restores full precision; `format_num` already emits up
to three decimals.

---

## 4. Node Compatibility

### 4.1 Aggregate

| Category | Nodes | Share |
|---|---|---|
| Rendered (leaf renderer or container-with-box) | 1 999 | **95.2 %** |
| Tag recognised by the tree but has no renderer | 91 | 4.3 % |
| Leaf whose `content` is silently dropped | 9 | 0.4 % |

### 4.2 Implemented — full or near-full parity

| Tag | Renderer | Attrs | Notes |
|---|---|---|---|
| `h1`–`h6`, `p`, `span` | `painter.rs:351` | none (base record) | Full typography stack, per-tag default sizes/weights |
| `img`, `image` | `painter.rs:505` | `src`, `alt` | SVG auto-detected → usvg; `objectFit`; radius clip |
| `svg` | `painter.rs:544` | inline or `src` | usvg; `objectFit`; radius clip |
| `video` | `painter.rs:599` | `src`, `volume`, `playbackRate`, `loop`, `offset`, `mode` | ffmpeg decode, trim + loop, `objectFit` default `cover` |
| `qrcode` | `qrcode_node.rs` | all 12 | **Full parity.** 6 `dotsType`, 4+4 corner shapes, logo, EC auto-bump, `margin`, memoized matrix cache |
| `chart` | `chart_node.rs` | `type`, `data`, colors | `bar` / `line` / `area` / `donut` / `pie` / `ring`. **Ignores `style` entirely.** Diverges from TS `chart` — see §4.5 |
| `lottie`, `skottie` | `lottie_node.rs` | `src`, `speed`, `loop` | skottie; `objectFit` |
| `camera` | `camera_node.rs` | pan / zoom / rotate / 3D rig / shake / vignette / bars | **Substantially exceeds** the TS `camera` (2D-only) |
| `audio` | `j2v-audio` (not painted) | `src`, `offset`, `volume`, `pan`, `loop`, `playbackRate` | Correct by design — audio never paints |
| `narrator` | `painter.rs:764` | anchor only | Invisible; participates in the timeline graph. **TTS synthesis not implemented** |
| `div`, `section`, `ul`, `ol`, `figure`, `figcaption`, `pre`, `blockquote` | `painter.rs:948` (`_` arm) | base record | **Box decoration + children work. `content` does NOT render.** No list markers, no `pre` whitespace semantics |
| `table`, `thead`, `tbody`, `tfoot`, `tr`, `th`, `td`, `caption`, `colgroup`, `col` | `painter.rs:948` (`_` arm) | base record | **No table semantics at all.** Cells lay out as flex children; borders do not collapse; `content` does not render |

### 4.3 Pending — declared in TS, not dispatched in Rust

91 nodes across 10 tags, 4.3 % of all nodes in the repo:

| Tag | Uses in repo | TS attrs | Effort |
|---|---|---|---|
| `latex` | 15 | MathJax/KaTeX subset | High — needs a math layout engine |
| `progress` | 14 | 19 attrs, 4 modes (`linear`/`circular`/`radial`/`segmented`) | **Low** — pure Skia primitives, ~1 day |
| `counter` | 12 | 13 attrs, 5 formats, keyframes | **Low** — text + digits, ~1 day |
| `terminal` | 12 | — (extended) | Medium — needs a shell/pty model |
| `waveform` | 11 | 16 attrs, 4 modes | Medium — needs audio decode in-render; `j2v-audio` already decodes |
| `shiki` | 9 | — (extended) | **None needed** — see §4.4 |
| `three` | 6 | — (extended) | Very high — WebGL scene graph |
| `cursor` | 3 | 7 attrs + waypoint path with curves, holds, click actions | Medium |
| `particles` | 1 | 20 attrs, 5 presets | Medium — needs a deterministic particle system |
| `captions` | 0 | `src`/`.srt`/`.vtt`, `cues`, `wordHighlight` | Medium — SRT/VTT parser + cue timeline |
| `compare` | 0 | `position`, `direction`, divider, labels | Low — needs dual-layer compositing |
| `ticker` | 0 | `items`, `speed`, `direction`, `gap`, `separator` | **Low** — one day |
| `callout` | 0 | `text`, `x`, `y`, label offset, line + dot | **Low** — one day |

Also pending, no in-repo usage: `mermaid` (extended), `void`, `hr`, `br` as standalone nodes.

### 4.4 The `shiki` → `code` tag divergence

The TS `<shiki>` node and the Rust `<code>` node are the same feature under different names.
A TS-authored project using `<shiki>` renders **nothing at all** in Rust, with no warning.

This is the most dangerous class of gap in the report: it is not "feature missing", it is
"project renders blank". It needs either a `shiki` → `code` alias in the dispatch match, or a
migration step in the loader that fails loudly.

### 4.5 Divergences that are not gaps

| Area | Rust | TS | Assessment |
|---|---|---|---|
| `chart` | Separate `chart` + `kpi` tags; `kpi` has no TS counterpart | Single `chart` with 7 types incl. `radar` | Rust **adds** a type; Rust **drops** `radar` |
| `code` | Editor chrome: traffic lights, line numbers, gutter, scroll, token morph | — | Rust-only (≈ TS `shiki`) |
| `shape` | `circle`/`ellipse`/`rect`/`line`/`path` | TS uses `<path>` only | Rust-only |
| `camera` | 2D + 3D rig, shake, vignette, cinematic bars, viewfinder | 2D pan/zoom/rotate only | Rust-only |
| `<code>` as text | Only an inline markup span | Also a top-level text tag | **Semantic collision** — a top-level `<code>` node renders the editor chrome in Rust, inline prose in TS |

### 4.6 `content` loss, quantified

1 153 nodes in the repo carry non-empty `content`. 88 of them (7.6 %) render nothing:

| Tag | Lost |
|---|---|
| `td` | 36 |
| `div` | 27 |
| `th` | 12 |
| `li` | 9 |
| `blockquote` | 3 |
| `narrator` | 1 |

Confirmed by rendering a four-node probe (`div` / `li` / `span` / `blockquote`, each with
`content` and a distinct colour): only `span` produced pixels. The fix is small — route container
`content` through the same text path as `p`/`span` — but it needs a default font size per container
tag, which is currently only defined for the text tags.

---

## 5. Animation Compatibility

### 5.1 Presets

The TS `AnimationPresetSchema` enum has **20** members (`schema/animation.ts:25-45`). **12 work**;
the 8 that **silently produce no animation at all** (opacity pinned to 1.0, identity transform)
were confirmed by executing `evaluate_preset_in` at the midpoint:

| Preset | Repo uses | Result |
|---|---|---|
| `fadeInLeft` | **26** | **silently ignored** |
| `fadeInRight` | **8** | **silently ignored** |
| `typing` | **6** | **silently ignored** |
| `typewriter` | **4** | **silently ignored** |
| `scaleInX` | 0 | silently ignored |
| `scaleInY` | 0 | silently ignored |
| `bounce` | 0 | silently ignored |
| `blur` | 0 | silently ignored |

**44 preset usages in this repository render as no animation whatsoever.**

Note the naming trap: Rust has `slideInLeft` / `slideInRight`; TS has **both** `fadeInLeft` /
`fadeInRight` **and** `slideInLeft` / `slideInRight`. A project migrating from TS that uses
`fadeInLeft` — the more intuitive of the two names — gets nothing.

Working presets (12 of 20): `fadeIn`, `fadeInUp`, `fadeInDown`, `slideInLeft`, `slideInRight`,
`slideInUp`, `slideInDown`, `zoomIn` / `scaleIn`, `fadeOut`, `zoomOut` / `scaleOut`.

Rust also ships three presets with no TS counterpart — `bounceIn`, `popIn`, `rotateIn` — of which
`rotateIn` is currently inert (§5.4).

### 5.2 Easing

`Easing::parse` recognises `linear`, `ease`, `easeIn`, `easeOut`, `easeInOut` and
`cubic-bezier(...)`. Everything else falls through to `EaseOut`. The TS `EasingSchema` enum has
**16** members (`schema/animation.ts:4-20`).

| Easing | Midpoint | Rust | Verdict |
|---|---|---|---|
| `linear` | 0.5 | 0.5 | ✅ |
| `easeIn` | 0.3154 | 0.3154 | ✅ |
| `easeOut` | 0.6846 | 0.6846 | ✅ (matches by coincidence — it *is* the fallback) |
| `easeInOut` | 0.5 | 0.5 | ✅ |
| `easeInCubic` | 0.125 | 0.6846 | ❌ |
| `easeOutCubic` | 0.875 | 0.6846 | ❌ |
| `easeInOutCubic` | 0.5 | 0.6846 | ❌ |
| `easeInBack` | −0.087 | 0.6846 | ❌ |
| `easeOutBack` | 1.087 | 0.6846 | ❌ |
| `easeInOutBack` | 0.5 | 0.6846 | ❌ |
| `easeInElastic` | — | 0.6846 | ❌ |
| `easeOutElastic` | — | 0.6846 | ❌ |
| `easeInBounce` | 0.26 | 0.6846 | ❌ |
| `easeOutBounce` | 0.74 | 0.6846 | ❌ |
| `easeInOutBounce` | 0.5 | 0.6846 | ❌ |
| `spring` | (params) | 0.6846 | ❌ not parsed |

**4 of 16 correct, 12 degrade to `easeOut`.** `easeInOutBack` and `easeInOutCubic` are worth
noting: their true midpoint is 0.5, and `easeOut(0.5)` is also 0.685 — so a reviewer eyeballing a
render sees "a reasonable ease" rather than an obviously broken one.

Because `EasingSchema` is `z.enum([...]).or(z.string())`, the TS side accepts any string silently
too — but it resolves named curves from a table. An agent that writes `easing: "easeOutCubic"`
gets a smooth curve in TS and a different smooth curve in Rust, with no diagnostic either way.

### 5.3 Animatable properties

Only 14 style properties can be keyframed: `transform`, `transformOrigin`, `opacity`,
`backgroundColor` / `background`, `color`, `filter`, `backdropFilter`, `outlineOffset`,
`outlineWidth`, `outlineColor`, `borderRadius`, `borderWidth`, `borderColor`, `boxShadow`,
`letterSpacing`, `content`.

Silently un-animatable despite being common: `width`, `height`, `top` / `right` / `bottom` / `left`,
`margin*`, `padding*`, `fontSize`, `fontWeight`, `lineHeight`, `textAlign`, `scale`, `rotate`,
`rotateX/Y`, `backgroundImage`, directional `border*Color`, `textShadow`, `textStroke*`,
`mixBlendMode`, `objectFit`, `whiteSpace`, `lineClamp`.

Attribute keyframes do work, and `attrs.<name>` is handled correctly — including the camera
attribute allowlist (`interpolate.rs:230+`). This is the one part of the animation dot-path scheme
that survived the port.

### 5.4 Other animation defects

| Defect | Location | Effect |
|---|---|---|
| Preset rotation discarded | `painter.rs:118-122` | Preset matrices are decomposed to translate + scale only. `rotateIn` produces no rotation. |
| `transformStyle: preserve-3d` flattened | ignored | 3D transforms cannot intersect. |
| Skew lost in lerp fallback | `lerp_css_string` step 3 | Always emits `translate() rotate() scale()`. |
| `AnimationIn.{speed, typing, caret}` never read | `j2v-types/src/animation.rs:17,19,21` | TS `typing` config has no Rust equivalent. |
| `humanize` / `caretColor` / `seed` absent from `AnimationIn` | type definition | TS typing fidelity unavailable. |

### 5.5 Schema validation

**The Rust engine has no validator.** The TS side runs `nodeRegistry` plugins whose `validate()`
returns typed `error` / `warning` issues for attr bounds, duplicate ids, media overlap, narrator
collisions, cue-time absoluteness, and z-order boxes.

Rust accepts all of it and fails at serde instead — or silently. A project with
`errorCorrection: "Z"`, `logoSize: 5`, `items: []` or `chart` with four conflicting data sources
loads without complaint in Rust. For an engine whose primary consumer is a language model that
generates JSON, a validation layer that reports errors the way the TS one does is arguably part of
the product, not just tooling.

---

## 6. Performance vs. Plan Targets

Targets are from `rust-plan/08-MULTIPHASE-ROADMAP-AND-EVALUATION.md` §3.2.

| Metric | Chrome engine | `j2v-rs` CPU target | Measured | Verdict |
|---|---|---|---|---|
| CLI / frame latency | ~1 500 ms | < 80 ms | **210 ms** warm, 1 250 ms cold | ❌ 2.6× over |
| Peak RSS | 350 – 600 MB | 30 – 50 MB | **469 MB** | ❌ ~10× over |
| 1080p throughput | 20 – 50 fps | 60 – 100 fps | **6.9 – 12.2 fps** | ❌ ~7× under |
| Binary size | ~180 MB | ~35 MB | **81 MB** | 🟡 2.3× over |

Measured on `rust/examples/`, 1920×1080:

| Project | Frames | Throughput |
|---|---|---|
| `showcase-mega.json` | 1 410 | 6.87 fps |
| `qrcode-node-demo.json` | 1 080 | 8.78 fps |
| `showcase.json` | 120 | 12.16 fps |

Two observations that matter more than the raw numbers:

- **Rust is currently slower than the Chrome pipeline it is meant to replace.** The plan's central
  performance argument — 150–250 fps GPU / 60–100 fps CPU versus Chrome's 20–50 fps — does not yet
  hold at any measured configuration. The rendering path is single-threaded on CPU; there is no GPU
  context wired up despite `04-SKIA-RENDERING-PIPELINE.md` calling for a Vulkan/Metal context.
- **The fps ceiling tracks node count, not pixels.** `showcase.json` (120 frames, 12.2 fps) versus
  `showcase-mega.json` (1 410 frames, 6.9 fps) points at per-node overhead — `ParagraphCache`
  misses, layout recomputation, or asset re-decoding — rather than fill rate. 469 MB peak RSS for a
  120-frame render suggests cache growth rather than working-set pressure.

Both deserve profiling before any further feature work; the performance gap is the largest single
blocker to the Rust port replacing the TS one.

---

## 7. Prioritised Remediation

### P0 — silent correctness (small diffs, disproportionate effect)

| # | Fix | Location | Effort |
|---|---|---|---|
| 1 | Strip `style.` prefix in the animation property match, alongside `attrs.` | `j2v-animation/src/interpolate.rs:226` | ~3 lines |
| 2 | Remove the integer-rounding branch; let `format_num` handle precision | `j2v-animation/src/interpolate.rs:135` | 1 line |
| 3 | Add `fadeInLeft` / `fadeInRight` presets (mirror `slideIn*`) | `j2v-animation/src/presets.rs:20+` | ~10 lines |
| 4 | Alias `shiki` → the `code` renderer, or fail loudly on load | `j2v-render/src/painter.rs:710` | ~5 lines |

Items 1 and 2 alone convert 21 silently-dead keyframes and every fractional tween into working
animation. Each needs a regression test — the bug class is "silently does nothing", so a test that
only checks the happy path will not catch a regression.

### P1 — high-frequency nodes and easing

| # | Item | Effort |
|---|---|---|
| 5 | Render container `content` (recovers 88 nodes) | 1–2 days |
| 6 | `flex` shorthand + `x`/`y` mapping | 1 day |
| 7 | Wire `zIndex` into paint order | 1 day |
| 8 | Implement the 12 missing easing curves (`spring` + `steps()` included) | 2–3 days |
| 9 | `ticker`, `callout`, `progress`, `counter` nodes | ~1 week combined |
| 10 | `typewriter` / `typing` presets + `humanize` / `caret` config | 1 week |
| 11 | Preset rotation preservation in decomposition | 1 day |

### P2 — structural gaps

| # | Item | Effort |
|---|---|---|
| 12 | Schema validator mirroring TS `validate()` | 1–2 weeks |
| 13 | Table renderer (`table` / `tr` / `td` semantics, `borderCollapse`) | 1–2 weeks |
| 14 | `display: block` / `inline` support, or graceful fallback | 2 days |
| 15 | Measure/paint font-family unification | 1 day |
| 16 | `ParagraphCache` key: add `direction`, `textDecoration*` | 1 hour |
| 17 | `captions`, `compare`, `cursor`, `waveform`, `particles` | 3–4 weeks |
| 18 | `three`, `latex`, `terminal`, `mermaid` | large, possibly out of scope |

### P3 — performance

| # | Item |
|---|---|
| 19 | Profile the 6.9 fps ceiling on `showcase-mega.json` — per-node overhead, not fill rate |
| 20 | Investigate 469 MB peak RSS against a 30–50 MB target |
| 21 | Wire the GPU context specified in `04-SKIA-GPU`, or restate the CPU-only target |

---

## 8. Summary Judgement

**On the HTML/CSS surface, the Rust port is close.** 99.1 % usage-weighted property coverage and
95.2 % node coverage, with the `<qrcode>` node at full parity, is a genuinely strong position for an
engine that must reimplement a browser's layout and paint from scratch. The remaining declarative
gaps are a short, well-understood list.

**On the motion surface, it is not yet close — but the distance is smaller than the gap count
suggests.** Forty-four preset usages, twenty-one keyframes and every fractional tween fail because
of roughly fifteen lines of code across three functions. Fix P0 before estimating the remaining
motion work; several P2 items will also become easier once preset rotation and `preserve-3d` stop
being silently discarded.

**The overriding risk is silence.** Of the defects in this report, `zIndex`, `transformStyle`, the
dot-path keys, the eight no-op presets, twelve degradable easings and 88 dropped `content` values
all produce *no* error and *no* warning. A user cannot distinguish a correct render from a
silently-degraded one without a decoder or a diff. A validator (§7 P2-12) and warnings on unknown
style properties would convert most of this report's findings from invisible to self-reporting.

**On performance, the port does not yet justify itself.** It is slower than the Chrome pipeline on
every measured axis. Until items 19–21 are addressed, the correctness and portability arguments for
the Rust engine stand on their own; the speed argument does not.

---

## Appendix A — Reproducing these findings

All probes were run out-of-tree against the compiled crates, leaving `rust/` untouched.

```bash
# CSS property coverage + node census
#   parse all Style struct fields from style.rs, walk every project JSON in the repo

# Animation dot-path + rounding
cd /tmp/opencode/compat-probe && cargo run --release
#   deps: j2v-animation, j2v-types, serde_json, glam  (all by path)

# Preset no-ops
#   call evaluate_preset_in(preset, 0.5, Some("easeOut"), Some(40.0)) for each TS preset name

# Easing fallback
#   call Easing::parse(name).evaluate(0.5) for each TS easing name

# container `content` loss
./target/release/j2v frame /tmp/opencode/ctest.json --time 0.5s --output /tmp/opencode/ctest.png

# Throughput
./target/release/j2v render examples/showcase-mega.json --output /tmp/x.mp4 --no-audio --json
```

## Appendix B — Evidence index

| Claim | Source |
|---|---|
| TS paints through a real DOM | `packages/core/src/renderer/scene.ts:18`, `canvas.ts:23,36` |
| TS registers 49 core tags + 7 extended | `packages/core/src/nodes/index.ts:44-99`, `packages/nodes-extended/src/index.ts:14-20` |
| TS base node schema is `.strict()` | `packages/core/src/schema/node.ts:41-56` |
| TS strips `style.` in 4 places | `packages/core/src/animation/engine.ts:118,121-122,253-254,291,301-302` |
| Rust strips only `attrs.` / `attr.` | `j2v-animation/src/interpolate.rs:226` |
| Integer rounding of tween results | `j2v-animation/src/interpolate.rs:135` |
| Rust `Style` has 118 fields | `j2v-types/src/style.rs:6-153` |
| `z_index` never read | declared `style.rs:55`, zero references elsewhere |
| `transform_style` never read | declared `style.rs:145`, zero references elsewhere |
| `Display` lacks `block` | `style.rs:158-162` |
| Container `content` not painted | `painter.rs:948` (`_` arm) vs. `painter.rs:351` (text arm) |
| `shiki` has no Rust counterpart | `painter.rs:710` handles `code` only |
| Preset rotation dropped | `painter.rs:118-122` |
| Measure font `sans-serif` vs. paint font `Google Sans` | `layout_bridge.rs` vs. `painter.rs` |
| Perf targets | `rust-plan/08-MULTIPHASE-ROADMAP-AND-EVALUATION.md` §3.2 |