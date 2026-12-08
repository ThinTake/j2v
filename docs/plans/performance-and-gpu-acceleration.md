# J2V-Rust Implementation Plan: Rendering Performance & Intel Iris Xe GPU Acceleration (Phases 1–5)

This plan is structured for autonomous execution by an AI coding agent. Every task is self-contained, compiles and passes tests independently, and specifies exact crate boundaries, file paths, Rust types, edge cases, Windows pitfalls, and verification commands.

> **Target Problem:** Rendering is CPU-bound and barely utilizes the GPU on Windows laptops with integrated **Intel(R) Iris(R) Xe Graphics**. All optimizations below preserve **zero quality loss** (identical resolution, FPS, CRF, audio bitrate, anti-aliasing, and blur fidelity).

---

## Global Architectural Invariants (Read Before Every Task)

1. **Zero Quality Loss:** Never lower resolution, FPS, CRF, audio bitrate, anti-aliasing, or blur accuracy. CPU/SIMD optimizations must produce **byte-identical** output; hardware encoder/GPU optimizations must preserve visual fidelity (PSNR >= 45 dB).
2. **Execute One Task at a Time:** Complete, test, and verify each task before starting the next. Never bundle multiple phases into one huge edit.
3. **Windows `MAX_PATH` Fix (Critical):** Before running `cargo` on Windows PowerShell, always set:
   ```powershell
   $env:CARGO_TARGET_DIR = "C:\rust\target"; $env:CARGO_HOME = "C:\rust\cargo_home"
   ```
4. **Hard Engine Invariants (Do Not Break):**
   - `crates/j2v-render/tests/sendcheck.rs` asserts that `ParagraphCache`, `ImageCache`, `VideoCache`, `BackgroundCache`, `SceneLayoutCache`, `ShaderCache`, `LottieCache`, `SvgCache`, `QrMatrixCache`, `MathCache`, and `SharedFontRegistry` are `Send + Sync`. Keep all of them `Send + Sync`.
   - `crates/j2v-render/tests/parallel_render.rs` asserts that 1-thread and 4-thread renders produce **byte-identical** frames in strict timeline order.
   - `crates/j2v-render/src/fonts.rs` `fonts::font_lock()` MUST still serialize every new Skia `ParagraphBuilder::build()` / shaping call.
   - Never call `.unwrap()`, `.expect()`, or `panic!()` on rendering hot paths — return `Result` or fall back cleanly.
   - Keep crate dependency direction strictly acyclic: `j2v-types` -> `j2v-timeline` -> `j2v-animation` / `j2v-layout` / `j2v-template` -> `j2v-render` -> `j2v-cli` / `j2v-server`.
   - Always write scratch `.mp4` / `.png` / `.wav` test outputs to `.j2v/` (git-ignored). Never leave artifacts in the repo root, `examples/`, or `crates/`.
5. **Pre-Commit Verification Gate (Run After Every Task):**
   ```bash
   cargo check --workspace
   cargo test -p j2v-render
   cargo test -p j2v-encoder
   cargo test -p j2v-cli
   ```
   If any Markdown documentation is modified, also run `python3 scripts/check-docs.py`.

---

## Task 0: Capture Baseline Benchmark (No Code Changes)

Before modifying any code, build **release** binaries (debug builds are 10x–30x slower in Skia glue, Taffy, and scalar YUV) and record baseline timings:

```bash
cargo build --release -p j2v-cli -p j2v-3d
mkdir -p .j2v
```

Run on 2–3 representative projects (e.g., `examples/css-animations-showcase.json`, `examples/3d-demo.json`, and a project with `<video>` or heavy text):

```powershell
# PowerShell (Windows)
$env:J2V_PROFILE = "1"
.\target\release\j2v.exe render examples\css-animations-showcase.json -o .j2v\base_sw.mp4
.\target\release\j2v.exe render examples\css-animations-showcase.json -o .j2v\base_qsv.mp4 --encoder qsv --hwaccel d3d11va --threads 7
```

Record these metrics from `[j2v-profile]` for comparison after each phase:
- `threads`, `encoder`, `decode`
- `raster` (total s and ms/frame cpu)
- `3d` (total s)
- `readback` (total s and ms/frame cpu)
- `pipe` (total s and ms/frame)
- `render wall` (total s) and final `fps avg`

---

## Phase 1: High-ROI, Low-Risk CPU & Cache Fixes

### Task 1: Enable Release Profile Optimizations (`Cargo.toml`)

- **File:** `Cargo.toml` (lines 102–107)
- **Why:** Currently `Cargo.toml` defines `[profile.dev]` and `[profile.test]` but no `[profile.release]` tuning. Adding Thin LTO and `codegen-units = 1` enables cross-crate inlining across `j2v-types`, `j2v-animation`, `j2v-layout`, and `j2v-render` hot loops for a free 10–25% speedup.
- **Exact Change:** Append after `[profile.test]`:
  ```toml
  [profile.release]
  opt-level = 3
  lto = "thin"
  codegen-units = 1
  ```
- **Verify:** `cargo build --release -p j2v-cli` compiles cleanly.

---

### Task 2: Fix `effective_order` Per-Frame Style/Attrs Double-Clone (`painter.rs`)

- **File:** `crates/j2v-render/src/painter.rs` (lines 78–140)
- **Root Cause:** `effective_z_index` guards cloning behind `animates_z_index(&resolved.node)`, but `effective_order` (line 126) triggers for **any** node with `!resolved.node.animations.is_empty()`. That clones the full `Style` struct and `attrs` `HashMap` and runs `evaluate_property_animations` for every animated node on every frame just to inspect `style.order`, right before `paint_node_with_keyframes` (lines 912–925) clones and evaluates them a second time.
- **Exact Changes:**
  1. Right below `animates_z_index` (line 93), add:
     ```rust
     fn is_order_property(prop: &str) -> bool {
         let stripped = prop
             .strip_prefix("style.")
             .or_else(|| prop.strip_prefix("attrs."))
             .or_else(|| prop.strip_prefix("attr."))
             .unwrap_or(prop);
         stripped.eq_ignore_ascii_case("order")
     }

     fn animates_order(node: &j2v_types::Node) -> bool {
         node.animations
             .iter()
             .any(|anim| anim.properties.keys().any(|prop| is_order_property(prop)))
     }
     ```
  2. In `effective_order` (line 126), change:
     ```rust
     Some(state) if !resolved.node.animations.is_empty() => {
     ```
     to:
     ```rust
     Some(state) if animates_order(&resolved.node) => {
     ```
  3. In `is_z_index_property` (line 86), replace the two heap allocations `.to_lowercase().replace(['-', '_'], "") == "zindex"` with zero-allocation comparisons:
     ```rust
     stripped.eq_ignore_ascii_case("zindex")
         || stripped.eq_ignore_ascii_case("z-index")
         || stripped.eq_ignore_ascii_case("z_index")
     ```
