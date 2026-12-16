# Phase 4: Visual Regression Tests, Docs, Skills, Example Corpus & Full Self-Check

**Prerequisites:** Phases 1–3 complete and green.  
**Goal:** Lock pixel-verified visual quality for JSON-to-Image rendering, document the workflow cleanly across reference docs, agent guides, and generated skills, ship a real multi-size example pack, and pass the complete repository verification suite.

---

## 1. Skia Pixel Regression Suite (`crates/j2v-render/tests/image_project_conformance.rs`)

Create deterministic Skia integration tests verifying every image-mode capability:
1. **Multi-size batch rendering:** One `ImageProject` containing 3 images (`320×320` PNG, `400×200` WebP, `240×120` JPEG) produces 3 valid encoded files with exact decoded dimensions and magic bytes (`\x89PNG`, `RIFF....WEBP`, `\xFF\xD8\xFF`).
2. **Transparent background alpha preservation:** `background: "transparent"` in PNG and WebP keeps corner alpha `0` while opaque content pixels have alpha `255`; JPEG cleanly flattens alpha without garbage pixels.
3. **HiDPI `scale: 2.0`:** Logical `200×100` image rendered at `scale: 2.0` produces a `400×200` pixel output where layout coordinates (`left: 50px`, `fontSize: 24px`) map cleanly to `2×` physical pixels.
4. **Settled-state default:** An image containing `<progress>` (`attrs.value: 0.75`), `<counter>` (`attrs.to: 100`), and a node with `animationIn` renders at **100% settled state** (full opacity, progress bar 75% filled) without setting `"at"`.
5. **Explicit `at` motion-freeze sampling:** An image with `at: "50%"` (or `at: "1.0s"`, `duration: "2s"`, `fps: 30`) containing a CSS `@keyframes` or `={{ progress }}` reactive node renders the exact midpoint pixel position, distinct from `at: "0s"` and `at: "100%"`.
6. **Shared bundled templates & `includeOverlays`:** An image using `<bento-grid>` / `<iphone>` expands and renders cleanly; a second image with `includeOverlays: false` omits the project watermark overlay while the first image paints it.
7. **Quality encoding:** JPEG `quality: 95` produces a larger byte stream than `quality: 25` on a gradient/detail canvas (proving `quality` is genuinely wired, not ignored).

---

## 2. Example Corpus (`examples/social-kit-images.json`)

Add a crisp, zero-network, self-contained multi-image example demonstrating:
- Shared `variables`, `styles`, `theme`, and `overlays` (subtle corner brand badge).
- 3 images in one file:
  1. `social-square` (`1080×1080` PNG) — metric card using bundled `<bento-card>` + `<icon>` + CSS grid.
  2. `og-banner` (`1200×630` WebP, `quality: 90`) — split editorial cover with `<math>` or `<diagram>` centerpiece.
  3. `transparent-sticker` (`600×600` PNG, `background: "transparent"`, `includeOverlays: false`) — alpha-transparent badge graphic.
- Verify `j2v validate examples/social-kit-images.json --json` returns **0 errors, 0 warnings** (and ensure `scripts/selfcheck.sh` validates it cleanly!).

---

## 3. Documentation & Skill Synchronization

1. **Reference Guide (`docs/reference/image-projects.md`):**
   - Full schema reference (`meta`, `images[]`, `$ref`, `format`/`quality`/`scale`, `includeOverlays`, settled vs. `at` sampling), CLI reference (`j2v images`), MCP tool reference (`render_images`), and HTTP server endpoints (`/api/projects/{id}/images`, `/api/images`).
   - Link from `docs/reference/README.md` (or top-level index) and `docs/reference/cli.md`.
2. **Agent Guide (`docs/agent/image-projects.md`):**
   - Compact agent authoring workflow: when to use `"images"` vs. `"scenes"`, reusing bundled `templates/` (and `at` for motion snapshots), HiDPI `scale: 2.0`, transparent PNG/WebP badges, and visual QA via `render_images` (`includeImages: true` / `inspectOverlay: true`).
   - Register in `docs/agent/README.md`.
3. **Sync Skill Templates (`docs/agent/SKILL.md`, `docs/agent/server-video-author.md`, `skills/`):**
   - Add a brief pointer in `docs/agent/SKILL.md` and `docs/agent/server-video-author.md` to `get_doc agent/image-projects` + `j2v images` / `render_images` for static graphics, thumbnails, carousels, and OG cards.
   - Sync generated copies under `skills/j2v-video-author/SKILL.md` and `skills/j2v-server-video-author/SKILL.md` (via `./target/debug/j2v skill install --skill all --force` when host libs allow, or exact copy verified by `python3 scripts/check-docs.py`).
4. **Update Master Plan Checkboxes:**
   - Mark Phases 1–4 `[x]` in `docs/plans/json-to-image/README.md`.

---

## 4. Final Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
python3 scripts/check-docs.py
python3 scripts/import-wpt-properties.py --self-test
python3 scripts/import-wpt-properties.py --audit-coverage
cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation -p j2v-template -p j2v-docs --locked
cargo check -p j2v-render --tests --locked
cargo check -p j2v-cli --tests --locked
cargo check -p j2v-server --tests --locked
```
*(On hosts with full Skia + ALSA link libraries, also run `cargo test -p j2v-render --test image_project_conformance --locked` and `bash scripts/selfcheck.sh`.)*
