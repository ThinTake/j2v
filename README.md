# J2V Native (Rust + Google Skia)

High-performance native JSON-to-Video renderer implemented in pure Rust, eliminating the browser/Chromium dependency while supporting declarative JSON projects with familiar CSS properties and narration synchronization.

---

## 1. Architecture Overview

The native engine is structured into modular workspace crates:

| Crate | Responsibility |
| :--- | :--- |
| **`j2v-types`** | Serde AST data model (`Project`, `Scene`, `Node`, `Style`), CSS camelCase deserializers, length/color parsers, variable substitution (`${var}`). |
| **`j2v-timeline`** | Nom-based grammar parser, topological DAG solver, cycle detection, narration word-count pace estimator, frame query engine (`get_frame_state`). |
| **`j2v-animation`** | Cubic-bezier and spring easing curves, entrance/exit presets (`fadeIn`, `fadeInUp`, `slideIn`, `zoomIn`, `bounceIn`), CSS transform decomposition, Oklab color interpolation, scene-cut math (eased progress, deterministic procedural masks/slices/drops). |
| **`j2v-layout`** | Style-to-Taffy converter, Flexbox/Grid computation, bounding box flattening into world coordinates. |
| **`j2v-render`** | Google Skia surface context (`RenderContext`), SkParagraph HarfBuzz/ICU typography, inline styled text (`<b>`, `<i>`), typewriter effect, image decoder with `object-fit`, shapes, drop shadows, borders. |
| **`j2v-math`** | Independent dynamic library extension (`cdylib`) providing Typst mathematical notation and formula rendering with bundled vector fonts. |
| **`j2v-3d`** | Independent dynamic library extension (`cdylib`) providing hardware-accelerated 3D rendering, geometric primitives, glTF/GLB models, and timeline math animations via WGPU & Kiss3d. |
| **`j2v-encoder`** | In-memory RGBA to PNG image encoder, contact-sheet filmstrip generator (`create_filmstrip`). |
| **`j2v-audio`** | Symphonia decode-once cache, rubato single-resample to 48 kHz, equal-power-pan offline mixer (`audio` nodes, `video` audio, project `audio[]` tracks). |
| **`j2v-cli`** | Standalone unified CLI (`j2v`) with commands for timeline inspection, single-frame PNG rendering, filmstrip generation, and streaming MP4 video rendering. |


---

## 2. CLI Usage

The engine compiles to a single standalone executable: `j2v` (23MB unstripped).

### Subcommands

```bash
# 1. Timeline Duration & DAG Inspection (< 1ms)
./target/release/j2v duration project.json [--json]
./target/release/j2v inspect project.json [--json]

# 2. Render Single Frame to PNG
./target/release/j2v frame project.json --time 1.5s -o frame.png

# 3. Generate Contact Sheet / Filmstrip
./target/release/j2v strip project.json -n 6 --columns 3 -o strip.png

# 4. Stream Render Full MP4 Video
./target/release/j2v render project.json -o output.mp4 [--fps 30] [--no-audio] [--audio-codec aac] [--audio-bitrate 320k] [--audio-rate 48000]
```

---

## 3. Core Features Implemented

- **Narration Synchronization:**
  - Relative start/end references (e.g. `speech@start + 0.2s`, `speech@end + 0.5s`, `voice@50%`).
  - Dynamic `until:target|minDur` expressions (e.g. `until:outro@start + 0.5s|2s`).
  - Speech duration estimation from word count at configurable reading pace (WPM).
  - Topological cycle detection preventing infinite dependency loops.
- **Taffy Flexbox Layout Bridge:**
  - Automatic intrinsic text measurement using HarfBuzz glyph shaping without browser reflow.
  - Full support for Flex direction (row, column), alignment, justification, gap, padding, and margin.
- **Skia Visual Painter:**
  - Box styling: background color, linear/radial gradients, border radius, borders, and soft drop shadows.
  - Typography: multiline text wrapping, custom fonts, weights, alignments, inline markup spans (`<b>`, `<i>`, `<br>`), and typewriter effect.
  - Image rendering: local and remote assets with `object-fit` (`contain`, `cover`, `fill`).
  - Shapes: circles, ovals, rectangles, lines, and SVG paths (`<path d="...">`).
