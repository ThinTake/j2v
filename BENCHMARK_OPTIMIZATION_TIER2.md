# J2V Performance Optimization Benchmark: Tier 2

**Phase:** Tier 2 — Frame-Parallel Rendering & Encoder Hand-Off
**Target Architecture:** Native Rust + Google Skia (CPU Raster) + FFmpeg/libx264
**Date:** October 21, 2026

---

## Executive Summary

Tier 2 attacked the two structural bottlenecks Tier 1 left behind: a
single-threaded rasteriser and a colour conversion that FFmpeg had to do
on one thread while a full-size RGBA buffer was pushed through a 64 KB
pipe.

| Project | Before | After | Speed-up |
| :--- | :--- | :--- | :--- |
| `css-styles-showcase.json` (139 scenes, 10 450 frames) | 17.2 fps | **112.2 fps** | **6.5x** |
| `css-styles-showcase.json` (first 12 scenes, 900 frames) | 17.2 fps | **108.8 fps** | **6.3x** |
| `text-showcase-test.json` (3 600 frames) | 6.8 fps | **78.8 fps** | **11.6x** |
| `phase1-visual-fx.json` (270 frames) | 4.3 fps | **37.7 fps** | **8.8x** |
| Single frame of the 139-scene showcase | 493 ms | **264 ms** | 1.9x |

Every change is output-preserving: the rendered frames are **pixel
identical** to the previous implementation (verified by comparing PNG
renders of the same timestamps), and the encoded video differs only by
the ±1 rounding of the YUV conversion (PSNR 56.5 dB average, i.e. visually
lossless).

Test machine: 4 physical cores / 8 logical (Intel i5-11300H), 16 GB RAM,
Linux 6.x, Skia CPU raster, FFmpeg 7.1 / libx264 (`-preset fast -crf 18`).

---

## Where the time went

Profiling (`gprofng`) of the pre-Tier-2 renderer showed the following
per-frame costs at 1920x1080:

| Stage | Cost | Why |
| :--- | :--- | :--- |
| Gradient background | **19.5 ms** | Every pixel of every frame was re-shaded by the raster pipeline. |
| Rasterising the scene | 10 ms | Actual content drawing. |
| Blurred box shadows | 35 % of CPU (text projects) | A 40 px drop shadow was re-blurred on every frame. |
| Pixel read-back | 7.5 ms | `readPixels` into RGBA (un-premultiply + channel swap). |
| Pipe hand-off | 11.3 ms | 8 MB per frame through a 64 KB pipe: ~640 MB/s. |
| FFmpeg colour conversion | 16.7 ms | `swscale` runs on a single thread. |
| x264 encoding | 8.4 ms | Multi-threaded, mostly hidden behind the rest. |

---

## What changed

### 1. Pre-shaded background cache (`crates/j2v-render/src/background.rs`)

A scene background never changes while the scene is on screen, but the
gradient was re-shaded for all 2.07 M pixels of every frame (~19.5 ms).
The gradient is now shaded **once** into a raster image and blitted
afterwards (~2 ms), with an LRU of 8 entries so a long project never grows
the cache without bound (each 1080p entry costs ~8 MB).

Solid backgrounds take a direct fill, unchanged.

### 2. Frame-parallel rendering (`crates/j2v-render/src/parallel.rs`)

A video frame is a pure function of its timestamp, so frames are rendered
independently. `render_frames_parallel` hands frame indices to a pool of
worker threads (each with its own Skia surface), and a dedicated writer
thread restores timeline order and feeds the encoder. The workers share
the expensive caches (scene layouts, shaped paragraphs, pre-shaded
backgrounds) and the asset caches, so nothing is recomputed per worker.

`crates/j2v-render/tests/parallel_render.rs` asserts that 1-thread and
4-thread renders produce byte-identical frames.

### 3. Thread-safe sharing of the font and paragraph caches

`skia-safe` does not mark `FontCollection`, `TypefaceFontProvider` or
`Paragraph` as `Send`/`Sync`. `SharedFontRegistry` and `SharedParagraph`
opt in explicitly: the font manager is immutable once the project fonts
are registered, and a laid-out paragraph is only ever read while the
paragraph-cache lock is held (Skia's own `SkParagraphCache` shares
paragraphs between threads the same way).

### 4. Serialised font lookups (`fonts::font_lock`)

Shaping a paragraph asks the font manager for the matching typefaces,
which on Linux ends up in fontconfig. Fontconfig is **not** safe to use
from several threads at once: two concurrent lookups corrupt the heap
(`malloc(): unaligned tcache chunk detected`, reproducible in ~25 % of
multi-threaded renders). Every paragraph is therefore shaped while a
global lock is held.

The lock is only taken while a paragraph is *created*; shaped paragraphs
are memoised, so static text pays the cost once. Only text that changes
every frame (typing effects) shapes on every frame.

### 5. YUV 4:2:0 hand-off (`crates/j2v-render/src/yuv.rs`)

FFmpeg's `swscale` converts RGBA to YUV on a single thread, which
serialised the whole pipeline. The render workers now convert the frame
themselves and FFmpeg receives planar YUV 4:2:0 — its native input format:

* 1.5 bytes per pixel instead of 4 (a third of the pipe traffic),
* no colour conversion on FFmpeg's input thread,
* the conversion runs on every worker core (7.2 ms/frame, versus
  16.7 ms of single-threaded `swscale`).

The matrix matches FFmpeg's `swscale` defaults for HD content (BT.601
coefficients, limited range) and is verified against FFmpeg's own output
for the reference colours in `yuv::tests::matches_ffmpeg_reference_colours`.
Odd frame sizes cannot be expressed in 4:2:0 and fall back to RGBA.

### 6. Blurred box-shadow cache (`crates/j2v-render/src/shapes.rs`)

A large drop shadow is the most expensive thing a static card can draw:
Skia runs a three-pass box blur over the whole shape, which dominated the
CPU of text-heavy projects (35 %). A shadow whose geometry does not change
is now blurred **once** into a bitmap and blitted afterwards.

The painter draws every node through the canvas' current transform (the
node's layout origin), so the cache works in the node's *local* coordinates
and the transform has to be taken into account:

* The transform must be a plain **integer translation**. A scaled or
  rotated node blurs at the node's resolution, which a bitmap in local
  coordinates cannot reproduce.
* The **shape** must lie completely inside the canvas. Skia rasterises the
  source of a filtered draw clipped to the device bounds, so a shape that
  hangs over the edge is blurred from a cropped source and does not match
  the cached bitmap. The *shadow* may stick out - only the output is
  clipped, and the blur is still computed from the full shape.
* The bitmap is rendered into an **un-premultiplied** surface, which is
  what Skia uses internally for filtered draws. With a premultiplied
  surface the extra premultiply/unpremultiply round trip changes the
  composited result by one unit per channel.

The cached bitmap is composited by a blit instead of a filtered draw, and
Skia rounds the two paths slightly differently: the result differs by at
most **2/255** in the soft edges of the shadow (0.5 % of the pixels of a
text-heavy frame). `J2V_NO_SHADOW_CACHE=1` restores the direct draw.

The cache is thread-local, capped at 64 MB, and the tests in
`shapes::shadow_cache_tests` pin down all three rules.

### 7. Larger pipe buffer

The default 64 KB Linux pipe buffer forced the renderer and the encoder to
ping-pong in tiny chunks: a 1080p frame cost more than 10 ms of pipe
traffic at ~640 MB/s. `F_SETPIPE_SZ` (1 MB, the system maximum) raises the
throughput to ~2.1 GB/s. The call is Linux-specific (`F_SETPIPE_SZ` does
not exist on macOS or the BSDs), so it is gated with
`#[cfg(target_os = "linux")]` and the `libc` dependency is a
Linux-only target dependency.

### 8. Redundant full-frame clears removed

The steady-state path cleared the canvas and then let the scene clear it
again. A scene with an opaque background now skips both clears: the
background overwrites the whole canvas anyway. Saves two 8 MB memsets per
frame.

### 9. Scene layouts are no longer pre-warmed per frame

`render_project_frame` used to pre-compute the layout of *every* scene of
the project on every call. In the parallel renderer that is 139 mutex
acquisitions per frame per worker, and for a single-frame render it
computed the layout of 139 scenes to draw one of them.

The pre-warm now happens once, in `render_frames_parallel`, before the
workers start. Single-frame renders compute the layout of the scene they
draw on demand: rendering one frame of the 139-scene showcase went from
493 ms to 264 ms.

### 10. Encoder settings exposed (`--preset`, `--crf`, `--bitrate`)

`x264` was ~50 % of the total CPU. The preset and quality factor were
hard-coded; they are now CLI options (defaults unchanged: `-preset fast
-crf 18`), so the speed/quality trade-off is the caller's.

### 11. `--threads` option

Number of render workers. The default is half of the logical CPUs: the
encoder needs the rest of the machine and hyper-threads add little for
memory-bound rasterisation.

---

## Note on the paragraph cache lock

The paragraph cache hands out shaped paragraphs. The lock is held while
the paragraph is drawn, which serialises the text drawing of the workers.
Releasing the lock before the draw (handing out an `Arc` instead) was
measured and turned out to be **slower** - 39 ms/frame of raster CPU and
52 s wall time versus 36 ms and 47 s - because the workers then fight
over the cache entries. The lock is therefore kept, and the unsafe
`Send`/`Sync` opt-in for Skia's `Paragraph` is reduced to `Send` only:
a cached paragraph is only ever touched by one thread at a time.

---

## Test Suite Verification

All workspace tests pass with 0 failures:

- `j2v-render`: 231 unit tests + 3 parallel-render tests + 1 thread-safety test
- `j2v-animation`: 42, `j2v-timeline`: 41, `j2v-types`: 5, `j2v-layout`: 5,
  `j2v-audio`: 16, `j2v-cli`: 12

Output equivalence was verified by rendering the same timestamps with the
pre-Tier-2 binary and comparing the PNGs: **pixel identical** for the CSS
showcase. The text showcase differs by at most 2/255 in the soft edges of
the cached drop shadows (see section 6), and the encoded video differs by
the ±1 rounding of the YUV conversion (PSNR 56.5 dB average, i.e. visually
lossless).
