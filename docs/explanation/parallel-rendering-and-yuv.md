# Parallel Rendering & Planar YUV Pipeline: Multi-Threaded Throughput Without Disk I/O

> [!NOTE]
> **Diátaxis Quadrant: Explanation**  
> This document details the parallel execution model, multi-core memory architecture, thread-safety synchronization, and planar color conversion pipeline in `j2v-render` and `j2v-encoder`. For CLI rendering options and flags, see the [CLI & MCP Reference](../reference/cli-and-mcp.md).

---

## 1. Frame Independence: The Pure Functional Invariant

In traditional video editors or stateful animation libraries, rendering frame $k$ often depends on having already computed frame $k-1$. This sequential dependency prevents parallelization across CPU cores.

In J2V, a video frame is modeled strictly as a pure mathematical function of the project AST and its absolute timestamp $t$:

$$\text{Frame}(t) = \mathcal{R}(\text{Project}, t)$$

Because no raster state is carried forward from one frame to the next:
- Frame 100 and Frame 101 can be computed concurrently on independent CPU cores.
- Worker threads can draw frames out of temporal order without any visual corruption.
- Frames are re-ordered into timeline order immediately prior to streaming into the encoder pipe.

---

## 2. Multi-Threaded Skia Architecture (`parallel.rs`)

J2V utilizes a scoped worker thread pool (`std::thread::scope`) that scales across the host's available physical CPU cores:

```mermaid
flowchart TD
    subgraph Master["Coordinator & Shared Caches"]
        ResolvedAST["ResolvedProject (Read-Only AST)"]
        LayoutCache["SceneLayoutCache (Taffy Tree Memoization)"]
        ParaCache["ParagraphCache (Shaped SkParagraph Glyphs)"]
        BgCache["BackgroundCache (Pre-Shaded 1080p Gradients)"]
        BufPool["BufferPool (Recycled Pixel Buffers)"]
        FrameQueue["Atomic Frame Index Counter (fetch_add)"]
    end

    subgraph Workers["Parallel Render Workers (Threads 1..N)"]
        W1["Worker 1: Independent Skia Surface"]
        W2["Worker 2: Independent Skia Surface"]
        W3["Worker N: Independent Skia Surface"]
    end

    subgraph ColorConv["In-Worker Planar Conversion"]
        YUV1["SIMD BT.601 RGBA -> YUV 4:2:0"]
        YUV2["SIMD BT.601 RGBA -> YUV 4:2:0"]
        YUVN["SIMD BT.601 RGBA -> YUV 4:2:0"]
    end

    subgraph Collector["Writer Thread & Re-ordering"]
        Channel["mpsc::sync_channel(queue_depth)"]
        BTree["BTreeMap<usize, Vec<u8>> (Re-order in Timeline Sequence)"]
        Recycle["Recycle Buffer back to BufferPool"]
    end

    subgraph Sink["Encoder Output Pipe"]
        FFmpegPipe["Expanded OS Kernel Pipe (1MB+) -> FFmpeg stdin"]
    end

    Master --> Workers
    Workers --> ColorConv
    ColorConv --> Channel
    Channel --> BTree
    BTree --> Recycle
    Recycle --> BufPool
    BTree --> FFmpegPipe
```

### 1. Independent Skia CPU Surfaces
In Google Skia, raster surfaces (`skia_safe::Surface`) and their underlying drawing canvases are **not thread-safe**. Sharing a single canvas across threads introduces fatal race conditions and data corruption.

J2V solves this by giving every render worker its own dedicated `RenderContext`:
- Each worker allocates an independent `surfaces::raster_n32_premul(width, height)`.
- Workers render in parallel with **zero lock contention** during canvas draw calls.
- By default, J2V allocates half of the logical CPU cores to render workers, leaving ample CPU capacity for FFmpeg's video compression threads.

### 2. Recycled Buffer Pool (`BufferPool`)
At 1080p (1920x1080), a single uncompressed RGBA frame occupies:

$$1920 \times 1080 \times 4\text{ bytes} \approx 8.29\text{ MB}$$

At 60 fps, allocating and dropping $8.29\text{ MB}$ per frame requires allocating over **$497\text{ MB}$ of memory every second**. This causes severe page-fault latency and memory fragmentation.

