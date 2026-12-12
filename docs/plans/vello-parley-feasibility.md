# Vello (CPU + GPU) + Parley as a Rust-Skia Replacement — Feasibility & Performance

> **Question:** Can `skia-safe` be replaced by [Vello](https://github.com/linebender/vello)
> (both its CPU-only and GPU variants, with auto-detection or separate builds) +
> [Parley](https://github.com/linebender/parley) for text? Lottie is explicitly out of scope.
>
> **Companion:** [`skia-replacement-audit.md`](skia-replacement-audit.md) (the Skia dependency inventory this builds on).
> Section references like §4.C below point into that audit.

## TL;DR verdict

**Feasible, with one large rewrite in the middle (text + painter) and two self-owned subsystems to build (a pixmap filter engine and a GLSL executor — §9).** Vello CPU is a credible drop-in rasterizer for the bulk of J2V; Vello GPU + `wgpu` auto-detection fits J2V's existing `--gpu` single-worker model. Parley + Fontique + glifo is the strongest pure-Rust text stack available and maps onto SkParagraph's duties unusually well — including things Skia made J2V hack around (inline boxes for sub/superscripts).

- **CPU backend (`vello_cpu` 0.5.0): GO.** Same shape as today's Canvas (`set_paint`/`fill_path`/`push_clip_path`/`save/restore` in 0.5.0), SIMD raster, premultiplied pixmap out. Gaps: complex filters panic, no backdrop-filter, no custom shaders.
- **GPU backend (`vello_gpu` 0.5.0 + wgpu 30): GO with constraints.** Headless render-to-texture + readback works (verified in spike). Masks and destructive blend modes panic — needs an offscreen-pixmap fallback route for masked content. Scene preprocessing stays on CPU per frame.
- **Text (`parley` 0.14 + `fontique` + `glifo`): GO, this is the best-fitting piece.** Layout metrics, cluster rects, decorations, font features, spacing, BiDi, inline boxes, custom-font registration, COLR/CBDT emoji all exist. `line-clamp`/ellipsis and text-shadow blur are J2V-side work.
- **Dual backend with auto-detection: GO.** `RenderSurfaceMode::{CpuRaster,GpuVulkan}` already exists in `context.rs`; swap Ganesh/Vulkan for `wgpu` adapter probing → CPU fallback. Feature flags (`gpu` on/off) give separate builds; runtime detection happens inside `new_gpu`/`probe_gpu_support` which already exist.
- **Kept without Skia (see §9):** custom GLSL shaders via a GLSL→WGSL transpiler on GPU + a GLSL subset interpreter on CPU (no SkSL anywhere), and *every* SVG/CSS filter via a J2V-owned pixmap postfx engine (all 18 `fe*` kinds + all 9 CSS functions + backdrop-filter + masks), shared by both backends. Lottie ignored per instructions — Skottie would remain the last Skia user.

---

## 1. What was actually checked (evidence, not vibes)

Cloned upstream `main` for `linebender/vello` (HEAD `cecb65f`) and `linebender/parley`
(HEAD `5a15ec0`), read the published-crate sources, and compiled/ran a scratch spike
(deps from crates.io, not git): `vello_cpu 0.5`, `vello_gpu 0.5`, `parley 0.14`,
`peniko 0.6`, `kurbo 0.13`, `wgpu 30`, `glifo 0.6` — all resolve and compile together
on this machine's Rust 1.99.1.

Spike results (320×180 scene: linear-gradient fill + rect + Parley text with Arabic):

```
parley: height=64.39 width=276.23 min=136.14 max=372.60 lines=2
cpu 20 frames: 12.89ms          (~0.64 ms/frame incl. per-frame context creation)
gpu ok (headless, adapter found; ~1.24s incl. device + shader compilation, first frame)
```

These are smoke-test numbers only (tiny scene, no Skia comparison) — §6 covers what
real performance validation requires. The spike proves: versions co-exist, Parley
layout → glifo glyph runs render on **both** backends, GPU headless readback works.

Published versions at audit time: `vello_cpu 0.5.0` + `vello_gpu 0.5.0` (2026-12-07),
`parley 0.14.0` (2026-12-02). All pre-1.0, monthly breaking releases — pin exact
versions and expect upgrade churn (§7).

### Which Vello is which (the repo reorganized)

| Crate | What it is | Use for J2V? |
| :--- | :--- | :--- |
| `vello_cpu` 0.5 | Sparse-Strips **CPU** renderer (SIMD, optional rayon multithreading), "most mature" per upstream | **Yes — CPU backend** |
| `vello_gpu` 0.5 | Sparse-Strips **GPU** renderer: CPU preprocessing (flatten/tile/strip schedule), GPU raster+composite via wgpu (or WebGL2 in browser). No compute shaders required | **Yes — GPU backend** |
| `vello` 0.12 (`research/`) | Original compute-shader renderer, experimental | No |
| `vello_common` 0.5 | Shared geometry/paint/blend/filter/pixmap types | Yes (transitive + direct for shared types) |
| `glifo` 0.6 | Glyph-run rendering shared by both Sparse-Strips backends (outline/COLR/bitmap) | Yes (via `text` features) |

Both backends record into the **same** `vello_common` vocabulary (`FillDraw`-style
types on main; stateful equivalents in 0.5.0 — see §2), which is what makes a
single painter driving both backends realistic.

---

## 2. API shape: 0.5.0 (published) vs main (unreleased) — pick consciously

- **Published 0.5.0** is *stateful and Canvas-like*, almost a 1:1 dolly from Skia:
  `set_paint`, `set_transform`, `set_fill_rule`, `fill_rect`/`fill_path`/`stroke_path`,
  `push_clip_path`/`push_clip_rect`/`pop_clip`, `push_layer(clip, blend, opacity, mask, filter)`,
  `pop_layer`, `save_current_state`/`restore_state`, `set_mask`, `set_blend_mode`,
  `set_filter_effect`, `glyph_run(&mut resources, font)` builder (`.font_size()`,
  `.normalized_coords()`, `.fill_glyphs()`/`.stroke_glyphs()` returning `Result`),
  `flush()` + `render(&mut Pixmap, &mut Resources)`.
- **Main (unreleased, destined for 0.6)** removes the state: `fill(FillDraw)`,
  `stroke(StrokeDraw)`, `push_layer(Layer, Affine)`, `glyph_run(..., paint, transform, mask)`.
  Cleaner for sharing one recording across backends, but it is a breaking redesign
  that landed days ago.

**Recommendation:** build J2V's painter against a thin **internal canvas trait**
(§5) wrapping the 0.5.0 stateful APIs, and pin `=0.5.0`. When 0.6 lands, only the
trait impls change. Do not chase main today.

J2V's current `&Canvas` immediate-mode call sites (~574 `canvas.` calls) map onto
the stateful API with unusual directness — `Paint` becomes `set_paint(...)` once per
draw instead of a fresh `Paint` per op, which is *less* allocation than today.

---

## 3. Text: Parley + Fontique + glifo vs SkParagraph (audit §4.C)

### 3.1 The stacks line up piece for piece

| J2V need (today, Skia) | Parley-stack equivalent | Notes |
| :--- | :--- | :--- |
| System font discovery + generic families (`FontMgr::default`) | `fontique::Collection::load_system_fonts()` (fontconfig/DirectWrite/CoreText via `fontique` system backends) | Own thread-safety story; verify vs `font_lock` (§3.3) |
| Bundled fonts registered by family+alias (`asset_fonts.rs`) | `Collection::register_fonts(Blob, info_override)` / `load_fonts_from_paths()` | Direct replacement; keep the same priority order (env → exe-adjacent → workspace → user dir) |
| Google-Fonts/custom URL cache → register (`fonts.rs`) | Same disk-cache code; register file bytes/paths into `Collection` | Cache logic is already Skia-free |
| Variable-font weight axes | `Run::normalized_coords()` → glifo `.normalized_coords()` | First-class in both |
| `ParagraphBuilder`/push_style spans | `LayoutContext::ranged_builder` + `StyleProperty` pushes (`FontSize`, `Brush`, `FontFamily`, `LineHeight`, …) | `Style` carries `font_features`, `letter_spacing`, `word_spacing`, underline/strikethrough (offset/size/brush) natively |
| `paragraph.layout(w)`, `height()`, `longest_line()` | `layout.break_all_lines(Some(w))`, `layout.height()`, `layout.width()` | |
| `min/max_intrinsic_width()` (Taffy inputs!) | `layout.calculate_content_widths()` → `ContentWidths{min, max, …}` | Verified in spike (136.14 / 372.60) |
| `get_line_metrics()` (ascent/descent/baseline) | `line.metrics()` → `LineMetrics` (ascent, descent, baseline, line_height…) | Table row heights/code lines use this |
| `get_rects_for_range()` (typing reveal, word highlight, `#id:text()` hit rects) | Clusters: `line.items()` → `GlyphRun.positioned_glyphs()`, `Cluster::glyphs()/visual_offset()/path()`, `Cluster::from_byte_index/from_point` | Richer than Skia's rects (per-glyph, per-cluster, logical+visual order) |
| Placeholders for sub/superscript (`add_placeholder` hack) | `InlineBox` layout items (`PositionedLayoutItem::InlineBox`) | **Better than Skia** — no manual baseline-shift workaround needed; overline still manual (as today) |
| Gradient text (`foreground_shader`) | Run brush = `PaintType::Gradient` via glifo paint | Brush is generic in Parley (`B: Brush`); use `peniko::Color` or `[u8;4]` |
| Text stroke outlines | glifo `.stroke_glyphs()` with stroke paint | Exists in 0.6 |
| Text shadows | No built-in; draw run twice (offset shadow paint), optionally in a blur-filter layer | Same manual approach as today, plus Vello blur layers (§4) |
| Decorations (underline/strikethrough/overline) | Parley `Style` underline/strikethrough + manual overline rects (as today) | Metrics from `run.font_metrics()` |
| BiDi RTL, CJK breaking, emoji | Parley + ICU4X segmentation/BiDi + HarfRust shaping (`complex-scripts` feature) | WPT-tested upstream; golden-diff against Skia corpus still required |
| Color emoji (CBDT `NotoColorEmoji`, COLRv1) | glifo renders outline, **COLR**, and **bitmap (CBDT/PNG)** glyphs | Bundled CBDT font registers the same way |
| `draw_str` single-line paths (terminal, filmstrip, math labels) | Single-glyph/short `glyph_run`s, or Parley one-line layouts | Terminal per-char fallback = Fontique fallback matching per run |
| `lineClamp` + ellipsis (`ParagraphStyle.max_lines`) | **Not found in Parley 0.14** | Implement in J2V text glue: break lines, truncate cluster range, append `…` run (doable with cluster APIs) |
| `font_lock()` serializing shaping | `LayoutContext` build is the shaping step; `FontContext/Collection` has internal locking for fallback caches | Keep a J2V-side lock around *builds* until proven shareable; layouts themselves are read-only data → `ParagraphCache` sharing model survives (verify `Layout: Sync` in spike) |

### 3.2 What still needs a parity spike

Line-breaking equivalence vs Skia on the J2V corpus (kinsoku rules, justification,
`wordBreak` ZWSP strategy — J2V currently pre-processes text with ZWSPs in
`text.rs`, which carries over unchanged), HarfRust vs HarfBuzz shaping diffs
(ligatures, Arabic joining), and fallback-face selection differences (Fontique vs
Skia's platform matchers). Expect *some* golden-frame churn in text metrics; Taffy
layout will shift by sub-pixel amounts where metrics differ. This is the same risk
the audit flagged for any shaper swap — Parley minimizes it, doesn't eliminate it.

### 3.3 Threading

J2V builds paragraphs under `font_lock` on worker threads, then shares them
read-only. Parley equivalent: build `Layout`s (in `prewarm` or under a lock),
share `Arc<Layout>`; glyph painting (`glyph_run(...).fill_glyphs(...)`) happens
per-worker against that worker's Vello `Resources`. Fontique `Collection` is
designed for shared use (internal `Mutex` fallback cache). One spike must confirm
`Layout`/`FontContext` are `Send+Sync`-shareable the way `sendcheck.rs` requires.

---

## 4. Feature-by-feature feasibility (audit §4 → Vello)

| Audit § | Feature | vello_cpu 0.5 | vello_gpu 0.5 | Verdict |
| :--- | :--- | :--- | :--- | :--- |
| §4.A | Surfaces, scaled contexts, readback (RGBA/premul/YUV) | `Pixmap` is **premultiplied** RGBA8; `take_rgba8(Alpha)` unpremultiplies (SIMD). YUV path in `yuv.rs` can read premul or straight — keep straight to match today's encoder input exactly | Render to `Rgba8Unorm` texture → copy to buffer → map (256-byte row padding strip). Premul semantics differ from CPU pixmap — pick one canonical output (unpremultiply on readback) | **Both OK.** CPU needs an unpremultiply pass for `extract_pixels` parity (or feed YUV directly from premul for opaque frames — measure) |
| §4.B | Generic 2D (fills/strokes/clips/transforms/layers) | Full: fills, strokes (kurbo `Stroke` incl. **dash patterns** `with_dashes`), clips (path/rect), layers (clip/blend/opacity/mask/filter), `Affine` transforms | Same recording API; **masks panic**, destructive blend modes panic (§4.I) | **CPU full; GPU needs mask/destructive-blend fallback** |
| §4.C | Text | Parley+glifo (§3) | Same glifo glyph runs (atlas cached on GPU) | **Both OK** |
| §4.D | Image decode + sampling | Decode via `image` crate (already in workspace); draw via `ImageBrush` (extend Pad/Repeat/Reflect, quality Low/Medium/High/Bicubic-ish) | Pixmap images upload to atlas *or* external `wgpu` textures via `TextureBindings`; repeat/reflect/bicubic need `full_image_support` (default on) | **Both OK.** Mitchell-cubic JFIF-style downscale ≈ High quality sampling; expect tiny golden diffs |
| §4.E | Video frames | Wrap FFmpeg RGBA → `Pixmap` (`ImageSource::Pixmap(Arc<Pixmap>)`) | Upload once as external texture per cached frame, reuse binding | **Both OK** (GPU avoids atlas churn for large frames) |
| §4.F | SVG static/SMIL/icons | `usvg` parsing unchanged; painter retargets `Path`→kurbo `BezPath` (segments already `tiny_skia_path` today — spoon-feeds kurbo), gradients/patterns/clips/masks/blends all present on CPU | Same, except **masks panic** → SVG masks need CPU-pixmap fallback (below) | **CPU full; GPU mask fallback needed** |
| §4.F | SVG filter primitives (`svg_filter.rs`) | Only **Flood, GaussianBlur, Offset, DropShadow/DropShadowOnly** execute (linear chains). `feBlend/feComposite/feConvolveMatrix/feDisplacementMap/feTurbulence/feLighting/feMorphology/feComponentTransfer/feTile/feImage` → `unimplemented!` panic in `vello_common::filter` | Same prepared-filter set | **Cut or hand-roll.** Hand-roll route: render filtered subtree to offscreen pixmap with vello_cpu, apply missing primitives in Rust (blur/shadow via Vello; matrix/convolve/displacement are simple pixel ops; turbulence/lighting are the expensive ones), composite as image. Doable, real work |
| §4.G | Lottie/Skottie | — | — | **Ignored per instructions.** Remains Skia-only; full Skia removal still blocked here |
| §4.H | GLSL→SkSL RuntimeEffect shaders | None | None (Vello's own WGSL is internal; no user-shader API) | **Kept via §9.2:** J2V GLSL→WGSL transpiler (GPU) + subset interpreter (CPU), sharing today's harness front-end. No SkSL anywhere |
| §4.I | CSS `filter:` chains | `Filter` graphs execute only Flood/Blur/Offset/DropShadow. `brightness/contrast/grayscale/invert/sepia/saturate/hue-rotate` exist as enum variants but `Filter::from_function` is `unimplemented!` for everything except Blur → today they'd **panic** | Same | **Hand-roll color-matrix filters** as own pixmap pass (render layer to pixmap, apply 4×5 matrix per pixel — trivial math, needs the offscreen-layer plumbing J2V already has via scratch surfaces), or upstream the primitives. `backdrop-filter` has no Vello concept at all → snapshot-backdrop manually or degrade |
| §4.I | Blend modes (`mix-blend-mode`) | peniko `Mix` covers all 16 CSS modes + Porter-Duff `Compose` | Same modes encode, but `set_blend_mode` **panics on destructive Compose** (Clear/Copy/SrcIn/DestIn/SrcOut/DestAtop); non-destructive CSS blends are fine when isolated in a layer | **CSS blends OK; J2V's `DstIn` mask compositing needs the pixmap fallback on GPU** |
| §4.I | Box/text shadows | `DropShadowOnly` primitive + `BlurredRoundedRectDraw` (incl. inset via path+invert on main) + blur-filter layers. J2V's thread-local blurred-shadow cache can be replaced by Vello's internal layer pixmaps, or kept at J2V level (render shadow to pixmap once) | Same filter primitives on GPU | **Both OK**, likely simpler than today's hand-cache |
| §4.J | Gradients (linear/radial/sweep/two-point) + patterns | peniko `Gradient` with stops, spread, interpolation color space; sweep needs angle care (CSS conic start-angle conventions — audit §4.J risks carry over) | Sweep behind `gradient_sweep` feature (default on) | **Both OK** |
| §4.K | GPU raster (today: Ganesh/Vulkan) | n/a | wgpu backend replaces it: `Renderer::new(device, queue, config)` returns `(Renderer, Resources)`; `render(scene, resources, encoder, target, bindings, options)` → `Result<_, RenderError>` | **Replaces `--gpu` directly.** Adapter probing = auto-detection (§5) |
| §4.L | Dash, path measure, picture cache | kurbo `Stroke::with_dashes` (SVG dash semantics built in); arc-length via kurbo subdivision/`ShapeOutline` utilities for draw-on & SMIL motion LUTs | Same geometry layer | **Both OK.** `Picture`→ cache rendered `Pixmap` (CPU) / pixmap image (GPU) |
| §4.M | Color/premul | peniko `Color`/`PremulColor` sRGB; CSS oklab/p3 still clamped in `j2v-types` as today | Texture `Rgba8Unorm` (non-premul storage) — unpremultiply/premultiply conversions at boundaries | **OK**, mind rounding parity |
| §4.N | Transitions | Scratch-pixmap snapshot compositing maps to recording a snapshot `Pixmap` as image fill; feather blur via `MaskFilter`-equivalent = blur filter layer (CPU) | Mask feather/DstIn → pixmap fallback | **Mostly OK**; Shader preset hits §4.H blocker |
| §4.O | Node renderers (chart/code/terminal/diagram/…) | Generic fills/strokes/text/SVG — all present | Same minus masks | **OK** (terminal per-char glyph runs; code morph measured via Parley clusters) |
| §4.Q | PNG encode (svg-to-png, filmstrip, icon sheet) | `Pixmap` + `png` crate feature / existing `image` crate paths | Readback buffer → same | **Trivial** |
| §4.P | Zero-alloc hot loop | Recording allocates scene vectors per frame (reset reuses capacity via `reset_with`); Skia immediate mode allocates less per op but J2V already caches paragraphs/layouts | Scene recording + strip preprocessing allocates per frame on the GPU worker thread | **Measure** (§6) — different allocation profile, not obviously worse |

**GPU mask/destructive-blend fallback (the recurring theme):** for masked subtrees
(CSS masks, SVG masks, transition `DstIn` feathering), render that subtree with a
CPU `RenderContext` into a `Pixmap`, apply the mask by hand (alpha multiply —
trivial), then draw the pixmap as an image in the GPU scene. Correct on both
backends, costs a CPU render of that subtree + upload. Acceptable; masks are
rare vs. full-frame content. Same offscreen route serves hand-rolled color-matrix
filters and the missing SVG filter primitives — build **one** "render subtree to
pixmap, post-process, composite" helper and reuse it for §4.F/§4.I gaps on both backends.

---

## 5. Dual-backend design (CPU + GPU, auto-detection, separate builds)

### 5.1 Shape of the integration

Both backends expose near-identical **stateful** recording APIs in 0.5.0
(verified method-for-method: `set_paint/set_transform/fill_rect/fill_path/stroke_path/
push_clip_path/push_layer/pop_layer/glyph_run/flush`). So J2V gets one internal
trait and two impls; every node renderer switches from `&Canvas` to `&mut dyn Canvas2`
(or a generic over the trait — prefer generics, zero vtable cost on hot paths):

```rust
pub trait Canvas2 {
    fn set_paint(&mut self, p: &Paint2);
    fn fill_path(&mut self, path: &BezPath, fill: Fill);
    fn stroke_path(&mut self, path: &BezPath, stroke: &Stroke);
    fn fill_rect(&mut self, rect: &Rect);
    fn push_clip_path(&mut self, path: &BezPath, fill: Fill);
    fn pop_clip(&mut self);
    fn push_layer(&mut self, layer: Layer2);
    fn pop_layer(&mut self);
    fn glyph_run(&mut self, font: &FontData, size: f32, glyphs: &[(u16, f32, f32)], paint: &Paint2);
    fn draw_pixmap(&mut self, img: &CachedImage, dst: Rect, sampling: Sampling2);
    // ...
}
enum Surface { Cpu(CpuSurface), #[cfg(feature="gpu")] Gpu(GpuSurface) }
```

`RenderContext` keeps today's public API (`new/new_scaled/new_gpu/probe_gpu_support/
extract_*`) — CLI, live-core and preview don't change at all. `new_gpu()` becomes:
try wgpu adapter (hardware, `force_fallback_adapter=false`, reject software drivers
like today) → `vello_gpu`, on any failure fall back to CPU with the same warning
text as today. `probe_gpu_support()` = adapter enumeration only.

### 5.2 Feature flags vs runtime detection

| Build | Contents | When |
| :--- | :--- | :--- |
| default | `vello_cpu` + Parley only | CI, headless servers, minimal binaries |
| `--features gpu` | + `vello_gpu` + `wgpu` (default backends Vulkan/Metal/DX12) | Desktop CLI builds like today's `--gpu` |
| runtime | `new_gpu()` probes adapter; `--gpu` CLI flag keeps current meaning | Auto-detection lives *inside* `new_gpu`, no CLI changes |

Binary-size note: `wgpu` adds weight (the spike binary with both backends +
Parley/ICU is 10.3 MB; today's `j2v.exe` is far larger but includes everything —
measure the delta on a release build during migration). Dropping Skia's C++
build also drops clang/ninja/fontconfig from Docker regardless.

### 5.3 Parallel model fits — with one warning

- **CPU:** keep J2V's frame-parallel workers, one `RenderContext` per worker,
  `vello_cpu` built **without** its `multithreading` feature (its internal rayon
  pool would oversubscribe against J2V's workers, and simple filters are
  unsupported in its multithreaded mode anyway). Live preview (single frame,
  latency-sensitive) could enable a multithreaded context later.
- **GPU:** keep today's single dedicated GPU worker thread. Per frame: record
  `Scene` (CPU flatten/strip work — this is the new fixed cost vs Ganesh, see §6),
  `Renderer::render` into the target texture, copy+map readback. `Resources` is
  bound to its `Renderer` instance and must be created from `Renderer::new` before
  recording glyphs — structure `GpuSurface` accordingly (device/queue/renderer/
  resources owned together, like today's `VulkanState` drop-order care).
- **Byte-identical invariant:** `tests/parallel_render.rs` (1 vs 4 threads) must
  hold per-backend. CPU deterministic raster should satisfy it; GPU path is
  single-worker by construction.

### 5.4 Version management (do not skip)

- Pin `vello_cpu = "=0.5.0"`, `vello_gpu = "=0.5.0"`, `parley = "=0.14.0"`.
  Upstream ships breaking changes monthly (0.5.0 on 2026-12-07; main already
  broke the API again). Budget a version bump per quarter or vendor-pin git revs.
- MSRV: Vello needs Rust 1.89, Parley **1.96** — fine on this machine (1.99.1),
  but CI/toolchain pins must move; edition-2024 crates inside J2V's 2021 workspace
  are fine.
- **kurbo duplication:** J2V pins kurbo 0.11 (layout rects everywhere); Vello wants
  kurbo 0.13 (via peniko 0.6). Cargo will build both; convert `kurbo::Rect` at the
  painter boundary (fields identical) or migrate the workspace to 0.13 in the same
  change (preferred long-term, one-time churn).
- `wgpu 30` in the host binary vs `j2v-3d` plugin's internal wgpu (via kiss3d):
  plugin is a separate cdylib — no conflict, same as today.

---

## 6. Performance: what we know, what we must measure

### 6.1 J2V's current numbers (from `docs/plans/performance-benchmarks.md`, Iris Xe, 8 threads)

| Example | CPU raster (Skia) | `--gpu` raster (Ganesh Vulkan) |
| :--- | :--- | :--- |
| css-animations-showcase (444f) | 27.4 ms/f summed | 1.9 ms/f |
| text-showcase-test (3600f) | 30.1 ms/f summed | 1.2 ms/f |
| phase1-visual-fx (270f) | 79.2 ms/f summed | 2.0 ms/f |
| shader-showcase (765f) | 40.5 ms/f summed | 1.1 ms/f |

GPU raster is 15–25× cheaper than CPU summed raster; end-to-end gains are capped
by readback + encode (total wall improves 1.0–2.5×). Any Vello GPU evaluation must
beat "1–2 ms/f raster + ~2–6 ms/f readback" to be a wash — plausible for
image/gradient/filter-heavy scenes, less certain for path/glyph-heavy dynamic
scenes where Vello GPU's CPU-side strip preprocessing is per-frame.

### 6.2 Structural expectations (honest, unmeasured)

- **vello_cpu** (Sparse Strips + SIMD `fearless_simd`, u8 pipeline default):
  designed for exactly J2V's workload shape (many small vector/text draws, large
  flat fills). Upstream publishes Blend2D-harness comparisons claiming strong
  results on x86_64/aarch64; there is **no published Skia comparison** in the repo.
  Expect roughly Skia-CPU-class or better on shapes/text; image scaling and blur
  quality modes need checking (`u8_pipeline` vs `f32_pipeline` — enabling both
  costs binary size; u8 may shift golden pixels vs Skia's float raster).
- **vello_gpu**: CPU preprocessing (flatten → tile → strip schedule) runs per
  frame on the recording thread; GPU does raster+composite. For static-ish heavy
  scenes this should land near Ganesh numbers; for rapidly-changing vector scenes
  preprocessing dominates and gains shrink (upstream says the same about their
  compute renderer vs this one). Readback stall per frame is identical in kind to
  today's Ganesh readback.
- **Parley layout cost:** layouts are cached like today's paragraphs
  (`ParagraphCache` → `Arc<Layout>`), built under lock at prewarm/measure time —
  hot path unchanged. HarfRust shaping is generally competitive with HarfBuzz;
  ICU segmentation data adds compile time/binary size (spike built fine).
- **Recording overhead:** Vello records ops then rasterizes; Skia paints
  immediately. For 60fps×hundreds-of-nodes scenes the recording vector traffic is
  the new fixed cost — `reset_with` reuses capacity across frames on a worker.

### 6.3 Required benchmark gate (before committing)

Run the §6.1 table's examples through `J2V_PROFILE=1` with the Vello CPU backend
and `--gpu` (Vello GPU), same machine/threads/encoders, and require:

1. CPU backend raster ms/f ≤ current Skia CPU (within noise) on text-showcase +
   css-animations (the two scalable scenes);
2. GPU backend total wall ≤ current `--gpu` wall on phase1-visual-fx + shader-free
   scenes (shader scene excluded until §4.H decision);
3. `parallel_render.rs` byte-identical gate + golden-frame PSNR ≥ today's
   47–52 dB bands vs Skia output.

If (1) fails only on image/blur-heavy scenes, the pixmap-fallback helper (§4) is
the first place to profile — those paths bypass Vello's fast paths by design.

---

## 7. Risks & open decisions

| # | Risk / decision | Impact | Mitigation |
| :--- | :--- | :--- | :--- |
| 1 | **Custom GLSL shaders (§4.H)** — no Vello equivalent | `<shader>` node, Shader transitions, GL-Transitions library have no backend | §9.2: GLSL→WGSL transpiler (GPU) + GLSL subset interpreter (CPU), sharing today's string-harness front-end. Unsupported constructs degrade to today's placeholder |
| 2 | **Complex filters** (CSS color functions, most SVG `fe*`) panic in both backends today | `filter: brightness(...)` etc. and fancy SVG filters crash renders if wired naively | §9.1: J2V pixmap postfx engine implements all primitives; never pass unsupported primitives to Vello. Guard test per primitive |
| 3 | **GPU masks panic** | CSS/SVG masks + transition feathering crash GPU backend | Pixmap fallback route for masked subtrees on GPU (§4) |
| 4 | **Backdrop-filter** unsupported conceptually | Glassmorphism-style scenes degrade | Manual snapshot composite on CPU; on GPU use pixmap round-trip or drop to contents-only filter |
| 5 | Pre-1.0 churn (monthly breaking) | Upgrade tax; 0.6 stateless API already on main | Pin `=0.5.0`; isolate behind internal trait (§5.1); bump deliberately |
| 6 | Text metric drift (Parley vs SkParagraph) | Layout shifts, golden churn | Parity corpus spike (§3.2) *before* painter rewrite: diff `calculate_content_widths`/line metrics on `text-showcase-test.json` nodes |
| 7 | kurbo 0.11 vs 0.13 | Two versions in tree, boundary conversions | Migrate workspace kurbo to 0.13 with the backend change |
| 8 | `u8_pipeline` pixel shifts vs Skia float raster | Golden diffs in tests | Evaluate `f32_pipeline` for test builds; PSNR gate (§6.3) |
| 9 | Lottie ignored | Skia stays linked for `<lottie>` nodes only | Acceptable interim: `skottie` feature only, or placeholder. Full removal needs a Lottie answer later (out of scope) |
| 10 | GPU `Resources`/renderer lifetime + readback stalls | Deadlocks/perf cliffs if mishandled | Mirror today's `VulkanState` drop-order discipline; benchmark readback (§6.3) |

---

## 8. Suggested migration order (if approved)

1. **Text spike (1–2 days):** Parley layouts for `text.rs`'s feature matrix;
   diff metrics/cluster rects vs Skia on the text-showcase corpus. Gate: §3.2.
2. **Canvas trait + CPU backend:** `context.rs`/`painter.rs` behind trait (§5.1),
   `vello_cpu` impl, `image`-crate decode swap (§4.D), `Pixmap` readback +
   YUV tap. Gate: `cargo test -p j2v-render`, golden frames, §6.3(1).
3. **SVG retarget:** `svg.rs` path conversion Skia→kurbo; masks/blends on CPU.
   Gate: svg/icon test corpus.
4. **GPU backend:** `wgpu` probing in `new_gpu`, `GpuSurface`, texture-binding
   cache for images/video. Gate: §6.3(2), headless verification like the spike.
5. **Postfx engine + GLSL executor (§9):** pixmap filter engine for CSS/SVG
   filters, masks, backdrop-filter; GLSL interpreter (CPU) then GLSL→WGSL
   transpiler (GPU) replacing `shader_pipeline.rs`'s SkSL backend.
6. **Cleanup:** drop `skia-safe` (keep `skottie` only if Lottie stays), remove
   `.cargo/config.toml` LibClang pin + Dockerfile Skia deps + `MAX_PATH` note,
   bump workspace kurbo to 0.13.

**Bottom line:** Vello CPU + Vello GPU + Parley is a *credible* Skia replacement
for the raster core and text today. GLSL shaders and the full SVG/CSS filter set
are kept by building two J2V-owned subsystems (§9) — a pixmap postfx engine and
a GLSL→WGSL transpiler + CPU interpreter — instead of relying on Vello/Skia for
them. The spike confirms the stack builds, lays out mixed-direction text, and
renders headlessly on both backends today. Performance parity is plausible but
unproven for J2V's workloads; §6.3 is the gate that turns this from feasible to
approved.

## 9. Keeping GLSL shaders and every SVG/CSS filter (no SkSL, no Skia ImageFilter)

Requirement: `<shader>` nodes, Shadertoy shaders, WebGL-style shaders, the bundled
GL-Transitions library, custom transition GLSL, **all** CSS filter functions,
`backdrop-filter`, CSS masks, and **all 18 SVG `fe*` primitives** currently
supported via Skia must keep working on both Vello backends. Neither Vello backend
offers this (only Flood/GaussianBlur/Offset/DropShadow execute; everything else
panics), so J2V owns two self-contained subsystems. Both are pure Rust + (GPU
path) `wgpu`, deterministic functions of their inputs — the parallel
byte-identical invariant is preserved by construction.

### 9.1 Shared pixmap postfx engine (`postfx.rs` in j2v-render)

**One abstraction serves everything:** *render a subtree in isolation to a
pixmap, post-process in Rust, composite the pixmap back as an image.*

```rust
fn render_isolated(&mut self, region: Rect /* expanded by filter padding */,
                   build: impl FnOnce(&mut dyn Canvas2)) -> RgbaPixmap;
```

- **CPU backend:** fresh `vello_cpu::RenderContext` at region size, translate by
  `-region.origin`, record the subtree, `flush()` + `render()` into a `Pixmap`.
- **GPU backend:** record the subtree into a `vello_gpu::Scene`, render to an
  offscreen texture of region size, copy+readback rows (strip 256-byte padding)
  into the same `RgbaPixmap`. Only filtered/masked/shader subtrees pay this;
  unfiltered content never leaves the GPU.
- Region-only pixmaps (bounds expanded by each primitive's `filter_expansion`,
  exactly like `vello_common::filter` padding math) + per-worker scratch pools
  (same pattern as `shapes.rs`'s thread-local shadow cache) keep allocations local.

**Filter graph executor.** Reuse the semantics of today's `svg_filter.rs`
(`resolve_input`, result map, subregion clipping, `ColorInterpolation::LinearRGB`
sRGB↔linear wraps) but target pixmaps instead of `ImageFilter`. A graph is a list
of primitives with primary/secondary inputs (`SourceGraphic`, `SourceAlpha`,
named results) — linear CSS chains are the trivial case of the same code.

| Primitive set | Implementation notes |
| :--- | :--- |
| `Flood` | Fill subregion with premultiplied color |
| `GaussianBlur` | Separable 1-D kernel, radius `ceil(3σ)`, per-axis σ; edge modes None/Duplicate/Wrap/Mirror via one sample function; f32 accumulators over u8 rows (autovectorizes) |
| `Offset` | Shift with transparent fill |
| `DropShadow` / `DropShadowOnly` | Alpha → blur → offset → colorize → SrcOver (or alone) |
| `ColorMatrix` (+ `Saturate`, `HueRotate`, `LuminanceToAlpha`) | 4×5 matrix per pixel in straight-alpha space (unpremultiply once per row-block, re-premultiply after); CSS `brightness/contrast/grayscale/invert/sepia/saturate/hue-rotate` compile to the matrices already hand-computed in `filters.rs` today |
| `ComponentTransfer` | Identity/table LUTs (reuse `build_transfer_table` logic, 256-entry per channel) + exact linear/gamma formulas |
| `Composite` | Porter-Duff `over/in/out/atop/xor` + `Arithmetic` (k1·i1·i2 + k2·i1 + k3·i2 + k4), premultiplied math |
| `Blend` | All 16 peniko `Mix` modes (standard W3C formulae, straight-space blend then premultiply) |
| `Merge` | Sequential SrcOver |
| `Morphology` | Dilate/erode sliding-window max/min per channel over radius (naive O(n·r²) ok for typical r≤3; sliding separability optional) |
| `ConvolveMatrix` | Kernel + bias, `preserveAlpha`, edge modes (sample function above) |
| `DisplacementMap` | Bilinear sample of `in2`, offset `scale·(channel−0.5)`, bilinear sample of primary |
| `Tile` | Modulo-sample primary into the primitive subregion |
| `Turbulence` | Spec Perlin/fractal noise: permutation table from `seed`, `baseFrequency`, `numOctaves`, `type` (fractalNoise/turbulence), optional stitchTiles. Deterministic per (seed, region). **Spec parity, not bit-parity** vs Skia's GPU noise shader — golden frames for turbulence scenes will differ, accept + document |
| `Image` (feImage) | Render referenced image/subtree pixmap, letterbox per `preserveAspectRatio` |
| `DiffuseLighting` / `SpecularLighting` | Height = alpha·surfaceScale; gradient via `kernelUnitLength` finite differences; distant/point/spot light formulae per SVG spec |

**CSS filters** compile onto the same graph: `blur→GaussianBlur`,
`drop-shadow→DropShadow`, the seven color functions→`ColorMatrix`
(constants move verbatim from `filters.rs`). `filter` on an element = 
`render_isolated(children) → executor → draw pixmap`; nested filters compose.

**Masks:** CSS `mask-image` and SVG masks render the mask source to a pixmap
(alpha or luminance per `mask-type`), multiply into the content pixmap
(the exact equivalent of today's `DstIn` + luma matrix). This simultaneously
solves the GPU "masks panic" gap (§4) — GPU masked subtrees go through
`render_isolated` on the CPU-texture already needed for readback.

**Backdrop-filter:** segment rendering using the same helper. At a backdrop
layer, the painter flushes the *prefix* recording (CPU: render current context
to pixmap, `save_current_state` first and restore after `reset_with`; GPU: render
prefix scene to texture + readback), runs the executor on the backdrop rect
(+ blur padding), draws the filtered backdrop clipped to the element's clip
(border-radius included), restores state, then records the element content.
Cost is one extra prefix render per backdrop-filter element — acceptable, and
browsers do the same. Where Vello's native `Layer.filter` covers a case exactly
(single blur/drop-shadow on contents), it may be used later as an optimization;
correctness path is always the executor.

**Performance guards:** region-sized pixmaps only; blur/convolve are the hot
primitives (separable, row-major, no per-pixel allocation); full-frame filters
at 1080p are ~2 Mpx passes (color matrix trivial; blur ~10–30 ms single-thread
worst case, comparable to today's Skia CPU filter cost — GPU compute passes are
a phase-2 optimization reusing the same primitive list, not required for v1).

### 9.2 GLSL execution without SkSL (transpiler + interpreter, shared front-end)

Today's `shader_pipeline.rs` is already string-based (sanitize → harness wrap →
`texture()`→`sampleChannel()`/`eval()` rewrites → uniform packing). Keep that
front-end shape; replace only the backends:

**Front-end (shared):** tokenizer-based (not regex) GLSL subset parser producing
a small AST: types `float/int/uint/bool/vec2/3/4/mat2/3/4`, constructors,
swizzles, user functions, `if/for/while`, operators, builtins
(`sin cos tan asin acos atan atan2 sinh cosh tanh exp exp2 log log2 pow sqrt
inversesqrt abs sign floor ceil fract mod min max clamp mix step smoothstep
length distance dot cross normalize reflect refract transpose`), entry detection
(Shadertoy `mainImage(out vec4, in vec2)` vs WebGL `void main()` +
`gl_FragColor/gl_FragCoord` shims — exactly today's two bridges).

**GPU path — GLSL→WGSL transpiler.** AST→WGSL emission is mechanical:
types (`float→f32`, `vec4→vec4f`, `int→i32`…), literal suffixing, `texture()/
texture2D()`→`textureSample(tex, sampler, uv)`, channel helpers replicate today's
semantics (`sampleChannelN(uv) = textureSample(iChannelN, fract(uv)·iResolution)`,
`getFromColor(uv) = textureSample(from, clamp(uv)·iResolution)`), `mainImage`
out-param → local `var fragColor` + synthesized `return fragColor`.
Uniforms = one WGSL `Params` struct (uniform buffer): built-ins
(`iResolution/iTime/iTimeDelta/iFrame/iMouse/progress/ratio/u_resolution/u_time`)
+ JSON-typed user uniforms (float/vec2/3/4/int, hex-string→vec4 — same rules as
today's `uniform_kind_tag`). Validate emitted WGSL with `naga` (already in the
wgpu dependency tree) at cache-build time; parse failure → today's transparent
placeholder. Execution is J2V's own `wgpu` pipeline (fullscreen triangle,
child textures `iChannel0..3`/`from`/`to` bound from snapshot/image textures,
render to offscreen texture at node-rect size × render scale), composited into
the Vello scene as an external texture — **zero CPU readback on the GPU path**.
The bundled GL-Transitions library needs no changes: it only uses
`getFromColor/getToColor/progress/iResolution` + basic math.

**CPU path — subset interpreter.** Compile the same AST to flat bytecode:
typed stack machine, locals in fixed slots, **zero allocation per pixel**,
executed 4 pixels wide with `[f32; 4]` lanes per scalar component (autovectorizes
under opt-level 3; this is the standard trick for shader interpreters).
`texture()` samples pixmaps bilinearly. Unsupported constructs (dynamic indexing,
structs, `textureLod/Grad`, derivatives `dFdx`, user-function `out/inout` params
in v1) → compile error → placeholder, identical UX to a SkSL compile failure
today. Honest cost: ~10–50× slower than the GPU path — shader *nodes* are
layout-box-sized (fine), full-frame Shader *transitions* on the CPU backend will
feel it (today's CPU Skia path is also rarely used for shader-showcase: 40 ms/f
scene raster vs 2.2 ms/f `--gpu`). The interpreter guarantees correctness
everywhere; the transpiler guarantees speed where a GPU exists. An optional
`wgpu` software-adapter (WARP/llvmpipe) acceleration for CPU builds can be added
later behind the same interface — never required.

**Cache:** `ShaderCache` stores `Arc<CompiledGlsl>` (AST/bytecode for CPU,
validated WGSL for GPU) keyed exactly as today's `compute_shader_cache_key` —
plain owned data, `Send+Sync` without the current `unsafe impl Send` wrapper
around `RuntimeEffect`.

### 9.3 Sequencing (each step independently shippable)

1. `render_isolated` + pixmap executor with CSS functions + blur/drop-shadow
   (unblocks filtered scenes on both backends; replaces `filters.rs` Skia path).
2. Full `fe*` executor incl. turbulence/lighting (replaces `svg_filter.rs`).
3. Masks + backdrop-filter via segment rendering.
4. GLSL interpreter (CPU correctness for `<shader>` + Shader transitions).
5. GLSL→WGSL transpiler + wgpu shader passes (GPU performance parity).

After step 5, Skia usage is gone except Lottie/Skottie (explicitly out of scope).

## 10. Follow-ups: WGSL "native"?, confidence, performance, PDF nodes

### 10.1 Does Vello support WGSL natively?

Two different claims, both true but different:

- **Vello GPU is WGSL-based internally.** Its shaders are authored in WESL and
  linked/validated to WGSL (`vello_gpu_shaders`, `naga` front-end) at build time;
  at runtime `wgpu` compiles them per device. Vello GPU has no compute-shader
  requirement (vertex/fragment pipelines).
- **Vello exposes no API to inject your own shaders** into its pipelines.
  `Renderer` pipelines are fixed. But J2V owns the `wgpu::Device`/`Queue` (we
  request the adapter ourselves and hand them to `Renderer::new`), so our
  transpiled WGSL runs as **our own additional wgpu render passes** on the same
  device — render shader into an offscreen texture, then composite that texture
  into the Vello scene via external-texture/pixmap image draws. No conflict, no
  fork needed; `wgpu`'s `wgsl` feature is already what Vello uses. `naga`
  (already in the dependency tree via wgpu) validates our emitted WGSL before
  pipeline creation, same as Vello validates its own.

### 10.2 Confidence in the pixmap postfx engine (§9.1)

Calibrated per part (probability the implementation is spec-correct and shippable
without redesign — **not** bit-identical to Skia; expect golden diffs, high PSNR):

| Part | Confidence | Why |
| :--- | :--- | :--- |
| Isolated-render plumbing + filter graph executor | ~90% | Direct port of existing `svg_filter.rs` resolution logic; `render_isolated` is the same pattern as today's scratch-surface transitions |
| ColorMatrix, ComponentTransfer, Flood, Offset, Composite, Blend, Merge, Tile | 90–95% | Closed-form W3C formulae; transfer-table code already exists; CSS matrices already computed in `filters.rs` |
| GaussianBlur (decimated, kernel ≤13 like Vello's) | ~90% correctness, ~85% perf | Standard separable + multi-scale decimation; Skia's own CPU blur is an approximation too (box-blur stack), so "different but correct-looking" is acceptable |
| Morphology, ConvolveMatrix, DisplacementMap | ~90% | Small, well-specified window ops |
| Backdrop-filter via segment rendering | ~70% | Mechanics (prefix render + state save/restore on both backends) need a spike; concept is proven (browsers do the same), state juggling is the risk |
| Turbulence (spec Perlin) | ~70% | Permutation-table generation from seed + stitchTiles has spec corners; output will differ from Skia's noise shader by design |
| Diffuse/Specular lighting | ~70–75% | Spec formulae are straightforward but parameter-rich (kernelUnitLength, light falloff); needs corpus tests against reference renders |

**Overall: ~85% confident** the engine ships all useful filters correctly (spec-level) with one build pass. Residual risk is concentrated in turbulence/lighting corners and backdrop state handling — both isolable behind the placeholder/fallback behavior already used for shader compile failures. A per-primitive golden test (one tiny SVG per primitive, compared to Skia output with PSNR tolerance) is the validation plan; turbulence/lighting tests assert properties (determinism, region bounds) rather than pixel equality.

### 10.3 Performance impact

Unfiltered content: **zero** — it never touches postfx. Filtered subtrees pay:
`isolated render (same raster you'd pay anyway) + executor passes + one blit`.
Costs are per-pixel and single-threaded *within* a frame's worker (frame-parallel
throughput still scales with worker count):

| Op (1080p, per frame, 1 thread) | Rough cost | Notes |
| :--- | :--- | :--- |
| ColorMatrix / ComponentTransfer / Composite / Blend | ~2–6 ms | Memory-bound (8 MB read+write); SIMD-friendly, autovectorizes |
| GaussianBlur σ=10 naive (kernel 61) | ~30–80 ms | **Do not ship naive** — use Vello-style decimation (kernel ≤13, downscale-blur-upscale) → ~5–10 ms; or native Vello layer blur when the graph is a single blur |
| Convolve 3×3 / Morphology r=2 | ~5–15 ms | Window ops; separable where possible |
| Displacement / Tile / Lighting | ~5–20 ms | Lighting is the worst (per-pixel gradient + light math) |
| GPU subtree readback (`render_isolated` on GPU) | ~proportional: full-frame ≈ today's frame readback (2–6 ms/f measured in §6.1) | Only for filtered/masked subtrees; region-sized in practice (icons, cards) → ≪1 ms typical |

Practical impact by scene shape:

- **Typical scenes** (icons with SVG filters, cards with shadows/small blurs):
  negligible — regions are small; blur/shadow should prefer Vello's native layer
  filter when the graph is exactly one supported primitive (Blur/DropShadow),
  executor only for composite graphs.
- **Full-screen CSS filter every frame** (e.g. `filter: blur()` on a root
  container, backdrop-filter glass over video): this is the expensive case on
  *any* CPU backend — Skia CPU pays similar today. Mitigations in order:
  native Vello GPU blur for single-blur graphs (fast), decimation on CPU,
  region-size caching when backdrop is static (video backdrops are not — no cache).
- **GLSL:** GPU WGSL path ≈ free (one extra fullscreen pass, today's Ganesh
  shader cost class). CPU interpreter is the only genuinely slow path
  (§9.2: ~10–50× GPU) — acceptable for node-sized regions, painful for full-frame
  Shader transitions on CPU-only builds; document, don't block.

Net: expect **no regression** on unfiltered/filter-light scenes, **parity-ish**
on blur/shadow scenes if native-filter fast paths are used, and a **known,
bounded cost** on exotic full-frame filter graphs until optional GPU compute
passes land. All of this is measurable with the §6.3 J2V_PROFILE gate per example.

### 10.4 PDF support (a `<pdf>` node displaying a page in video)

Key fact first: **Skia cannot render PDFs** (its `pdf` feature is PDF *generation*,
currently unused in J2V). PDF display is a new capability either way — dropping
Skia loses nothing here. Options:

| Option | What | Cost / caveats |
| :--- | :--- | :--- |
| **`pdfium-render` 0.9.7 + libpdfium** (recommended v1) | Industrial-strength PDF renderer (Chromium's PDFium) via Rust FFI wrapper; render page → RGBA pixmap → treat exactly like an `<img>` | Native dep returns: bundle/link `libpdfium` per platform (~few MB, prebuilt binaries exist; `thread_safe` feature available). Wrapper itself is MIT/Apache; PDFium is BSD-style. Render at node DPI, cache per (file, page, dpi-bucket) like `VideoCache`. Works identically on CPU/GPU backends (pixmap in, image draw out). Encrypted/JS/XFA PDFs: partial — fine for display |
| Pure-Rust interpreter (`lopdf` 0.48 parse → own content-stream interpreter → kurbo paths/text/images on Vello) | `lopdf` is a manipulation library (MIT, pure Rust), **not a renderer** — the renderer would be ours: path ops, text (embedded fonts → Fontique), images, shadings, transparency groups, clipping… | Large (~an SVG painter's worth, ×2 for PDF graphics state/color spaces/patterns). Subset coverage risk is high (Type3 fonts, shading patterns, overprint…). Only worth it if "no native deps anywhere" is a hard product rule |
| Subprocess `pdftoppm` (poppler) / Ghostscript | Shell out like `<video>` does to FFmpeg | Extra runtime dependency, awkward in server/Docker contexts; acceptable fallback if libpdfium bundling is rejected |
| MuPDF bindings | Full-featured | Native + AGPL/GPL licensing typically — avoid |

**Recommendation:** feature-flagged `pdf` node backed by `pdfium-render`:
`<pdf src="doc.pdf" page="3" dpi="144">` → `PdfCache` (cf. `VideoCache`) renders
the page once per (src, page, dpi bucket) to a premultiplied pixmap, painter draws
it via the normal image path (`objectFit` reuse). Page-turn/page-flip animations
work via existing node animation (bitmap crossfade/parallax); animated PDF
*content* (moving pages) = re-render per frame at low dpi or pre-render frames —
defer. Pure-Rust interpreter only as a later, optional backend if native linking
becomes a blocker.

### 10.5 Why not skip Vello and use wgpu directly?

`wgpu` (gfx-rs) is a **GPU API abstraction** (WebGPU-style: Instance/Adapter/
Device/Queue, buffers, textures, bind groups, render/compute pipelines) — the
same layer Skia's Ganesh backend and Vello GPU both sit on. It contains **no 2D
renderer**: no scene recording, no path rasterization/AA, no gradients/blends/
filters, no glyph atlas, no text. "Use wgpu instead of Vello/Skia" therefore
means **write the 2D renderer ourselves** (tessellate paths, design coverage/AA
strategy, write WGSL raster+composite pipelines, glyph atlas, image atlas,
filter passes, readback paths) — i.e. re-implement Vello GPU (research renderer
alone was a multi-year, multi-person effort) on top of `lyon`-style tessellation.
Tessellation (even-odd/nonzero triangle generation) is the easy 10%; production
AA quality at arbitrary transforms/scales, blend/filter correctness, atlas
management, and performance tuning across Intel/Apple/NVIDIA drivers is the rest.
It also **loses the CPU backend entirely** — wgpu's software fallback adapters
(WARP/llvmpipe) are platform-dependent, slow, and not guaranteed (headless
servers/CI), breaking the CPU+GPU requirement. J2V already uses wgpu successfully
*below* a renderer (the `j2v-3d` Kiss3d/WGPU plugin, and Vello GPU itself); the
sane layering is Parley + Vello (renderers) on wgpu (GPU API) — which is exactly
the §5 design, with J2V's own wgpu passes only for GLSL shaders (§9.2).

*Method note:* upstream evidence from cloned `main` trees + crates.io 0.5.0/0.14.0
registry sources + the local spike (scratch crate, not committed). Re-check
versions before acting — this ecosystem moves monthly.