- **Verify:** `cargo test -p j2v-render` passes all stacking/order tests.

---

### Task 3: Eliminate Global Mutex Contention in `ParagraphCache` (`text.rs`)

- **File:** `crates/j2v-render/src/text.rs` (lines 1065–1157)
- **Root Cause:** `ParagraphCache::with_cached_rich_or_create` locks `self.paragraphs: Arc<Mutex<HashMap<u64, CachedParagraph>>>` and **holds the mutex guard while invoking `action(&entry.rich)`**, which executes Skia text painting (`render_rich_paragraph`). All parallel render worker threads serialize one-by-one whenever drawing any cached text node, collapsing multi-core scaling on text-heavy projects.
- **Constraints:**
  - `ParagraphCache` MUST remain `Clone + Default + Send + Sync` (verified by `crates/j2v-render/tests/sendcheck.rs` and used by `RenderContext`, `SceneCaches`, and `j2v-live-core`).
  - `ParagraphCache::clear(&self)` MUST invalidate entries across all threads.
  - `create_rich_paragraph` MUST continue to acquire `fonts::font_lock()` internally during shaping.
- **Exact Design (Thread-Local Storage + Atomic Cache ID & Generation):**
  1. Add a unique ID counter:
     ```rust
     static NEXT_PARAGRAPH_CACHE_ID: std::sync::atomic::AtomicU64 =
         std::sync::atomic::AtomicU64::new(1);
     ```
  2. Replace `ParagraphCache`'s fields with lock-free `Send + Sync` handles:
     ```rust
     #[derive(Clone)]
     pub struct ParagraphCache {
         id: u64,
         generation: Arc<std::sync::atomic::AtomicU64>,
     }

     impl Default for ParagraphCache {
         fn default() -> Self {
             Self::new()
         }
     }
     ```
     - `ParagraphCache::new()` sets `id = NEXT_PARAGRAPH_CACHE_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)` and `generation = Arc::new(AtomicU64::new(0))`.
     - `ParagraphCache::clear(&self)` increments `self.generation.fetch_add(1, std::sync::atomic::Ordering::Release)`.
     - Set per-thread bounds: `pub const MAX_CAPACITY: usize = 1024;` and `pub const TARGET_CAPACITY: usize = 512;` so memory across N threads stays bounded.
  3. Define a `thread_local!` store (mirroring `SHADOW_CACHE` in `shapes.rs` and `CSS_SPEC_CACHE` in `painter.rs`):
     ```rust
     struct ThreadLocalParagraphStore {
         cache_id: u64,
         generation: u64,
         tick: u64,
         entries: HashMap<u64, CachedParagraph>,
     }

     thread_local! {
         static TL_PARAGRAPH_CACHE: std::cell::RefCell<ThreadLocalParagraphStore> =
             std::cell::RefCell::new(ThreadLocalParagraphStore {
                 cache_id: 0,
                 generation: 0,
                 tick: 1,
                 entries: HashMap::new(),
             });
     }
     ```
  4. Implement `with_cached_rich_or_create`:
     - Load `let gen = self.generation.load(std::sync::atomic::Ordering::Acquire);`
     - Inside `TL_PARAGRAPH_CACHE.with(|cell| ...)`:
       - First check hit under `cell.borrow_mut()`:
         - If `store.cache_id != self.id || store.generation != gen`, clear `store.entries`, reset `store.cache_id = self.id`, `store.generation = gen`, `store.tick = 1`.
         - If `let Some(entry) = store.entries.get_mut(&key)`:
           - Update `entry.last_used = store.tick; store.tick = store.tick.wrapping_add(1);`
           - Return `Some(action(&entry.rich))` (confirm `action` never re-enters `ParagraphCache`; `render_rich_paragraph` only calls Skia paint/annotation APIs).
         - Otherwise return `None` so the `RefCell` borrow is **dropped before shaping**.
       - On miss (outside any `RefCell` borrow!):
         - Build `let rich = create_rich_paragraph(params, font_registry, layout_width);`
         - Run `let res = action(&rich);`
         - Re-borrow `TL_PARAGRAPH_CACHE` mutably:
           - Re-check `store.cache_id == self.id && store.generation == gen` (if not, reset).
           - Evict if `store.entries.len() >= Self::MAX_CAPACITY` (keep newest `Self::TARGET_CAPACITY` entries).
           - Insert `CachedParagraph { rich, last_used: tick }`.
         - Return `res`.
- **Pitfalls:**
  - Never hold `cell.borrow_mut()` across `create_rich_paragraph(...)` — if anything ever re-entered `TL_PARAGRAPH_CACHE`, `RefCell` would panic.
  - Because `CachedParagraph` never leaves the thread that created it, Skia's non-thread-safe `Paragraph` is strictly single-threaded with zero mutex contention.
- **Verify:**
  ```bash
  cargo test -p j2v-render --test sendcheck
  cargo test -p j2v-render --test parallel_render
  cargo test -p j2v-render
  cargo test -p j2v-live-core
  ```

---

### Task 4: Cache External GLSL Sources & Shader Lookup Keys (`shader_node.rs` & `shader_pipeline.rs`)

- **Files:**
  - `crates/j2v-render/src/shader_node.rs` (lines 65–165)
  - `crates/j2v-render/src/shader_pipeline.rs` (lines 28–65, 331–440)
- **Root Cause:** On **every single frame**, `render_shader_node`:
  1. Calls `std::fs::read_to_string(&path)` when `attrs.src` is set (disk I/O every frame).
  2. Clones `attrs.uniforms` into a brand-new `HashMap<String, Value>`.
  3. Runs `compile_shadertoy_to_sksl()` every frame (multiple string allocations and `.replace()` scans).
  4. Allocates `format!("node:{}:fy:{}", sksl, flip_y)` containing the entire transpiled SkSL source code as the cache lookup key.
