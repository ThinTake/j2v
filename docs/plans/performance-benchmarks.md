# J2V Performance Benchmarks: Before vs. After (Phases 1–5)

Results captured from release builds (`J2V_PROFILE=1`, `J2V_3D_PROFILE=1`) following [the performance and GPU acceleration plan](performance-and-gpu-acceleration.md).

## Test Environment

- **CPU:** 8 logical processors
- **GPU:** `Intel(R) Iris(R) Xe Graphics` (Driver `30.0.101.1003`)
- **FFmpeg:** `ffmpeg-9.0.2-full_build`
- **3D WGPU Backend:** `Dx12` (`IntegratedGpu`)
- **2D Skia GPU Backend (Phase 5 `--gpu`):** Vulkan (`INTEGRATED_GPU`, queue family `0`, with GPU-side `Alpha8` YUV/NV12 shader readback)

---

## 1. Software Encode (`--encoder software` / `libx264`)

| Project | Frames | Phase | Threads | Raster (total / ms/f) | 3D (s) | Readback (total / ms/f) | Pipe (total / ms/f) | Render Wall (s) | Total Wall (s) | FPS Avg | Speedup vs. Baseline |
| :--- | ---: | :--- | ---: | :--- | ---: | :--- | :--- | ---: | ---: | ---: | ---: |
| `examples/css-animations-showcase.json` | 444 | Before | 4 | 31.89s (71.8 ms/f) | 0.00s | 7.06s (15.9 ms/f) | 3.96s (8.9 ms/f) | 10.61s | 11.98s | 37.1 | 1.00x |
| `examples/css-animations-showcase.json` | 444 | After (CPU) | 4 | 18.30s (41.2 ms/f) | 0.00s | 2.98s (6.7 ms/f) | 5.01s (11.3 ms/f) | 6.67s | 7.34s | 60.5 | **1.63x** |
| `examples/css-animations-showcase.json` | 444 | After (`--gpu`) | 1 | 1.36s (3.1 ms/f) | 0.00s | 2.70s (6.1 ms/f) | 0.53s (1.2 ms/f) | 4.29s | 4.72s | 94.1 | **2.54x** |
| `examples/3d-demo.json` | 255 | Before | 4 | 80.03s (313.9 ms/f) | 73.09s | 1.38s (5.4 ms/f) | 0.35s (1.4 ms/f) | 20.40s | 21.03s | 12.1 | 1.00x |
| `examples/3d-demo.json` | 255 | After (CPU) | 4 | 70.78s (277.6 ms/f) | 65.18s | 0.42s (1.7 ms/f) | 0.56s (2.2 ms/f) | 18.08s | 18.69s | 13.6 | **1.13x** |
| `examples/text-showcase-test.json` | 3600 | Before | 4 | 92.55s (25.7 ms/f) | 0.00s | 41.95s (11.7 ms/f) | 8.88s (2.5 ms/f) | 34.30s | 34.83s | 103.4 | 1.00x |
| `examples/text-showcase-test.json` | 3600 | After (CPU) | 4 | 106.58s (29.6 ms/f) | 0.00s | 14.55s (4.0 ms/f) | 9.46s (2.6 ms/f) | 31.91s | 32.43s | 111.0 | **1.07x** |
| `examples/text-showcase-test.json` | 3600 | After (`--gpu`) | 1 | 7.91s (2.2 ms/f) | 0.00s | 23.44s (6.5 ms/f) | 5.03s (1.4 ms/f) | 31.79s | 32.14s | 112.0 | **1.08x** |
| `examples/phase1-visual-fx.json` | 270 | Before | 4 | 17.56s (65.1 ms/f) | 0.00s | 2.27s (8.4 ms/f) | 0.42s (1.5 ms/f) | 5.02s | 5.39s | 50.1 | 1.00x |
| `examples/phase1-visual-fx.json` | 270 | After (CPU) | 4 | 17.01s (63.0 ms/f) | 0.00s | 0.61s (2.2 ms/f) | 0.52s (1.9 ms/f) | 4.55s | 4.87s | 55.5 | **1.11x** |
| `examples/phase1-visual-fx.json` | 270 | After (`--gpu`) | 1 | 0.59s (2.2 ms/f) | 0.00s | 1.52s (5.6 ms/f) | 0.22s (0.8 ms/f) | 2.29s | 2.63s | 102.5 | **2.05x** |
| `examples/shader-showcase.json` | 765 | After (CPU) | 4 | 30.98s (40.5 ms/f) | 0.00s | 0.89s (1.2 ms/f) | 2.90s (3.8 ms/f) | 8.23s | 8.51s | 89.9 | — |
| `examples/shader-showcase.json` | 765 | After (`--gpu`) | 1 | 0.88s (1.1 ms/f) | 0.00s | 2.96s (3.9 ms/f) | 1.13s (1.5 ms/f) | 4.13s | 4.38s | 174.7 | **1.94x vs. CPU** |

---

## 2. Intel Iris Xe Hardware Encode (`--encoder qsv --hwaccel d3d11va`)

