//! Headless Vulkan GPU backend for Skia Ganesh (`--gpu` / `J2V_GPU=1`).
//!
//! Creates a single headless Vulkan instance, hardware physical device (explicitly
//! rejecting CPU/software Vulkan drivers such as SwiftShader, llvmpipe, or WARP),
//! logical device + graphics queue, and a Skia `DirectContext`.

use ash::vk::{self, Handle};
use skia_safe::runtime_effect::ChildPtr;
use skia_safe::{
    gpu, AlphaType, Canvas, ColorType, Data, ImageInfo, Paint, RuntimeEffect, Surface,
};
use std::ffi::CStr;

const GPU_YUV_SKSL: &str = r#"
uniform shader src;
uniform float u_width;
uniform float u_height;
uniform float u_nv12;

half4 main(float2 fragCoord) {
    float px = floor(fragCoord.x);
    float py = floor(fragCoord.y);

    if (py < u_height) {
        half4 c = src.eval(float2(px + 0.5, py + 0.5));
        float3 rgb = c.a > 0.0001 ? clamp(float3(c.rgb) / float(c.a), 0.0, 1.0) : float3(0.0);
        float y_val = (16.0 + 219.0 * (0.299 * rgb.r + 0.587 * rgb.g + 0.114 * rgb.b)) / 255.0;
        return half4(0.0, 0.0, 0.0, half(clamp(y_val, 0.0, 1.0)));
    }

    float bx;
    float by;
    bool is_v;

    if (u_nv12 > 0.5) {
        float cy = py - u_height;
        bx = floor(px * 0.5) * 2.0;
        by = cy * 2.0;
        is_v = (px - bx) >= 0.5;
    } else {
        float total_idx = (py - u_height) * u_width + px;
        float half_w = u_width * 0.5;
        float c_size = half_w * (u_height * 0.5);
        is_v = total_idx >= c_size;
        float plane_idx = is_v ? (total_idx - c_size) : total_idx;
        float block_row = floor((plane_idx + 0.5) / half_w);
        float block_col = max(0.0, plane_idx - block_row * half_w);
        bx = block_col * 2.0;
        by = block_row * 2.0;
    }

    half4 c00 = src.eval(float2(bx + 0.5, by + 0.5));
    half4 c01 = src.eval(float2(bx + 1.5, by + 0.5));
    half4 c10 = src.eval(float2(bx + 0.5, by + 1.5));
    half4 c11 = src.eval(float2(bx + 1.5, by + 1.5));

    float3 rgb00 = c00.a > 0.0001 ? clamp(float3(c00.rgb) / float(c00.a), 0.0, 1.0) : float3(0.0);
    float3 rgb01 = c01.a > 0.0001 ? clamp(float3(c01.rgb) / float(c01.a), 0.0, 1.0) : float3(0.0);
    float3 rgb10 = c10.a > 0.0001 ? clamp(float3(c10.rgb) / float(c10.a), 0.0, 1.0) : float3(0.0);
    float3 rgb11 = c11.a > 0.0001 ? clamp(float3(c11.rgb) / float(c11.a), 0.0, 1.0) : float3(0.0);
    float3 rgb = (rgb00 + rgb01 + rgb10 + rgb11) * 0.25;

    float chroma;
    if (is_v) {
        chroma = (128.0 + 224.0 * (0.5 * rgb.r - 0.418688 * rgb.g - 0.081312 * rgb.b)) / 255.0;
    } else {
        chroma = (128.0 + 224.0 * (-0.168736 * rgb.r - 0.331264 * rgb.g + 0.5 * rgb.b)) / 255.0;
    }
    return half4(0.0, 0.0, 0.0, half(clamp(chroma, 0.0, 1.0)));
}
"#;

struct VkDeviceGuard(ash::Device);

impl Drop for VkDeviceGuard {
    fn drop(&mut self) {
        // SAFETY: `DirectContext` has already been flushed, abandoned, and dropped
        // before this field drops.
        unsafe {
            let _ = self.0.device_wait_idle();
            self.0.destroy_device(None);
        }
    }
}

struct VkInstanceGuard(ash::Instance);

impl Drop for VkInstanceGuard {
    fn drop(&mut self) {
        // SAFETY: `VkDeviceGuard` has already dropped before this field drops.
        unsafe {
            self.0.destroy_instance(None);
        }
    }
}