- **Exact Changes:**
  1. Add a thread-safe file source cache in `shader_node.rs`:
     ```rust
     static SHADER_SOURCE_CACHE: std::sync::OnceLock<
         std::sync::RwLock<HashMap<std::path::PathBuf, std::sync::Arc<str>>>,
     > = std::sync::OnceLock::new();
     ```
     Helper `load_shader_source_cached(path: &std::path::Path) -> Option<std::sync::Arc<str>>`: check `.read()` first, only call `std::fs::read_to_string` on miss, then insert under `.write()`.
  2. Compute a compact `u64` hash key **before** transpiling:
     - Hash the raw GLSL source string (or resolved file path + content), `flip_y`, and the sorted list of custom uniform `(name, value_kind_tag)` pairs (where `value_kind_tag` distinguishes number/bool/string/array-len since `compile_shadertoy_to_sksl` only inspects uniform types, not values!).
     - Format a short cache key: `let cache_key = format!("node:{:016x}", hash);`
  3. Add `pub fn get_or_compile_with<F>(&self, key: &str, build_sksl: F) -> Result<Arc<SendableEffect>, String> where F: FnOnce() -> String` on `ShaderCache` in `shader_pipeline.rs`:
     - Under `.read()` lock, return immediately if `key` exists — **skipping `build_sksl()` completely on cache hits**.
     - Only invoke `let sksl = build_sksl();` on cache miss, compile `RuntimeEffect::make_for_shader(&sksl, None)`, insert under `.write()`, and return.
  4. Add a zero-clone uniform helper in `shader_pipeline.rs`:
     - `pub fn pack_uniform_data_map(effect: &RuntimeEffect, named_floats: &[(&str, &[f32])], custom_uniforms: Option<&serde_json::Map<String, serde_json::Value>>) -> skia_safe::Data` (or generic over an iterator of `(&String, &serde_json::Value)` so `pack_uniform_data` and `pack_uniform_data_map` share 100% of the logic without cloning `attrs.uniforms`).
- **Verify:** `cargo test -p j2v-render` passes all shader tests.

---

### Task 5: Lock-Free I/O & Eager Raster Decode in `ImageCache` (`assets.rs`)

- **File:** `crates/j2v-render/src/assets.rs` (lines 7–88)
- **Root Cause:**
  1. `self.cache.lock()` (`Mutex`) is held during disk reads (`std::fs::read`) and network fetches (`reqwest`), stalling all parallel workers trying to access already-cached images.
  2. `Image::from_encoded(data)` creates a lazy-decoded Skia image that re-decodes compressed bytes on demand inside the draw loop.
