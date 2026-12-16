# Image Projects Reference (`images[]`)

J2V can render **static and motion-frozen multi-image packs** from one JSON document without FFmpeg, audio, TTS, or forced alignment. An image project is auto-detected by its top-level `"images"` array (mutually exclusive with `"scenes"`). Each entry lowers to its own single-scene `Project` and is rasterized with the same CSS cascade, Taffy Flexbox/Grid layout, Skia painters, templates, themes, variables, and overlays as video projects.

---

## 1. Quick Example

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
    "scale": 1.0
  },
  "variables": { "accent": "#2563eb" },
  "theme": { "colors": { "primary": "#2563eb" } },
  "styles": [".eyebrow { letter-spacing: 3px; color: ${theme.primary}; }"],
  "overlays": [
    {
      "tag": "span",
      "content": "Made with J2V",
      "style": { "position": "absolute", "right": "32px", "bottom": "32px", "fontSize": "18px" }
    }
  ],
  "images": [
    {
      "id": "square",
      "nodes": [
        { "tag": "h1", "content": "Hello", "style": { "fontSize": "96px" } }
      ]
    },
    {
      "id": "og-banner",
      "width": 1200,
      "height": 630,
      "format": "webp",
      "quality": 90,
      "scale": 2.0,
      "output": "og-banner@2x.webp",
      "nodes": []
    },
    {
      "id": "sticker",
      "width": 600,
      "height": 600,
      "background": "transparent",
      "includeOverlays": false,
      "nodes": []
    }
  ]
}
```

See [`examples/social-kit-images.json`](../../examples/social-kit-images.json) for a complete zero-network pack combining shared variables, styles, theme, overlays, bundled `<bento-card>` and `<icon>` nodes, a `<diagram>` centerpiece, WebP quality output, and a transparent alpha sticker.

---

## 2. Schema Reference

### Root Fields

| Field | Type | Description |
| :--- | :--- | :--- |
| `version` | string | Schema version, default `"1.0"`. |
| `meta` | object | Shared image metadata and defaults (`ImageMeta`). |
| `variables` | object | `${key}` load-time substitutions across nodes, styles, templates, and SVG. |
| `fonts` | array | Shared font definitions (same contract as video projects). |
| `theme` | string \| object | Preset name (`editorial-paper`, `chalkboard`, `broadcast`), `{"$ref": "brand.json"}`, or inline theme. Publishes `theme.<color>` variables. |
| `templates` | object | Reusable component templates (plus auto-discovered and bundled `templates/`). |
| `styles` | string \| array | Global CSS stylesheets compiled at load time (selectors, `:root` vars, `@keyframes`). |
| `overlays` | array | Persistent nodes painted on top of every image unless that image sets `includeOverlays: false`. |
| `keyframes` | object | Optional top-level `@keyframes` definitions (useful with `at` sampling). |
| `images` | array | Required non-empty list of image specs or `$ref` entries. |

**Mutual exclusivity:** `"scenes"` and `"images"` cannot both appear at the root (validation error).

**Video-only root fields:** `audio`, `tts`, `outro`, and `autoSfx` are ignored in image projects and produce validator warnings — remove them or move the content to a `scenes[]` video project.

### `meta` (`ImageMeta`)

| Field | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `title` | string | `"j2v_image"` | Project title. |
| `width` | u32 | `1080` | Default logical canvas width. |
| `height` | u32 | `1080` | Default logical canvas height. |
| `background` | string | `"#000000"` | CSS color, gradient, or `"transparent"`. |
| `format` | string | `"png"` | `"png"`, `"jpeg"` (alias `"jpg"`), or `"webp"`. |
| `quality` | u8 | `92` | Encoder quality `1..=100` for JPEG and WebP (ignored by PNG). |
| `scale` | f32 | `1.0` | HiDPI output multiplier `0.1..=4.0`. |
| `rootFontSize` | number \| string | `16` | Base font size for `rem` / root `em`. |
| `rootColor` | string | `"#ffffff"` | Inherited root text color. |
| `author` | string | none | Optional author metadata. |
| `description` | string | none | Optional description metadata. |

### `images[]` (`ImageSpec`)

| Field | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `id` | string | required | Non-empty unique ID; used for default output filename `<sanitized-id>.<ext>`. |
| `width` / `height` | u32 | `meta.width` / `meta.height` | Per-image logical canvas dimensions. |
| `background` | string | `meta.background` | Per-image color, gradient, or `"transparent"`. |
| `format` | string | `meta.format` | `"png"`, `"jpeg"`, or `"webp"`. |
| `quality` | u8 | `meta.quality` | `1..=100` compression quality. |
| `scale` | f32 | `meta.scale` | HiDPI raster scale `0.1..=4.0`. |
| `output` | string | `<id>.<ext>` | Safe relative filename for this image inside the output directory (validated against traversal; absolute paths and Windows drive prefixes rejected). |
| `includeOverlays` | bool | `true` | Set `false` to omit project-level `overlays` for this image. |
| `at` | string | omitted | Optional time/frame/percent selector for motion-freeze mode. Omit for settled static mode (see §3). |
| `duration` | string | `"5s"` | Motion clock scene duration used only when `at` is set. |
| `fps` | u32 | `30` | Motion clock fps used only when `at` is set (must be ≥ 1). |
| `nodes` | array | `[]` | Normal J2V visual nodes (same tags, attrs, styles, and templates as video scenes). |

### Logical vs Physical Dimensions

- Logical layout uses `width × height` (from `meta` or per-image override). `vw`, `vh`, `%`, and media queries resolve against that logical canvas.
- Physical output uses `round(logical × scale)` per side via `RenderContext::new_scaled`, so layout coordinates scale directly (for example logical `left: 50px` at `scale: 2.0` lands at physical pixel `100`).
- Hard limits: `MAX_IMAGE_EXPORT_DIMENSION = 16384` px per side and `MAX_IMAGE_EXPORT_PIXELS = 64_000_000` total pixels.

### Modular Images (`$ref` / `src`)

An image entry may point to an external JSON file instead of inlining `nodes`:

```json
{
  "images": [
    { "$ref": "images/slide-04.json", "id": "slide-04" },
    { "src": "images/sticker.json", "width": 600, "format": "png", "includeOverlays": false }
  ]
}
```

- Paths resolve relative to the project file and are validated with `join_contained`; `..`, absolute paths, and Windows drive prefixes are rejected.
- Any of `id`, `width`, `height`, `background`, `format`, `quality`, `scale`, `output`, `includeOverlays`, `at`, `duration`, and `fps` supplied on the reference object override the referenced file's fields before typed parsing.
- `j2v split project.json` decomposes inline images into `images/<id>.json` files and rewrites the root to `$ref` entries; `j2v bundle project.json` inlines and expands them.

---

## 3. Settled vs `at` Sampling

A static image pack should not render stateful nodes at `t = 0` (charts, counters, progress bars, diagrams, and templates would paint their entrance state). J2V therefore defaults to a fully settled frame unless `at` is explicitly set.

### Default: Settled Mode (`at` omitted)

- Timing/animation fields are stripped recursively from every node and overlay: `start`, `end`, `duration`, `triggerBy`, `animationIn`, `animationOut`, and `animations`.
- Each image lowers to a one-scene project with `duration: "60s"` and `fps: 1`. Frame pre-baking is skipped.
- The frame is sampled at `t = 59.99s`, so stateful nodes render at 100% state (`enter_progress = 1.0`, `progress = 1.0`): counters show their `to` value, progress bars their final fill/value, and animations their final opacity/position.
- Video-only tags (`narrator`, `audio`, `captions`, `presenter`) are warned about in settled images; timing fields present on nodes also trigger validator warnings suggesting `at` if motion is intended.

### Motion-Freeze Mode (`at` set)

Set `at` (plus optional `duration` and `fps`) to snapshot a specific moment of animated or procedural content:

```json
{
  "id": "orbit-hero",
  "width": 1200,
  "height": 630,
  "at": "50%",
  "duration": "2s",
  "fps": 30,
  "nodes": []
}
```

- Node timing, `animationIn`/`animationOut`, `animations[]`, CSS `@keyframes`, SVG SMIL, Lottie, `={{ ... }}` frame expressions, and `onFrame` hooks are preserved.
- The motion clock uses `duration` (default `"5s"`) and `fps` (default `30`). Frame dynamics are baked sequentially only up to `target_frame = round(selector_seconds × fps)` via `bake_resolved_project_up_to` (never the whole clip).
- Supported `at` selectors: seconds (`"1.5s"`, `"1.5"`), milliseconds (`"500ms"`), frames (`"45f"`, `"f45"`), minutes (`"0.5m"`), percentage of the image duration (`"50%"`), timecode (`"00:02.5"`, `"00:00:02.5"`), `"start"`, and `"end"`.
- A selector equal to the total duration samples `total_duration - 0.01s` (the final live frame); selectors outside `[0, duration]` fail validation/render.

---

## 4. CLI Reference

### `j2v images`

Renders one or more images from an image project directly to encoded files (zero FFmpeg).

```bash
j2v images [project] [OPTIONS]
```

| Option | Default | Description |
| :--- | :--- | :--- |
| `project` | `project.json` | Path to the image project JSON file. |
| `-o`, `--output` | `.j2v/images` | Destination file when selecting a single image and giving an image extension (`.png`/`.jpg`/`.jpeg`/`.webp`); otherwise a destination directory. |
| `--only` | all | Comma-separated image IDs, 0-based indices, or inclusive ranges (`"hero,1..2"`). |
| `--format` | per-image | Override output format: `png`, `jpeg` (or `jpg`), or `webp`. |
| `--quality` | per-image | Override compression quality `1..=100` for JPEG/WebP. |
| `--scale` | per-image | Override HiDPI render scale `0.1..=4.0`. |
| `--width` | logical width | Target output width in pixels; adjusts render scale to preserve aspect ratio. |
| `--inspect-overlay` | `false` | Draw safe zones, bounding boxes, dimension chips, and inspector HUD; includes `inspect` metadata in `--json` output. |
| `--json` | `false` | Print machine-readable render metadata. |

The command validates the expanded project first and aborts on errors (warnings are returned in the JSON payload). Output filenames use the per-image `output` override when present, otherwise `<sanitized-id>.<ext>` in the output directory (default filenames are disambiguated with `-<index+1>` when sanitized IDs collide). **Important:** explicit `output` overrides that resolve to the same path overwrite each other, so keep explicit output names unique.

Successful `--json` output shape:

```json
{
  "success": true,
  "count": 2,
  "outputDir": ".j2v/images",
  "images": [
    {
      "id": "square",
      "index": 0,
      "outputPath": ".j2v/images/square.png",
      "width": 1080,
      "height": 1080,
      "logicalWidth": 1080,
      "logicalHeight": 1080,
      "scale": 1.0,
      "format": "png",
      "bytes": 273042,
      "renderTimeMs": 212.4
    }
  ],
  "warnings": [],
  "totalRenderTimeMs": 310.2
}
```

### Related Commands

- `j2v validate project.json --json` — auto-detects image projects and validates `images[]`/overlay fields, templates, styles, and `$ref` paths.
- `j2v render project.json -o out` — auto-dispatches image projects to the image pipeline instead of encoding video (the output is a file or directory according to the same rules as `j2v images`).
- `j2v bundle` / `j2v split` — inline or modularize image `$ref` files.
- `j2v schema --section image` — prints the image-project schema section.
- `j2v docs show reference/image-projects` — serve this reference from the embedded docs catalog.

---

## 5. MCP Tool Reference (`render_images`)

`render_images` renders an image project through the same shared-cache batch renderer and returns JSON metadata plus optional inline MCP image blocks.

| Parameter | Type | Description |
| :--- | :--- | :--- |
| `projectPath` | string | Path to an image project file on disk. Provide exactly one of `projectPath` or `projectJson`. |
| `projectJson` | object \| string | Inline image project JSON. |
| `output` | string | File path for a single selected image, or output directory for a batch (default `.j2v/images`). |
| `only` | string[] | Filter images by ID, 0-based index, or range (`["hero", "1..2"]`). |
| `format` | string | Override output format (`png`, `jpeg`/`jpg`, `webp`). |
| `quality` | integer | Override compression quality `1..=100`. |
| `scale` | number | Override HiDPI scale `0.1..=4.0`. |
| `width` | integer | Override output width in pixels (preserves aspect ratio). |
| `inspectOverlay` | boolean | Draw the layout inspect overlay and include `inspect` metadata (default `false`). |
| `includeImages` | boolean | Append inline MCP image preview blocks (default `true` when ≤ 4 images are selected, else `false`). |

Returns a JSON text payload matching the CLI shape (`success`, `count`, `outputDir`, `images[]`, `warnings`, `totalRenderTimeMs`) followed by inline image content blocks when `includeImages` is enabled. Validation failures return a structured tool error with the validation report. `validate_project` auto-detects image projects, and `get_project_schema(section: "image")` returns the consolidated image schema.

Example:

```json
{
  "name": "render_images",
  "arguments": {
    "projectPath": "examples/social-kit-images.json",
    "output": ".j2v/social-kit",
    "only": ["social-square", "transparent-sticker"],
    "scale": 2.0,
    "inspectOverlay": false,
    "includeImages": true
  }
}
```

---

## 6. HTTP Server Endpoints

### `POST /api/projects/{id}/images`

Renders images from a project file inside the server's isolated project workspace (`projects/<id>/`).

Request JSON body (all fields optional):

```json
{
  "projectFile": "project.json",
  "output": ".j2v/images/export",
  "only": ["hero", "1..2"],
  "format": "webp",
  "quality": 90,
  "scale": 2.0,
  "width": 1200,
  "inspectOverlay": false
}
```

- `projectFile` defaults to `"project.json"`; `output` defaults to `.j2v/images` inside the project workspace. Both are validated with `join_contained` (traversal returns `400`). Missing workspace or file returns `404`.
- The response is the `render_images` JSON shape with `images[].outputPath` rewritten workspace-relative (for example `.j2v/images/hero.png`) and `images[].url` set to `/api/projects/{id}/files/<path>`.
- Fetch rendered bytes with `GET /api/projects/{id}/files/<path>?raw=true`.

```bash
curl -X POST http://localhost:8080/api/projects/img-proj/images \
  -H "Content-Type: application/json" \
  -d '{}'
