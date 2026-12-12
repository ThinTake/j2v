# Rust-Skia Dependency Audit — Replacement Feasibility Inventory

> **Purpose:** Exhaustive inventory of every feature in this workspace that depends on
> `skia-safe` (rust-skia), so the project can judge whether Skia can be replaced by
> pure-Rust / native crates. This is an inventory + evaluation checklist, not a
> migration plan. Difficulty ratings are estimates to be validated by spikes.
>
> **Snapshot:** `skia-safe 0.153.3` (workspace pin), audited by grepping all `*.rs`
> and `Cargo.toml` files for `skia_safe` / `skia-safe`.
>
> **Headline numbers (verified at audit time):**
>
> - **59 `.rs` files** reference `skia_safe`: 57 under `crates/j2v-render/src/` + 2 test files.
> - **572** `skia_safe` occurrences in `crates/j2v-render/src/`, ~574 `canvas.` calls, ~272 `.draw_` calls.
> - **Exactly one crate links Skia:** `crates/j2v-render` (`skia-safe` in its `Cargo.toml` only).
>   No other workspace crate imports `skia_safe` directly.
> - Everything else (`j2v-cli`, `j2v-live-core`, `j2v-server`, `apps/j2v-preview`) reaches Skia
>   only indirectly through the `j2v-render` public API and plain byte buffers.

---

## 1. Where Skia is declared (dependency footprint)

| Location | What |
| :--- | :--- |
| `Cargo.toml` (workspace `[workspace.dependencies]`) | `skia-safe = 0.153.3`, features: `gl`, `vulkan`, `textlayout`, `svg`, `skottie`, `webp` |
| `crates/j2v-render/Cargo.toml` | Consumes the workspace pin. Windows: unchanged. Non-Windows: adds `egl`, `wayland`, `x11`, `pdf`. Own feature `gpu-vulkan` → optional dep `ash 0.38` (Vulkan loader) |
| `crates/j2v-cli/Cargo.toml` | Feature `gpu-vulkan = ["j2v-render/gpu-vulkan"]`; CLI flag `--gpu` |
| `.cargo/config.toml` | Pins `LIBCLANG_PATH` to LLVM for `skia-bindings`/bindgen on Windows |
| `Dockerfile` | Build + runtime images install clang, libclang, ninja, fontconfig, freetype, libgl/libegl/libgles; `SKIA_NINJA_COMMAND` wrapper limits Skia C++ build jobs |
| `scripts/generate-third-party-licenses.py` | Attributes `skia-safe` |

### Declared features vs. actually exercised in Rust code

| Feature enabled | Used? | Evidence / note |
| :--- | :--- | :--- |
| `textlayout` | **Yes — heavily** | `ParagraphBuilder`, `ParagraphStyle`, `TextStyle`, `FontCollection`, `TypefaceFontProvider` (§4.C) |
| `skottie` | **Yes** | `skia_safe::skottie::Animation` in `lottie_node.rs` (§4.G) |
| `vulkan` | **Yes, behind `gpu-vulkan` feature** | `gpu::direct_contexts::make_vulkan` in `gpu_vk.rs` (§4.K) |
| `svg` | **No direct use found** | No `sksvg::` / `SVGDOM` references anywhere. SVG is parsed by `usvg` and painted by a hand-written painter onto Skia (§4.F). The feature looks droppable today (verify by building without it) |
| `gl` | **No direct use found** | No `gl::` / GL context calls; only the Vulkan Ganesh path is wired. Verify before dropping |
| `webp` | **Indirect only** | No WebP API calls; WebP support comes implicitly from `Image::from_encoded` decoding (§4.D) |
| `egl` / `wayland` / `x11` (non-Windows) | **No direct use found** | No window/EGL calls in Rust code; likely only affects native linkage |
| `pdf` (non-Windows) | **No direct use found** | No PDF surface calls anywhere |

Removing Skia would also remove the build coupling above: no clang/LibClang for
bindgen, no ninja C++ fallback build, no fontconfig/FreeType system libraries for
the renderer itself, and no Windows `MAX_PATH` workaround needed for the Skia C++
build (see `AGENTS.md` §2). That build simplification is part of the prize —
count it in the evaluation.

---

## 2. Crate boundary: who depends on Skia, and how

| Crate / app | Direct `skia_safe`? | How it reaches Skia |
| :--- | :--- | :--- |
| `crates/j2v-render` | **Yes — the only one** | All 57 files in §7 |
| `crates/j2v-cli` | No | Depends on `j2v-render`; calls `RenderContext::new/new_gpu/probe_gpu_support`, `render_project_frame`, `render_frames_parallel`, `FontRegistry`, caches, `render_svg_to_png`, `render_icon_sheet`, `compose_contact_sheet`, overflow/layout audits. CLI commands involved: `render`, `frame`, `strip`, `inspect`-overlay path, `svg-to-png`, `icons sheet`, MCP handlers (`preview`, `render`, `preview_svg`, `preview_icons`, …) |
| `crates/j2v-live-core` | No | `render_pool.rs` + `loader.rs` use `RenderContext::new_scaled` + `render_project_frame` + `extract_pixels` (unpremultiplied RGBA bytes out) |
| `crates/j2v-server` | No | No `j2v-render` dependency at all; spawns the `j2v` CLI as a child process per render job (`worker.rs`) |
| `apps/j2v-preview` (excluded from workspace) | No | Depends on `j2v-live-core`; receives finished RGBA byte buffers (`Pixels::set_shared` in `rune`). Its `Cargo.lock` shows `skia-safe` only transitively via `j2v-render` |

**Consequence:** a replacement only has to provide a `j2v-render`-internal
backend with the same outward contracts:

- `RenderContext::{new, new_scaled, new_gpu, probe_gpu_support, canvas_scale, scratch_pair, extract_pixels, extract_pixels_premul, extract_pixels_premul_scaled, extract_yuv420p, extract_nv12, extract_yuva420p}` (`context.rs`)
- `render_project_frame` / `render_frames_parallel(..., FramePixelFormat::{Rgba8888,Yuv420p,Nv12,Yuva420p})` (`renderer.rs`, `parallel.rs`)
- Caches shared across worker threads: `ImageCache`, `VideoCache`, `LottieCache`, `SvgCache`, `QrMatrixCache`, `MathCache`, `ShaderCache`, `BackgroundCache`, `SceneLayoutCache`, `ParagraphCache`, `SharedFontRegistry` — all asserted `Send + Sync` by `crates/j2v-render/tests/sendcheck.rs`
- `FontRegistry` construction/registration (used by CLI pre-render font loading and overflow checks in `project_load.rs`)

All consumers outside `j2v-render` already speak in plain `&[u8]` pixel buffers
and timestamps, so the blast radius of a backend swap is contained to this crate.

---

## 3. How to read §4

For each feature: **where** (files) → **Skia APIs** actually used → **user-visible
behavior at stake** → **replacement difficulty** (estimate) → **native candidates to
evaluate** (name only; maturity/fit must be spiked, not assumed) → **parity risks**.

Difficulty key:

- **Trivial** — mechanical swap, behavior identical by construction.
- **Moderate** — well-understood APIs, needs a parity test pass.
- **Hard** — replacement reshapes internal architecture or risks visible output divergence.
- **Blocker-class** — no known pure-Rust equivalent with matching semantics; expect
  a rewrite of the feature or an accepted behavior change.

---

## 4. Feature inventory (grouped by Skia capability)

### 4.A Surface, canvas core, and pixel readback — the foundation everything sits on

- **Where:** `context.rs` (sole owner of the main surface), `renderer.rs`, `parallel.rs`, plus every node renderer taking `&Canvas`.
- **Skia APIs:** `surfaces::raster_n32_premul`, `Surface`, `surface.canvas()`, `surface.read_pixels(ImageInfo{ColorType,AlphaType,ColorSpace})`, `surface.peek_pixels()`, `surface.image_snapshot()`, `ImageInfo::new/new_n32_premul`, `ColorType::{RGBA8888,BGRA8888}`, `AlphaType::{Premul,Unpremul}`, scratch-surface pairs for transitions, scaled-surface cache with `draw_image_rect_with_sampling_options` (Linear/no-mipmap) in `extract_pixels_premul_scaled`.
- **Behavior at stake:**
  - CPU raster per render worker thread; logical-vs-physical size via `new_scaled` (0.1×–2.0× scale clamps) driving live preview at reduced resolution without changing layout.
  - Pixel formats handed outward: straight RGBA8888, premultiplied RGBA, and — via `yuv.rs` (pure Rust, see §6) — YUV420p / NV12 / YUVA420p from `peek_pixels`/`read_pixels`. Windows surfaces may report `BGRA8888`; the code branches on it.
  - `scratch_pair()` surfaces reused for every scene-transition blend (no per-frame allocation).
  - Parallel renderer: N worker threads each own a `RenderContext`; frames are pure functions of `t`; 1-thread vs 4-thread output must stay byte-identical (`tests/parallel_render.rs`).
