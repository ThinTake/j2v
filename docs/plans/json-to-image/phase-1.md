# Phase 1: Core Schema, `$ref` Bundling, Zero-Copy Lowering, Template Expansion & Static Validator

**Prerequisites:** Read [`README.md`](./README.md) and `/workspace/j2v/AGENTS.md`.  
**Goal:** Add the typed `ImageProject` schema, `$ref` bundling with file provenance, zero-copy lowering to single-frame `Project`s (both settled static mode and optional `at` motion-freeze mode), `j2v-template` expansion on `"images"`, static-mode validation, and `get_project_spec(Some("image"))` — with comprehensive unit tests across `j2v-types` and `j2v-template`.

---

## 1. `crates/j2v-types/src/image_project.rs` (Create)

Define the static multi-image schema mirroring `project.rs` and `scene.rs` (`#[serde(rename_all = "camelCase")]`):

1. **`ImageOutputFormat`:**
   ```rust
   #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
   #[serde(rename_all = "lowercase")]
   pub enum ImageOutputFormat {
       #[default]
       Png,
       #[serde(alias = "jpg")]
       Jpeg,
       Webp,
   }
   ```
   - Helper `extension(&self) -> &'static str` (`"png"`, `"jpg"`, `"webp"`) and `mime_type(&self) -> &'static str`.
2. **`ImageMeta`:**
   - `title: String` (default `"j2v_image"`), `width: u32` (default `1080`), `height: u32` (default `1080`), `background: String` (default `"#000000"`), `format: ImageOutputFormat` (default `Png`), `quality: u8` (default `92`), `scale: f32` (default `1.0`), `root_font_size: Option<f32>` (reuse `deserialize_root_font_size_opt`), `root_color: Option<Color>`, `author: Option<String>`, `description: Option<String>`.
3. **`ImageSpec`, `ImageReference`, `ImageItem`:**
   - `ImageSpec`: `id: String`, `width: Option<u32>`, `height: Option<u32>`, `background: Option<String>`, `format: Option<ImageOutputFormat>`, `quality: Option<u8>`, `scale: Option<f32>`, `output: Option<String>`, `include_overlays: Option<bool>`, `at: Option<String>`, `duration: Option<String>`, `fps: Option<u32>`, `nodes: Vec<Node>`.
   - `ImageReference`: `#[serde(rename = "$ref", alias = "src")] ref_path: String`, plus optional overrides (`id`, `width`, `height`, `background`, `format`, `quality`, `scale`, `output`, `include_overlays`, `at`, `duration`, `fps`).
   - `ImageItem`: `Reference(ImageReference)` | `Inline(ImageSpec)` (custom `Deserialize` matching `SceneItem`: if object contains `"$ref"` or `"src"`, deserialize `ImageReference`, else `ImageSpec`).
4. **`ImageProject` & `RawImageProject`:**
   - Fields: `version`, `meta: ImageMeta`, `variables`, `fonts`, `theme`, `overlays`, `templates`, `styles` (reuse `deserialize_styles`), `keyframes` (optional for `at` sampling), `images: Vec<ImageSpec>` (or `Vec<ImageItem>` in `RawImageProject`).
