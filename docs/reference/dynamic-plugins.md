# Dynamic C ABI Plugins Reference

J2V implements a modular **dynamic C ABI plugin architecture** for compute-intensive extensions:
- **`j2v-math`**: High-precision vector formula typesetting powered by [Typst](https://typst.app/) and bundled New Computer Modern math fonts.
- **`j2v-3d`**: Hardware-accelerated 3D primitives, camera trajectories, and GLTF/GLB/OBJ model rendering powered by Kiss3d and WGPU.

The core `j2v-cli` and `j2v-render` crates maintain **zero static link dependencies** on Typst, Kiss3d, or WGPU. Shared libraries are discovered and loaded at runtime via `libloading` using stable C-compatible ABIs. If an extension library is absent or fails to load, the engine logs a diagnostic warning and renders a stylized fallback preview card without crashing or aborting the video render.

---

## 1. Platform Artifacts & Naming

Dynamic plugins compile as shared C dynamic libraries (`cdylib`):

| Extension | Platform | Artifact Filename | Cargo Build Command |
| :--- | :--- | :--- | :--- |
| **Typst Math (`j2v-math`)** | Windows | `j2v_math.dll` | `cargo build -p j2v-math --release` |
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

When the engine encounters a `<math>`, `<typst>`, or `<3d>` node during layout measurement or frame rendering, it searches candidate paths in the following strict order (highest priority first):

```mermaid
flowchart TD
    EnvVar["1. Environment Variable Override<br>(J2V_MATH_PLUGIN or J2V_3D_PLUGIN)"] -->|Not set or missing| ExeDir["2. Executable Directory<br>&lt;exe_dir&gt;/&lt;plugin&gt;"]
    ExeDir -->|Not found| ExeSub["3. Executable Subdirectories<br>&lt;exe_dir&gt;/extensions/, plugins/, lib/"]
    ExeSub -->|Not found| CwdDir["4. Working Directory<br>./&lt;plugin&gt;, ./extensions/, ./plugins/"]
    CwdDir -->|Not found| BuildDir["5. Cargo Build Output<br>./target/release/, ./target/debug/<br>./rust/target/release/, ../target/release/"]
    BuildDir -->|Not found| FallbackCard["6. Graceful Degradation<br>Render Stylized Preview Card"]
```

### Detailed Search Paths

1. **Environment Variable Override**:
   - `J2V_MATH_PLUGIN`: Direct filesystem path to the math dynamic library file.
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

## 3. Typst Math Plugin ABI (`j2v-math`)

The math plugin compiles Typst math markup into standalone vector SVG documents with intrinsic bounding dimensions.

### 3.1 ABI Version & Data Structures

The math plugin operates on **ABI Version 1**. All structs adhere to `#[repr(C)]` layout:

```c
#include <stdint.h>
#include <stdbool.h>

/**
 * Parameters passed from j2v-render to the math compiler.
 */
typedef struct {
    /** Null-terminated UTF-8 Typst math expression string (e.g. "$ E = m c^2 $"). */
    const char* formula;

    /** Base font size in points/pixels (default: 32.0). */
    float font_size;

    /** Text fill color packed as 0xRRGGBBAA 32-bit unsigned integer (default: 0xFFFFFFFF). */
    uint32_t color_rgba;

    /** Display mode: true = block display math, false = inline math. */
    bool display_mode;
} MathCompileParamsC;

/**
 * Results populated by the math compiler.
 */
typedef struct {
    /** Intrinsic rendered SVG width in points/pixels. */
    float width;

    /** Intrinsic rendered SVG height in points/pixels. */
    float height;

    /**
     * Null-terminated UTF-8 SVG XML string.
     * Allocated by callee; MUST be freed via j2v_math_free_string().
     */
    char* svg_data;

    /**
     * Null-terminated UTF-8 error message if compilation failed.
     * Allocated by callee; MUST be freed via j2v_math_free_string().
     */
    char* error_msg;
} MathCompileResultC;
```

### 3.2 Exported C ABI Functions

The shared library must export the following `extern "C"` functions with unmangled symbols:

#### `j2v_math_version`
```c
uint32_t j2v_math_version(void);
```
- **Description**: Returns the supported ABI version.
- **Return Value**: Must return `1`. Any other value causes `j2v-render` to reject the plugin.

#### `j2v_math_compile`
```c
int32_t j2v_math_compile(const MathCompileParamsC* params, MathCompileResultC* result);
```
- **Description**: Compiles the Typst formula specified in `params` into vector SVG.
- **Parameters**:
  - `params`: Non-null pointer to initialized `MathCompileParamsC`.
  - `result`: Non-null pointer to zero-initialized `MathCompileResultC`.
- **Return Value**:
  - `0`: Success. `result->svg_data` contains the SVG payload; `result->width` and `height` contain dimensions.
  - Non-zero: Failure. `result->error_msg` contains diagnostic information.

#### `j2v_math_free_string`
```c
void j2v_math_free_string(char* ptr);
```
- **Description**: Deallocates strings allocated by the math plugin (`svg_data` or `error_msg`).
- **Memory Ownership Rule**: Because memory allocators may differ across compiler toolchains and DLL boundaries, the host application (`j2v-render`) **never** calls `free()` on returned string pointers directly; it always transfers ownership back via `j2v_math_free_string()`.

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

When Typst math compilation fails or `j2v-math` is missing:
- **Geometry**: Rounded rectangle matching `style.borderRadius` (minimum `8.0px`).
- **Background**: Dark semi-transparent card fill (`rgba(31, 36, 46, 0.85)`).
- **Border**: Subtle slate stroke (`1.5px rgba(97, 107, 133, 0.6)`).
- **Icon & Formula**: Displays `∑ <formula>` (truncated with `...` if exceeding 27 characters) in crisp off-white text (`rgba(217, 224, 242, 0.9)`).
- **Diagnostics**: A single non-fatal diagnostic warning is emitted to `stderr` upon the first encounter; subsequent frames render silently without log spam.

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

# 2. Render a single frame containing math and 3D nodes
j2v frame examples/math-and-3d-demo.json -t 2.0s -o test-frame.png

# 3. Test explicit plugin override via environment variable
$env:J2V_MATH_PLUGIN = "C:\rust\target\release\j2v_math.dll"
$env:J2V_3D_PLUGIN = "C:\rust\target\release\j2v_3d.dll"
j2v frame examples/math-and-3d-demo.json -t 2.0s -o test-frame-plugins.png

# 4. Measure 3D render stage profiling overhead
$env:J2V_PROFILE = "1"
j2v render examples/math-and-3d-demo.json -o out.mp4
# Inspect profiler output: prints total ms and percentage spent in 3D readback
```