- **Exact Changes:**
  1. Change `cache: Arc<Mutex<HashMap<String, Image>>>` to `cache: Arc<std::sync::RwLock<HashMap<String, Image>>>` (`RwLock` is `Send + Sync`).
  2. In `get_or_load`:
     - First acquire `.read()`, return `Ok(img.clone())` on hit, and drop the read guard.
     - Perform data-URI decode / HTTP fetch / `std::fs::read` and `Image::from_encoded(data)` **outside any lock**.
     - Eagerly rasterize the decoded image once:
       - Check the exact `skia-safe 0.153.3` API (`decoded.make_raster_image(...)` or drawing once onto a `surfaces::raster_n32_premul((decoded.width(), decoded.height()))` if `make_raster_image` requires a context or isn't available). Note: preserve alpha by clearing the raster surface to `Color::TRANSPARENT` if using a surface fallback, and only rasterize when `decoded.width() > 0 && decoded.height() > 0`.
     - Acquire `.write()`, insert `image.clone()`, and return `Ok(image)`.
- **Verify:**
  ```bash
  cargo test -p j2v-render --test sendcheck
  cargo test -p j2v-render assets
  ```

---

## Phase 2: Windows Pipe Throughput & Intel Iris Xe QSV Integration

### Task 6: Create a 4 MB FFmpeg Stdin Pipe on Windows (`j2v-cli`)

- **Files:**
  - `crates/j2v-cli/Cargo.toml`
  - `crates/j2v-cli/src/lib.rs`
  - `crates/j2v-cli/src/main.rs` (lines 1541–1567)
  - `crates/j2v-cli/src/mcp/handlers.rs` (lines 1476–1495)
- **Root Cause:** `enlarge_pipe_buffer` in `crates/j2v-cli/src/lib.rs` is a no-op on Windows (`#[cfg(not(target_os = "linux"))]`). Windows anonymous pipes default to a **4 KB** buffer, causing ~780 kernel context switches per 1080p YUV frame (~46,800/sec at 60 fps).
- **Critical Windows Pitfall:**
  - Windows **cannot** resize an anonymous pipe after `Command::spawn()`. You MUST call Win32 `CreatePipe` with `nSize = 4 * 1024 * 1024` **before** spawning FFmpeg.
  - You MUST mark the **write end** non-inheritable (`SetHandleInformation(write_handle, HANDLE_FLAG_INHERIT, 0)`). If FFmpeg inherits the write handle, closing the parent's handle will **never send EOF** and `ffmpeg.wait()` will hang forever!
- **Exact Changes:**
  1. In `crates/j2v-cli/Cargo.toml`, add `windows-sys` (matching `0.59` already in `Cargo.lock` from `j2v-server`):
     ```toml
     [target.'cfg(windows)'.dependencies]
     windows-sys = { version = "0.59", features = [
         "Win32_Foundation",
         "Win32_Security",
         "Win32_System_Pipes",
     ] }
     ```
  2. In `crates/j2v-cli/src/lib.rs`, keep `pub fn enlarge_pipe_buffer` for backwards compatibility, and add:
     ```rust
     pub enum FfmpegStdinPipe {
         Child(std::process::ChildStdin),
         #[cfg(windows)]
         File(std::fs::File),
     }

     impl std::io::Write for FfmpegStdinPipe {
         fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
             match self {
                 Self::Child(s) => s.write(buf),
                 #[cfg(windows)]
                 Self::File(f) => f.write(buf),
             }
         }
         fn flush(&mut self) -> std::io::Result<()> {
             match self {
                 Self::Child(s) => s.flush(),
                 #[cfg(windows)]
                 Self::File(f) => f.flush(),
             }
         }
     }
     ```
  3. Add `pub fn spawn_with_large_stdin_pipe(cmd: &mut std::process::Command, pipe_bytes: usize) -> std::io::Result<(std::process::Child, FfmpegStdinPipe)>`:
     - **`#[cfg(windows)]` implementation:**
       - Allocate `SECURITY_ATTRIBUTES` with `nLength = size_of::<SECURITY_ATTRIBUTES>() as u32`, `lpSecurityDescriptor = null_mut()`, `bInheritHandle = 1`.
       - Call `CreatePipe(&mut read_raw, &mut write_raw, &sa, pipe_bytes.min(u32::MAX as usize) as u32)`.
       - If `CreatePipe` fails, fall back cleanly to `cmd.stdin(Stdio::piped()).spawn()`.
       - Call `SetHandleInformation(write_raw, HANDLE_FLAG_INHERIT, 0)`. If that fails, close both handles via `CloseHandle` and fall back to `cmd.stdin(Stdio::piped()).spawn()`.
       - Wrap `read_raw` and `write_raw` in `std::os::windows::io::OwnedHandle::from_raw_handle(...)`.
       - Convert `read_owned` to `std::process::Stdio::from(read_owned)` and pass to `cmd.stdin(read_stdio)`.
       - Convert `write_owned` to `std::fs::File::from(write_owned)`.
       - Call `let child = cmd.spawn()?;` (dropping `read_stdio` in the parent immediately).
       - Return `Ok((child, FfmpegStdinPipe::File(write_file)))`.
     - **`#[cfg(not(windows))]` implementation:**
       - Call `let mut child = cmd.stdin(std::process::Stdio::piped()).spawn()?;`
       - Take `stdin = child.stdin.take().ok_or_else(|| std::io::Error::other("missing stdin"))?;`
       - Call `enlarge_pipe_buffer(&stdin, pipe_bytes);`
       - Return `Ok((child, FfmpegStdinPipe::Child(stdin)))`.
  4. Replace the manual `.stdin(Stdio::piped()).spawn()` + `enlarge_pipe_buffer` calls in **both**:
     - `crates/j2v-cli/src/main.rs` (lines 1541–1567)
     - `crates/j2v-cli/src/mcp/handlers.rs` (lines 1476–1495)
     Use `4 * 1024 * 1024` (4 MB) as `pipe_bytes`.
- **Verify:**
  - Add a unit test in `crates/j2v-cli/src/lib.rs` that spawns a small command consuming stdin (on Unix `cat > /dev/null` or `wc -c`; on Windows `cmd /C "find /c /v \"\""` or `more` or `ffmpeg`), writes 4 MB, drops the writer, and asserts the child exits with status 0 without hanging!
  - `cargo test -p j2v-cli`.

---

### Task 7: Auto-Scale Render Threads & Fix `queue_depth` for Hardware Encoders (`j2v-cli`)

- **Files:**
  - `crates/j2v-cli/src/lib.rs`
  - `crates/j2v-cli/src/main.rs` (lines 1641–1660)
  - `crates/j2v-cli/src/mcp/handlers.rs` (lines 1531–1553)
- **Root Cause:**
  1. Default worker threads is always `available_parallelism() / 2` to leave half the CPU for software `libx264`. When `encoder_plan.used.is_hardware()` is true (QSV, NVENC, AMF, VideoToolbox, VAAPI), the GPU media engine handles encoding and half the CPU sits idle.
  2. Both `main.rs:1658` and `handlers.rs:1551` use `..Default::default()` on `ParallelRenderOptions`, which computes `queue_depth` from the *default* thread count instead of the *selected* thread count.
- **Exact Changes:**
  1. In `crates/j2v-cli/src/lib.rs`, add:
     ```rust
     pub fn default_render_threads(hw_encoder: bool) -> usize {
         std::thread::available_parallelism()
             .map(|n| {
                 let cores = n.get();
                 if hw_encoder {
                     cores.saturating_sub(1).max(1)
                 } else {
                     (cores / 2).max(1)
                 }
             })
             .unwrap_or(1)
     }
     ```
  2. In `main.rs` and `handlers.rs`:
     ```rust
     let chosen_threads = threads
         .unwrap_or_else(|| j2v_cli::default_render_threads(encoder_plan.used.is_hardware()))
         .max(1)
         .min(total_frames as usize);
     let render_options = ParallelRenderOptions {
         threads: chosen_threads,
         queue_depth: (chosen_threads * 2).max(4),
         pixel_format: ...,
         ..Default::default()
     };
     ```
- **Verify:**
  - Add unit test in `j2v-cli` checking `default_render_threads(true) >= default_render_threads(false)`.
  - Run `j2v render ... --encoder qsv --json` on Windows and verify `"threads"` equals `logical_cores - 1`.

---

### Task 8: Native `NV12` Output for Intel QSV & VAAPI (`yuv.rs`, `context.rs`, `parallel.rs`, `j2v-encoder`, `j2v-cli`)

- **Why:** Intel Quick Sync (`h264_qsv`) natively consumes semi-planar **`nv12`** (full-res Y plane + interleaved `U, V, U, V...` chroma plane, same 1.5 bytes/pixel as `yuv420p`). Currently `crates/j2v-encoder/src/video.rs:346` forces `-pix_fmt yuv420p`, causing FFmpeg to run a single-threaded CPU copy/interleave (`yuv420p -> nv12`) on every frame before feeding QSV.
- **Exact Changes:**
  1. **`crates/j2v-render/src/yuv.rs`:**
     - Add `pub fn rgba_to_nv12(src: &[u8], width: usize, height: usize, order: SourceOrder, out: &mut [u8]) -> bool`.
     - Monomorphize `convert<const BGRA: bool, const NV12: bool>(...)` (so `rgba_to_i420` calls `convert::<BGRA, false>` and `rgba_to_nv12` calls `convert::<BGRA, true>`):
       - When `NV12 == false`: write `u_plane[c_index]` and `v_plane[c_index]` (exact existing behavior).
       - When `NV12 == true`: write `uv_plane[c_index * 2] = u; uv_plane[c_index * 2 + 1] = v;`.
     - Add unit test `nv12_matches_i420_planes` verifying Y plane is byte-identical to `rgba_to_i420` and interleaved UV pairs match `(U[i], V[i])` byte-for-byte across multiple colors and sizes.
  2. **`crates/j2v-render/src/context.rs`:**
     - Add `pub fn extract_nv12(&mut self, buffer: &mut [u8]) -> Result<(), String>` calling `self.with_surface_pixels(|bytes, w, h, order| ... crate::yuv::rgba_to_nv12(...))`.
  3. **`crates/j2v-render/src/parallel.rs`:**
     - Add `Nv12` variant to `FramePixelFormat`:
       - `frame_bytes`: `FramePixelFormat::Nv12 => w * h * 3 / 2`
       - `read_frame`: `FramePixelFormat::Nv12 => ctx.extract_nv12(out)`
     - Add a test in `crates/j2v-render/tests/parallel_render.rs` verifying `FramePixelFormat::Nv12` produces identical frames for 1 vs 4 threads and matches `Yuv420p` planes.
  4. **`crates/j2v-encoder/src/video.rs`:**
     - In `build_concrete_plan` for `VideoEncoderKind::Qsv` (line 346), change `"-pix_fmt", "yuv420p"` to `"-pix_fmt", "nv12"`.
     - Add method on `EncoderPlan`:
       ```rust
       pub fn prefers_nv12_input(&self) -> bool {
           matches!(self.used, VideoEncoderKind::Qsv | VideoEncoderKind::Vaapi)
       }
       ```
     - Update any affected tests in `crates/j2v-encoder/src/video.rs`.
  5. **`crates/j2v-cli/src/main.rs` (lines 1419–1430, 1651–1658) & `crates/j2v-cli/src/mcp/handlers.rs` (lines 1286–1296, 1358–1386, 1544–1550):**
     - **Important ordering fix in `mcp/handlers.rs`:** Currently `input_pix_fmt` is computed at line 1290 *before* `plan_video_encoder` at line 1358. Move `use_yuv420p` / `use_nv12` / `input_pix_fmt` computation **after** `plan_video_encoder` in `handlers.rs` so both CLI and MCP share identical logic:
       ```rust
       let use_yuv420p = !alpha
           && width.is_multiple_of(2)
           && height.is_multiple_of(2)
           && std::env::var("J2V_PIXEL_FORMAT").as_deref() != Ok("rgba");
       let use_nv12 = use_yuv420p && encoder_plan.prefers_nv12_input();
       let input_pix_fmt = if alpha {
           "yuva420p"
       } else if use_nv12 {
           "nv12"
       } else if use_yuv420p {
           "yuv420p"
       } else {
           "rgba"
       };
       ```
     - Set `pixel_format` in `ParallelRenderOptions` accordingly (`Yuva420p`, `Nv12`, `Yuv420p`, or `Rgba8888`).
- **Verify:**
  - `cargo test -p j2v-encoder`
  - `cargo test -p j2v-render`
  - Render on Windows with `--encoder qsv` and visually inspect a frame to confirm colors match software `--encoder software` (no swapped R/B or U/V chroma).

---

## Phase 3: SIMD YUV Conversion, Chunked Scheduling & `<video>` Decoding

### Task 9: AVX2 SIMD + Branchless Opaque Fast Path in `yuv.rs`

- **File:** `crates/j2v-render/src/yuv.rs`
- **Root Cause:** `convert()` runs a scalar loop with a per-pixel branch (`if a == 255`) and `UNPREMUL[a]` table lookup, preventing LLVM auto-vectorization and costing ~4–8 ms/frame CPU at 1080p.
- **Exact Design (100% Bit-Identical to Scalar):**
  1. Keep the existing scalar loop as `fn convert_scalar<const BGRA: bool, const NV12: bool>(...)`.
  2. Add an `#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]` AVX2 fast path guarded by `std::is_x86_feature_detected!("avx2")`:
     - Signature:
       ```rust
       #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
       #[target_feature(enable = "avx2")]
       unsafe fn convert_avx2<const BGRA: bool, const NV12: bool>(
           src: &[u8],
           width: usize,
           height: usize,
           out: &mut [u8],
       )
       ```
     - Iterate `y` in `(0..height).step_by(2)`.
     - Inner loop processes **8 pixels horizontally per iteration** (`while x + 8 <= width`), reading 32 bytes from `row0` (`v0`) and 32 bytes from `row1` (`v1`) using `_mm256_loadu_si256`.
     - **Fast All-Opaque Check (Zero Branching on Solid MP4 Frames):**
       - Compute `and_rows = _mm256_and_si256(v0, v1)`.
       - Compare with `0xFF`: `eq_ff = _mm256_cmpeq_epi8(and_rows, _mm256_set1_epi8(-1))`.
       - Extract mask: `mask = _mm256_movemask_epi8(eq_ff) as u32`.
       - Every pixel's alpha byte is at byte index `3, 7, 11, 15, 19, 23, 27, 31` -> bitmask `0x8888_8888u32`.
       - If `(mask & 0x8888_8888u32) != 0x8888_8888u32` (at least one pixel in this 8x2 block has `a < 255`): run the exact scalar 2x2 block helper for `dx in (0..8).step_by(2)` and continue! That guarantees **100% bit-exact un-premultiplication** on translucent pixels with zero accuracy compromise.
     - **Opaque Vectorized Math (exact 32-bit integer arithmetic matching scalar constants):**
       - Extract `R0, G0, B0` (8 `i32` lanes from `v0`) and `R1, G1, B1` (8 `i32` lanes from `v1`) via `_mm256_srli_epi32` + `_mm256_and_si256(..., 0xFF)` (choosing shift `16/8/0` for `BGRA == true` and `0/8/16` for `BGRA == false` — simple, clean, zero tricky cross-lane shuffles!).
       - Compute luma for `row0` and `row1`:
         ```rust
         // Exact match to: ((YR * r + YG * g + YB * b + 32768) >> 16) + 16, clamped to [0, 255]
         ```
         using `_mm256_mullo_epi32`, `_mm256_add_epi32`, `_mm256_srai_epi32::<16>`, `_mm256_max_epi32(..., zero)`, `_mm256_min_epi32(..., c255)`.
       - Pack 8 `i32` luma values to 8 `u8` bytes (e.g., pack16 -> packus8 + lane permute, or extract two 128-bit lanes) and store 8 bytes into `y0[x..x+8]` and `y1[x..x+8]`.
       - Compute 2x2 averages for the 4 chroma pairs:
         - Vertical sum: `sr = _mm256_add_epi32(r0, r1)`, `sg = _mm256_add_epi32(g0, g1)`, `sb = _mm256_add_epi32(b0, b1)`.
         - Horizontal pair sum: `_mm256_hadd_epi32` (remember AVX2 `_mm256_hadd_epi32` operates per 128-bit lane, producing `[p0+p1, p2+p3, _, _, p4+p5, p6+p7, _, _]`, so permute or use `_mm256_srli_si256` + add to collect the 4 block sums cleanly into an `__m128i` of 4 `i32`s!).
         - Add `2` and shift right by `2` (`_mm_srli_epi32::<2>`).
         - Apply exact `UR/UG/UB` and `VR/VG/VB` (`+ 32768 >> 16 + 128`, clamp `[0, 255]`) in 128-bit SSE (`__m128i`, 4 `i32`s!).
         - Store 4 U bytes and 4 V bytes (either separately into `u_plane`/`v_plane` when `!NV12`, or interleaved `u0,v0,u1,v1,u2,v2,u3,v3` into `uv_plane` when `NV12`).
     - Finish any remaining tail pixels (`width % 8 != 0`, e.g., 2, 4, or 6 trailing pixels) using the exact scalar 2x2 helper.
  3. **Safety Note:** Keep all pointer writes bounds-checked via debug assertions and exact slice math (`x + 8 <= width`, `y + 2 <= height`, pre-validated `src.len()` and `out.len()` at entry).
- **Verify:**
  - Add test `avx2_is_bit_identical_to_scalar` covering:
    - Width `1922` (not a multiple of 8!), height `108`
    - Both `SourceOrder::Bgra` and `SourceOrder::Rgba`
    - Both `rgba_to_i420` and `rgba_to_nv12`
    - Mix of fully opaque gradients, saturated primaries, and semi-transparent pixels (`a = 0, 1, 64, 128, 254, 255`)
    - Assert `assert_eq!(fast_out, scalar_out)` (zero byte difference allowed).
  - Run release benchmark:
    ```bash
    cargo test --release -p j2v-render bench_1080p_conversion -- --ignored --nocapture
    ```
    Confirm 1080p conversion drops below **1.0 ms/frame**.

---

### Task 10: Contiguous Chunk Frame Scheduling (`parallel.rs`)

- **File:** `crates/j2v-render/src/parallel.rs` (lines 71–95, 224–318)
- **Root Cause:** Interleaved `next_frame.fetch_add(1)` sends frames out-of-order across workers, causing `<video>` streams to thrash/respawn and reducing locality for thread-local `ParagraphCache` and `ShadowCache`.
- **Exact Changes:**
  1. Add `pub chunk_size: usize` to `ParallelRenderOptions` with default `8` in `Default::default()`.
  2. Inside `render_frames_parallel`, clamp effective chunk size so short videos still use all workers:
     ```rust
     let eff_chunk = options
         .chunk_size
         .max(1)
         .min((expected / (options.threads * 2).max(1)).max(1));
     ```
  3. Adjust channel capacity and buffer pool cap so chunked frames never deadlock or allocate excessively:
     ```rust
     let channel_cap = options
         .queue_depth
         .max(options.threads * eff_chunk)
         .min(64);
     let pool_cap = (channel_cap + options.threads + 4).min(96);
     ```
     Pass `pool_cap` into `recycle_buffer(&pool, buf, pool_cap)`.
  4. In the worker loop, claim `[start, end)` via `next_frame.fetch_add(eff_chunk, Ordering::Relaxed)` and loop `for index in start..end`, sending **each frame immediately** over `tx` as soon as it is rendered (never accumulate a whole chunk before sending).
- **Pitfall Check (Deadlock Avoidance):**
  - The writer thread drains `rx` into `pending: BTreeMap` continuously whenever `on_frame` is not blocking, so `tx` can only block if `pending` exceeds `channel_cap` while waiting for `next_index`. Because `eff_chunk` is small (`<= 8`) and `channel_cap >= threads * eff_chunk`, no worker holding `next_index` can be starved behind another worker's chunk.
- **Verify:**
  - `cargo test -p j2v-render --test parallel_render`
  - Add a new test in `crates/j2v-render/tests/parallel_render.rs` rendering 120 frames with 4 threads and `chunk_size: 16`, asserting exact timeline ordering and byte-identical output to 1 thread.

---

### Task 11: Eliminate `<video>` FFmpeg Respawn Thrashing (`video.rs`)

- **File:** `crates/j2v-render/src/video.rs` (lines 186–382, 557–645)
- **Root Causes:**
  1. `active_streams: HashMap<String, ActiveStream>` holds only **1** FFmpeg decoder process per video file. When 2+ workers render parallel chunks (e.g., frames `0..8` and `8..16`), they steal the single stream, fail the `dt` check, kill FFmpeg, and spawn a brand-new FFmpeg process with `-ss` seek on almost every frame.
  2. `self.active_streams.lock()` is held across `read_next_frame()` and `spawn_stream_with_fallback()`, serializing all `<video>` decoding across workers.
  3. `frame_cache` calls `frame_map.clear()` as soon as `len() > 64`, wiping frames currently needed by other workers.
  4. `extract_single_frame_once` copies `output.stdout[..expected].to_vec()` even when `output.stdout.len() == expected`.
- **Exact Changes:**
  1. Change `active_streams` to `Arc<Mutex<HashMap<String, Vec<ActiveStream>>>>` with `const MAX_STREAMS_PER_VIDEO: usize = 4;`.
  2. **Checkout / Return Pattern (No Lock Held During FFmpeg I/O):**
     - Lock `active_streams`, look up `streams.get_mut(&path)`, search for the best stream where `dt = target_time - stream.current_time` is in `[-0.01, stream.frame_dur * 6.5]` (prefer smallest non-negative `dt`).
     - If found, `swap_remove` it from the `Vec` and **drop the mutex lock immediately**.
     - Outside the lock:
       - If `dt > stream.frame_dur * 1.5`, advance the stream by calling `stream.read_next_frame()` in a small loop (up to 6 skips) until `target_time - stream.current_time <= stream.frame_dur * 1.5`. (Skipping 3–6 frames in an already-open stream is 10x faster than killing and respawning FFmpeg!)
       - Read the target frame (`stream.read_next_frame()`).
     - If no suitable stream was found, drop the lock, spawn a new stream via `spawn_stream_with_fallback(...)`, and read its first frame.
     - Re-lock `active_streams`, push the healthy `ActiveStream` back into `streams.entry(path).or_default()`, and if `vec.len() > MAX_STREAMS_PER_VIDEO`, remove index 0 (oldest stream, whose `Drop` kills it cleanly).
  3. Replace `frame_cache: Arc<Mutex<HashMap<String, Image>>>` with a proper LRU struct (`order: VecDeque<String>`, `map: HashMap<String, Image>`, `MAX_CACHED_FRAMES = 96`), evicting only the single oldest entry on overflow instead of calling `.clear()`.
  4. In `extract_single_frame_once` (line 596): if `output.stdout.len() == expected`, return `Ok(output.stdout)` directly; if `> expected`, truncate in place (`let mut v = output.stdout; v.truncate(expected); Ok(v)`) to avoid an extra 8 MB copy.
- **Verify:**
  - `cargo test -p j2v-render --test sendcheck`
  - `cargo test -p j2v-render video`
  - Test a multi-threaded render of a project with a `<video>` clip using `--hwaccel d3d11va` and confirm smooth throughput without repeated FFmpeg process churn.

---

## Phase 4: Hot-Path CSS Memoization & 3D GPU Pipeline Overlap

### Task 12: Thread-Local Memoization for Hot CSS Parsers (`filters.rs`, `shapes.rs`, `gradient.rs`)

- **Files:**
  - `crates/j2v-render/src/filters.rs` (`parse_filter_chain`, `filter_overflow_px`)
  - `crates/j2v-render/src/shapes.rs` (`parse_box_shadows`)
  - `crates/j2v-render/src/gradient.rs` (`parse_gradient`)
- **Root Cause:** `painter.rs` calls these string parsers on every node on every frame (lines 381, 397, 1086, 1139, 1157, 1181), repeatedly tokenizing static CSS strings and allocating temporary `Vec`s/`String`s.
- **Exact Changes:**
  - Inside each module, add a bounded `thread_local! { static ...: RefCell<HashMap<String, ...>> }` capped at 512 entries (clearing when full):
    1. `filters::parse_filter_chain(filter_str: &str) -> Option<ImageFilter>` — cache `Option<ImageFilter>` (`ImageFilter::clone` is an atomic ref-count bump in Skia).
    2. `filters::filter_overflow_px(filter_str: &str) -> f32` — cache `f32`.
    3. `shapes::parse_box_shadows(s: &str) -> Vec<BoxShadow>` — cache `Vec<BoxShadow>` (or `Arc<[BoxShadow]>` if you add a cached internal helper; keep `pub fn parse_box_shadows` signature unchanged so no external callers break).
    4. `gradient::parse_gradient(s: &str) -> Option<LinearGradientSpec>` — cache `Option<LinearGradientSpec>`.
  - Look up `cache.get(trimmed)` before allocating a `String` key (only allocate `trimmed.to_string()` on cache miss!).
- **Verify:** `cargo test -p j2v-render`.

---

### Task 13: Verify Hardware Adapter & Overlap 3D GPU Render/Readback (`j2v-3d` & `three_d_node.rs`)

- **Files:**
  - `vendor/kiss3d/src/window/wgpu_canvas.rs` (inspect adapter selection first!)
  - `vendor/kiss3d/src/window/screenshot.rs` (inspect `snap_begin` / `snap_finish_rgba_into` first!)
  - `crates/j2v-3d/src/renderer.rs` (lines 18–66, 320–457, 685–715)
  - `crates/j2v-render/src/three_d_node.rs` (lines 79–126)
- **Root Causes:**
  1. Need to verify WGPU on Windows actually selects `Intel(R) Iris(R) Xe Graphics` (DX12/Vulkan) and is **not** falling back to Microsoft Basic Render Driver (WARP CPU software rasterizer).
  2. `crates/j2v-3d/src/renderer.rs:700–711` calls `pollster::block_on(surface.render_3d(...))` immediately followed by blocking `surface.snap_rgba_into(out_rgba)`, stalling the GPU pipeline between every frame.
  3. `crates/j2v-render/src/three_d_node.rs:88` renders into `THREE_D_SCRATCH_RGBA` and then copies the entire RGBA buffer a second time via `Data::new_copy(slice)`.
- **Exact Changes (Inspect `vendor/kiss3d` files BEFORE editing!):**
  1. **Log Selected WGPU Adapter:** In `vendor/kiss3d/src/window/wgpu_canvas.rs`, check `request_adapter` options (`power_preference: HighPerformance`, `force_fallback_adapter: false`). When `std::env::var("J2V_3D_PROFILE").is_ok()`, log the selected adapter name, backend, and device type (`IntegratedGpu` / `DiscreteGpu` / `Cpu`) once to `stderr` so you can immediately verify Iris Xe is selected on Windows.
  2. **Overlap GPU Render & Readback in `crates/j2v-3d/src/renderer.rs`:**
     - Read `vendor/kiss3d/src/window/screenshot.rs` first to confirm how `snap_begin()` and `snap_finish_rgba_into()` allocate/map the staging buffer.
     - Inside `spawn_worker_thread()`'s `rx.recv()` loop:
       - If a `RenderScene` command arrives and `rx.try_recv()` immediately yields a second pending `RenderScene` command (common when parallel Skia workers submit frames concurrently), use two distinct `OffscreenSurface` slots from `SurfacePool` (keyed by `(width, height, slot_idx)`):
         1. Render job 1 onto `surf_0` and call `surf_0.snap_begin()` (submits GPU copy without blocking).
         2. Immediately render job 2 onto `surf_1` and call `surf_1.snap_begin()` while Iris Xe finishes job 1's copy in parallel.
         3. Call `surf_0.snap_finish_rgba_into(out_0, false)` (check exact `flip_vertical` boolean matching `snap_rgba_into` in `screenshot.rs`!) and send `reply_0`, then `surf_1.snap_finish_rgba_into(out_1, false)` and send `reply_1`.
       - Keep the single-job path untouched when no second job is queued in `rx`.
       - Keep C-ABI v2 (`j2v_3d_scene_render`) completely unchanged.
  3. **Eliminate Double Copy in `crates/j2v-render/src/three_d_node.rs`:**
     - Instead of copying `THREE_D_SCRATCH_RGBA` into `Data::new_copy(slice)`, allocate or reuse a thread-local `skia_safe::Surface` (`surfaces::raster_n32_premul` or `RGBA8888` Premul raster surface matching `(w, h)`), peek its mutable pixels (or write directly via `skia_safe::Bitmap` with `alloc_pixels`), render the 3D plugin directly into the bitmap's pixel slice, and call `canvas.draw_image_rect(&bitmap.as_image(), ...)`. Verify color order (`RGBA8888` vs `BGRA8888` — `j2v-3d` outputs `RGBA8888` Premul, so the `ImageInfo` MUST specify `ColorType::RGBA8888, AlphaType::Premul`).
- **Verify:**
  ```bash
  cargo build --release -p j2v-3d -p j2v-cli
  cargo test -p j2v-3d
  J2V_PROFILE=1 J2V_3D_PROFILE=1 ./target/release/j2v render examples/3d-demo.json -o .j2v/3d_test.mp4
  ```
  Verify `stderr` prints `Intel(R) Iris(R) Xe Graphics` (not `Microsoft Basic Render Driver`) and `readback` avg ms decreases.

---

## Phase 5: Opt-In Skia Vulkan GPU Backend for Intel Iris Xe (Separate Branch / PR)

> **STOP GATE:** Do **NOT** begin Phase 5 until Phases 1–4 are complete, benchmarked, and all workspace tests are green. Implement Phase 5 behind an opt-in CLI flag (`--gpu` / `J2V_GPU=1`, default `false`) so CPU rendering stays 100% safe and untouched.

### Task 14: Headless Vulkan Skia `DirectContext` + GPU YUV/NV12 Readback

- **Goal:** Move heavy 2D Skia raster operations (`backdrop-filter` glassmorphism, `filter: blur()`, large `box-shadow`s, custom `<shader>` SkSL nodes, gradients, and shader transitions) onto Intel Iris Xe's 80–96 Execution Units.
- **Architectural Design (Critical for Intel Iris Xe):**
  - **Do NOT** spawn 8 Vulkan `DirectContext`s on 8 threads (causes driver contention and memory thrashing on integrated GPUs).
  - Instead, run **1 dedicated GPU worker thread** (owning 1 `DirectContext`, 1 main Vulkan `Surface`, and 2 scratch Vulkan `Surface`s for transitions) feeding the existing writer thread + QSV encoder pipe.
  - Because Intel Iris Xe shares unified system RAM with the CPU, GPU->CPU readback is fast — and converting RGBA -> YUV/NV12 on the GPU cuts readback bandwidth by **62.5%** (3.11 MB vs 8.29 MB per 1080p frame).
- **Step-by-Step Implementation:**
  1. **Check `ash` version in `Cargo.lock`:** Add `ash` (exact version already in `Cargo.lock`) to `crates/j2v-render/Cargo.toml` under an optional feature:
     ```toml
     [features]
     default = []
     gpu-vulkan = ["dep:ash"]

     [dependencies]
     ash = { version = "...", optional = true }
     ```
     (Check `skia-safe` 0.153.3's `skia_safe::gpu::vk::BackendContext` and `skia_safe::gpu::direct_contexts::make_vulkan` signatures before writing code.)
  2. **Create `crates/j2v-render/src/gpu_vk.rs` (gated by `#[cfg(feature = "gpu-vulkan")]`):**
     - Initialize headless Vulkan (zero window/swapchain extensions needed):
       1. `ash::Entry::load()`
       2. `vk::Instance` (API version 1.1+, no surface extensions)
       3. Enumerate physical devices; prefer `INTEGRATED_GPU` or `DISCRETE_GPU`; **explicitly reject `CPU` devices** (llvmpipe / SwiftShader / WARP) so `--gpu` never silently runs slower on software Vulkan.
       4. Find a queue family supporting `QueueFlags::GRAPHICS`, create `vk::Device` + `vk::Queue`.
       5. Build `skia_safe::gpu::vk::BackendContext::new(instance, phys_dev, device, (queue, queue_family_idx), &get_proc)` and call `direct_contexts::make_vulkan(&backend, None)`.
     - **CRITICAL DROP ORDER (Prevents Exit Segfaults):**
       - Struct field order in Rust drops top-to-bottom! Declare fields in this exact order:
         1. `surface` / `scratch_a` / `scratch_b` / `yuv_surface` (dropped FIRST)
         2. `direct_context: skia_safe::gpu::DirectContext` (call `flush_and_submit()` + `abandon()` in `Drop`, dropped SECOND)
         3. `device: ash::Device` (`destroy_device` in `Drop`, THIRD)
         4. `instance: ash::Instance` (`destroy_instance` in `Drop`, FOURTH)
         5. `_entry: ash::Entry` (dropped LAST)
  3. **Extend `RenderSurfaceMode` & `RenderContext` in `crates/j2v-render/src/context.rs`:**
     - Add `#[cfg(feature = "gpu-vulkan")] GpuVulkan(Box<crate::gpu_vk::VulkanState>)` to `RenderSurfaceMode`.
     - Add `RenderContext::new_gpu(width: i32, height: i32) -> Result<Self, String>` which allocates `surfaces::render_target(&mut direct_context, Budgeted::Yes, &info, None, SurfaceOrigin::TopLeft, None, false, None)` and falls back to `CpuRaster` with a warning if Vulkan init fails.
     - Update `scratch_pair()` to allocate GPU render targets when in `GpuVulkan` mode.
     - Update `extract_yuv420p` / `extract_nv12` / `extract_yuva420p`:
       - **Note:** On GPU surfaces, `surface.peek_pixels()` returns `None`!
       - **Stage 5a (Correctness First):** If `peek_pixels()` returns `None`, call `self.surface.read_pixels(&rgba_info, &mut self.readback_rgba_scratch, row_bytes, (0, 0))` (reusing a `Vec<u8>` scratch field on `RenderContext` to avoid per-frame 8 MB allocations), then run the AVX2 `rgba_to_i420` / `rgba_to_nv12` / `rgba_to_yuva420p`.
       - **Stage 5b (GPU YUV Readback Optimization):** Add a tiny SkSL `RuntimeEffect` that samples the rendered GPU `Image` (`surface.image_snapshot()`) and writes limited-range BT.601 Y (top `h` rows) + U/V or NV12 (bottom `h/2` rows) into a `width x (height * 3 / 2)` `ColorType::Alpha8` GPU render target, then `read_pixels()` only **3.11 MB** instead of 8.29 MB.
     - **Important Skia GPU Texture Note:** Cached CPU raster images (`BackgroundCache`, `ImageCache`, `ShadowCache`) draw fine onto a Vulkan `Surface` (Skia uploads them automatically), **except** never share a GPU-backed `Image` created on one `DirectContext` with a different `DirectContext`. Keeping 1 GPU worker thread guarantees every GPU texture belongs to the single `DirectContext`.
  4. **Expose CLI Flag (`crates/j2v-cli/src/main.rs`):**
     - Add `--gpu` (env `J2V_GPU`, default `false`) to `Commands::Render`.
     - When enabled, pass `use_gpu: true` in `ParallelRenderOptions` (with `threads = 1`, or allow `threads = 1` GPU worker + writer thread + QSV encoder).
- **Verify:**
  - Build with `cargo build --release -p j2v-cli --features j2v-render/gpu-vulkan`.
  - Render `examples/phase1-visual-fx.json` and `examples/css-animations-showcase.json` with both CPU and `--gpu`, compare frame PSNR (must be >= 45 dB), and verify exit code `0` with zero crash on shutdown.

---

## Final Sign-Off & Benchmark Report (Required Before Closing)

After completing Phases 1–4 (and optionally Phase 5), the implementing agent MUST verify and report:

1. `python3 scripts/check-docs.py` — passes with 0 errors.
2. `cargo test --workspace` — all tests pass (`sendcheck`, `parallel_render`, `yuv`, `video`, `j2v-encoder`, `j2v-cli`, `j2v-3d`).
3. Side-by-side benchmark table comparing Task 0 Baseline vs. Final Release build (`J2V_PROFILE=1`):
   - Software encode (`--encoder software`): before vs. after (`raster`, `readback`, `pipe`, `wall`, `fps`)
   - Intel Iris Xe (`--encoder qsv --hwaccel d3d11va`): before vs. after (`threads`, `raster`, `3d`, `readback`, `pipe`, `wall`, `fps`)
   - Confirm Windows Task Manager shows active **Video Encode** (Quick Sync) and **3D** utilization on `Intel(R) Iris(R) Xe Graphics`.
4. `git status` — confirm zero stray `.mp4`, `.png`, or `.wav` files outside `.j2v/`.