- **QR Codes (`<qrcode>`):**
  - ISO/IEC 18004 encoding via the `qrcode-generator` crate (matrix only, pulled in with `default-features = false, features = ["qr"]` so it adds **zero** transitive dependencies).
  - Every visual detail is drawn by j2v with Skia primitives — no SVG string, no per-frame parse: 6 body-module shapes (`square`, `rounded`, `dots`, `extra-rounded`, `classy`, `classy-rounded`), 4 finder-ring shapes and 4 finder-dot shapes (`cornersSquareType` / `cornersDotType`), independent `dotsColor` / `cornersColor` / `backgroundColor` (omit or use `transparent` for none), and a `margin` quiet zone of 0–16 modules.
  - `logo` overlays a centred image (relative path, URL, or `data:` URI) with a contrast backdrop; `logoSize` 0.05–0.5 and `logoMargin` 0–0.2 control it. Because a logo destroys recoverable modules, setting `logo` silently raises `errorCorrection` to `H` when the level is `L`, `M` or unset.
  - `errorCorrection` accepts `L` / `M` / `Q` / `H` (default `M`). Encoded symbols are memoized in a `QrMatrixCache` keyed by payload + level, so repeated frames cost nothing.
  - Symbol output is byte-for-byte parity with the TypeScript `<qrcode>` node. See `examples/qrcode-node-demo.json` (6 scenes, 47 codes, every option labeled on screen) — regenerate with `python3 examples/generate_qrcode_demo.py`.
- **High-Performance In-Memory Pipeline:**
  - Zero-intermediate-disk-IO MP4 rendering by piping raw RGBA buffers directly into FFmpeg stdin.
  - Sub-millisecond timeline DAG evaluation.
- **Scene Transitions (one cut, one effect):**
  - `scene.transition = {"preset", "duration", "easing"?, params?}` governs the cut from the previous scene into this one (first scene arrives from the project background); optional project-level `outro` fades the video end into the background. Cut time is shared (overlap), clamped to half of the shorter adjacent scene; `cut` is a hard cut with no overlap.
  - Basics: `cut`, `fade`, `dissolve`, `fadeToBlack`, `slideLeft/Right/Up/Down`, `wipeLeft/Right/Up/Down`, `zoomIn`, `zoomOut`.
  - Wipe family: `diagonalWipe` (`angle` deg, `feather` 0..1 soft edge).
  - `blinds` (`count` slats, `direction: horizontal|vertical`, staggered).
  - `pixelate` (block-mosaic dissolve), `paintBrush` (procedural brush-stroke reveal, `count` strokes), `liquidStreaks` (`intensity`), `liquidDrops` (`count`).
  - `glitch` (RGB-split slice displacement, ends with a punch), `glitchReveal` (resolves clean), `pageTurn` (2D corner curl with shadow + backface).
  - During a cut both scenes render to reused scratch surfaces and composite once; steady-state frames keep the direct-draw fast path. All procedural noise is seeded (`seed` param, default hashes the scene id) so renders are reproducible. See `examples/transition-showcase.json` (all presets) and `examples/transition-demo.json` + `examples/assets/transition-demo.mp4` (45s demo covering every preset and option, labeled on screen).
- **Lossless-until-encode Audio:**
  - `audio` nodes + `video` audio streams + project-level `audio[]` tracks, each with `start`, `duration`, `volume`, `loop`, `offset`, `pan`, `muted` (`playbackRate` on nodes).
  - Symphonia decode-once (WAV/MP3/AAC/OGG/FLAC/ALAC), single rubato FFT resample to 48 kHz, `f32` mix bus with equal-power panning, one final AAC encode (`-b:a 320k` default, `-c:v copy` so video is untouched by the audio mux).