/// Owns the Skia Vulkan `DirectContext` and underlying `ash` handles.
///
/// Field declaration order is strictly enforced so Rust drops surfaces and
/// `DirectContext` BEFORE destroying `VkDevice`, `VkInstance`, and `Entry`.
pub struct VulkanState {
    pub scratch_a: Option<Surface>,
    pub scratch_b: Option<Surface>,
    yuv_surface: Option<Surface>,
    yuv_effect: Option<RuntimeEffect>,
    yuv_probe_attempted: bool,
    pub direct_context: gpu::DirectContext,
    _device: VkDeviceGuard,
    _instance: VkInstanceGuard,
    _entry: ash::Entry,
}

impl Drop for VulkanState {
    fn drop(&mut self) {
        self.scratch_a = None;
        self.scratch_b = None;
        self.yuv_surface = None;
        self.yuv_effect = None;
        self.direct_context.flush_and_submit();
        self.direct_context.abandon();
    }
}

impl VulkanState {
    /// Probes whether a hardware Vulkan GPU with graphics queue is available
    /// and usable by Skia without leaving any context alive.
    pub fn probe() -> Result<(), String> {
        let (vk, surface) = Self::new(2, 2)?;
        // `surface` must strictly drop before `vk` (`DirectContext` / `VkDevice`).
        drop(surface);
        drop(vk);
        Ok(())
    }

    /// Initializes a headless Vulkan `DirectContext` and allocates the main GPU
    /// render target surface of `(width, height)`.
    pub fn new(width: i32, height: i32) -> Result<(Self, Surface), String> {
        let entry = unsafe { ash::Entry::load() }
            .map_err(|e| format!("Failed to load Vulkan loader: {}", e))?;

        let loader_version = unsafe { entry.try_enumerate_instance_version() }
            .ok()
            .flatten()
            .unwrap_or(vk::API_VERSION_1_1);
        if loader_version < vk::API_VERSION_1_1 {
            return Err("Vulkan 1.1+ is required by Skia".to_string());
        }

        let app_info = vk::ApplicationInfo::default().api_version(loader_version);
        let instance_ci = vk::InstanceCreateInfo::default().application_info(&app_info);
        let raw_instance = unsafe { entry.create_instance(&instance_ci, None) }
            .map_err(|e| format!("vkCreateInstance failed: {:?}", e))?;
        let instance = VkInstanceGuard(raw_instance);

        let pdevices = unsafe { instance.0.enumerate_physical_devices() }
            .map_err(|e| format!("vkEnumeratePhysicalDevices failed: {:?}", e))?;

        let mut best: Option<(u8, vk::PhysicalDevice, u32, String, vk::PhysicalDeviceType)> = None;
        for pdev in pdevices {
            let props = unsafe { instance.0.get_physical_device_properties(pdev) };
            // Explicitly reject CPU/software Vulkan devices (SwiftShader / llvmpipe / WARP).
            if props.device_type == vk::PhysicalDeviceType::CPU {
                continue;
            }
            let score = match props.device_type {
                vk::PhysicalDeviceType::DISCRETE_GPU => 3,
                vk::PhysicalDeviceType::INTEGRATED_GPU => 2,
                _ => 1,
            };
            let qfams = unsafe { instance.0.get_physical_device_queue_family_properties(pdev) };
            let Some(qidx) = qfams
                .iter()
                .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            else {
                continue;
            };
            let name = unsafe { CStr::from_ptr(props.device_name.as_ptr()) }
                .to_string_lossy()
                .into_owned();
            if best.as_ref().is_none_or(|(s, ..)| score > *s) {
                best = Some((score, pdev, qidx as u32, name, props.device_type));
            }
        }

        let (_, phys_dev, queue_family_idx, dev_name, dev_type) = best.ok_or_else(|| {
            "No hardware Vulkan GPU with graphics queue found (CPU/software devices rejected)"
                .to_string()
        })?;

        let priorities = [1.0f32];
        let queue_cis = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(queue_family_idx)
            .queue_priorities(&priorities)];
        let device_ci = vk::DeviceCreateInfo::default().queue_create_infos(&queue_cis);
        let raw_device = unsafe { instance.0.create_device(phys_dev, &device_ci, None) }
            .map_err(|e| format!("vkCreateDevice failed: {:?}", e))?;
        let device = VkDeviceGuard(raw_device);
        let queue = unsafe { device.0.get_device_queue(queue_family_idx, 0) };

