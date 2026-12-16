---
name: j2v-image
description: Create static and motion-frozen graphics (PNG, JPEG, WebP) with the J2V JSON-to-Image engine. Use this skill whenever the user mentions thumbnails, OG cards, Open Graph banners, social graphics, Instagram carousels, slides, posters, badges, alpha PNG/WebP stickers, image packs, `images[]`, `j2v images`, or `render_images` — without video timelines, audio, or FFmpeg.
---

# Image Projects — Agent Authoring Guide

Use a **J2V image project** (`"images": [...]`) when the deliverable is static graphics — social cards, thumbnails, OG covers, carousels, slides, posters, badges, or alpha PNG/WebP stickers — instead of a video. Image projects reuse the full J2V node/style/template/overlay engine with zero FFmpeg, audio, or TTS overhead. Full schema, HTTP, and CLI details: `get_doc reference/image-projects` (`j2v docs show reference/image-projects`).

---

## 1. `"images"` vs `"scenes"`

| Choose | When |
| :--- | :--- |
| `"images": [...]` | Static packs, one-shot social/OG graphics, multi-size exports, transparent stickers, or a frozen motion snapshot. No narration/audio/timeline. |
| `"scenes": [...]` | Any narrated, audio-mixed, transitioned, or time-evolving video rendered to MP4/WebM. |

- `"images"` and `"scenes"` are mutually exclusive at the project root (validation error if both exist).
- **Never put video-only content in an image project:** root `audio`, `tts`, `outro`, `autoSfx` and tags `narrator`, `audio`, `captions`, `presenter` are rejected/warned.
- Root fields available: `version`, `meta`, `images`, `overlays`, `variables`, `fonts`, `theme`, `templates`, `styles`, `keyframes`.

---

## 2. Minimal Image Project

```json
{
  "version": "1.0",
  "meta": {
    "title": "Launch Pack",
    "width": 1080,
    "height": 1080,
    "background": "#0f172a",
    "format": "png",
    "quality": 92,
    "scale": 1.0
  },
  "variables": { "accent": "#22d3ee" },
  "theme": { "colors": { "primary": "#6366f1", "accent": "#22d3ee" } },
  "styles": [".eyebrow { letter-spacing: 3px; color: ${theme.accent}; }"],
  "overlays": [
    {
      "tag": "span",
      "content": "Made with J2V",
      "style": { "position": "absolute", "right": "32px", "bottom": "32px", "fontSize": "18px", "color": "#94a3b8" }
    }
  ],
  "images": [
    {
      "id": "social-square",
      "width": 1080,
      "height": 1080,
      "format": "png",
      "nodes": [
        { "tag": "h1", "content": "One JSON. Every surface.", "style": { "fontSize": "72px", "fontWeight": 800 } }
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
      "id": "transparent-sticker",
      "width": 600,
      "height": 600,
      "background": "transparent",
      "includeOverlays": false,
      "nodes": []
    }
  ]
}
```

- Every image gets its own logical canvas (`width`/`height` override `meta`), so one pack can mix `1080x1080`, `1200x630`, `1080x1920`, etc.
- Per-image overrides: `width`, `height`, `background`, `format` (`png`/`jpeg`/`webp`), `quality` `1..=100`, `scale` `0.1..=4.0`, `output`, `includeOverlays`, `at`, `duration`, `fps`.
- Shared `variables`, `theme`, `styles`, `templates`, `fonts`, and `overlays` apply to every image. Set `includeOverlays: false` on images that must stay clean (e.g. alpha stickers).
- Split large packs modularly: `j2v split project.json` writes `images/<id>.json` and rewrites root entries to `{"$ref": "images/<id>.json"}`; references are containment-checked and can override fields.
- `j2v bundle project.json -o bundled.json` inlines `$ref`s and expands templates.

---

## 3. Settled Default vs `at` Motion Snapshot

**Default (`"at"` omitted) = fully settled static frame.** Timing/animation fields (`start`, `end`, `duration`, `triggerBy`, `animationIn`, `animationOut`, `animations`) are stripped recursively; each image renders at its 100% settled state (counters at `to`, progress bars full/value, `<diagram>`/`<chart>` complete, entrance animations gone). Do **not** add timing fields to settled image nodes/overlays — the validator warns that they are ignored.

**Motion snapshot (`"at"` set):** preserves animations, CSS `@keyframes`, SVG SMIL, `={{ ... }}`, and `onFrame`, baking only up to the selected moment. Adds `duration` (default `"5s"`) and `fps` (default `30`).

```json
{
  "id": "motion-card",
  "width": 1200,
  "height": 630,
  "at": "50%",
  "duration": "2s",
  "fps": 30,
  "nodes": [
    { "tag": "div", "attrs": { "class": "slide" }, "style": { "position": "absolute", "left": "40px", "top": "40px", "width": "200px", "height": "120px", "backgroundColor": "#22d3ee" } }
  ]
}
```

