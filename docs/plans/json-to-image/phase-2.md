# Phase 2: Targeted Baking, Shared-Cache Batch Renderer, HiDPI `scale` + Quality Encoding & CLI Commands

**Prerequisites:** Phase 1 complete and green.  
**Goal:** Build the fast, zero-FFmpeg static image rendering pipeline across `j2v-template`, `j2v-render`, and `j2v-cli` — supporting shared asset/font caches, crisp Skia HiDPI `scale` (`0.1..=4.0`), real PNG/JPEG/WebP quality encoding, selective frame baking for `at` mode, the new `j2v images` command, and seamless auto-detection in `j2v validate`, `j2v render`, `j2v bundle`, and `j2v split`.

---

## 1. Targeted Single-Frame Baking for `at` Mode (`crates/j2v-template/src/frame_baker.rs`)

- Add `pub fn bake_resolved_project_up_to(project: &mut ResolvedProject, audio: &AudioCache, max_frame_inclusive: u64) -> TemplateResult<BakeStats>`:
  - Identical to `bake_resolved_project`, except per-node baking stops immediately after `max_frame_inclusive` instead of baking the entire `duration`!
  - Keeps stateful `onFrame` physics deterministic (still steps `0..=target_frame` sequentially) while avoiding wasted work for frames after `at`.
  - When an image uses `ImageSampleSpec::Settled` (`at` omitted), **do not call `frame_baker` at all** (zero Rhai frame-engine startup cost).

---

## 2. HiDPI `RenderContext` & Native Image Encoding (`crates/j2v-render`)

1. **`crates/j2v-render/src/context.rs`:**
   - Widen `RenderContext::new_scaled` max scale from `2.0` to `4.0` (keep `0.1..=4.0`) AND enforce explicit safety caps matching `svg_export.rs` (`MAX_IMAGE_EXPORT_DIMENSION = 16_384`, `MAX_IMAGE_EXPORT_PIXELS = 64_000_000`) returning a structured `Err(...)` instead of panicking or OOMing.
   - Add `pub fn encode_surface_image(&mut self, format: ImageOutputFormat, quality: u8) -> Result<Vec<u8>, String>` (using Skia's already-compiled `self.surface.image_snapshot().encode(None, sk_fmt, quality.clamp(1, 100) as u32)` for `PNG`, `JPEG`, and `WEBP`, compositing onto opaque `#000000` or the image's background when encoding `JPEG` so alpha channels never produce undefined garbage!).
2. **`crates/j2v-render/src/image_export.rs` (Create & re-export from `lib.rs`):**
   - `pub struct ImageRenderOptions`:
     - `pub format_override: Option<ImageOutputFormat>`
     - `pub quality_override: Option<u8>`
     - `pub scale_override: Option<f32>`
     - `pub width_override: Option<u32>` (optional resize preserving aspect ratio)
     - `pub inspect_overlay: bool`
   - `pub struct RenderedImageOutput`:
     - `pub id: String`, `pub index: usize`, `pub width: u32`, `pub height: u32`, `pub logical_width: u32`, `pub logical_height: u32`, `pub scale: f32`, `pub format: ImageOutputFormat`, `pub bytes: Vec<u8>`, `pub render_time_ms: f64`, `pub inspect: Option<FrameInspectInfo>`
   - **Shared-Cache Batch Execution:**
     - Create `FontRegistry` (loaded once via `load_project_fonts`), `ImageCache`, `SvgCache`, `QrMatrixCache`, `MathCache`, `LottieCache`, `VideoCache`, and `AudioCache` (lazy — zero files decoded unless a node references media) **once** for the entire batch.
     - Reuse a `RenderContext` whenever consecutive images share `(logical_width, logical_height, scale)` (calling `ctx.surface.canvas().clear(Color::TRANSPARENT)` and clearing `layout_cache` between distinct projects).
     - When `images.len() >= 2` and no GPU lock is required, optionally parallelize across CPU threads via `std::thread::scope` + `SharedFontRegistry` (mirroring `parallel.rs` without adding any crate!) so 10-slide carousels render concurrently.
     - For `ImageSampleSpec::Settled`, resolve at `target_time = (resolved.total_duration - 0.01).max(0.0)` (`59.99s` on a `60s` synthetic scene).
     - For `ImageSampleSpec::At { selector, .. }`, resolve `selector` (`"1.5s"`, `"50%"`, `"45f"`) against `resolved` using the existing time-selector parser, run `bake_resolved_project_up_to(..., target_frame)` only if any node has reactive expressions/`onFrame`, and sample at `target_time`.
     - If `inspect_overlay` is enabled, draw `render_inspect_overlay` and return `collect_frame_inspect_info`.

---

## 3. CLI Subcommand & Seamless Auto-Detection (`crates/j2v-cli`)

1. **New Command `j2v images` (`crates/j2v-cli/src/commands/images.rs` + `main.rs`):**
   ```text
   j2v images [project.json] \
     [-o / --output <file-or-dir>] \
     [--only <ids,indices,ranges>] \
     [--format png|jpeg|webp] \
     [--quality <1-100>] \
     [--scale <0.1-4.0>] \
     [--width <px>] \
     [--inspect-overlay] \
     [--json]
   ```
   - **Output path resolution rules:**
     - If selected image count == `1` AND `-o` ends with `.png` / `.jpg` / `.jpeg` / `.webp`: write directly to `-o` (and infer format from extension if `--format` wasn't explicitly passed).
     - Otherwise treat `-o` (default `.j2v/images`) as a directory: for each image write `join_contained(out_dir, image.output_override)` or `<out_dir>/<sanitized_id>.<ext>`. Reject path traversal in `image.output` cleanly.
   - Print structured JSON (`--json`) with `{ success, count, outputDir, images: [{ id, index, outputPath, width, height, logicalWidth, logicalHeight, scale, format, bytes, renderTimeMs, inspect? }], warnings, totalRenderTimeMs }` or clean human summary.
2. **Auto-Detection Across Existing Commands:**
   - **`j2v validate <file>`:** Auto-detects `"images"` projects (via `project_load.rs`), expands templates on `"images"`, runs static validation, supports `--scenes` / `--only` filtering, and outputs identical JSON/CLI report shape.
   - **`j2v render <file> -o <out>`:** If `<file>` is an `"images"` project, automatically dispatch to the `images` renderer (zero FFmpeg invocation!) instead of failing with "missing scenes".
   - **`j2v bundle` & `j2v split`:** Support `"images"` `$ref` bundling and splitting into `images/<id>.json` identically to `"scenes"`.
   - **`j2v schema --section image`:** Prints the image-project JSON spec from `get_project_spec(Some("image"))`.
   - **`j2v frame`:** Also fix `commands/frame.rs` JPEG/WebP quality encoding to honor `--quality` when specified (tiny cleanup alongside shared encoding helper).

---

## 4. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-template -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation --locked
cargo check -p j2v-render --tests --locked
cargo check -p j2v-cli --tests --locked
python3 scripts/check-docs.py
```
- Add unit tests covering:
  - `bake_resolved_project_up_to` stopping cleanly at `max_frame_inclusive`.
  - Output filename resolution (single-image file path vs. multi-image directory + `join_contained` rejection on `../escape.png`).
  - Scale clamping + max-pixel safety rejection in `RenderContext::new_scaled`.
  - CLI arg parsing for `j2v images`.
