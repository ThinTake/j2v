# Changelog

All notable changes to **J2V** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.20] - 2026-12-16

### Added
- **JSON-to-Image Rendering (`images[]`):**
  - First-class static and motion-frozen multi-image rendering reusing the full CSS, HTML, Taffy, Skia, template, theme, variable, and overlay engine with zero FFmpeg or audio overhead.
  - Settled-by-default sampling plus optional per-image `at` (`"1.5s"`, `"50%"`, `"45f"`), `width`/`height`, `background` (including `"transparent"`), `format` (`png`, `jpeg`, `webp`), `quality` (`1..=100`), `scale` (`0.1..=4.0`), `output`, `includeOverlays`, and `$ref` modularity.
  - CLI `j2v images` command with auto-detection across `j2v validate`, `j2v render`, `j2v bundle`, `j2v split`, and `j2v schema --section image`.
  - MCP `render_images` tool (local stdio and remote HTTP server) and REST endpoints (`POST /api/projects/{id}/images`, `POST /api/images`).
  - Dedicated `j2v-image` agent skill (`docs/agent/image-projects.md`) and `examples/social-kit-images.json`.
- **HTML & CSS Conformance:**
  - 292 implemented CSS properties backed by WPT conformance vectors (`6,355` active pass target) and 118 built-in HTML/J2V tags with Inline Formatting Context (IFC), Flexbox, Grid, `@keyframes`, and SVG SMIL animation support.
- **Agent & Server Ecosystem:**
  - Native stdio (`j2v mcp`) and HTTP streamable (`j2v-server`) MCP servers, OIDC Resource Server authentication, embedded single-source docs (`j2v docs`), vendored offline icon packs (`j2v icons`), and installable agent skills (`j2v-video`, `j2v-image`, `j2v-server-video-author`, `j2v-rhai-templates`).
- **Release Automation & Community Docs:**
  - GitHub Actions release workflow building portable Linux and Windows distributions, plus `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, and issue/PR templates.

### Changed
- Renamed primary local video skill from `j2v-video-author` to `j2v-video` (retaining `j2v-video-author` as a backwards-compatible alias in `j2v skill`).
- Updated `docker-compose.yml` to build `j2v-server`, `supertonic`, and `aligner` from local Dockerfiles by default.
