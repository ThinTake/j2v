# Dynamic C ABI Plugins Reference

J2V implements a modular **dynamic C ABI plugin architecture** for compute-intensive extensions:
- **`j2v-math`**: Native LaTeX parsing/layout powered by [RaTeX](https://github.com/erweixin/RaTeX), embedded KaTeX fonts, and versioned DisplayList JSON for Skia rendering and equation morphing.
- **`j2v-3d`**: Hardware-accelerated 3D primitives, camera trajectories, and GLTF/GLB/OBJ model rendering powered by Kiss3d and WGPU.

The core `j2v-cli` and `j2v-render` crates maintain **zero static link dependencies** on RaTeX, Kiss3d, or WGPU. Shared libraries are discovered and loaded at runtime via `libloading` using stable C-compatible ABIs. If an extension library is absent or fails to load, the engine logs a diagnostic warning and renders a stylized fallback preview card without crashing or aborting the video render.

---

## 1. Platform Artifacts & Naming

Dynamic plugins compile as shared C dynamic libraries (`cdylib`):

| Extension | Platform | Artifact Filename | Cargo Build Command |
| :--- | :--- | :--- | :--- |
| **RaTeX Math (`j2v-math`)** | Windows | `j2v_math.dll` | `cargo build -p j2v-math --release` |
| | Linux | `libj2v_math.so` | `cargo build -p j2v-math --release` |
| | macOS | `libj2v_math.dylib` | `cargo build -p j2v-math --release` |
| **3D Kiss3d/WGPU (`j2v-3d`)** | Windows | `j2v_3d.dll` | `cargo build -p j2v-3d --release` |
| | Linux | `libj2v_3d.so` | `cargo build -p j2v-3d --release` |
| | macOS | `libj2v_3d.dylib` (or `libj2v_3d.so`) | `cargo build -p j2v-3d --release` |

> [!NOTE]
> On Windows, build artifacts are written to `$env:CARGO_TARGET_DIR\release\` (or `.\target\release\`). To compile dynamic plugins on Windows without hitting `MAX_PATH` limitations, set short target directories:
> ```powershell
> $env:CARGO_TARGET_DIR = "C:\rust\target"; $env:CARGO_HOME = "C:\rust\cargo_home"
> cargo build -p j2v-math --release
> cargo build -p j2v-3d --release
> ```

---

## 2. Discovery & Search Path Order

When the engine encounters a `math`, legacy `typst`, or `3d` node during layout measurement or frame rendering, it searches candidate paths in the following strict order (highest priority first):

```mermaid
flowchart TD
    EnvVar["1. Environment Variable Override<br>(J2V_RATEX_PLUGIN / J2V_MATH_PLUGIN or J2V_3D_PLUGIN)"] -->|Not set or missing| ExeDir["2. Executable Directory<br>&lt;exe_dir&gt;/&lt;plugin&gt;"]
    ExeDir -->|Not found| ExeSub["3. Executable Subdirectories<br>&lt;exe_dir&gt;/extensions/, plugins/, lib/"]
    ExeSub -->|Not found| CwdDir["4. Working Directory<br>./&lt;plugin&gt;, ./extensions/, ./plugins/"]
    CwdDir -->|Not found| BuildDir["5. Cargo Build Output<br>./target/release/, ./target/debug/<br>./rust/target/release/, ../target/release/"]
    BuildDir -->|Not found| FallbackCard["6. Graceful Degradation<br>Render Stylized Preview Card"]
```

### Detailed Search Paths

1. **Environment Variable Override**:
   - `J2V_RATEX_PLUGIN`: Preferred direct path to the math dynamic library file.
   - `J2V_MATH_PLUGIN`: Legacy alias for the math plugin path.
   - `J2V_3D_PLUGIN`: Direct filesystem path to the 3D dynamic library file.
2. **Current Executable Directory (`<exe_dir>`)**:
   - `<exe_dir>/<file_name>`
   - `<exe_dir>/extensions/<file_name>`
   - `<exe_dir>/plugins/<file_name>`
   - `<exe_dir>/lib/<file_name>`
3. **Current Working Directory (`./`)**:
   - `./<file_name>`
   - `./extensions/<file_name>`
   - `./plugins/<file_name>`
4. **Target Build Output Directories**:
   - `./target/release/<file_name>`
   - `./target/debug/<file_name>`
   - `./rust/target/release/<file_name>`
   - `./rust/target/debug/<file_name>`
   - `../target/release/<file_name>`
   - `../target/debug/<file_name>`

If all candidates fail to load, `get_math_plugin()` or `get_three_d_plugin()` returns an `Err(String)` detailing every searched path and OS loader error.

---

## 3. RaTeX Math Plugin ABI (`j2v-math`)

The math plugin parses LaTeX with RaTeX, validates the layout, and returns a versioned DisplayList JSON document in em units. J2V caches settled equations as Skia pictures and samples adjacent lists for morph transitions.

### 3.1 ABI Version & Data Structures

The math plugin uses **ABI Version 2**. The previous Typst SVG ABI Version 1 is intentionally rejected.

```c
#include <stdint.h>
#include <stdbool.h>

typedef struct {
    /** Null-terminated UTF-8 LaTeX equation. */
    const char* formula_ptr;

    /** Base font size in points/pixels. */
    float font_size;

    /** Default color packed as 0xRRGGBBAA. */
    uint32_t color_rgba;

    /** true = display style, false = inline/text style. */
    bool display_mode;
} MathCompileParamsC;

typedef struct {
    /** Intrinsic width in J2V units. */
    float width;

    /** Intrinsic total height (ascent + depth) in J2V units. */
    float height;

    /** Null-terminated UTF-8 DisplayList JSON; free with j2v_math_free_string. */
    char* display_list_json_ptr;

    /** Null-terminated UTF-8 error message; free with j2v_math_free_string. */
    char* error_ptr;
} MathCompileResultC;
```

DisplayList geometry is emitted in em units. Glyph items include both the logical `char_code` and a `glyph_code` normalized for the bundled KaTeX TTF cmap. Item variants are `GlyphPath`, `Line`, `Rect`, and `Path`.

### 3.2 Exported C ABI Functions

#### `j2v_math_version`
```c
uint32_t j2v_math_version(void);
```
Returns `2`.

#### `j2v_math_compile`
```c
int32_t j2v_math_compile(const MathCompileParamsC* params, MathCompileResultC* result);
```

Status codes:

- `0`: success; `display_list_json_ptr` contains JSON and dimensions are valid.
- `1`: parse, layout, validation, or serialization error; `error_ptr` contains details.
- `-1`: null argument.
- `-2`: caught panic inside the RaTeX pipeline.

The plugin wraps parse/layout/serialization in `catch_unwind`, caps formula size and display-item count, and never lets a Rust panic cross the C ABI.

#### `j2v_math_font_data`
```c
int32_t j2v_math_font_data(
    const char* font_id,
    const uint8_t** out_data,
    size_t* out_len
);
```

Returns immutable embedded KaTeX TTF bytes for IDs such as `Main-Regular`, `Math-Italic`, `AMS-Regular`, and `Size1-Regular`. The pointer remains valid for the plugin lifetime; Skia copies it during font registration. Status `1` means the font ID has no embedded face (for example CJK/emoji fallback IDs).

#### `j2v_math_free_string`
```c
void j2v_math_free_string(char* ptr);
```

Frees JSON/error strings allocated by the plugin. The host never calls the system allocator directly across the DLL boundary.

---
## 4. 3D Animation Plugin ABI (`j2v-3d`)

The 3D plugin renders hardware-accelerated 3D scenes (primitives, lighting, materials, cameras, and GLTF/GLB models) into offscreen RGBA8888 pixel buffers.

### 4.1 ABI Versions

The 3D plugin supports two ABI revisions:
- **ABI Version 1 (Stateless)**: Renders a single frame from scratch for each invocation via `j2v_3d_render_frame`.
- **ABI Version 2 (Stateful Scene Handles, Default)**: Creates persistent offscreen scene instances via `j2v_3d_scene_create`, retaining GPU vertex buffers, textures, and scene graphs across frames.

To force legacy ABI v1 mode, set the environment variable `J2V_3D_ABI=1`.

### 4.2 Exported C ABI Functions

```c
#include <stdint.h>
#include <stddef.h>

/** Queries 3D extension ABI version (returns 1 or 2). */
uint32_t j2v_3d_version(void);

/**
 * Creates an offscreen 3D scene instance from a JSON descriptor string.
 * Returns a 64-bit non-zero scene handle ID, or 0 on failure.
 */
uint64_t j2v_3d_scene_create(const char* descriptor_json);

/**
 * Renders an existing scene handle at timestamp into an RGBA8888 buffer.
 * Returns 0 on success, or a negative error status code.
 */
int32_t j2v_3d_scene_render(
    uint64_t scene_id,
    double time,
    uint32_t width,
    uint32_t height,
    uint8_t* output_rgba,
    size_t buffer_len
);

/**
 * Destroys a previously created scene instance and frees GPU resources.
 * Returns 0 on success.
 */
int32_t j2v_3d_scene_destroy(uint64_t scene_id);

/**
 * One-shot stateless frame rendering (ABI v1 & fallback).
 * Compiles descriptor JSON and renders a single frame.
 */
int32_t j2v_3d_render_frame(
    const char* descriptor_json,
    double time,
    uint32_t width,
    uint32_t height,
    uint8_t* output_rgba,
    size_t buffer_len
);

/**
 * Explicitly clears all cached offscreen GPU surfaces and Kiss3d window contexts.
 * Returns 0 on success.
 */
int32_t j2v_3d_clear_cache(void);
```

### 4.3 Error Status Codes

Functions returning `int32_t` status codes adhere to the following convention:

| Status Code | Identifier | Description | Engine Recovery Behavior |
| :--- | :--- | :--- | :--- |
| `0` | `SUCCESS` | Frame rendered successfully into buffer. | Composited to Skia canvas. |
| `-1` | `ERR_NULL_POINTER` | Null pointer passed for descriptor, output buffer, or handle. | Renders fallback card. |
| `-2` | `ERR_INVALID_JSON` | Invalid UTF-8 or JSON syntax error in scene descriptor. | Logs error, renders fallback card. |
| `-3` | `ERR_BUFFER_TOO_SMALL`| `buffer_len < width * height * 4` bytes. | Logs error, renders fallback card. |
| `-4` | `ERR_RENDER_FAILED` | Internal Kiss3d/WGPU pipeline or shader compilation failure. | Logs error, renders fallback card. |
| `-5` | `ERR_UNKNOWN_SCENE_ID`| Scene handle ID is invalid or worker process respawned. | **Self-healing**: Invalidate handle cache, recreate scene once, and retry. |

### 4.4 Premultiplied Alpha & Compositing Invariant

Offscreen Kiss3d instances render against transparent black `rgba(0, 0, 0, 0)` using standard alpha blending (`SrcAlpha` / `OneMinusSrcAlpha`). This yields **inherently premultiplied RGB channels**.

`j2v-render` wraps the returned pixel buffer in Skia as:
```rust
let info = ImageInfo::new(
    ISize::new(w as i32, h as i32),
    ColorType::RGBA8888,
    AlphaType::Premul,
    None,
);
```
> [!IMPORTANT]
> Marking the buffer as `AlphaType::Unpremul` would cause Skia to multiply RGB by alpha a second time when compositing onto the canvas, producing dark halo fringes around 3D silhouettes. `AlphaType::Premul` ensures seamless anti-aliasing against arbitrary video backgrounds.

---

## 5. Graceful Fallback Preview Cards

When dynamic plugins are absent, unloadable, or encounter fatal runtime errors, **the video render never aborts or crashes**. Instead, `j2v-render` paints a high-aesthetic preview card matching the node's layout dimensions:

### 5.1 Math Node Fallback Card

When RaTeX parsing/layout fails, the plugin uses an unsupported ABI, or `j2v-math` is missing:
- **Geometry**: Rounded rectangle matching `style.borderRadius` (minimum `8.0px`, minimum `120x40px`).
- **Background**: Dark red semi-transparent card fill (`Color4f(0.22, 0.08, 0.08, 0.92)`).
- **Border**: Red stroke (`2.0px Color4f(0.92, 0.28, 0.28, 0.9)`).
- **Icon & Formula**: Displays `⚠ RaTeX Math: <formula>` (truncated to 26 characters + `...` if exceeding 30 characters) in light rose text (`Color4f(0.98, 0.85, 0.85, 1.0)`).
- **Diagnostics**: Warnings to `stderr` are throttled after 5 occurrences to avoid slowing down rendering loops.

### 5.2 3D Node Fallback Card

When `j2v-3d` is missing or offscreen GPU rendering fails:
- **Geometry**: Rounded rectangle matching `style.borderRadius` (minimum `8.0px`).
- **Background**: Deep obsidian card fill (`rgba(20, 26, 38, 0.88)`).
- **Border**: Neon cyan border stroke (`1.5px rgba(89, 115, 166, 0.7)`).
- **Centerpiece**: Procedurally rendered **isometric wireframe cube** drawn with cyan anti-aliased vectors (`rgba(102, 179, 242, 0.85)`).
- **Label**: Displays `[3D] <src>`, `[3D] <primitive>`, or `[3D Scene]`.
- **Diagnostics**: Warnings to `stderr` are throttled after 5 occurrences to avoid slowing down rendering loops.

---

## 6. Complete Verification & Testing Workflow

To verify dynamic plugin loading and inspect fallback rendering from the CLI:

```powershell
# 1. Verify build artifacts
ls target\release\*.dll

# 2. Render single frames containing math and 3D nodes
j2v frame examples/ratex-math-demo.json -t 2.0s -o .j2v/test-math.png
j2v frame examples/3d-demo.json -t 2.0s -o .j2v/test-3d.png

# 3. Test explicit plugin override via environment variable
$env:J2V_RATEX_PLUGIN = "C:\rust\target\release\j2v_math.dll"
$env:J2V_3D_PLUGIN = "C:\rust\target\release\j2v_3d.dll"
j2v frame examples/ratex-math-demo.json -t 2.0s -o .j2v/test-math-plugin.png
j2v frame examples/3d-demo.json -t 2.0s -o .j2v/test-3d-plugin.png

# 4. Measure 3D render stage profiling overhead
$env:J2V_PROFILE = "1"
j2v render examples/3d-demo.json -o .j2v/out-3d.mp4
# Inspect profiler output: prints total ms and percentage spent in 3D readback
```