J2V implements an atomic buffer recycling pool (`BufferPool = Arc<Mutex<Vec<Vec<u8>>>>`):
- When a worker needs to extract pixels, it calls `take_buffer(&pool, frame_bytes)`, reusing an existing memory allocation.
- Once the writer thread pipes the frame to FFmpeg, it immediately returns the buffer to the pool via `recycle_buffer(&pool, pixels)`.
- The pool caps its size to 32 buffers, bounding total rendering memory to $< 265\text{ MB}$ regardless of video length.

### 3. Bounded Channel & In-Order Reassembly
Workers fetch work dynamically via an atomic counter (`next_frame.fetch_add(1, Ordering::Relaxed)`). Because complex visual frames (such as 3D charts or particle bursts) take longer to rasterize than simple text cards, frames finish out of order.

The frames pass through a bounded channel (`sync_channel(options.queue_depth)`) into a dedicated **Writer Thread**:
- The writer thread inserts completed frames into an in-memory `BTreeMap<usize, Vec<u8>>`.
- It streams frames sequentially into FFmpeg (`next_index == frame.index`), preserving strict timeline order.
- The bounded queue depth prevents fast workers from racing ahead and consuming unbounded RAM while waiting for the video encoder.

---

## 3. Thread Safety & The `fonts::font_lock` Invariant

While Skia's drawing primitives are thread-local, text shaping interacts with operating system font facilities (Fontconfig on Linux, DirectWrite on Windows, CoreText on macOS).

### The Concurrency Hazard
Underlying OS font discovery APIs are **not thread-safe**. If multiple worker threads attempt to query system fonts or shape initial `SkParagraph` instances concurrently, internal font tables corrupt, causing fatal segmentation faults (`malloc(): unaligned tcache chunk` or access violation crashes).

### The Invariant: Strict Text Shaping Synchronization
J2V enforces strict serialization during paragraph construction via a global mutex:

```rust
// In crates/j2v-render/src/fonts.rs
pub fn font_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
```

```rust
// In crates/j2v-render/src/text.rs
pub fn build_paragraph(...) -> Paragraph {
    // Serialise access to Skia's font system
    let _guard = crate::fonts::font_lock();
    builder.build()
}
```

### Why `font_lock` Does NOT Bottle-Neck Rendering
The lock is held **only during the initial shaping** of a paragraph. Once shaped, paragraphs are memoized in the thread-safe `ParagraphCache` (keyed by font family, size, weight, text content, and line width). 

- Static text (headings, titles, code snippets) pays the shaping cost exactly once on frame 0.
- Subsequent frames read pre-shaped glyph layouts from the cache concurrently with **zero lock contention**.
- Only dynamic character-by-character typewriter animations shape new glyph slices per frame.

---

## 4. Multi-Level Layout & Background Caching

To minimize per-frame computation, J2V pre-computes and memoizes expensive graphics stages prior to the parallel render pass:

### 1. Scene Layout Pre-Warming (`SceneLayoutCache`)
Before worker threads spawn, the coordinator calls `layout_cache.prewarm_project(project)`. 
- Taffy layout trees for all static scenes are computed and cached ahead of time.
- Workers never compete to calculate flexbox or grid layouts on frame 0.

### 2. Shaded Gradient Cache (`BackgroundCache`)
A 1080p radial or linear background gradient requires calculating complex color shaders across $2,073,600$ pixels.
- On a CPU raster surface, rendering a full-screen shader takes approximately **$19.5\text{ ms}$**.
- The `BackgroundCache` stores pre-rendered background pixel surfaces in an LRU cache (capacity of 8 backdrops).
- On subsequent frames, rendering the background reduces to a fast memory blit taking less than **$1.8\text{ ms}$**.

---

## 5. In-Worker Planar YUV 4:2:0 Conversion

Video codecs (H.264, HEVC, VP9) do not compress RGB pixels directly. They operate on planar **YUV 4:2:0** (one full-resolution luma plane $Y$, and two quarter-resolution chroma planes $U$ and $V$).

### The FFmpeg Input Bottleneck
In naive video pipelines, the renderer pipes raw RGBA frames into FFmpeg, forcing FFmpeg's `swscale` filter to perform the RGBA $\to$ YUV 4:2:0 color conversion on a single input thread. As renderer throughput increases, this single thread becomes a hard bottleneck, capping rendering speed at ~30 fps.