- **Difficulty:** Hard (not because any one call is hard, but because *every* other feature is expressed against `Canvas`/`Paint`/`Surface` — this is the rewrite itself).
- **Candidates to evaluate:** `tiny-skia` (already in the tree transitively via `usvg`; direct dep possible with no new transitive crates), or a small internal canvas trait over `tiny-skia`/`raqote`-style rasterizers. The internal-API surface is the real design problem: ~574 `canvas.` call sites.
- **Parity risks:** premultiplied vs straight alpha rounding at readback edges; BGRA vs RGBA surface order; anti-aliasing coverage differences (visible on every edge in golden frames); scaled-preview sampling kernel differences.

### 4.B Generic 2D raster primitives (shapes, fills, strokes, clips, transforms, layers)

- **Where:** every renderer in §7; heaviest in `painter.rs` (the node dispatcher: transforms incl. 3D `rotateX/Y/Z` + perspective via `M44`, `transformOrigin`, `backfaceVisibility`, opacity, enter/exit animations, `wipeIn` clipping), `shapes.rs`, `borders.rs`, `clip_path.rs`, `background.rs`, `nodes.rs`, `mask.rs`, `overflow` painting in `renderer.rs`.
- **Skia APIs (call inventory across the crate):** `canvas.save/restore` (61/84), `draw_rrect` (59), `draw_rect` (52), `draw_line` (43), `clip_rect` (39), `draw_path` (34), `draw_circle` (26), `clip_rrect` (18), `translate` (18), `save_layer` (15, incl. backdrop-filter layers), `draw_image_rect` (14), `scale` (13), `clip_path` (12), `draw_image` (8), `concat` (5), `rotate` (2), `draw_oval`, `draw_color`, `draw_paint`, `device_clip_bounds`.
  `Paint::{set_anti_alias, set_style(Fill/Stroke), set_stroke_width, set_color/set_color4f, set_shader, set_path_effect, set_blend_mode, set_alpha_f, set_image_filter, set_stroke_cap/join/miter}`.
  Geometry types leaking through APIs: `Rect`, `RRect` (per-corner radii), `Point`, `Matrix`, `M44`, `Path`/`PathBuilder` (MoveTo/LineTo/QuadTo/CubicTo/Close, fill types Winding/EvenOdd).
