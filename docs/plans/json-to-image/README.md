# J2V JSON-to-Image Rendering — Master Plan

**Goal:** Add first-class **multi-image static rendering** to J2V (`images[]` projects) that reuses **98%+ of the existing engine** (all 292 CSS properties, 118 HTML/J2V tags, Taffy Flexbox/Grid layout, Skia painters, `styles`, `theme`, `variables`, `fonts`, `templates`, `overlays`, and `$ref` modularity) while skipping video-only overhead (FFmpeg, audio, TTS, forced alignment, and unnecessary frame baking).

---

## 1. Architectural Decisions

### 1.1 No Separate Crate — Zero-Copy Lowering in `j2v-types` + Shared-Cache Batch Rendering in `j2v-render`
- **Do NOT create a separate `j2v-image` crate or duplicate Skia painters.** A separate rendering AST would either drift from `j2v-css`/`j2v-layout`/`j2v-render` or still adapt back into `ResolvedProject`.
- **Zero-copy lowering (`ImageProject::into_single_frame_projects(self)`):** Moves each `ImageSpec`'s `Vec<Node>` by value into a standalone 1-scene `Project` (microseconds, zero node deep-clones). Each image gets its **own** `Project` so one JSON pack can freely mix dimensions (`1080×1080`, `1200×630`, `1080×1920`, `2400×1260`) and resolve `vw`/`vh`/`%`/`@media` against each image's exact canvas.
- **Where performance actually lives:**
  1. **Zero video-only work:** Never invoke FFmpeg, TTS synthesis, audio decoding, word-alignment, or (when `at` is omitted) `frame_baker`.
  2. **Shared caches across the entire image batch:** Load `FontRegistry`, `ImageCache`, `SvgCache`, `QrMatrixCache`, and `MathCache` **once** per project and reuse them across every image in `images[]` (with optional Rayon parallelism via `SharedFontRegistry` when rendering multi-image packs).
  3. **True HiDPI rasterization & native encoding:** Render directly at `(width * scale, height * scale)` via Skia `RenderContext::new_scaled` (widened up to `4.0x`, capped by `MAX_IMAGE_EXPORT_DIMENSION = 16_384` and `MAX_IMAGE_EXPORT_PIXELS = 64_000_000`) and encode PNG/JPEG/WebP with real `quality` (`1..=100`) using Skia's already-compiled `EncodedImageFormat` encoders (zero new crates in `Cargo.lock`).

### 1.2 Shared `templates/` Registry + Settled-by-Default & Optional `at` Sampling
- **Reuse existing `templates/` verbatim.** All 18 bundled templates (`iphone`, `laptop`, `browser`, `bento-grid`, `bento-card`, `scene-comparison-cards`, `scene-metric-monument`, `scene-split-explainer`, etc.) are already static load-time `{{ expr }}` trees with zero animation/timeline dependencies. Future image-focused templates (e.g. `social`, `posters`, `slides`, `thumbnails`) live in the same `templates/` directory so both video and image projects share one catalog.
- **Never default to frame `0` (`t = 0s`):** At `t = 0s`, stateful visual nodes (`chart`, `progress`, `counter`, `diagram`, `terminal`) paint at `0%` entrance progress.
  - **Default (`at` omitted — Pure Static / Settled Mode):** Strip entrance/exit animation fields (`animationIn`, `animationOut`, `animations`, `start`, `end`, `duration`, `triggerBy`), lower to a 1-scene `Project` with `duration: "60s"`, `fps: 1`, skip `frame_baker`, and sample at `t = 59.99s` (`enter_progress = 1.0`, `progress = 1.0`). Every chart, gauge, counter, diagram, and static template renders at **100% settled state** in a single shot.
  - **Explicit `"at"` on an image (Optional Motion-Freeze Mode):** Accepts `"1.5s"`, `"50%"`, `"45f"`, or `"500ms"` (plus optional `"fps"` defaulting to `30` and `"duration"` defaulting to `"5s"`). Preserves node animations, CSS `@keyframes`, SVG SMIL (`<animate*>`), Lottie, `={{ ... }}` expressions, and `onFrame` scripts — baking sequentially **only up to `target_frame`** (`max_frame_inclusive`) so authors can snapshot any exact moment of a dynamic or procedural template without rendering a video.

---

## 2. Image Project Schema Overview

Auto-detected by the presence of top-level `"images"` (mutually exclusive with `"scenes"`):

```json
{
  "version": "1.0",
  "meta": {
    "title": "Launch Visual Pack",
    "width": 1080,
    "height": 1080,
    "background": "#0f172a",
    "format": "png",
    "quality": 92,
    "scale": 1.0,
    "rootFontSize": 16,
    "rootColor": "#ffffff",
    "author": "ThinTake.in",
    "description": "Created using J2V"
  },
  "variables": { "accent": "#2563eb" },
  "fonts": [],
  "theme": {},
  "templates": {},
  "styles": [],
  "overlays": [],
  "images": [
    {
      "id": "instagram-square",
      "background": "#0f172a",
      "nodes": []
    },
    {
      "id": "og-banner",
      "width": 1200,
      "height": 630,
      "format": "webp",
      "quality": 90,
      "scale": 2.0,
      "output": "og-banner@2x.webp",
      "includeOverlays": true,
      "nodes": []
    },
    {
      "id": "orbit-hero",
      "width": 1600,
      "height": 900,
      "at": "1.2s",
      "duration": "4s",
      "fps": 30,
      "nodes": []
    },
    { "$ref": "images/slide-04.json", "id": "slide-04" }
  ]
}
```