        let resolver = |of: gpu::vk::GetProcOf| -> *const std::os::raw::c_void {
            unsafe {
                match of {
                    gpu::vk::GetProcOf::Instance(inst, name) => entry
                        .get_instance_proc_addr(vk::Instance::from_raw(inst as u64), name)
                        .map_or(std::ptr::null(), |fp| fp as *const _),
                    gpu::vk::GetProcOf::Device(dev, name) => instance
                        .0
                        .get_device_proc_addr(vk::Device::from_raw(dev as u64), name)
                        .map_or(std::ptr::null(), |fp| fp as *const _),
                }
            }
        };

        let backend = unsafe {
            gpu::vk::BackendContext::new_builder(
                instance.0.handle().as_raw() as gpu::vk::Instance,
                phys_dev.as_raw() as gpu::vk::PhysicalDevice,
                device.0.handle().as_raw() as gpu::vk::Device,
                (queue.as_raw() as gpu::vk::Queue, queue_family_idx as usize),
                &resolver,
                None,
            )
            .build()
        };

        let mut direct_context = gpu::direct_contexts::make_vulkan(&backend, None)
            .ok_or_else(|| "Skia gpu::direct_contexts::make_vulkan returned None".to_string())?;
        drop(backend);

        let main_info = ImageInfo::new(
            (width.max(2), height.max(2)),
            ColorType::RGBA8888,
            AlphaType::Premul,
            None,
        );
        let surface = gpu::surfaces::render_target(
            &mut direct_context,
            gpu::Budgeted::Yes,
            &main_info,
            None,
            gpu::SurfaceOrigin::TopLeft,
            None,
            false,
            None,
        )
        .ok_or_else(|| "Failed to create main Skia Vulkan render target".to_string())?;

        if std::env::var("J2V_PROFILE").is_ok() {
            eprintln!(
                "[j2v-gpu-vk] device={:?} type={:?} queue_family={}",
                dev_name, dev_type, queue_family_idx
            );
        }