- **Mathematical Notation (`<math>` / `<typst>`):**
  - Powered by [Typst](https://github.com/typst/typst) and rendered into native Skia vector paths with embedded New Computer Modern Math fonts.
  - Packaged as an independent dynamic extension (`libj2v_math.so` / `j2v_math.dll` / `libj2v_math.dylib`) loaded at runtime via `libloading` on demand. The core `j2v` binary has **zero** static or dynamic link-time dependencies on Typst.
  - Supports scaling modes (`attrs.fit`: `"contain"`, `"cover"`, `"fill"`, `"none"`), CSS styling (`color`, `fontSize`, `backgroundColor`, `borderRadius`, `padding`, `border`), and intrinsic Taffy layout measurements.
  - Resilient fallback: renders a stylized card if the dynamic extension is not installed or if an equation contains syntax errors.
  - See [`docs/typst-node.md`](docs/typst-node.md) and [`examples/typst-math-demo.json`](examples/typst-math-demo.json).
- **3D Animation & Models (`<3d>`):**
  - Hardware-accelerated offscreen 3D rendering pipeline powered by WGPU and Kiss3d.
  - Packaged as an independent dynamic extension (`libj2v_3d.so` / `j2v_3d.dll` / `libj2v_3d.dylib`) loaded at runtime on demand. The core `j2v` binary has **zero** static or dynamic link-time dependencies on Kiss3d or WGPU.
  - **True Alpha Transparency**: Headless offscreen render targets preserve alpha channels, seamlessly blending 3D objects over Skia 2D gradient backdrops, frosted glassmorphism cards, and text layers.
  - **Procedural Timeline Math Animations**: Evaluates dynamic mathematical expressions in rotation and position (`sin(time * N)`, `cos(time * N)`, `time * 60`) per frame.
  - **Declarative Primitives & glTF/GLB Models**: Supports cubes, spheres, cylinders, cones, custom triangle meshes, and external `.glb`/`.gltf` model files with skeletal animation timeline synchronization.
  - Resilient fallback: renders an isometric 3D wireframe preview card if the extension is missing or unaccelerated.
  - See [`docs/3d-node.md`](docs/3d-node.md) and [`examples/3d-demo.json`](examples/3d-demo.json).

---

## 4. Building from Source

### Prerequisites

| Platform | C/C++ Compiler & Build Tools | Graphics & System Dependencies | Media Encoder |
| :--- | :--- | :--- | :--- |
| **Linux** (Debian/Ubuntu) | `build-essential`, `clang`, `pkg-config`, `python3` | `libfontconfig1-dev`, `libssl-dev`, `libgl1-mesa-dev` | `ffmpeg` (`sudo apt install ffmpeg`) |
| **Linux** (Fedora/RHEL) | `gcc`, `gcc-c++`, `clang`, `pkg-config`, `python3` | `fontconfig-devel`, `openssl-devel`, `mesa-libGL-devel` | `ffmpeg` (`sudo dnf install ffmpeg`) |
| **Linux** (Arch) | `base-devel`, `clang`, `pkg-config`, `python3` | `fontconfig`, `mesa` | `ffmpeg` (`sudo pacman -S ffmpeg`) |
| **macOS** | Xcode Command Line Tools (`xcode-select --install`), `python3` | Native Metal / OpenGL / CoreText | `ffmpeg` (`brew install ffmpeg`) |
| **Windows** | Visual Studio 2022 (with *Desktop development with C++* workload) | Windows 10/11 SDK | `ffmpeg` (`winget install Gyan.FFmpeg`) |

Ensure the **Rust toolchain** (1.75+ or latest stable) is installed via [rustup.rs](https://rustup.rs/):
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### Build Commands

```bash
# Clone and enter the rust directory
cd rust

# 1. Build the core j2v CLI (standalone, decoupled from Typst & 3D)
cargo build -p j2v-cli                  # Debug build
cargo build --release -p j2v-cli        # Release build (target/release/j2v)

# 2. Build the optional dynamic math extension (Typst + NewCMMath font)
cargo build -p j2v-math                 # Debug cdylib
cargo build --release -p j2v-math       # Release cdylib (target/release/libj2v_math.so)

# 3. Build the optional dynamic 3D animation extension (WGPU + Kiss3d)
cargo build -p j2v-3d                   # Debug cdylib
cargo build --release -p j2v-3d         # Release cdylib (target/release/libj2v_3d.so)
```

The resulting binaries are generated at:
- **Core CLI**:
  - Linux / macOS: `target/release/j2v`
  - Windows: `target/release/j2v.exe`
- **Dynamic Math Extension (`cdylib`)**:
  - Linux: `target/release/libj2v_math.so`
  - macOS: `target/release/libj2v_math.dylib`
  - Windows: `target/release/j2v_math.dll`
- **Dynamic 3D Animation Extension (`cdylib`)**:
  - Linux: `target/release/libj2v_3d.so`
  - macOS: `target/release/libj2v_3d.dylib`
  - Windows: `target/release/j2v_3d.dll`

### Dynamic Extension Discovery

When encountering extension nodes (`<math>`, `<typst>`, `<3d>`), `j2v` searches for the respective dynamic library at runtime in the following locations:
1. Environment variables (`J2V_MATH_PLUGIN`, `J2V_3D_PLUGIN`) for explicit override paths.
2. Directly next to the `j2v` executable (`<exe_dir>/libj2v_math.so`, `<exe_dir>/libj2v_3d.so`).
3. An `extensions/` or `plugins/` directory next to the executable (`<exe_dir>/extensions/`).
4. Working directory or build target folders (`./target/release/`, `./target/debug/`).

If an extension is not found, `j2v` renders a styled fallback card without crashing or aborting the video render.

---

## 5. Packaging & Distribution Guide

### Distribution Package Anatomy

To ensure 100% rendering fidelity (text, code, CJK, symbols, math, and emoji) across clean systems without requiring users or OSes to preinstall dependencies, the distribution package bundles fonts and optional extensions:

```
j2v-<version>-<platform>-<arch>/
├── j2v                      # Executable (or j2v.exe on Windows)
├── extensions/              # Optional Dynamic Extensions
│   ├── libj2v_math.so       # Typst Math Extension (or .dll / .dylib)
│   └── libj2v_3d.so         # 3D Animation Extension (or .dll / .dylib)
├── assets/
│   └── fonts/               # Bundled Variable & Fallback Fonts (~85 MB)
│       ├── Google_Sans/     # UI & Text typography (Variable: GRAD,opsz,wght)
│       ├── Noto_Sans_Mono/  # Code & monospace typography (Variable: wdth,wght)

│       ├── Noto_Sans_JP/    # Japanese CJK fallback
│       ├── Noto_Sans_KR/    # Korean CJK fallback
│       ├── Noto_Sans_SC/    # Simplified Chinese CJK fallback
│       ├── Noto_Sans_TC/    # Traditional Chinese CJK fallback
│       ├── Noto_Sans_Symbols/   # Technical & math symbols
│       ├── Noto_Sans_Symbols_2/ # Miscellaneous pictographs & arrows
│       └── Noto_Color_Emoji/    # Full color emoji glyphs
├── README.md                # Usage & quickstart documentation
└── LICENSE                  # MIT & font OFL licenses
```

> **Zero-Copy Memory-Mapped Font Loading**:
> Font files are loaded via Skia's zero-copy memory mapping (`mmap`). Only the glyph tables actively used by the project are mapped into physical RAM (e.g. standard Latin videos consume < 15 MB RAM for fonts; CJK and Emoji tables are paged on demand).
>
> **Asset Resolution Priority**:
> The `j2v` binary automatically discovers its fonts at runtime via:
> 1. Environment variables: `J2V_FONTS_DIR` or `J2V_ASSETS_DIR`
> 2. Relative to executable: `<exe_dir>/assets/fonts` or `<exe_dir>/fonts`
> 3. Standard user data directory:
>    - Linux/macOS: `~/.local/share/j2v/fonts` (or `$XDG_DATA_HOME/j2v/fonts`)
>    - Windows: `%APPDATA%\j2v\fonts` or `%LOCALAPPDATA%\j2v\fonts`

---

### Platform-Specific Packaging Instructions

#### 1. Linux (`x86_64` & `aarch64`)

```bash
# 1. Build optimized release binaries
cargo build --release -p j2v-cli
cargo build --release -p j2v-math

# 2. Strip debug symbols (reduces binary size significantly)
strip target/release/j2v
strip target/release/libj2v_math.so

# 3. Assemble distribution folder
PKG_NAME="j2v-v0.1.0-linux-x86_64"
mkdir -p dist/${PKG_NAME}/assets dist/${PKG_NAME}/extensions

cp target/release/j2v dist/${PKG_NAME}/
cp target/release/libj2v_math.so dist/${PKG_NAME}/extensions/
cp -r assets/fonts dist/${PKG_NAME}/assets/
cp README.md dist/${PKG_NAME}/

# 4. Create tarball (.tar.gz)
tar -czvf dist/${PKG_NAME}.tar.gz -C dist ${PKG_NAME}
```

*For ARM64 Linux (e.g. AWS Graviton, Raspberry Pi 4/5):*
```bash
rustup target add aarch64-unknown-linux-gnu
cargo build --release -p j2v-cli -p j2v-math --target aarch64-unknown-linux-gnu
```

---

#### 2. macOS (Apple Silicon, Intel & Universal Binary)

On macOS, you can build native slices for Apple Silicon (`aarch64-apple-darwin`) and Intel (`x86_64-apple-darwin`), or package a single **Universal Binary** (`fat` binary) that runs natively on all Macs.

```bash
# 1. Add targets
rustup target add aarch64-apple-darwin x86_64-apple-darwin

# 2. Build both architectures
cargo build --release -p j2v-cli -p j2v-math --target aarch64-apple-darwin
cargo build --release -p j2v-cli -p j2v-math --target x86_64-apple-darwin

# 3. Create Universal Binaries using lipo
mkdir -p dist/universal/extensions
lipo -create -output dist/universal/j2v \
  target/aarch64-apple-darwin/release/j2v \
  target/x86_64-apple-darwin/release/j2v

lipo -create -output dist/universal/extensions/libj2v_math.dylib \
  target/aarch64-apple-darwin/release/libj2v_math.dylib \
  target/x86_64-apple-darwin/release/libj2v_math.dylib

# Verify architectures
lipo -info dist/universal/j2v
# Output: Architectures in the fat file: dist/universal/j2v are: x86_64 arm64

# 4. Strip symbols
strip dist/universal/j2v
strip dist/universal/extensions/libj2v_math.dylib

# 5. Ad-hoc codesign (or use your Apple Developer ID)
codesign --force --options runtime --sign - dist/universal/j2v
codesign --force --options runtime --sign - dist/universal/extensions/libj2v_math.dylib

# 6. Assemble package
PKG_NAME="j2v-v0.1.0-macos-universal"
mkdir -p dist/${PKG_NAME}/assets dist/${PKG_NAME}/extensions
cp dist/universal/j2v dist/${PKG_NAME}/
cp dist/universal/extensions/libj2v_math.dylib dist/${PKG_NAME}/extensions/
cp -r assets/fonts dist/${PKG_NAME}/assets/
cp README.md dist/${PKG_NAME}/

# 7. Create distribution archive
tar -czvf dist/${PKG_NAME}.tar.gz -C dist ${PKG_NAME}
# or: zip -r dist/${PKG_NAME}.zip dist/${PKG_NAME}
```

---

#### 3. Windows (`x86_64-pc-windows-msvc`)

In PowerShell (Visual Studio Developer Command Prompt or standard PowerShell with MSVC tools):

```powershell
# 1. Build optimized release binary and math extension
cargo build --release -p j2v-cli -p j2v-math

# 2. Assemble distribution folder
$PKG_NAME = "j2v-v0.1.0-windows-x64"
New-Item -ItemType Directory -Path "dist\$PKG_NAME\assets" -Force
New-Item -ItemType Directory -Path "dist\$PKG_NAME\extensions" -Force

Copy-Item "target\release\j2v.exe" "dist\$PKG_NAME\"
Copy-Item "target\release\j2v_math.dll" "dist\$PKG_NAME\extensions\"
Copy-Item -Recurse "assets\fonts" "dist\$PKG_NAME\assets\"
Copy-Item "README.md" "dist\$PKG_NAME\"

# 3. (Optional) Bundle static FFmpeg executable alongside j2v.exe
# If providing a fully self-contained zero-install bundle:
# Copy-Item "path\to\ffmpeg.exe" "dist\$PKG_NAME\"

# 4. Create ZIP archive
Compress-Archive -Path "dist\$PKG_NAME\*" -DestinationPath "dist\$PKG_NAME.zip" -Force
```

---

### Release Optimization Profile (`Cargo.toml`)

To achieve optimal runtime throughput and minimal binary footprint, add a dedicated release profile to [`rust/Cargo.toml`](file:///root/orca/workspaces/j2v-HiC/rust-viability/rust/Cargo.toml):

```toml
[profile.release]
opt-level = 3        # Maximum optimizations
lto = "thin"         # Link-Time Optimization across workspace crates
codegen-units = 1    # Maximize compiler optimization opportunities
panic = "abort"      # Eliminate panic unwinding tables for smaller binary size
strip = true         # Automatically strip symbols from binary output
```

With this profile:
- Compilation performs inter-procedural dead-code elimination.
- Stripped executable size drops to **~18–24 MB**.

---

### Automated Multi-Platform CI / Release Matrix (GitHub Actions)

Example `.github/workflows/release.yml` workflow for cross-compiling and producing release assets for all 3 operating systems:

```yaml
name: Release Builds

on:
  push:
    tags:
      - 'v*'

jobs:
  build:
    strategy:
      matrix:
        include:
          - os: ubuntu-latest
            target: x86_64-unknown-linux-gnu
            artifact_name: j2v-linux-x86_64
            archive_ext: tar.gz
            exe: j2v
            ext: libj2v_math.so
          - os: macos-latest
            target: aarch64-apple-darwin
            artifact_name: j2v-macos-arm64
            archive_ext: tar.gz
            exe: j2v
            ext: libj2v_math.dylib
          - os: windows-latest
            target: x86_64-pc-windows-msvc
            artifact_name: j2v-windows-x64
            archive_ext: zip
            exe: j2v.exe
            ext: j2v_math.dll

    runs-on: ${{ matrix.os }}

    steps:
      - uses: actions/checkout@v4

      - name: Install Rust
        uses: dtolnay/rust-toolchain@stable
        with:
          targets: ${{ matrix.target }}

      - name: Install Linux Dependencies
        if: runner.os == 'Linux'
        run: sudo apt-get update && sudo apt-get install -y libfontconfig1-dev ffmpeg

      - name: Build Release Binary & Math Extension
        run: cargo build --release -p j2v-cli -p j2v-math --target ${{ matrix.target }}
        working-directory: rust

      - name: Package Distribution
        shell: bash
        run: |
          cd rust
          DIR_NAME="${{ matrix.artifact_name }}-${{ github.ref_name }}"
          mkdir -p "dist/${DIR_NAME}/assets" "dist/${DIR_NAME}/extensions"
          cp "target/${{ matrix.target }}/release/${{ matrix.exe }}" "dist/${DIR_NAME}/"
          cp "target/${{ matrix.target }}/release/${{ matrix.ext }}" "dist/${DIR_NAME}/extensions/"
          cp -r assets/fonts "dist/${DIR_NAME}/assets/"
          cp README.md "dist/${DIR_NAME}/"
          
          if [ "${{ runner.os }}" = "Windows" ]; then
            7z a "dist/${DIR_NAME}.zip" "./dist/${DIR_NAME}/*"
          else
            strip "dist/${DIR_NAME}/${{ matrix.exe }}" || true
            strip "dist/${DIR_NAME}/extensions/${{ matrix.ext }}" || true
            tar -czvf "dist/${DIR_NAME}.tar.gz" -C dist "${DIR_NAME}"
          fi

      - name: Upload Artifacts
        uses: actions/upload-artifact@v4
        with:
          name: ${{ matrix.artifact_name }}
          path: rust/dist/*.${{ matrix.archive_ext }}
```