Selectors: `"1.5s"`, `"500ms"`, `"45f"`, `"50%"`, `"00:02.5"`, `"start"`, `"end"`. Use `at` when you want an animated template frozen at a specific frame; omit it when you just want finished static art.

---

## 4. Reuse Bundled Templates First

Bundled templates in [`templates/`](../../templates) are shared with video projects and expand at load time inside `images[]` and `overlays[]`:

- Devices: `<iphone>`, `<android>`, `<browser>`, `<laptop>`, `<desktop>`, `<tablet>`, `<computer>`
- Layout: `<bento-grid>`, `<bento-card>`, `<bento-cards>`, `<stack>`, `<cluster>`

Discover exact props and slots with `list_templates` / `get_template` (MCP) or `j2v templates list` / `j2v templates show <tag>` (CLI); catalog cheatsheet at `get_doc agent/templates` (single-source docs: prefer `get_doc` / `search_docs` over guessing).

```json
{
  "tag": "bento-grid",
  "attrs": { "columns": 2, "gap": "24px" },
  "style": { "position": "absolute", "left": "72px", "top": "72px", "width": "936px", "height": "420px" },
  "children": [
    {
      "tag": "bento-card",
      "attrs": { "span": 1, "title": "Monthly active users", "accent": "#6366f1" },
      "children": [
        { "tag": "icon", "attrs": { "set": "lucide", "name": "users", "size": 44, "color": "#22d3ee" } },
        { "tag": "text", "content": "4.8M", "style": { "fontSize": "96px", "fontWeight": 800, "color": "#f8fafc" } }
      ]
    }
  ]
}
```

For metric cards, pair `<bento-card>` with `<icon>` and a CSS grid (`display: "grid"`, `gridTemplateColumns`, `gap`). Use `<diagram>` (native, zero plugin) or `<math>` for editorial centerpieces. Check icon names via `search_icons` / `get_icon` — unknown icons are validation errors.

---

## 5. HiDPI, Formats & Transparent Badges

- **HiDPI (`scale: 2.0`):** logical layout stays in design pixels; physical output doubles via `render_scale` (for example logical `1080x1080` at `scale: 2.0` → `2160x2160`). Set per image or in `meta`; max scale `4.0`, capped at `16384` px per side and `64_000_000` pixels.
- **Formats & quality:** `png` (lossless, alpha), `jpeg` (smaller, alpha flattened onto black), `webp` (alpha + real `quality`). Raise `quality` to ~90–95 for text/detail, lower to 25–60 for small thumbnails. `--format`, `--quality`, `--scale`, and `--width` override project settings at render time.
- **Transparent PNG/WebP badges/stickers:** set `"background": "transparent"` on the image (or `meta`), keep the content inside a centered safe shape so corners/edges remain alpha 0, and set `"includeOverlays": false` so watermarks do not pollute transparency. JPEG cannot preserve alpha — use PNG or WebP.
- **Alpha-safe QA:** verify corner pixels remain transparent in PNG/WebP and that opaque content has alpha 255.

---

## 6. Visual QA & Dispatch

Always validate → render → inspect before delivering:

1. **Validate 0 errors, 0 warnings:** `j2v validate project.json --json` or MCP `validate_project`. Fix timing-field warnings in settled images and video-only tag warnings.
2. **Render & inspect:** call MCP `render_images` with `includeImages: true` to see inline previews and JSON metadata (`width`, `height`, `logicalWidth`, `logicalHeight`, `scale`, `format`, `bytes`), and `inspectOverlay: true` when checking layout bounds/safe zones (`inspect` metadata). Use `only` to spot-check specific IDs/ranges and `output` to control files.
3. **Check the output:** confirm pixel dimensions match `logical × scale`, format/quality bytes look sane, text does not overflow the canvas, and transparent badges have clean alpha edges.
4. **CLI fallback:** `j2v images project.json -o .j2v/images --json`; `j2v render project.json` auto-dispatches image projects. Keep all rendered outputs inside `.j2v/`.
5. **Remote server:** `render_images` (with `projectId` where supported), or `POST /api/projects/{id}/images` and `POST /api/images` — see `get_doc reference/image-projects`.

```sh
j2v validate examples/social-kit-images.json --json
j2v images examples/social-kit-images.json -o .j2v/social-kit --json
j2v images examples/social-kit-images.json --only transparent-sticker --scale 2 --inspect-overlay -o .j2v/sticker.png --json
```

---

## 7. Pitfalls

- Both `scenes` and `images` in the same file → validation error.
- `narrator`, `audio`, `captions`, `presenter` in settled images → warning (static mode has no speech/audio).
- `start`/`duration`/`animationIn` on settled image nodes → stripped with warning; add `at` if motion is intended.
- `output` or `$ref` escaping the output/project directory → rejected (`..`, absolute paths, drive prefixes).
- `scale` outside `0.1..=4.0`, `quality` outside `1..=100`, or unknown format → validation errors.
- Mixing `output` overrides that resolve to the same filename overwrites earlier files; keep explicit output names unique.