- **Behavior at stake:** CSS backgrounds (color/gradient/image/pattern, `backgroundBlendMode`, `backgroundClip`), borders (solid/dashed/dotted/double per-side wedges, outlines with offset — `borders.rs` uses `PathEffect` dashing), border-radius clipping, `clip-path` shapes (`circle/ellipse/polygon/inset(path)` — `clip_path.rs`), `overflow:hidden` clipping, CSS transforms (2D + 3D perspective), `isolation:isolate` layering, `visibility:hidden` skipping, shape nodes (`rect/circle/line/path/polygon` with `path_d`).
- **Difficulty:** Moderate per-op; Hard in aggregate (this is most of the crate's LOC).
- **Candidates to evaluate:** `tiny-skia` covers rects/rounded rects/paths/clips/transforms/blends but has **no stroke-dash path effects and no save-layer backdrop semantics** of its own — those need hand-rolled geometry (dash subdivision is straightforward; backdrop needs a snapshot+filter pass, see §4.I). `kurbo` (already a direct dep) covers path geometry/flattening/arc-length.
- **Parity risks:** dashed/dotted border appearance; rounded-corner AA; 3D-transform matrix convention (`mat4_to_m44` in `painter.rs` must match the replacement's matrix math bit-for-bit or golden frames drift); clip AA edges.

### 4.C Text handling — the deepest dependency (read this section first)

Skia is used for **font management, shaping, layout measurement, and rasterization**
of all text. Nothing else in the crate depends on Skia this heavily.

#### 4.C.1 Font registry, discovery, caching, web-font fetching

- **Where:** `fonts.rs` (`FontRegistry { collection: FontCollection, font_provider: TypefaceFontProvider }`, `SharedFontRegistry`, `font_lock()`), `asset_fonts.rs` (bundled-font registration).
- **Skia APIs:** `FontCollection::set_default_font_manager(FontMgr::default(), fallback)`, `TypefaceFontProvider::register_typeface`, `FontMgr::{default, match_family_style, match_family_style_character, legacy_make_typeface}`, `Data::from_filename/new_copy` for font bytes, `Typeface`, `FontStyle`/`font_style::{Weight,Slant,Width}`.
- **Behavior at stake:**
  - System font discovery per OS (fontconfig on Linux, DirectWrite on Windows, CoreText on macOS) via Skia's default `FontMgr` — e.g. generic-family fallback (`sans-serif`, `monospace`, …), per-character fallback resolution (`match_family_style_character`, used by the terminal renderer).
  - 10 bundled font families memory-mapped/registered at startup (`asset_fonts.rs`): Google Sans, Inter, Noto Sans Mono, Noto Sans JP/KR/SC/TC (variable fonts), Noto Sans Symbols 1+2, Noto Color Emoji (CBDT/CBLC bitmap color font).
  - Project `fonts[]` definitions: local files, custom URLs, and Google Fonts CSS → disk cache (`~/.cache/j2v/fonts` etc.) → registration. Variable-font weight axes are constrained when querying faces.
  - KaTeX fonts registered on demand by the math plugin bridge (`fonts.rs:667` → `svg::register_svg_font_data` — note: plugin font bytes flow into *both* the Skia collection and the usvg fontdb).
  - **`font_lock()` invariant:** Skia fontconfig/DirectWrite access is not thread-safe; every new `ParagraphBuilder::build()`/shaping pass serializes on a global mutex (`text.rs:528`, `AGENTS.md` invariant 3). Any replacement must state its own threading story.
- **Difficulty:** Hard. Font *discovery/fallback* parity (which face wins for a given family+char+weight on each OS) is the risk, not registration itself.
- **Candidates to evaluate:** `fontdb` (already in tree via `usvg`; used for SVG text today), plus a shaping stack from §4.C.2. Watch: variable fonts, color emoji (CBDT and COLRv1), and per-character fallback matching are exactly where fontdb-based stacks historically diverge.
- **Parity risks:** missing-glyph boxes appearing/disappearing, wrong weight selected from variable fonts, emoji rendering in monochrome, CJK fallback order.

#### 4.C.2 Shaping, paragraph layout, and measurement (feeds Taffy layout!)

- **Where:** `text.rs` (`create_paragraph`, `ParagraphCache`, `SharedParagraph`), consumed by `layout_bridge.rs` (Taffy intrinsic sizing), `table_node.rs`, `code_node.rs`, `code_morph.rs`, `ticker_node.rs`, `target.rs`, `layout_audit.rs`, `auto_size.rs`, `overflow.rs` (via layout), `inspect.rs`, plus label text in ~15 node renderers.
- **Skia APIs:** `ParagraphBuilder::new(&ParagraphStyle, FontCollection)`, `builder.add_text`, `builder.push_style(&TextStyle)`, `builder.add_placeholder`, `paragraph.layout(width)`, `paragraph.paint(canvas, point)`, metrics: `height()`, `longest_line()`, `min_intrinsic_width()`, `max_intrinsic_width()`, `get_line_metrics()` (ascent/descent/line-height per line), `get_rects_for_range(range, RectHeightStyle::Tight, RectWidthStyle::Tight)`. `ParagraphStyle { text_align, text_direction (LTR/RTL), max_lines, ellipsis, replace_tab_characters, strut-style-ish settings }`; `TextStyle { font_family/size/style, color, foreground_paint/background_paint, shadows, decorations, letter/word spacing, font_features, baseline_shift (ignored by Skia — worked around, see below) }`.
- **Behavior at stake:**
  - **Layout itself:** Taffy gets min/max-content and height from shaped paragraphs (`measure_text_node` in `layout_bridge.rs`); table auto/fixed column sizing, code-line heights, and ticker periods all derive from these numbers. A different shaper ⇒ different layout ⇒ different frames everywhere text wraps.
  - Line breaking: greedy wrap at paragraph width, `wordBreak`/`overflowWrap` strategies (ZWSP injection in `text.rs`), `lineClamp` + ellipsis, `whiteSpace`/`textWrap` modes.
  - BiDi: RTL paragraphs (Arabic/Hebrew), mixed-direction runs, `direction: rtl` style.
  - Rich inline markup: `<b>/<i>/<u>/<s>/<span style>/<a>/<mark annotate>` spans with per-span style pushes; `<br>`; tab replacement.
  - **Baseline-shift workaround:** Skia ignores `TextStyle::baseline_shift`, so sub/superscripts are implemented as separate placeholder runs (`add_placeholder` with baseline alignment) measured and painted manually (`text.rs:2289-2358`, `docs/reference/nodes/typography.md` §Skia Placeholder Architecture). Overline decoration is likewise painted manually (Skia misplaces it).
  - Typing/typewriter reveal: per-grapheme rects via `get_rects_for_range` to reveal prefixes deterministically.
  - Word-highlight (karaoke captions, word-sync pragmas): per-word rects + per-run paint colors (`WordHighlightParams`, captions node, `text.rs` paint paths).
  - Hit-testing for agents: `#id:text("…")` sub-targets resolve via `get_rects_for_range` (`target.rs:617`); code-line sub-targets similar (with a width-probe fallback).
  - `ParagraphCache`: paragraphs are built under `font_lock`, then shared read-only across workers (`SharedParagraph`); cache keys include font generation.
- **Difficulty:** **Blocker-class for parity.** This is the single hardest part of the swap: line breaking + BiDi + metrics must match closely enough that Taffy layout, table sizing, and hit rects don't visibly shift.
- **Candidates to evaluate:** `parley` (already used by the `rune` preview app for its own UI text — same workspace family), `cosmic-text`, or a hand-rolled `rustybuzz` (HarfBuzz port) + own line-breaker over `fontdb` faces. Each must be spiked against: CJK line breaking (kinsoku), Arabic shaping/ligatures, emoji ZWJ sequences, variable-font metrics, `get_rects_for_range`-equivalent cluster rects, and min/max intrinsic widths.
- **Parity risks:** everything in `docs/reference/fonts-and-typography.md` and `typography.md` (ligatures, BiDi, CJK fallback, emoji, stroke outlines, shadows, typewriter). Expect golden-frame diffs even with a good shaper; budget for a typography test corpus (`examples/text-showcase-test.json`).

#### 4.C.3 Simple `draw_str` text paths (no paragraph machinery)

- **Where:** `terminal_node.rs` (per-character cell drawing with per-char typeface fallback), `filmstrip.rs` + `icon_sheet.rs` (mono labels via `FontMgr`-matched typeface), `math_node.rs` (equation text items + fallback labels), `three_d_node.rs` (axis labels with default `Font`).
- **Skia APIs:** `Font::new(&Typeface, size)` / `Font::default()`, `canvas.draw_str(&str, Point, &Font, &Paint)`, `FontMgr::match_family_style[_character]`, `Typeface` fallback chains.
- **Behavior at stake:** terminal glyphs pick a fallback face per character (Powerline/Nerd-Font icons, wide CJK); filmstrip/icon-sheet labels use system mono; math text items use plugin-registered KaTeX faces with a default-font fallback.
- **Difficulty:** Moderate (needs glyph rasterization with correct advances — `draw_str` has no layout; a replacement must place glyphs itself or use the §4.C.2 stack in single-line mode).
- **Candidates to evaluate:** same stack as §4.C.2, or `ab_glyph`/`fontdue`-style rasterizers if the paragraph stack can't do raw `draw_str` semantics cheaply.
- **Parity risks:** terminal cell alignment (per-char advances must be integer-stable), fallback-face selection.

#### 4.C.4 Decorative text effects built on paragraph primitives

- **Where:** `text.rs` (`foreground_shader` gradient text via `Shader` on `TextStyle`, `stroke_paint` text outlines, `TextShadow`s, decoration styles/colors/thickness, `font_feature_settings` → `TextStyle::set_font_features`, `font_variant_numeric`), `annotate.rs` (hand-drawn `<mark annotate>` circles/highlights/brackets/underlines drawn as wavy `Path`s around measured text rects), `gradient.rs` shaders reused for gradient text.
- **Difficulty:** Moderate–Hard (depends on §4.C.2 exposing per-span paint/shader hooks and rect queries; annotate geometry itself is pure path math).
- **Parity risks:** gradient-text clipping to glyphs, outline stroke join behavior, shadow blur radius semantics.

### 4.D Image decoding, raster images, and sampling

- **Where:** `assets.rs` (`ImageCache`), `image_node.rs`, `background.rs` (image backgrounds + tiling), `video.rs` (frame wrapping), `three_d_node.rs` (plugin bitmap compositing), `svg.rs` (embedded raster images), `filmstrip.rs` (thumbnail wrapping), `compare_node.rs`/`camera_node.rs` via cached images.
- **Skia APIs:** `Image::from_encoded(Data)` (all codecs compiled into Skia: PNG/JPEG/WebP/GIF/…), `Image::make_raster_image(None, CachingHint::Allow)`, `images::raster_from_data(&ImageInfo, Data, row_bytes)` (raw RGBA→`Image`, used for video frames, filmstrip thumbs, 3D plugin frames), `canvas.draw_image[_rect[_with_sampling_options]](..., SrcRectConstraint::Strict)`, `SamplingOptions::{new(FilterMode,MipmapMode), from(CubicResampler::mitchell())}` (Lanczos-like Mitchell kernel for downscales), `Image::to_shader(TileMode, SamplingOptions, matrix)` (SVG patterns).
- **Behavior at stake:** `<img>`/background-image from file, URL (15 s timeout fetch), or data-URI (base64 + percent-encoded); `objectFit`/`objectPosition` crop math (pure Rust) + sampling; animated GIF first-frame only (via Skia decode); WebP decode (the `webp` feature); premultiplied-alpha correctness when compositing the 3D plugin's bitmap (`three_d_node.rs` — wrong alpha type = dark halos, documented in `docs/reference/dynamic-plugins.md`).
- **Difficulty:** Moderate. Decoding is well covered by the `image` crate **already used in this workspace** (`j2v-encoder`, CLI frame/icons commands — PNG/JPEG/WebP features on). Sampling kernels (Mitchell cubic vs Lanczos3) will differ slightly.
- **Candidates to evaluate:** `image` crate (already a workspace dep) for decode + resize; keep raw-RGBA wrapping trivial. Animated WebP/GIF multi-frame semantics need checking (today only the decoded still/first frame is used).
- **Parity risks:** color-profile handling (Skia honors embedded ICC loosely; `image` crate tags/ignores differently), CMYK JPEGs, 16-bit PNGs, gamma-correct downscaling.

### 4.E Video frames (`<video>` node)

- **Where:** `video.rs` (`VideoCache`, FFmpeg pipe decoding via `build_decode_prefix_args`, `-hwaccel` modes: software/d3d11va/vaapi/videotoolbox/cuda).
- **Skia APIs:** only the last step: `images::raster_from_data` wrapping decoded RGBA bytes into `Image` (`make_image_from_rgba`, `AlphaType::Premul` in `ImageInfo`), then generic `draw_image_rect` by callers.
- **Behavior at stake:** FFmpeg subprocess decoding, seeking, hwaccel selection — **none of that is Skia**. Only the RGBA→`Image` wrap is.
- **Difficulty:** Trivial (wrap = own image struct; see §4.D).
- **Parity risks:** none beyond §4.D. Note `VideoCache` is `Send+Sync`-asserted; replacement image type must stay shareable.

### 4.F SVG rendering (custom painter over `usvg`) + SMIL animation + SVG filters

**Important correction to the obvious assumption:** Skia's own SVG module (`sksvg`)
is **not used**. Parsing is 100% `usvg` (pure Rust); J2V hand-wrote the painter
that converts `usvg::Tree` nodes into Skia `Path`s/`Paint`s. So the question here
is only: *what paints the already-parsed tree?*

- **Where:** `svg.rs` (2,392 lines: `SvgCache`, `render_usvg_tree[_anim|_in_box[_anim]]`, `usvg_path_to_skia`, paint/clip/mask application), `svg_filter.rs` (fe\* filters), `svg_smil/{mod,eval,fast_path,motion,dom,timing,values}` (SMIL evaluation; only `fast_path.rs`+`motion.rs` touch Skia types), `svg_export.rs` (standalone `svg-to-png`), consumers: `icon_node.rs`, `cursor_node.rs`, `diagram_node.rs` (node icons), `presenter_node.rs` (tool art), `auto_size.rs` (intrinsic size), `target.rs` (nested-SVG sub-targets).
- **Skia APIs:** `PathBuilder` conversion from `usvg::tiny_skia_path::PathSegment`s (MoveTo/LineTo/QuadTo/CubicTo/Close), `Matrix` from `usvg::Transform` (`to_skia_matrix`), `Paint` fill/stroke with `PaintCap/PaintJoin`, `PathFillType::{Winding,EvenOdd}`, gradient shaders (`linear_gradient`, `radial_gradient`, `two_point_conical_gradient`, `TileMode` spread mapping), pattern tiles (rasterize tile to a `Surface`, `image_snapshot().to_shader(Repeat, Mitchell, matrix)`), clip paths (`clip_path`/`clip_rect` + dedicated clip-mask layer with `Color::BLACK` fill), masks (`save_layer` + `luma_color_filter` for luminance masks), blend modes (full Porter-Duff + separable list in `convert_blend_mode`), opacity/`save_layer` groups, `PathMeasure` for draw-on animation dash offsets, embedded raster images (PNG/JPEG/GIF/WebP via §4.D; nested SVG subtrees recurse), **SVG `<text>` is flattened to paths by usvg** (`text.flattened()` — glyphs come from usvg's `fontdb`, not Skia text; fontdb is seeded from bundled fonts + project-registered fonts via `register_svg_font_data`).
- **SVG filters (`svg_filter.rs`):** compiles `usvg::filter::Filter` chains into Skia `ImageFilter` graphs: `blur`, `offset`, `blend` (SrcOver/SrcIn/SrcOut/SrcATop/Xor), `arithmetic`, `merge`, `compose`, `crop`, `color_filter` (matrix, `table_argb` lookup tables, sRGB↔linear gamma via `ColorSpace`), `dilate/erode`, `matrix_convolution`, `displacement_map`, `tile`, `flood` (shader), `turbulence/fractal_noise` (procedural `shaders::fractal_noise/turbulence`), `image` (`PictureRecorder`→`Picture`→`image_filters::picture`), `distant/point/spot_lit_diffuse|specular`, `drop_shadow`. Filter regions/crops map to `TileMode::Decal`.
- **SMIL:** Tier-1 fast path (`fast_path.rs`) evaluates per-node overrides onto a single `usvg::Tree` and paints with composed `Matrix`es (`use skia_safe::{Color4f, Matrix, Rect}`); `motion.rs` compiles `animateMotion` tracks into LUTs using `PathMeasure` (`get_position/get_tangent` equivalents) for rotate modes.
- **Behavior at stake:** every `<svg>` node, `<icon>`, cursor art (Bibata SVGs recolored at runtime), diagram icons, presenter tools, `j2v svg-to-png` + MCP `preview_svg`, SMIL `animate/animateTransform/set/animateMotion`, draw/reveal/highlight/dim SVG animation attrs (paint-only, no re-layout — a stated invariant in `docs/reference/frame-dynamics.md`).
- **Difficulty:** Static SVG painting: **Moderate** — the tree walker is the work, and it already exists; only the final `Path/Paint/Canvas` calls move. `tiny-skia` + `kurbo` map almost 1:1 (usvg already emits `tiny_skia_path` segments — today converted *into* Skia paths). SVG **filters: Hard** — `ImageFilter` graph semantics (compositing, crops, turbulence, lighting) must be reimplemented as image passes; no pure-Rust filter-graph crate with parity is in the tree today. Patterns (tile surfaces) and masks are Moderate.
- **Candidates to evaluate:** `resvg` (the sibling crate of `usvg`; renders trees via `tiny-skia` — but would replace the custom painter wholesale, losing SMIL/fast-path/draw-on hooks unless re-plumbed), or keep the custom painter shape and retarget its calls to `tiny-skia`/`kurbo`. Filters likely need a hand-written pass pipeline over RGBA buffers.
- **Parity risks:** stroke dash/linecap rendering, gradient spread edge cases, mask/clip layer ordering, filter-region clipping, turbulence seeds. (usvg parsing itself is unchanged either way — a big de-risk.)

### 4.G Lottie animation (Skottie)

- **Where:** `lottie_node.rs` (`LottieCache`, `render_lottie_node`), dispatched from `painter.rs` for tags `lottie`/`skottie`; layout intrinsic size 300×300 default in `layout_bridge.rs`/`table_node.rs`.
- **Skia APIs:** `skottie::Animation::from_str(json)`, `anim.seek_frame(frame)`, `anim.render(canvas, Some(rect))`, `anim.{in_point,out_point,fps,size}`. Sources: file path, http(s) URL, data-URI (base64/percent), or inline JSON in `content`.
- **Behavior at stake:** full Bodymovin feature set as implemented by Skottie (shape/trim/keyframe easing, masks, mattes, expressions subset, images/glyphs in assets); loop/speed/`objectFit` handling is J2V-side frame math (`seek_frame(in_point + elapsed*fps)`), fallback placeholder card on parse failure.
- **Threading flag:** `LottieCache` shares `Arc<Animation>` across parallel workers, and J2V calls `seek_frame` per render. Skia's `Animation` tolerates this (seek is const-correct via internal state in the C++ binding); a replacement must either support concurrent seeks or serialize/cache per seek-time — verify before committing (correctness *and* the byte-identical-parallel invariant).
- **Difficulty:** **Blocker-class.** There is no mature pure-Rust Lottie renderer in the current tree (`velato`/`lottie` crates exist in the ecosystem but are not present here; feature parity with Skottie — especially expressions, mattes, and text layers — must be spiked).
- **Parity risks:** expression-heavy files, tracked mattes, image assets inside Lottie JSON, glyph/text layers (would route through §4.C), performance on shape-heavy files (Skottie is highly optimized).

### 4.H Custom GLSL shaders → SkSL `RuntimeEffect` (Shadertoy, GL-Transitions, transition shaders)

- **Where:** `shader_pipeline.rs` (GLSL→SkSL transpilation, uniform marshalling, `ShaderCache`, GL-Transitions library), `shader_node.rs` (`<shader>` node: Shadertoy `mainImage` wrapping, `iChannel0..3` image uniforms, WebGL GLSL), reused by `transition_blend.rs` (`TransitionKind::Shader` preset), and `gpu_vk.rs` (GPU YUV-readback SkSL, §4.K).
- **Skia APIs:** `RuntimeEffect::make_for_shader(sksl, None)`, `RuntimeShaderBuilder` (`set_uniform_float/int`), `effect.make_shader(uniform_data, children, None)` with child image shaders (`uniform shader child; child.eval(uv)`), `RuntimeEffect::uniforms()` introspection (`UniformType`), `ChildPtr` (GPU path). `SendableEffect` is an `unsafe impl Send/Sync` wrapper — SkSL effects are immutable/thread-safe in Skia; a replacement must offer the same shareability (asserted by `sendcheck.rs`).
- **Behavior at stake:** arbitrary user GLSL fragment shaders (Shadertoy format and raw WebGL-style), the bundled GL-Transitions set (with `from`/`to` image children + `progress/ratio/iResolution` uniforms), custom transition GLSL in project JSON, uniform typing rules (float/vec2-4/int/colors-from-hex/arrays), transparent-fallback shader on compile failure.
- **Difficulty:** **Blocker-class — the hardest single item.** SkSL has no pure-Rust equivalent. Options are all rewrites: (a) transpile GLSL→WGSL (`naga` is already in the tree via the preview app's patches / `wgpu`) and run on a GPU backend — but J2V's CPU raster workers then need a GPU readback per shader node, breaking the parallel-CPU model; (b) transpile GLSL→CPU Rust closures per shader (huge, unsafe surface); (c) reimplement the curated GL-Transitions + common Shadertoy patterns as built-in CPU effects and drop arbitrary-GLSL support (feature cut, needs product sign-off).
- **Parity risks:** precision differences, `texture()` channel semantics, any shader using SkSL-only constructs after transpilation. **This feature alone can veto a pure-CPU replacement.**

### 4.I CSS filters, backdrop-filter, masks, and blend modes (image-filter graphs)

- **Where:** `filters.rs` (`parse_filter_chain`, `to_skia_blend_mode`), `painter.rs` (element `filter` via `save_layer` + backdrop layer), `shapes.rs` (box-shadow via `drop_shadow_only`), `mask.rs` (`mask-image` gradients + `BlendMode::DstIn` + luminance `ColorMatrix`), `text.rs` (text shadows), `transition_blend.rs` (feather `MaskFilter::blur`).
- **Skia APIs:** `ImageFilter` composition: `image_filters::{blur, color_filter, drop_shadow, drop_shadow_only, crop, compose, ...}`, `color_filters::{matrix_row_major, matrix, blend, linear_to_srgb_gamma, srgb_to_linear_gamma, table_argb}`, `BlendMode` (all CSS `mix-blend-mode` values → SrcOver/Multiply/Screen/Overlay/Darken/Lighten/ColorDodge/ColorBurn/HardLight/SoftLight/Difference/Exclusion/Hue/Saturation/Color/Luminosity), `SaveLayerRec::{bounds, backdrop, paint}` for `backdrop-filter`, `MaskFilter::blur(BlurStyle::Normal, sigma)`.
- **Behavior at stake:** CSS `filter:` chains (blur/brightness/contrast/grayscale/invert/saturate/sepia/hue-rotate/drop-shadow) with per-thread chain cache; `backdrop-filter` blur/color effects over already-painted content; box-shadow rendering (three-pass box blur in Skia; J2V caches blurred shadow images thread-locally in `shapes.rs` — the cache *idea* survives a swap, the filter doesn't); CSS masks (alpha/luminance) over isolated layers; `mix-blend-mode` on elements and backgrounds.
- **Difficulty:** Hard. Blur/color-matrix/drop-shadow map to hand-written passes (Moderate each); correct `save_layer`-with-backdrop + isolation-group semantics (paint only within group, blend with backdrop, clip to bounds) is the fiddly part. `tiny-skia` has no filters at all — everything here is new code (or revisit §4.F's filter pipeline and share it).
- **Parity risks:** blur sigma→radius conventions (CSS px vs Skia sigma), edge bleed/clamping at filter bounds (`filter_overflow_px` padding), rounded-rect shadow shapes, premultiplied filter math.

### 4.J Gradients and procedural patterns

- **Where:** `gradient.rs` (`parse_linear_gradient`, conic/sweep, `create_gradient_shader`), callers: `background.rs`, `shapes.rs` (box decoration), `text.rs` (gradient text), `chart_node.rs`, `waveform_node.rs`, `progress_node.rs`, `camera_node.rs` (vignette radial), `transition_blend.rs` (wipe/brush gradients), `mask.rs` (mask gradients).
- **Skia APIs:** `gradient::shaders::{linear_gradient, radial_gradient, sweep_gradient}` with `GradientInfo { colors, color_space: ColorSpace::new_srgb(), stops, TileMode::{Clamp,Mirror,Repeat} }`, applied via `paint.set_shader`. Procedural background textures (`pattern:grid/dots/…` in `background.rs`) are rasterized once onto small `Surface`s and tiled with `draw_image`.
- **Behavior at stake:** CSS `linear-gradient` (angle/corner keywords, stop fixups), `radial-gradient`, conic via sweep, repeating variants; gradient text/backgrounds/charts/waveforms; sRGB stop interpolation.
- **Difficulty:** Moderate. Gradient fill can be done per-span/per-pixel on CPU (or with path fills + clip) — needs care for diagonal gradients under transforms (shader local matrix vs device space).
- **Candidates to evaluate:** hand-rolled CPU gradient in the canvas layer; `tiny-skia` has `LinearGradient/RadialGradient` paint support in newer versions — verify API/exact stop semantics by spike.
- **Parity risks:** interpolation color space (sRGB vs linear — Skia here is sRGB), stop clamping/fixup order, sweep start-angle conventions.

### 4.K GPU rasterization (Vulkan / Ganesh) — optional feature

- **Where:** `gpu_vk.rs` (435 lines, behind `gpu-vulkan` Cargo feature), `context.rs` (`RenderSurfaceMode::GpuVulkan`, `new_gpu`, `probe_gpu_support`), `parallel.rs` (single dedicated GPU worker when enabled), CLI `--gpu`/`J2V_GPU=1`.
- **Skia APIs:** `gpu::DirectContext` via `gpu::direct_contexts::make_vulkan(backend, None)`, `ash` Vulkan instance/device/queue owned by J2V, `surfaces::render_target` render targets + scratch pairs, `flush_and_submit/abandon` lifetime ordering (surfaces must drop before `DirectContext` before `VkDevice`), GPU YUV readback via a SkSL `RuntimeEffect` sampling the surface as a child shader (`GPU_YUV_SKSL` in `gpu_vk.rs`), `ColorType::{RGBA8888,BGRA8888}` readback.
- **Behavior at stake:** opt-in hardware rasterization on a headless Vulkan device (software drivers like SwiftShader/llvmpipe explicitly rejected), single-threaded GPU pipeline with CPU fallback + warning on any failure, GPU-side RGB→YUV conversion avoiding CPU readback conversion.
- **Difficulty:** Hard *as a feature*, but it is **separable**: nothing else requires it. A replacement can drop Ganesh and either (a) drop GPU 2D raster entirely (keep CPU; `j2v-3d` plugin already does its own WGPU rendering into a bitmap), or (b) re-implement on `wgpu` (already used by `j2v-3d` and the preview app) — a large project either way.
- **Parity risks:** driver differences already exist (this path is best-effort today); main risk is scope, not pixels.

### 4.L Path utilities: dash effects, arc-length measurement, pictures

- **Where:** `borders.rs` (dashed/dotted borders/outlines), `diagram_node.rs` (dashed edges), `inspect.rs` (dashed safe-area guides), `math_node.rs` (dashed construction lines), `svg.rs` + `svg_smil/motion.rs` (draw-on via `PathMeasure`), `math_node.rs` + `svg_filter.rs` (picture recording).
- **Skia APIs:** `PathEffect::make_dash(intervals, phase)` via `paint.set_path_effect`, `PathMeasure::new(path, rescale)` + segment length/position/tangent queries, `PictureRecorder` → `Picture` (`math_node.rs` caches each settled equation as a `Picture` and replays it per frame; `svg_filter.rs` records SVG filter `feImage` subtrees).
- **Behavior at stake:** dashed strokes everywhere (border styles, diagram edges, inspector guides); stroke-draw reveals (`drawProgress` on SVG paths, presenter ink, diagram edge sweeps, SMIL `animateMotion` along paths); math equation caching (record once at prewarm, blit forever — part of the "no scripting/HarfBuzz in workers" invariant).
- **Difficulty:** Moderate. Dash/motion = geometry J2V already half-owns (`kurbo` has arc-length/point queries; dash subdivision is simple). Picture caching = replace with cached raster image (memory ↑, simplicity ↑) or a recorded command list in the new backend.
- **Parity risks:** dash phase alignment at path joins/corners (visible in borders), `PathMeasure` rescale semantics for draw-on.

### 4.M Color types and color-space handling

- **Where:** pervasive (`Color4f` in nearly every renderer signature, e.g. `TextRenderParams.color`, `parse_css_color`), `gradient.rs`/`svg_filter.rs` (`ColorSpace::new_srgb()`, sRGB↔linear gamma conversions), `context.rs` (Premul/Unpremul readback), `mask.rs`/`transition_blend.rs` (`ColorMatrix` luma).
- **Skia APIs:** `Color` (packed ARGB), `Color4f` (float RGBA), `ColorSpace`, `ColorMatrix`, alpha-type conversions at surface readback.
- **Behavior at stake:** CSS colors are parsed to float `Color4f` in `j2v-types` (oklab/oklch/display-p3/color-mix clamped to sRGB — documented hue-shift caveat for out-of-gamut P3), then handed to Skia shades. Premultiplied storage internally; straight-alpha at `extract_pixels`; premultiplied variants (`extract_pixels_premul[_scaled]`) exist as public API for GPU compositors but had no in-workspace caller at audit time (live preview and the parallel renderer both use the straight-alpha/YUV extracts).
- **Difficulty:** Trivial–Moderate (own `Color4f` type already exists in `j2v-types::values::Color`; the work is disciplined premultiply/round-tripping, not algorithms).
- **Parity risks:** off-by-one channel rounding compounding across filter passes; P3-originated colors.

### 4.N Scene transitions and compositing

- **Where:** `transition_blend.rs` (1,525 lines; pure layout math in `j2v-animation::transition`), `renderer.rs` (snapshot A/B into scratch surfaces, then blend), `context.rs` (`scratch_pair`).
- **Skia APIs:** offscreen `Surface` snapshots + `draw_image`/`draw_image_rect`, `save_layer` masking with `BlendMode::DstIn`, `MaskFilter::blur` feathering, gradient `Shader`s (wipes/brush/liquid), `color_filters::matrix` (glitch channel ops), and `RuntimeEffect` for the `Shader` preset (§4.H). Presets: Cut, Fade/Dissolve, FadeToBlack, Slide×4, ZoomIn/Out, Wipe×4, DiagonalWipe, Blinds, Pixelate, PaintBrush, LiquidDrops/Streaks, Glitch/GlitchReveal, PageTurn, InkDrop, BlockReveal, Morph (shared-element), Shader.
- **Behavior at stake:** all scene-cut visuals; seeded deterministic noise (same frame ⇒ same pixels regardless of worker); morph rect/radius interpolation (pure math, already Skia-free).
- **Difficulty:** Moderate for the snapshot/clip/gradient presets (generic canvas ops); Hard only via the `Shader` preset (§4.H).
- **Parity risks:** page-turn perspective math is J2V's own (safe); brush/liquid mask feathering (blur) ties to §4.I.

### 4.O Specialized node renderers (generic canvas + text/SVG reuse)

These files mostly need §4.A/§4.B (+ text/SVG), listed so nothing is missed. Unique Skia needs are flagged; everything else is `Canvas`/`Paint`/`draw_*` + `create_paragraph`:

| Node / feature | File | Unique Skia dependency beyond §4.B |
| :--- | :--- | :--- |
| `<chart>` / `<kpi>` | `chart_node.rs` | Inline linear-gradient shaders; axis/grid lines |
| `<code>` + morph | `code_node.rs`, `code_morph.rs` | Single-run paragraph measurement for token widths (`max_intrinsic_width`), `get_rects_for_range` for token highlight boxes; syntax highlighting itself is `lumis` (pure Rust) |
| `<terminal>` (asciinema cast) | `terminal_node.rs` | Per-char `draw_str` + `FontMgr::match_family_style_character` fallback (§4.C.3); VT emulation pure |
| `<diagram>`/`<flow>` | `diagram_node.rs` | Dashed edges (§4.L), `save_layer` step reveals, embedded SVG icons (§4.F), text labels |
| `<presenter>` | `presenter_node.rs`, `target.rs` | Ink strokes (`Path`+`PathMeasure`-style prefixes), SVG tool art (§4.F), `#id:text(...)` hit rects (§4.C.2) |
| `<cursor>` | `cursor_node.rs` | Recolored Bibata SVG via usvg painter (§4.F), badge text |
| `<callout>` | `callout_node.rs` | Leader line/dot/bubble + measured label text |
| `<captions>` | `captions_node.rs` | Karaoke word rects/highlight via §4.C.2; SRT/VTT parsing pure |
| `<counter>` | `counter_node.rs` | Measured animated-number text only |
| `<ticker>` | `ticker_node.rs` | Period from `max_intrinsic_width`; repeated paragraph paints |
| `<particles>` | `particles_node.rs` | Generic `draw_circle/rect` under rotate/translate; PRNG pure |
| `<waveform>` | `waveform_node.rs` | Linear/radial gradient shaders (§4.J); PCM math pure (`j2v-audio`) |
| `<progress>` | `progress_node.rs` | Linear-gradient fill shader; arcs/segments generic |
| `<qrcode>` | `qrcode_node.rs` | Generic rounded-rect/path fills only; matrix from `qrcode-generator` (pure) |
| `<compare>` | `compare_node.rs` | `clip_rect` half-layer compositing; chrome generic |
| `<camera>` overlays | `camera_node.rs` | Vignette radial-gradient shader; letterbox rects generic |
| `<math>` | `math_node.rs` | `PictureRecorder` cache (§4.L), per-glyph `draw_str` via plugin typefaces (§4.C.3), `GlyphId` lookup; DisplayList math pure (RaTeX plugin) |
| `<3d>` | `three_d_node.rs` | Bitmap blit of plugin-rendered RGBA (premul care, §4.D), placeholder `draw_str` labels; WGPU rendering lives in `j2v-3d` plugin (not Skia) |
| `<shader>` | `shader_node.rs` | §4.H entirely |
| `<table>` | `table_node.rs` | §4.C.2 measurement (line metrics → row heights, auto column widths) + §4.B borders/clips; layout algorithm pure |
| `<svg>`/`<icon>` | `svg.rs`, `icon_node.rs` | §4.F |
| Inspect overlay / filmstrip / icon sheet | `inspect.rs`, `filmstrip.rs`, `icon_sheet.rs` | Dashed guides (§4.L); filmstrip/icon-sheet: `FontMgr` mono `draw_str` (§4.C.3), Mitchell downscale + **PNG encode via Skia** (§4.Q); filmstrip used by `j2v strip` |

### 4.P Animation evaluation inside the painter (not a Skia feature — but coupled)

- **Where:** `painter.rs` (`eval_node_anim[_with_keyframes]`, CSS `@keyframes` evaluation, `evaluate_css_transform_opacity_with_base` + per-thread spec cache), `j2v-animation` (easings/springs — pure).
- **Clarification:** easing/transform math is already pure Rust. Skia's role is only applying the resulting `Matrix`/opacity/clips. The zero-allocation hot-loop invariant (borrowed `&node.attrs`, no clones) is a *performance contract a replacement backend must preserve* — rasterizer call overhead per node matters at 60 fps × hundreds of nodes.
- **Difficulty:** Trivial as a swap item; include in perf spikes.

### 4.Q Raster image encoding (PNG out)

- **Where:** `svg_export.rs` (`render_svg_to_png`), `filmstrip.rs` (`compose_contact_sheet` → PNG), `icon_sheet.rs` (`render_icon_sheet` → PNG).
- **Skia APIs:** `surface.image_snapshot().encode(None, EncodedImageFormat::PNG, 100)`.
- **Behavior at stake:** `j2v svg-to-png`, `j2v strip`, `j2v icons sheet`, MCP `preview_svg`/`preview_icons` image blocks.
- **Difficulty:** Trivial. The `image` crate (workspace dep, PNG feature on) already encodes/decodes in `j2v-encoder` and CLI commands.
- **Parity risks:** none material (PNG is lossless; bytes may differ, pixels must not).

### 4.R Build-system and platform coupling (often forgotten)

- **Where:** `.cargo/config.toml` (LibClang path), `Dockerfile` (clang/ninja/fontconfig/freetype/GL libs, `SKIA_NINJA_JOBS`), `AGENTS.md` (Windows `MAX_PATH` + `CARGO_TARGET_DIR=C:\rust\target` workaround for Skia C++ builds), `.github`/CI if present, release packaging (hidden Windows console, asset bundling unaffected).
- **Behavior at stake:** cold build time and toolchain prerequisites (LLVM/clang + ninja on every contributor machine and CI runner); binary size (Skia is a large static C++ lib; `tiny-skia`-class stacks are far smaller); cross-compile story.
- **Difficulty:** Trivial–Moderate (removing is easy; verifying every CI/Docker path after removal is the work).
- **Note:** `apps/j2v-preview` already builds a full native GUI (`rune`/`wgpu`/`parley_engine`) without linking Skia itself — proof the workspace can ship Skia-free binaries alongside.

---

## 5. What does NOT depend on Skia (already native — reusable as-is)

These stay untouched by any backend swap; several are the replacement building blocks:

| Area | Crate / files |
| :--- | :--- |
| Project AST, CSS cascade/units, validators | `j2v-types` (no Skia types except doc comments) |
| Timeline DAG, narration/word-sync | `j2v-timeline` |
| Layout (Taffy Flex/Grid) | `j2v-layout` + `j2v-render/src/layout_bridge.rs` glue (glue calls §4.C.2 for text intrinsics only) |
| Animation math (easing, springs, Oklab lerp) | `j2v-animation` (one doc-comment mention of Skia) |
| CSS compilation (`lightningcss`) | `j2v-css` |
| Templates, Rhai baking | `j2v-template` (doc comments only) |
| Audio decode/mix/TTS | `j2v-audio`, `j2v-agent-script` |
| Encoding (FFmpeg pipe, contact-sheet overlay via `image` crate) | `j2v-encoder` |
| YUV conversion | `j2v-render/src/yuv.rs` — pure Rust; only the *source pixels* come from Skia surfaces |
| SVG parsing + SMIL evaluation + `<text>` flattening | `usvg`/`fontdb` (already pure Rust; the painter target is the only Skia part) |
| Syntax highlighting | `lumis` (pure Rust) |
| QR matrix generation | `qrcode-generator` (pure) |
| Image decode/resize/encode in CLI+encoder paths | `image` crate (already a workspace dependency: png/jpeg/webp) |
| 3D rendering | `j2v-3d` plugin (WGPU/Kiss3d — returns RGBA bytes; host-side Skia use is only the premul blit) |
| Math typesetting | `j2v-math` plugin via RaTeX (returns DisplayList JSON + font bytes; host-side Skia use is picture/draw_str) |
| Diagnostics, overflow checks, auto-size | `overflow.rs`, `layout_audit.rs`, `auto_size.rs` — Skia-free except they call `create_paragraph` / `parse_svg_str` |

---

## 6. Indirect Skia dependents inside `j2v-render` (no direct `skia_safe` import)

These files compile without Skia types but break if the APIs they call change:

| File | Depends on |
| :--- | :--- |
| `parallel.rs` | `RenderContext`, `extract_*`, `ParagraphCache` sharing model |
| `svg_smil/mod.rs`, `eval.rs`, `dom.rs`, `timing.rs`, `values.rs` | `svg.rs` painter + `usvg` trees (SMIL DOM/eval is pure) |
| `yuv.rs` | Pixel buffers from `context.rs` (`peek_pixels` color-type branch lives in `context.rs`) |
| `math_plugin.rs`, `three_d_plugin.rs` | Plugin byte buffers → `fonts.rs` registration / `three_d_node.rs` blit |
| `overflow.rs`, `auto_size.rs`, `layout_audit.rs` | `create_paragraph` metrics; `auto_size` also `parse_svg_str` |
| `lib.rs` re-exports | Public API surface consumed by CLI/live-core (§2) |

---

## 7. Appendix: every file that directly references `skia_safe`

57 files under `crates/j2v-render/src/` + 2 test files directly reference `skia_safe`
(three further files — `parallel.rs`, `auto_size.rs`, `yuv.rs` — are included below
marked *Indirect* because they depend on Skia only via the APIs in §6).
Grouped by §4 category; "APIs" summarizes the dominant Skia surface per file (see §4).

### Core, surfaces, dispatch

| File | Lines | Main Skia APIs |
| :--- | :--- | :--- |
| `context.rs` | 473 | `Surface`, `surfaces::raster_n32_premul`, `ImageInfo/ColorType/AlphaType`, `read_pixels/peek_pixels`, scaled extract, GPU mode (§4.A, §4.K) |
| `renderer.rs` | 1,687 | `Canvas` save/scale/clip, background `draw_color`, overlay compositing, transition scratch blits |
| `painter.rs` | 2,554 | Node dispatch: `Canvas` save/restore/clip/`save_layer`(backdrop), `M44` 3D transforms, `PaintStyle`, blur image-filters, `PathBuilder` (§4.B, §4.I, §4.P) |
| `parallel.rs` | 448 | *Indirect* — `RenderContext` per worker, `extract_*` formats (§2, §6) |

### Text and fonts (§4.C)

| File | Lines | Main Skia APIs |
| :--- | :--- | :--- |
| `text.rs` | 3,509 | `ParagraphBuilder/Paragraph/TextStyle/ParagraphStyle`, placeholders, `get_rects_for_range`, `get_line_metrics`, intrinsic widths, `FontStyle/Weight/Slant`, foreground `Shader`, stroke `Paint` |
| `fonts.rs` | 911 | `FontCollection`, `TypefaceFontProvider`, `FontMgr`, `Data`, `font_lock()` |
| `asset_fonts.rs` | 167 | `TypefaceFontProvider::register_typeface`, `FontMgr`, `Data::from_filename` |
| `layout_bridge.rs` | 1,165 | `TextAlign` mapping; paragraph intrinsic metrics → Taffy |
| `layout_audit.rs` | 657 | `create_paragraph` measurements (contrast/overlap audits) |
| `target.rs` | 1,314 | `get_rects_for_range` hit rects for `#id:text(..)`, `Rect` (§4.C.2) |

### Images, video, backgrounds (§4.D, §4.E)

| File | Lines | Main Skia APIs |
| :--- | :--- | :--- |
| `assets.rs` | 157 | `Image::from_encoded(Data)`, `make_raster_image` |
| `image_node.rs` | 150 | `draw_image_rect` + `SrcRectConstraint::Strict` |
| `background.rs` | 1,020 | `draw_image[_rect]` tiling/crops, procedural-pattern raster surfaces, `clip_rrect` |
| `video.rs` | 911 | `images::raster_from_data` RGBA wrap (`ImageInfo`, `Data`/`ISize`) |

### SVG, icons, SMIL (§4.F)

| File | Lines | Main Skia APIs |
| :--- | :--- | :--- |
| `svg.rs` | 2,392 | `usvg`→`Path` conversion, `Matrix`, gradient/pattern shaders, tile `Surface`+`to_shader`, clips, luminance masks, `save_layer` groups, `PathMeasure`, blend modes |
| `svg_filter.rs` | 514 | Full `ImageFilter` graph (§4.F list), `PictureRecorder`, turbulence/lighting shaders, gamma `ColorSpace` |
| `svg_smil/fast_path.rs` | 1,089 | `Matrix/Rect/Color4f` override painting over one `usvg::Tree` |
| `svg_smil/motion.rs` | 618 | `Path`/`PathMeasure` motion LUTs |
| `svg_smil/tests.rs` | 1,630 | Test surfaces/`ImageInfo` pixel probes |
| `svg_export.rs` | 481 | Raster surface + PNG `encode` (§4.Q) |
| `icon_node.rs` | 207 | `Rect/Color4f`; paints via `svg.rs` |
| `icon_sheet.rs` | 164 | `draw_str` labels, clip, PNG `encode` |
| `auto_size.rs` | 716 | *Indirect* — `parse_svg_str` intrinsic sizes (§6) |

### Lottie (§4.G)

| File | Lines | Main Skia APIs |
| :--- | :--- | :--- |
| `lottie_node.rs` | 266 | `skottie::Animation::{from_str, seek_frame, render, in/out_point, fps, size}`, `clip_rect` |

### Shaders (§4.H)

| File | Lines | Main Skia APIs |
| :--- | :--- | :--- |
| `shader_pipeline.rs` | 986 | `RuntimeEffect::make_for_shader`, `RuntimeShaderBuilder` uniforms, `SendableEffect` |
| `shader_node.rs` | 297 | `effect.make_shader(...)` with image children, `shaders::color` fallback |

### Filters, masks, gradients, shadows, borders (§4.I, §4.J, §4.L)

| File | Lines | Main Skia APIs |
| :--- | :--- | :--- |
| `filters.rs` | 353 | `ImageFilter` chains, `color_filters::matrix_row_major`, `BlendMode` (§4.I) |
| `gradient.rs` | 568 | `gradient::shaders::{linear,radial,sweep}`, `TileMode`, `ColorSpace` |
| `shapes.rs` | 881 | `drop_shadow_only` filters + thread-local blurred-shadow `Surface` cache, `Image` blits |
| `borders.rs` | 896 | `PathEffect` dashing, `RRect` wedges, `clip_rrect/path` |
| `clip_path.rs` | 374 | `Path/PathBuilder/PathFillType/RRect` from CSS clip-path |
| `mask.rs` | 148 | `BlendMode::DstIn`, `ColorMatrix` luma `color_filters::matrix`, gradient mask shader |
| `nodes.rs` | 29 | `draw_rrect` box helper |

### Transitions and GPU (§4.N, §4.K)

| File | Lines | Main Skia APIs |
| :--- | :--- | :--- |
| `transition_blend.rs` | 1,525 | Scratch `Surface`s, `save_layer`+`DstIn` masks, `MaskFilter::blur`, gradient shaders, `color_filters::matrix`, `RuntimeEffect` shader preset |
| `gpu_vk.rs` | 435 | `gpu::DirectContext` (Vulkan/Ganesh), render targets, `RuntimeEffect` YUV readback (§4.K) |

### Node renderers (§4.O)

| File | Lines | Dominant Skia APIs |
| :--- | :--- | :--- |
| `chart_node.rs` | 956 | gradient shaders, `draw_path/line/rrect/circle`, labels via paragraph |
| `code_node.rs` | 2,245 | Paragraphs per line, `get_rects_for_range` highlights, `save_layer`, rounded clips |
| `code_morph.rs` | 493 | Paragraph measurement (`max_intrinsic_width`), `Color4f` lerps |
| `terminal_node.rs` | 1,719 | `Font/Typeface/FontMgr` per-char fallback, `draw_str`, `clip_rrect/rect` |
| `diagram_node.rs` | 3,728 | `draw_rrect/path/line`, dashed `PathEffect`s, `save_layer`, SVG icons, labels |
| `presenter_node.rs` | 2,525 | Ink `Path`s/`Paint`s, SVG tools, target text |
| `cursor_node.rs` | 1,311 | SVG painter (§4.F), badge `draw_rrect`/text |
| `callout_node.rs` | 503 | `draw_circle/line/rrect`, label paragraphs |
| `captions_node.rs` | 1,347 | Pill `draw_rrect`, karaoke word paragraphs/rects |
| `counter_node.rs` | 682 | Animated-number paragraphs (`TextAlign` mapping) |
| `ticker_node.rs` | 417 | `max_intrinsic_width` period, clipped repeated paints |
| `particles_node.rs` | 584 | `draw_circle/rrect` under translate/rotate |
| `waveform_node.rs` | 717 | Linear/radial gradient shaders, stroked `Path`s |
| `progress_node.rs` | 756 | Gradient shader fill, arcs/`draw_rrect/circle`, labels |
| `qrcode_node.rs` | 800 | `draw_path/rrect/circle` module shapes (generic) |
| `compare_node.rs` | 554 | `clip_rect` wipe, handle/labels |
| `camera_node.rs` | 739 | Radial vignette shader, letterbox `draw_rect/line` |
| `math_node.rs` | 2,202 | `PictureRecorder→Picture`, `draw_str`+`Font/Typeface` (KaTeX), glyph `Path`s, dash effects, clips |
| `three_d_node.rs` | 335 | Premul plugin `Image` blit `draw_image_rect`, `draw_str` labels, `clip_rrect` |
| `table_node.rs` | 3,621 | Paragraph metrics/line-metrics, `save_layer` cell clipping, borders |
| `annotate.rs` | 1,507 | Wavy/circle/bracket annotation `Path`s from measured text rects |

### Overlays, contact sheets, filmstrip (§4.O, §4.Q)

| File | Lines | Main Skia APIs |
| :--- | :--- | :--- |
| `inspect.rs` | 575 | Dashed guides (`PathEffect`), `draw_rect/line/circle`, HUD paragraphs |
| `filmstrip.rs` | 415 | `FontMgr` mono `draw_str`, `images::raster_from_data`, Mitchell-cubic downscale, PNG `encode` |
| `yuv.rs` | 1,023 | *Indirect* — pure conversion; pixels arrive via `context.rs` (§6) |

### Tests directly touching Skia

| File | Skia use |
| :--- | :--- |
| `crates/j2v-render/tests/css_animation_render.rs` | `ImageInfo/ColorType/AlphaType` readback probes |
| `crates/j2v-render/tests/icon_render.rs` | Raster surface + `Color` pixel assertions |
| `crates/j2v-render/tests/parallel_render.rs` | Indirect (public API) — byte-identical 1 vs 4 thread invariant lives here |
| `crates/j2v-render/tests/sendcheck.rs` | Indirect — `Send+Sync` cache assertions (§2) |

(In-crate `#[cfg(test)]` modules also build `surfaces::raster_n32_premul` +
`ImageInfo` pixel probes throughout `svg.rs`, `text.rs`, `painter.rs` tests, etc.
— they are part of the file entries above, not separate files.)

---

## 8. Evaluation checklist (use this to decide)

Score each block item before committing to a replacement. Suggested spike order
is cheapest/most-revealing first; §4.H and §4.G are go/no-go items — spike them
**before** any large rewrite.

1. **Text stack parity (§4.C)** — Spike: shape the corpus in `examples/text-showcase-test.json` (BiDi Arabic, CJK, emoji ZWJ, variable fonts, sub/superscripts, line-clamp, justified) with `parley`/`cosmic-text`/custom and diff: line breaks, `longest_line`/intrinsic widths, line metrics, per-cluster rects. Gate: Taffy layouts built on the new metrics must match golden bounds within tolerance; tables must not reflow.
2. **Font discovery parity (§4.C.1)** — Per-OS fallback: generic families, per-character fallback (terminal Powerline glyphs), bundled-family registration, Google-Fonts cache files. Gate: no tofu regressions on the three OSes.
3. **Raster core (§4.A/§4.B)** — Spike `tiny-skia` (already in tree): rounded-rect AA, clip AA, transforms incl. `M44` perspective, blend modes. Gate: golden-frame pixel diffs within AA tolerance on `painter` test scenes; measure per-node call overhead vs Skia.
4. **SVG painter retarget (§4.F static)** — Re-point `svg.rs` calls at the new canvas; keep `usvg` parsing. Gate: `svg_export`/`icon` test corpus pixel-parity; patterns/masks/clips included.
5. **SVG filters (§4.F filters) + CSS filters/backdrop (§4.I)** — Inventory which `fe*` primitives and CSS functions the example corpus actually exercises; spike blur/drop-shadow/compositing passes. Gate: filter-region clipping + sRGB/linear conversions match.
6. **Lottie (§4.G)** — Spike the candidate on the repo's Lottie corpus + expression/matte-heavy samples; check concurrent `seek_frame` story vs parallel workers. **Go/no-go.**
7. **Shaders (§4.H)** — Decide the product question first: arbitrary GLSL support required, or curated-effects-only? If arbitrary: spike GLSL→WGSL on `wgpu` including per-node GPU readback cost inside CPU workers. **Go/no-go.**
8. **GPU path (§4.K)** — Decide drop-vs-`wgpu` explicitly; confirm `--gpu` flag semantics. Independent of the CPU decision.
9. **Images/video (§4.D/§4.E) + PNG encode (§4.Q)** — `image` crate swap; check ICC/16-bit/animated cases + Mitchell-vs-Lanczos golden diffs.
10. **Transitions (§4.N), gradients (§4.J), dash/picture (§4.L), color (§4.M)** — mostly follow from 3+5; verify feather/mask blur and dash phase alignment visually.
11. **Threading/perf invariants** — `sendcheck.rs` equivalents for every cache (esp. paragraph cache, shader cache, lottie cache); `parallel_render.rs` byte-identical gate; `font_lock` replacement story; shadow-blur cache retained.
12. **Build/platforms (§4.R)** — Remove `.cargo/config.toml` LibClang pin, Dockerfile Skia deps, `MAX_PATH` workaround; verify Windows/Linux/macOS builds + Docker cold build time and binary size delta.

### Bottom line for the decision

- **Contained blast radius:** only `j2v-render` links Skia; CLI/live/preview/server already consume byte buffers. The swap is a one-crate backend rewrite, not a workspace rewrite.
- **Already de-risked:** SVG *parsing*/SMIL/text-flattening (usvg/fontdb), YUV conversion, layout, animation math, syntax highlighting, QR, audio, encoding — all pure Rust today.
- **Likely achievable:** surfaces/readback, generic 2D painting, gradients, images/video wrap, PNG encode, transitions (minus shader preset), static SVG painting, dash/measure utilities.
- **The hard core:** SkParagraph-grade text (§4.C), the SVG/CSS filter graphs (§4.F/§4.I), and font fallback parity — all doable with effort + golden-test budgeting, none trivial.
- **Potential vetoes:** arbitrary GLSL shaders via SkSL (§4.H) and full-fidelity Lottie (§4.G) have no known pure-Rust drop-in; each needs a spike and possibly a product-level feature decision before any commitment.
- **Optional by design:** GPU/Vulkan Ganesh (§4.K) can be dropped without affecting CPU rendering correctness.
- **Cleanup wins if feasible:** drop clang/ninja/fontconfig build deps, Windows `MAX_PATH` workaround, and a large C++ static dependency; `svg`/`gl`/`pdf`/`egl`/`wayland`/`x11` Skia features already look unused in Rust code (verify by building without them).

*Method note:* counts were produced by scripted grep over `*.rs`/`Cargo.toml`
(excluding `target/`, `vendor/`, `.git/`) at audit time. Re-run before acting —
file/line references in §7 are a snapshot.