### The Solution: Offloading Conversion to the Worker Pool
In J2V, **each worker thread converts its own frame to planar YUV 4:2:0 directly in memory before sending it over the pipe**:

```mermaid
flowchart LR
    RGBA["Skia RGBA Premultiplied Frame (8.29 MB)"] --> Convert["rgba_to_i420 (Fixed-Point BT.601)"]
    Convert --> Y["Y Plane: 1920x1080 (2.07 MB)"]
    Convert --> U["U Plane: 960x540 (0.52 MB)"]
    Convert --> V["V Plane: 960x540 (0.52 MB)"]
    Y & U & V --> Output["Planar YUV 4:2:0 Buffer (3.11 MB)"]
```

### Mathematical Formulation: Limited-Range BT.601
The conversion adheres to standard broadcast TV specifications (ITU-R BT.601 limited range):

$$Y = 16 + \frac{219}{255} \left(0.299 R + 0.587 G + 0.114 B\right)$$

$$U = 128 + \frac{224}{255} \left(-0.168736 R - 0.331264 G + 0.5 B\right)$$

$$V = 128 + \frac{224}{255} \left(0.5 R - 0.418688 G - 0.081312 B\right)$$

In `crates/j2v-render/src/yuv.rs`, these coefficients are pre-scaled to $16.16$ fixed-point arithmetic (`YR = 16826`, `YG = 33035`, `YB = 6417`), enabling branchless, SIMD-friendly integer execution with zero floating-point operations.

### Benefits of In-Worker YUV Conversion
1. **Parallelized Color Math**: Conversion work scales linearly across all available worker threads instead of saturating a single FFmpeg thread.
2. **Reduced Pipe Payload**: Frame size drops from $8.29\text{ MB}$ (RGBA) to **$3.11\text{ MB}$ (YUV 4:2:0)**, cutting memory bus traffic by **62.5%**.
3. **Transparent Video Support (`YUVA 4:2:0`)**: When transparent video is requested (`--alpha`), workers extract planar YUVA (adding an uncompressed $2.07\text{ MB}$ alpha plane), streaming directly to `libvpx-vp9`.

---

## 6. High-Throughput Memory Pipes & Kernel Buffer Optimization

Video renderers often write intermediate image files (PNG/TIFF sequences) to disk, creating massive NVMe/SSD wear and bottlenecking on disk I/O. J2V eliminates disk writes completely:

$$\text{Render Workers} \longrightarrow \text{Writer Thread} \xrightarrow[\text{stdin}]{\text{In-Memory Pipe}} \text{FFmpeg Process}$$

### The OS Pipe Buffer Bottleneck
By default, operating system pipes provide small buffers:
- Linux: 64 KB default buffer
- Windows: 64 KB – 128 KB default buffer

When streaming a 3.11 MB YUV frame into a 64 KB pipe, the writer thread must yield and context-switch dozens of times per frame. At 60 fps, this incurs over **3,000 context switches per second**, wasting 10 ms to 15 ms of CPU time per frame on pipe traffic alone.

### Pipe Buffer Expansion (`enlarge_pipe_buffer`)
To eliminate context switching, `j2v-cli` expands the OS pipe buffer to $1\text{ MB}$ or larger:

```rust
// On Linux (fcntl F_SETPIPE_SZ):
enlarge_pipe_buffer(&ffmpeg_stdin, 1024 * 1024);
```

This allows full sub-frame chunks to pass through the pipe in single, un-interrupted writes, maximizing memory throughput.

---

## 7. Performance Profiling Breakdown

When running with `J2V_PROFILE=1`, J2V outputs the exact hardware timing breakdown across every pipeline phase:

```
[j2v-profile] threads=8 | encoder=software | decode=0.04s | raster 12.42s (2.6 ms/frame cpu) | 3d 0.00s | readback 2.11s (0.4 ms/frame cpu) | pipe 1.84s (0.3 ms/frame) | render wall 3.12s
```

- **`raster`**: Time spent in Skia 2D canvas draw operations.
- **`readback`**: Time spent in parallel planar YUV 4:2:0 fixed-point conversion.
- **`pipe`**: Time spent in non-blocking kernel pipe hand-off to FFmpeg.
- **`render wall`**: Actual elapsed wall-clock time from start to completion.

On modern multi-core workstations, J2V achieves sustained rendering speeds of **120 to 240+ frames per second** at 1080p, rendering a 1-minute 60fps video in under 15 seconds.
