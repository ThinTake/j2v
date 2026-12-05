# `j2v-preview`

Native, read-only live preview utility for J2V projects—scrub timelines, step frames, listen to synchronized 48 kHz audio, and switch preview resolution without encoding an MP4.

Built with [`anomalyco/rune`](https://github.com/anomalyco/rune) on top of [`j2v-live-core`](../../crates/j2v-live-core), and distributed under the repository's [J2V Source-Available License & Community Trust Covenant](../../LICENSE).

---

## Features

- **Real-Time Skia Viewport:** Renders project frames directly via `j2v-render` and presents zero-copy straight-alpha RGBA8 textures (`rune::Pixels::set_shared`), preserving aspect ratio (`SurfaceFit::Fit`) and showing a dark backdrop for transparent projects.
- **Timeline Scrubber & Scene Rail:** Seek to any point on the timeline, inspect scene boundaries, and track exact `mm:ss.ss` timecodes and frame indices (`f<current>/<last>`).
- **Play / Pause (`Space`):** Sample-accurate playback synchronized to the pre-mixed 48 kHz stereo audio bus via `cpal` (with an automatic wall-clock fallback when muted or on headless systems without audio hardware).
- **Frame Stepping (`←` / `→`):** Step backward or forward 1 frame at a time (or ±10 frames with `Shift`).
- **Audio Volume & Mute (`M`):** Adjust playback volume (`0%–100%`) or mute/unmute in real time without re-mixing or resetting the playhead.
- **Preview Quality Switch (`Auto | 25% | 50% | 75% | 100%`):**
  - Uses true scaled Skia rasterization (`RenderContext::new_scaled`) while keeping Taffy layouts at logical project dimensions, reducing pixel fill up to 16× at `25%` without shifting layout or text wrapping.
  - Defaults to **`Auto`**, starting at `100%` and stepping down automatically (`100% → 75% → 50% → 25%`) if frame render times exceed the project's real-time frame budget.

---

## Usage

### Launching via `j2v` CLI

When `j2v-preview` is installed alongside `j2v` (or available on `PATH`):

```bash
# Open interactive preview at the start of project.json (Auto quality)
j2v preview project.json

# Jump to a specific timestamp or scene selector
j2v preview examples/narrator-demo.json --time "scene-english-narration@50%"

# Start at 50% preview quality with audio muted
j2v preview project.json --quality 50 --muted
```

### Launching `j2v-preview` Directly

```bash
j2v-preview [PROJECT] [OPTIONS]
```

| Flag | Values | Default | Description |
| :--- | :--- | :--- | :--- |
| `[PROJECT]` | Path to `.json` | `project.json` | J2V project file to load and preview |
| `-t, --time <TIME>` | `1.5s`, `500ms`, `45f`, `50%`, `scene@50%` | `0s` | Initial playhead position |
| `-q, --quality <QUALITY>` | `auto`, `25`, `50`, `75`, `100` (or `0.25`..`1.0`) | `auto` | Initial rasterization quality |
| `--muted` | Flag | `false` | Start with audio muted |

### Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Space` / Media Play-Pause | Play / Pause |
| `←` / `→` | Step −1 / +1 frame (pauses if playing) |
| `Shift + ←` / `Shift + →` | Step −10 / +10 frames |
| `M` | Mute / Unmute audio |
| `0` | Switch quality to `Auto` |
| `1` / `2` / `3` / `4` | Switch quality to `25%` / `50%` / `75%` / `100%` |

---

## Building from Source

### Why `apps/j2v-preview` Is a Standalone Cargo Workspace

`apps/j2v-preview` defines its own `[workspace]` in [`Cargo.toml`](Cargo.toml) and is excluded from the root `j2v-rust` workspace:
1. `anomalyco/rune` requires root-level `[patch.crates-io]` overrides (`winit`, `wgpu-hal`, `naga`, `parley_engine`, `sctk-adwaita`, `accesskit_*`), whereas `crates/j2v-3d` links `vendor/kiss3d` (`wgpu = "30"`, `winit = "0.30"`). Keeping `apps/j2v-preview` separate avoids `[patch.crates-io]` collisions.
2. Headless `j2v` CLI, `j2v-server`, and Docker builds never pull in desktop GUI, windowing, or `wgpu` dependencies.

### Windows (`PowerShell`)

Per the repository's short-path requirement, set `CARGO_TARGET_DIR` and `CARGO_HOME` before invoking `cargo`:

```powershell
$env:CARGO_TARGET_DIR = "C:\rust\target"
$env:CARGO_HOME = "C:\rust\cargo_home"

# Run unit & headless UI invariant tests
cargo test --manifest-path apps/j2v-preview/Cargo.toml

# Lint with clippy
cargo clippy --manifest-path apps/j2v-preview/Cargo.toml --all-targets -- -D warnings

# Build debug or release binary
cargo build --manifest-path apps/j2v-preview/Cargo.toml
cargo build --manifest-path apps/j2v-preview/Cargo.toml --release
```

### Linux / macOS

On Debian/Ubuntu Linux, ensure Rune's windowing system libraries are installed (`libxkbcommon-dev`, `libwayland-dev`, `libxkbcommon-x11-0`):

```bash
cargo test --manifest-path apps/j2v-preview/Cargo.toml
cargo build --manifest-path apps/j2v-preview/Cargo.toml --release
```

### Headless Snapshot & Accessibility Inspection

`j2v-preview` includes deterministic fixture scenes (`ready`, `playing-50`, `muted-25`, `loading`, `error`) for headless visual and AccessKit verification:

```bash
# List available fixture scenes
j2v-preview --list-scenes

# Render a PNG snapshot and accessibility/layout tree into .j2v/
j2v-preview --snap .j2v/ready.png --tree .j2v/ready.json --scene ready --theme dark --size 1120x720 --scale 2
```

---

## License

Licensed under the **J2V Source-Available License & Community Trust Covenant** — see [`../../LICENSE`](../../LICENSE).