### Root & Per-Image Fields
- **Allowed root fields (static mode):** `version`, `meta`, `variables`, `fonts`, `theme`, `templates`, `styles`, `overlays`, `images` (and optional `keyframes` only when an image uses `at`).
- **Disallowed / warned video-only root fields:** `scenes` (hard error if both `scenes` and `images` are present), `audio`, `tts`, `outro`, `autoSfx` (validator warning in image projects).
- **Per-image overrides (`ImageSpec`):**
  - `id: String` (required, unique, filesystem-safe slug or sanitized for default filename `<id>.<ext>`)
  - `width: Option<u32>` / `height: Option<u32>` (fallback to `meta.width` / `meta.height`, default `1080×1080` or `1920×1080` — use `1080×1080` default on `ImageMeta` when omitted)
  - `background: Option<String>` (color, gradient, or `"transparent"` for alpha PNG/WebP; fallback to `meta.background`)
  - `format: Option<ImageOutputFormat>` (`png` | `jpeg` | `webp`, fallback to `meta.format`, default `png`)
  - `quality: Option<u8>` (`1..=100`, fallback to `meta.quality`, default `92`)
  - `scale: Option<f32>` (`0.1..=4.0`, fallback to `meta.scale`, default `1.0`)
  - `output: Option<String>` (relative filename override inside output dir, validated via `join_contained`)
  - `includeOverlays: Option<bool>` (default `true`; lets specific cards opt out of project-level watermarks)
  - `at: Option<String>` (optional time/frame/percent selector; when omitted, renders settled static frame)
  - `duration: Option<String>` / `fps: Option<u32>` (optional motion clock parameters used only when `at` is set; defaults `"5s"` and `30`)
  - `nodes: Vec<Node>`

---

## 3. Phase Schedule (Execute Strictly in Order)

| Phase | Document | Scope | Primary Crates | Status |
| :--- | :--- | :--- | :--- | :---: |
| **Phase 1** | [`phase-1.md`](./phase-1.md) | Core `ImageProject` / `RawImageProject` / `ImageSpec` / `ImageItem` schema, `$ref` bundler & provenance, zero-copy `into_single_frame_projects`, `j2v-template` `"images"` expansion, static-mode validator, and `schema_spec("image")` | `j2v-types`, `j2v-template` | [x] |
| **Phase 2** | [`phase-2.md`](./phase-2.md) | Targeted `bake_resolved_project_up_to` (`max_frame_inclusive`), HiDPI `RenderContext::new_scaled` (`<= 4.0x` + pixel caps), Skia PNG/JPEG/WebP encoder with real `quality`, shared-cache batch renderer, `j2v images` CLI command, and auto-detect in `validate`/`render`/`bundle`/`split` | `j2v-template`, `j2v-render`, `j2v-cli` | [x] |
| **Phase 3** | [`phase-3.md`](./phase-3.md) | MCP `render_images` tool (local stdio + HTTP server), auto-detect in `validate_project` & `get_project_schema(section: "image")`, and `j2v-server` REST endpoint (`/api/projects/{id}/images` & `/api/images`) | `j2v-cli`, `j2v-server` | [x] |
| **Phase 4** | [`phase-4.md`](./phase-4.md) | Skia pixel regression tests (`image_project_conformance.rs`), reference & agent docs (`docs/reference/image-projects.md`, `docs/agent/image-projects.md`), `SKILL.md` / `skills/` sync, multi-size example (`examples/social-kit-images.json`), and full `scripts/selfcheck.sh` | `crates/j2v-render/tests/`, `docs/`, `skills/`, `examples/` | [x] |

---

## 4. Non-Negotiable Engine Invariants (Every Phase)

1. **Zero New External Crates (`Cargo.lock` Locked):**
   - Use already-locked `skia-safe` (with `webp` feature enabled), `image = "0.25"`, `serde`, `serde_json`, `clap`, and `rmcp`. Verify `git diff --exit-code -- Cargo.lock` after every phase.
2. **Strict Workspace Crate Dependency Graph (`AGENTS.md` §1):**
   - `j2v-types` MUST NOT depend on `j2v-css`, `j2v-timeline`, `j2v-template`, or `j2v-render`.
   - Keep `ImageProject` schema, `$ref` resolution, zero-copy lowering, and static validation inside `j2v-types`.
3. **Zero Panics / `unsafe` in Non-Test Library Code (`AGENTS.md` §3):**
   - No `unwrap()`, `expect()`, `panic!()`, `todo!()`, `unimplemented!()`, or `unsafe` outside `#[cfg(test)]`.
4. **Path Containment (`join_contained`):**
   - Every `$ref` image file and every per-image `output` filename override MUST be validated with `j2v_types::join_contained` so crafted JSON cannot read or overwrite files outside the project or output directory.
5. **Zero Video Regressions:**
   - Existing `scenes[]` video projects, `examples/*.json`, WPT CSS conformance tests (`active_pass_target: 6,355`, `xfail: 1,986`), and HTML visual conformance tests must remain 100% unaffected.
6. **Pre-Build Doc Gate:**
   - Run `python3 scripts/check-docs.py` before every commit touching Markdown files.