| Project | Frames | Phase | Threads | Raster (total / ms/f) | 3D (s) | Readback (total / ms/f) | Pipe (total / ms/f) | Render Wall (s) | Total Wall (s) | FPS Avg | Speedup vs. Baseline |
| :--- | ---: | :--- | ---: | :--- | ---: | :--- | :--- | ---: | ---: | ---: | ---: |
| `examples/css-animations-showcase.json` | 444 | Before | 7 | 20.07s (45.2 ms/f) | 0.00s | 6.65s (15.0 ms/f) | 7.89s (17.8 ms/f) | 8.42s | 12.49s | 35.5 | 1.00x |
| `examples/css-animations-showcase.json` | 444 | After (CPU, NV12) | 7 | 12.15s (27.4 ms/f) | 0.00s | 2.45s (5.5 ms/f) | 5.66s (12.7 ms/f) | 6.12s | 10.06s | 44.1 | **1.24x** |
| `examples/css-animations-showcase.json` | 444 | After (`--gpu`, NV12) | 1 | 0.83s (1.9 ms/f) | 0.00s | 2.03s (4.6 ms/f) | 2.71s (6.1 ms/f) | 5.37s | 8.15s | 54.5 | **1.53x** |
| `examples/3d-demo.json` | 255 | Before | 7 | 116.87s (458.3 ms/f) | 111.26s | 1.24s (4.8 ms/f) | 2.74s (10.8 ms/f) | 19.12s | 22.08s | 11.6 | 1.00x |
| `examples/3d-demo.json` | 255 | After (CPU, NV12) | 7 | 113.82s (446.4 ms/f) | 107.62s | 0.50s (2.0 ms/f) | 3.47s (13.6 ms/f) | 18.19s | 21.09s | 12.1 | **1.05x** |
| `examples/text-showcase-test.json` | 3600 | Before | 7 | 117.74s (32.7 ms/f) | 0.00s | 43.80s (12.2 ms/f) | 20.40s (5.7 ms/f) | 27.02s | 29.99s | 120.1 | 1.00x |
| `examples/text-showcase-test.json` | 3600 | After (CPU, NV12) | 7 | 108.29s (30.1 ms/f) | 0.00s | 16.12s (4.5 ms/f) | 25.15s (7.0 ms/f) | 26.50s | 29.38s | 122.5 | **1.02x** |
| `examples/text-showcase-test.json` | 3600 | After (`--gpu`, NV12) | 1 | 4.25s (1.2 ms/f) | 0.00s | 17.70s (4.9 ms/f) | 6.35s (1.8 ms/f) | 25.58s | 28.81s | 125.0 | **1.04x** |
| `examples/phase1-visual-fx.json` | 270 | Before | 7 | 22.72s (84.2 ms/f) | 0.00s | 2.92s (10.8 ms/f) | 3.23s (12.0 ms/f) | 6.11s | 8.95s | 30.2 | 1.00x |
| `examples/phase1-visual-fx.json` | 270 | After (CPU, NV12) | 7 | 21.40s (79.2 ms/f) | 0.00s | 0.88s (3.3 ms/f) | 4.66s (17.3 ms/f) | 6.13s | 9.38s | 28.8 | 0.95x |
| `examples/phase1-visual-fx.json` | 270 | After (`--gpu`, NV12) | 1 | 0.53s (2.0 ms/f) | 0.00s | 1.39s (5.1 ms/f) | 3.64s (13.5 ms/f) | 5.46s | 9.16s | 29.5 | 0.98x |

> **Note on short QSV clips:** `h264_qsv` incurs ~2–3s of MediaSDK/oneVPL session initialization and flush overhead per FFmpeg process, so on short 9–15s clips (`phase1-visual-fx` at 270 frames, `css-animations-showcase` at 444 frames), `--gpu --encoder software` (using Iris Xe for 2D raster and CPU cores for `libx264`) outperforms `h264_qsv`. On longer clips (`text-showcase-test`, 3600 frames), `--gpu --encoder qsv` reaches **125.0 fps avg**.

---

## 3. Subsystem Microbenchmarks & Visual Parity

- **1080p YUV Conversion (`bench_1080p_conversion`):**
  - Pre-AVX2 scalar: `6.52 ms/frame` (single-threaded)
  - 16-px AVX2 SIMD (`convert_avx2`): **`1.20 ms/frame`** (**5.43x speedup**, bit-identical to scalar verified by `avx2_is_bit_identical_to_scalar`)
  - Parallel frame readback in real 1080p renders dropped from `8.4–15.9 ms/frame cpu` down to **`1.7–6.7 ms/frame cpu`**.
- **3D WGPU (`examples/3d-demo.json`, 660 jobs):**
  - Adapter verified on Windows DX12: `Intel(R) Iris(R) Xe Graphics` (`IntegratedGpu`)
  - Dual-surface overlapped render/readback (`j2v-3d`): `render avg 12.67ms`, `readback avg 2.03ms` (QSV) / `4.01ms` (SW).
- **Visual Fidelity (FFmpeg PSNR):**
  - `css-animations-showcase` (`qsv` NV12 vs `software` I420): **51.64 dB avg** (`min: 47.77 dB`)
  - `css-animations-showcase` (`--gpu --encoder qsv` vs CPU `software`): **51.04 dB avg** (`min: 46.87 dB`)
  - `phase1-visual-fx` (`--gpu --encoder software` vs CPU `software`): **51.30 dB avg** (`min: 49.20 dB`)
  - `text-showcase-test` (`--gpu --encoder software` vs CPU `software`): **52.30 dB avg** (`min: 49.88 dB`)
  - `shader-showcase` (`--gpu --encoder software` vs CPU `software`): **37.30 dB avg** (expected floating-point trig/hash divergence in procedural noise shaders)