5. **Detection & Resolution Helpers:**
   - `pub fn is_image_project_value(val: &serde_json::Value) -> bool`: returns `true` when `val.get("images").is_some()` (and `val.get("scenes").is_none()`).
   - `pub struct LoweredImageJob`:
     - `pub id: String`
     - `pub index: usize`
     - `pub project: Project` (1-scene `Project` with that image's exact `width`, `height`, `background`, `fps`)
     - `pub format: ImageOutputFormat`
     - `pub quality: u8` (clamped `1..=100`)
     - `pub scale: f32` (clamped `0.1..=4.0`)
     - `pub output_override: Option<String>`
     - `pub sample_at: ImageSampleSpec` (`Settled` vs `At { selector: String, fps: u32, duration_secs_hint: Option<f64> }`)
   - **`ImageProject::into_single_frame_projects(self) -> Vec<LoweredImageJob>` (Zero-Copy Node Move):**
     - Iterate `self.images.into_iter().enumerate()` moving `img.nodes` directly into `Scene { id: img.id, duration, background: img.background, transition: None, beats: vec![], nodes }`.
     - **Settled mode (`img.at.is_none()`):** Recursively strip `start`, `end`, `duration`, `trigger_by`, `animation_in`, `animation_out`, `animations` on the moved nodes (so every node mounts cleanly at full opacity with zero entrance fade), set `ProjectMeta.fps = 1`, `Scene.duration = Some("60s".into())`, and set `sample_at = ImageSampleSpec::Settled` (the renderer samples at `t = 59.99s` without invoking `frame_baker`).
     - **Explicit `at` mode (`img.at.is_some()`):** Preserve all node timing/animations/`onFrame`/`={{ }}` fields, set `ProjectMeta.fps = img.fps.unwrap_or(30).max(1)`, `Scene.duration = Some(img.duration.unwrap_or_else(|| "5s".into()))`, and set `sample_at = ImageSampleSpec::At { selector, fps }`.
     - Include `self.overlays.clone()` only when `img.include_overlays.unwrap_or(true)` (and strip animations on overlays in `Settled` mode).
     - Apply `${var}` variable substitution identically to `parse_project_json_with_base_dir` (respecting `raw: true` nodes and theme loading).

---

## 2. `$ref` Bundling, Loading & Provenance (`crates/j2v-types/src/lib.rs`)

- Re-export `image_project::*` from `crates/j2v-types/src/lib.rs`.
- Extend `bundle_project_value` and `bundle_project_value_with_provenance` (and add `load_image_project_file`, `parse_image_project_json_with_base_dir`):
  - When `"images"` is present on the root object, resolve every `{"$ref": "..."}` / `{"src": "..."}` item inside `"images"` using `join_contained(base_dir, ref_path)` (identical security guarantees to `"scenes"`!), merge inline override fields (`id`, `width`, `height`, `background`, `format`, `quality`, `scale`, `output`, `at`, `includeOverlays`), and record per-image origin filenames in `scene_sources` (or `item_sources`) for validator file provenance.

---

## 3. Static-Mode Validation & Schema Spec (`crates/j2v-types/src/validator/`, `schema_spec.rs`)

1. **`crates/j2v-types/src/validator/structural.rs`:**
   - If a root JSON object contains **both** `"scenes"` and `"images"`, emit a clear `ValidationSeverity::Error` at `/` explaining they are mutually exclusive.
   - If `"images"` is present (and `"scenes"` is absent), dispatch to `validate_image_project_structure(root)`:
     - Check root keys against `IMAGE_ROOT_KNOWN_FIELDS` (`version`, `meta`, `images`, `overlays`, `variables`, `fonts`, `theme`, `templates`, `styles`, `keyframes`). Emit helpful warnings if video-only root keys (`audio`, `tts`, `outro`, `autoSfx`) are present.
     - Validate `meta` (`width`/`height` positive integers, valid `format` in `png|jpeg|jpg|webp`, `quality` in `1..=100`, `scale` in `0.1..=4.0`, valid `background` color/gradient).
     - Validate each item in `images[]`: required non-empty unique `id`, valid per-image overrides (`width`, `height`, `format`, `quality`, `scale`, `output` safe relative path with no `..` or absolute prefix, valid `at` syntax if present), and run `validate_node` on every node in `nodes[]` (reusing 100% of tag, CSS, style, attr, and variable checks!).
     - Skip timeline/DAG/narrator/choreography checks in `Settled` mode; emit warnings when video-only tags (`narrator`, `audio`, `captions`, `presenter`) appear in an image, or when animation/timing properties (`animationIn`, `animationOut`, `animations`, `triggerBy`, `start`, `duration`) are set on an image without `"at"`.
     - Populate `ValidationSummary` cleanly (`scenes` = image count, `fps` = `0` or `1`).
2. **`crates/j2v-types/src/schema_spec.rs`:**
   - Support `get_project_spec(Some("image"))` (and include an `"imageProject"` summary under `"all"`), documenting `ImageMeta`, `images[]`, `$ref`, `format`/`quality`/`scale`, and settled-vs-`at` semantics.

---

## 4. Shared Template Expansion on `"images"` (`crates/j2v-template/src/expander.rs`)

- Update `expand_project_value` in `crates/j2v-template/src/expander.rs:116`:
  - Check for `"scenes"` OR `"images"` container array (`let (container_key, items) = ...`).
  - Expand `nodes` inside every image item with JSON pointer paths `/images/{i}/nodes` (preserving full `{{ expr }}`, `fragment(...)`, `<slot>`, `inlineScript`, `onFrame` file resolution, and `hoist_frame_exprs_deep` support for `at` mode!).
  - Keep `overlays` expansion identical.

---

## 5. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-template -p j2v-css -p j2v-timeline --locked
python3 scripts/check-docs.py
```
- Add unit tests covering:
  - `ImageProject` serde round-trip, default `ImageMeta`, per-image overrides, and `$ref` bundling + `join_contained` traversal rejection.
  - `into_single_frame_projects` settled stripping vs. `at` preservation, mixed image dimensions, and `includeOverlays: false`.
  - Static validator: rejects both `scenes`+`images`, catches duplicate image IDs, bad `format`/`quality`/`scale`/`output`, warns on `narrator`/`animationIn` without `at`, passes clean `0 errors, 0 warnings` on valid image projects.
  - `j2v-template::expand_project_value` expanding bundled templates (`iphone`, `bento-grid`, `scene-comparison-cards`) inside an `"images"` project.
