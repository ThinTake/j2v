# Vendored Kiss3d Patches

This document records the custom patches applied to `vendor/kiss3d` in this repository so they can be easily re-applied during future vendor updates.

---

### 1. Thread-Local Storage Cleanup Safety (`try_with`)
* **Files**:
  * `vendor/kiss3d/src/builtin/deform.rs`
  * `vendor/kiss3d/src/context/context.rs`
  * `vendor/kiss3d/src/resource/material_manager2d.rs`
  * `vendor/kiss3d/src/resource/mesh_manager2d.rs`
  * `vendor/kiss3d/src/window/window_cache.rs`
* **Purpose**: Replaces bare `.with()` calls in destructor and reset routines with `.try_with(...)`. During worker thread teardown or runtime panic unwinding, TLS access order is non-deterministic; `try_with` prevents secondary panics ("cannot access a Thread Local Storage value when it is being destroyed").

---

### 2. Windows WGPU Backend Fallback & Environment Override
* **Files**:
  * `vendor/kiss3d/src/window/wgpu_canvas.rs`
  * `vendor/kiss3d/src/window/mod.rs`
  * `vendor/kiss3d/src/lib.rs`
* **Purpose**:
  1. Default to DirectX 12 on Windows to avoid vendor Vulkan ICD crashes (e.g. Intel Iris Xe `igvk64.dll`).
  2. If DX12 adapter initialization fails (e.g. CI environments, VMs, or older Windows), transparently fall back to all backends (`wgpu::Backends::all()`).
  3. Robustly parse `WGPU_BACKEND` via `backends_from_env()`: explicit handling for `"all"`, whitespace trimming, and empty-backend filtering (`filter(|b| !b.is_empty())`) so empty or invalid values gracefully trigger the platform fallback instead of creating an empty backend instance and crashing adapter request.

---

### 3. OIT Transparent Pass Alpha Blend
* **Files**:
  * `vendor/kiss3d/src/post_processing/hdr.rs`
  * `vendor/kiss3d/src/builtin/hdr_oit.wgsl`
* **Purpose**: In the Weighted-Blended Order-Independent Transparency (OIT) composite pass, the alpha blend component uses:
  ```rust
  alpha: wgpu::BlendComponent {
      src_factor: wgpu::BlendFactor::One,
      dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
      operation: wgpu::BlendOperation::Add,
  }
  ```
  This computes `coverage + dst.a * (1 - coverage)` (`out.a = (1.0 - reveal) + dst.a * reveal`), accurately preserving semi-transparent coverage when rendering over transparent offscreen render targets (`dst.a = 0`), while preserving `1.0` on opaque targets (`dst.a = 1.0`). Inline comments in `hdr.rs` and `hdr_oit.wgsl` document this blending behavior.