```

### `POST /api/images`

Renders an inline image project posted directly in the request body. The final rendered response may be JSON metadata or raw image bytes.

Request body: either a raw image project JSON document, or a wrapper:

```json
{
  "project": { "version": "1.0", "meta": { "width": 1080, "height": 1080 }, "images": [] },
  "options": {
    "only": ["hero"],
    "format": "png",
    "scale": 2.0,
    "inspectOverlay": false,
    "includeImages": true
  }
}
```

Options (`only`, `format`, `quality`, `scale`, `width`, `inspectOverlay`, `includeImages`) may also be supplied at the top level next to the project fields, or nested under `options`.

- **Raw image response:** send `?raw=true` or `Accept: image/*`. Exactly one image must be selected (multi-image raw requests return `400`); the response body is the encoded bytes with the matching `Content-Type` (`image/png`, `image/jpeg`, or `image/webp`). Temporary output files are removed after the response.
- **JSON response (default):** returns `success`, `count`, `outputDir`, `images[]`, `warnings`, and `totalRenderTimeMs`. Each image gains `mimeType` and, when previews are enabled, a base64 `base64` field. `includeImages`/`include_images` defaults to `true` when 4 or fewer images are returned. Inline renders write to `.j2v/images/<uuid>/` under the server process working directory unless an output directory is provided.
- **Related routes:** `/api/validate` (and `/api/projects/{id}/validate`) auto-detect image projects; `GET /api/schema?section=image` returns the image-project schema.

---

## 7. Validation & Gotchas

- **0 errors required; avoid warnings:** use camelCase keys, valid format names, quality `1..=100`, scale `0.1..=4.0`, and boolean `includeOverlays`.
- **Settled images warn on timing fields:** remove `start`, `duration`, `animationIn`, `animationOut`, and `animations` from nodes/overlays in settled images unless the image sets `at`.
- **Video-only tags:** `narrator`, `audio`, `captions`, and `presenter` are warned about in settled images; use `at` only if the tag makes sense in a sampled static frame, or move to a video project.
- **Output containment:** `output` and `$ref` paths reject `..`, absolute paths, and Windows drive prefixes.
- **Encoder semantics:** PNG ignores `quality`; JPEG flattens alpha onto opaque black; WebP and PNG preserve alpha for `background: "transparent"`.
- **Caching:** font/asset caches are shared across all images in one render call; each image still resolves its own canvas so mixed dimensions and per-image `vw`/`vh` remain correct.