        let state = Self {
            scratch_a: None,
            scratch_b: None,
            yuv_surface: None,
            yuv_effect: None,
            yuv_probe_attempted: false,
            direct_context,
            _device: device,
            _instance: instance,
            _entry: entry,
        };
        Ok((state, surface))
    }

    pub fn alloc_render_target(&mut self, width: i32, height: i32) -> Result<Surface, String> {
        let info = ImageInfo::new(
            (width.max(2), height.max(2)),
            ColorType::RGBA8888,
            AlphaType::Premul,
            None,
        );
        gpu::surfaces::render_target(
            &mut self.direct_context,
            gpu::Budgeted::Yes,
            &info,
            None,
            gpu::SurfaceOrigin::TopLeft,
            None,
            false,
            None,
        )
        .ok_or_else(|| format!("Failed to allocate Vulkan render target {}x{}", width, height))
    }

    pub fn scratch_pair(&mut self, width: i32, height: i32) -> Result<(&mut Surface, &mut Surface), String> {
        let w = width.max(2);
        let h = height.max(2);
        let need_a = self
            .scratch_a
            .as_ref()
            .is_none_or(|s| s.width() != w || s.height() != h);
        if need_a {
            self.scratch_a = Some(self.alloc_render_target(w, h)?);
        }
        let need_b = self
            .scratch_b
            .as_ref()
            .is_none_or(|s| s.width() != w || s.height() != h);
        if need_b {
            self.scratch_b = Some(self.alloc_render_target(w, h)?);
        }
        match (self.scratch_a.as_mut(), self.scratch_b.as_mut()) {
            (Some(a), Some(b)) => Ok((a, b)),
            _ => Err("Failed to allocate Vulkan transition scratch surfaces".to_string()),
        }
    }

    /// Attempts GPU-side RGBA -> YUV420p/NV12 conversion into an `Alpha8` GPU
    /// render target of size `(width, height * 3 / 2)` so readback transfers
    /// 3.11 MB instead of 8.29 MB at 1080p. Returns `Ok(false)` if the GPU
    /// driver does not support `Alpha8` render targets, letting the caller fall
    /// back to RGBA readback + AVX2 conversion.
    pub fn try_readback_yuv(
        &mut self,
        source_surface: &mut Surface,
        width: usize,
        height: usize,
        nv12: bool,
        out: &mut [u8],
    ) -> Result<bool, String> {
        let yuv_h = height * 3 / 2;
        let expected_bytes = width * yuv_h;
        if out.len() < expected_bytes {
            return Err("YUV readback buffer too small".to_string());
        }

        let need_init = !self.yuv_probe_attempted
            || self
                .yuv_surface
                .as_ref()
                .is_some_and(|s| s.width() != width as i32 || s.height() != yuv_h as i32);
        if need_init {
            self.yuv_probe_attempted = true;
            if self.yuv_effect.is_none() {
                self.yuv_effect = RuntimeEffect::make_for_shader(GPU_YUV_SKSL, None).ok();
            }
            if self.yuv_effect.is_some() {
                let info = ImageInfo::new(
                    (width as i32, yuv_h as i32),
                    ColorType::Alpha8,
                    AlphaType::Premul,
                    None,
                );
                self.yuv_surface = gpu::surfaces::render_target(
                    &mut self.direct_context,
                    gpu::Budgeted::Yes,
                    &info,
                    None,
                    gpu::SurfaceOrigin::TopLeft,
                    None,
                    false,
                    None,
                );
            }
        }

        let (Some(ref mut yuv_surf), Some(ref effect)) =
            (self.yuv_surface.as_mut(), self.yuv_effect.as_ref())
        else {
            return Ok(false);
        };

        let snapshot = source_surface.image_snapshot();
        let Some(src_shader) = snapshot.to_shader(None, skia_safe::SamplingOptions::default(), None)
        else {
            return Ok(false);
        };

        let uniforms_arr: [f32; 3] = [width as f32, height as f32, if nv12 { 1.0 } else { 0.0 }];
        let mut uniform_buf = vec![0u8; effect.uniform_size()];
        for (name, val) in [
            ("u_width", uniforms_arr[0]),
            ("u_height", uniforms_arr[1]),
            ("u_nv12", uniforms_arr[2]),
        ] {
            if let Some(u) = effect.find_uniform(name) {
                if u.offset() + 4 <= uniform_buf.len() {
                    uniform_buf[u.offset()..u.offset() + 4].copy_from_slice(&val.to_ne_bytes());
                }
            }
        }
        let uniform_data = Data::new_copy(&uniform_buf);
        let children = [ChildPtr::Shader(src_shader)];
        let Some(shader) = effect.make_shader(uniform_data, &children, None) else {
            return Ok(false);
        };

        let mut paint = Paint::default();
        paint.set_shader(shader);
        paint.set_blend_mode(skia_safe::BlendMode::Src);
        let canvas: &Canvas = yuv_surf.canvas();
        canvas.draw_rect(
            skia_safe::Rect::from_wh(width as f32, yuv_h as f32),
            &paint,
        );

        let read_info = ImageInfo::new(
            (width as i32, yuv_h as i32),
            ColorType::Alpha8,
            AlphaType::Premul,
            None,
        );
        if !yuv_surf.read_pixels(&read_info, &mut out[..expected_bytes], width, (0, 0)) {
            self.yuv_surface = None;
            return Ok(false);
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vulkan_context_render_and_yuv_readback_if_available() {
        let Ok((mut vk, mut surface)) = VulkanState::new(64, 64) else {
            // No hardware Vulkan GPU in headless CI; fallback path is covered by RenderContext::new_gpu.
            return;
        };
        surface.canvas().clear(skia_safe::Color::from_rgb(255, 0, 0));
        let mut yuv = vec![0u8; 64 * 64 * 3 / 2];
        let used_gpu_yuv = vk
            .try_readback_yuv(&mut surface, 64, 64, true, &mut yuv)
            .expect("readback");
        if used_gpu_yuv {
            // Limited-range BT.601 luma for pure red is 81.
            assert!((yuv[0] as i32 - 81).abs() <= 2, "unexpected Y={}", yuv[0]);
        }
    }
}
