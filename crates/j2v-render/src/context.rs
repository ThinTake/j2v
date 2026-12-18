use j2v_types::ImageOutputFormat;
use skia_safe::{surfaces, Color, EncodedImageFormat, ImageInfo, Surface};

/// Maximum output width or height of an encoded image.
pub const MAX_IMAGE_EXPORT_DIMENSION: u32 = 16_384;
/// Maximum output pixel count (64 megapixels, ~256 MiB RGBA).
pub const MAX_IMAGE_EXPORT_PIXELS: u64 = 64_000_000;

pub enum RenderSurfaceMode {
    CpuRaster,
    #[cfg(feature = "gpu-vulkan")]
    GpuVulkan(Box<crate::gpu_vk::VulkanState>),
}

pub struct RenderContext {
    pub surface: Surface,
    /// Physical surface pixel width.
    pub width: i32,
    /// Physical surface pixel height.
    pub height: i32,
    /// Logical project width (used to compute raster scale).
    pub logical_width: i32,
    /// Logical project height (used to compute raster scale).
    pub logical_height: i32,
    /// Active rasterization scale factor (e.g. 0.25, 0.5, 0.75, 1.0).
    pub render_scale: f32,
    scratch_a: Option<Surface>,
    scratch_b: Option<Surface>,
    scaled_surface: Option<(i32, i32, Surface)>,
    readback_rgba_scratch: Vec<u8>,
    /// Surface mode (placed after all `Surface` fields so Vulkan `DirectContext`
    /// drops strictly after every surface created from it).
    pub mode: RenderSurfaceMode,
    pub layout_cache: crate::layout_bridge::SceneLayoutCache,
    pub paragraph_cache: crate::text::ParagraphCache,
    /// Pre-shaded static backgrounds (gradients), reused across frames.
    pub background_cache: crate::background::BackgroundCache,
    /// Per-render runtime shader load/compilation error collector.
    pub shader_errors: crate::shader_node::ShaderErrorCollector,
}

impl RenderContext {
    pub fn new(width: i32, height: i32) -> Result<Self, String> {
        Self::new_scaled(width, height, 1.0)
    }

    /// Probes whether hardware Vulkan GPU rendering is compiled in and available
    /// on this machine before committing to a single-threaded GPU pipeline.
    pub fn probe_gpu_support() -> Result<(), String> {
        #[cfg(feature = "gpu-vulkan")]
        {
            crate::gpu_vk::VulkanState::probe()
        }
        #[cfg(not(feature = "gpu-vulkan"))]
        {
            Err("j2v-render was built without 'gpu-vulkan' feature".to_string())
        }
    }

    /// Creates a Vulkan-backed GPU `RenderContext` when built with the
    /// `gpu-vulkan` feature and a hardware Vulkan GPU is present; otherwise
    /// falls back cleanly to CPU raster with a warning.
    pub fn new_gpu(width: i32, height: i32) -> Result<Self, String> {
        #[cfg(feature = "gpu-vulkan")]
        {
            let w = width.max(2);
            let h = height.max(2);
            match crate::gpu_vk::VulkanState::new(w, h) {
                Ok((vk_state, surface)) => {
                    return Ok(Self {
                        surface,
                        width: w,
                        height: h,
                        logical_width: w,
                        logical_height: h,
                        render_scale: 1.0,
                        scratch_a: None,
                        scratch_b: None,
                        scaled_surface: None,
                        readback_rgba_scratch: Vec::new(),
                        mode: RenderSurfaceMode::GpuVulkan(Box::new(vk_state)),
                        layout_cache: crate::layout_bridge::SceneLayoutCache::new(),
                        paragraph_cache: crate::text::ParagraphCache::new(),
                        background_cache: crate::background::BackgroundCache::new(),
                        shader_errors: crate::shader_node::ShaderErrorCollector::new(),
                    });
                }
                Err(e) => {
                    eprintln!(
                        "Warning: Vulkan GPU initialization failed ({}); falling back to CPU raster.",
                        e
                    );
                }
            }
        }
        #[cfg(not(feature = "gpu-vulkan"))]
        {
            eprintln!(
                "Warning: j2v-render was built without 'gpu-vulkan' feature; falling back to CPU raster."
            );
        }
        Self::new(width, height)
    }

    /// Creates a `RenderContext` whose Skia surface is allocated at
    /// `round(logical * scale)` while keeping logical project dimensions for
    /// coordinate scaling during `render_project_frame`.
    pub fn new_scaled(logical_width: i32, logical_height: i32, scale: f32) -> Result<Self, String> {
        let clamped_scale = if scale.is_finite() {
            scale.clamp(0.1, 4.0)
        } else {
            1.0
        };
        let logical_w = logical_width.max(2);
        let logical_h = logical_height.max(2);
        let (phys_w, phys_h, render_scale) = if (clamped_scale - 1.0).abs() < 1e-4 {
            (logical_w, logical_h, 1.0)
        } else {
            let pw = ((logical_w as f64 * clamped_scale as f64).round())
                .clamp(2.0, f64::from(i32::MAX) + 1.0);
            let ph = ((logical_h as f64 * clamped_scale as f64).round())
                .clamp(2.0, f64::from(i32::MAX) + 1.0);
            (pw as i32, ph as i32, clamped_scale)
        };
        if phys_w < 0
            || phys_h < 0
            || phys_w as u32 > MAX_IMAGE_EXPORT_DIMENSION
            || phys_h as u32 > MAX_IMAGE_EXPORT_DIMENSION
        {
            return Err(format!(
                "Image output dimensions {}x{} exceed the limit (max {}px per side, {} pixels)",
                phys_w.max(0),
                phys_h.max(0),
                MAX_IMAGE_EXPORT_DIMENSION,
                MAX_IMAGE_EXPORT_PIXELS
            ));
        }
        let pixels = u64::from(phys_w as u32).saturating_mul(u64::from(phys_h as u32));
        if pixels > MAX_IMAGE_EXPORT_PIXELS {
            return Err(format!(
                "Image output dimensions {}x{} ({} pixels) exceed the limit (max {}px per side, {} pixels)",
                phys_w, phys_h, pixels, MAX_IMAGE_EXPORT_DIMENSION, MAX_IMAGE_EXPORT_PIXELS
            ));
        }
        let surface = surfaces::raster_n32_premul((phys_w, phys_h))
            .ok_or_else(|| "Failed to allocate Skia CPU raster surface".to_string())?;

        Ok(Self {
            surface,
            width: phys_w,
            height: phys_h,
            logical_width: logical_w,
            logical_height: logical_h,
            render_scale,
            scratch_a: None,
            scratch_b: None,
            scaled_surface: None,
            readback_rgba_scratch: Vec::new(),
            mode: RenderSurfaceMode::CpuRaster,
            layout_cache: crate::layout_bridge::SceneLayoutCache::new(),
            paragraph_cache: crate::text::ParagraphCache::new(),
            background_cache: crate::background::BackgroundCache::new(),
            shader_errors: crate::shader_node::ShaderErrorCollector::new(),
        })
    }

    /// Clears recorded runtime shader load/compilation errors on this context.
    pub fn clear_shader_errors(&self) {
        self.shader_errors.clear();
    }

    /// Drains and returns runtime shader load/compilation errors recorded on this context.
    pub fn take_shader_errors(&self) -> Vec<String> {
        self.shader_errors.take()
    }

    /// Returns a snapshot of runtime shader errors recorded on this context without draining them.
    pub fn shader_errors(&self) -> Vec<String> {
        self.shader_errors.snapshot()
    }

    /// Encodes the current surface as PNG, JPEG, or WebP.
    ///
    /// `quality` is clamped to `1..=100`. JPEG cannot carry alpha, so the
    /// surface is flattened onto opaque `#000000` before encoding.
    pub fn encode_surface_image(
        &mut self,
        format: ImageOutputFormat,
        quality: u8,
    ) -> Result<Vec<u8>, String> {
        let quality = quality.clamp(1, 100) as u32;
        let sk_format = match format {
            ImageOutputFormat::Png => EncodedImageFormat::PNG,
            ImageOutputFormat::Jpeg => EncodedImageFormat::JPEG,
            ImageOutputFormat::Webp => EncodedImageFormat::WEBP,
        };
        let image = if matches!(format, ImageOutputFormat::Jpeg) {
            let mut flat = surfaces::raster_n32_premul((self.width, self.height))
                .ok_or_else(|| "Failed to allocate JPEG flatten surface".to_string())?;
            flat.canvas().clear(Color::BLACK);
            flat.canvas()
                .draw_image(&self.surface.image_snapshot(), (0.0, 0.0), None);
            flat.image_snapshot()
        } else {
            self.surface.image_snapshot()
        };
        let data = image
            .encode(None, sk_format, quality)
            .ok_or_else(|| format!("Failed to encode surface image as {:?}", format))?;
        Ok(data.as_bytes().to_vec())
    }

    /// Returns the `(sx, sy)` canvas scale factors mapping logical project
    /// coordinates onto physical surface pixels.
    #[inline]
    pub fn canvas_scale(&self) -> (f32, f32) {
        if (self.render_scale - 1.0).abs() < 1e-4
            && self.width == self.logical_width
            && self.height == self.logical_height
        {
            (1.0, 1.0)
        } else {
            (
                self.width as f32 / self.logical_width.max(1) as f32,
                self.height as f32 / self.logical_height.max(1) as f32,
            )
        }
    }

    /// Two scratch surfaces matching the main surface size, allocated once
    /// and reused for every transition overlap (snapshot A/B compositing).
    pub fn scratch_pair(&mut self) -> Result<(&mut Surface, &mut Surface), String> {
        let (w, h) = (self.width, self.height);
        #[cfg(feature = "gpu-vulkan")]
        if let RenderSurfaceMode::GpuVulkan(ref mut vk) = self.mode {
            return vk.scratch_pair(w, h);
        }
        if self.scratch_a.is_none() {
            self.scratch_a = surfaces::raster_n32_premul((w, h));
        }
        if self.scratch_b.is_none() {
            self.scratch_b = surfaces::raster_n32_premul((w, h));
        }
        match (self.scratch_a.as_mut(), self.scratch_b.as_mut()) {
            (Some(a), Some(b)) => Ok((a, b)),
            _ => Err("Failed to allocate transition scratch surfaces".to_string()),
        }
    }

    pub fn extract_pixels(&mut self, buffer: &mut [u8]) -> Result<(), String> {
        let info = ImageInfo::new(
            (self.width, self.height),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Unpremul,
            None,
        );
        let row_bytes = (self.width * 4) as usize;
        let success = self.surface.read_pixels(&info, buffer, row_bytes, (0, 0));
        if !success {
            return Err("Failed to read pixels from Skia surface".to_string());
        }
        Ok(())
    }

    /// Extracts pixels in premultiplied format (required by GPU compositors like Flutter).
    pub fn extract_pixels_premul(&mut self, buffer: &mut [u8]) -> Result<(), String> {
        let info = ImageInfo::new(
            (self.width, self.height),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Premul,
            None,
        );
        let row_bytes = (self.width * 4) as usize;
        let success = self.surface.read_pixels(&info, buffer, row_bytes, (0, 0));
        if !success {
            return Err("Failed to read premultiplied pixels from Skia surface".to_string());
        }
        Ok(())
    }

    /// Extracts pixels in premultiplied format at a specified target resolution.
    /// If target resolution matches surface resolution, reads directly.
    /// If downscaling, samples onto a cached scaled surface with high-performance linear filtering.
    pub fn extract_pixels_premul_scaled(
        &mut self,
        buffer: &mut [u8],
        target_w: i32,
        target_h: i32,
    ) -> Result<(), String> {
        if target_w == self.width && target_h == self.height {
            return self.extract_pixels_premul(buffer);
        }

        let needed_bytes = (target_w * target_h * 4) as usize;
        if buffer.len() < needed_bytes {
            return Err(format!(
                "Scaled buffer too small: expected {} bytes, got {}",
                needed_bytes,
                buffer.len()
            ));
        }

        let needs_realloc = match &self.scaled_surface {
            Some((w, h, _)) => *w != target_w || *h != target_h,
            None => true,
        };
        if needs_realloc {
            // A GPU snapshot drawn onto a CPU raster canvas reads back
            // blank, so the scaled surface must live on the same backend.
            let surf = {
                #[cfg(feature = "gpu-vulkan")]
                {
                    match &mut self.mode {
                        RenderSurfaceMode::GpuVulkan(vk) => {
                            vk.alloc_render_target(target_w, target_h)?
                        }
                        RenderSurfaceMode::CpuRaster => surfaces::raster_n32_premul((
                            target_w, target_h,
                        ))
                        .ok_or_else(|| "Failed to allocate scaled raster surface".to_string())?,
                    }
                }
                #[cfg(not(feature = "gpu-vulkan"))]
                {
                    surfaces::raster_n32_premul((target_w, target_h))
                        .ok_or_else(|| "Failed to allocate scaled raster surface".to_string())?
                }
            };
            self.scaled_surface = Some((target_w, target_h, surf));
        }

        let (_, _, ref mut scaled_surf) = self.scaled_surface.as_mut().unwrap();
        let snap = self.surface.image_snapshot();
        scaled_surf.canvas().clear(skia_safe::Color::TRANSPARENT);

        let paint = skia_safe::Paint::default();
        let sampling = skia_safe::SamplingOptions::new(
            skia_safe::FilterMode::Linear,
            skia_safe::MipmapMode::None,
        );
        scaled_surf.canvas().draw_image_rect_with_sampling_options(
            &snap,
            None,
            skia_safe::Rect::from_wh(target_w as f32, target_h as f32),
            sampling,
            &paint,
        );

        let info = ImageInfo::new(
            (target_w, target_h),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Premul,
            None,
        );
        let row_bytes = (target_w * 4) as usize;
        let success = scaled_surf.read_pixels(&info, &mut buffer[..needed_bytes], row_bytes, (0, 0));
        if !success {
            return Err("Failed to read scaled premultiplied pixels from Skia surface".to_string());
        }
        Ok(())
    }

    /// Reads the surface back as planar YUV 4:2:0 (BT.601, limited range)
    /// without an intermediate RGBA copy.
    ///
    /// This is the format the H.264 encoder consumes, so the frame can go
    /// straight into the encoder: a quarter less pipe traffic and no
    /// colour conversion on FFmpeg's single input thread.
    pub fn extract_yuv420p(&mut self, buffer: &mut [u8]) -> Result<(), String> {
        let (w, h) = (self.width as usize, self.height as usize);
        if w == 0 || h == 0 || !w.is_multiple_of(2) || !h.is_multiple_of(2) {
            return Err("YUV 4:2:0 output needs even frame dimensions".to_string());
        }
        #[cfg(feature = "gpu-vulkan")]
        if let RenderSurfaceMode::GpuVulkan(ref mut vk) = self.mode {
            if vk.try_readback_yuv(&mut self.surface, w, h, false, buffer)? {
                return Ok(());
            }
        }
        self.with_surface_pixels(|bytes, w, h, order| {
            if !crate::yuv::rgba_to_i420(bytes, w, h, order, buffer) {
                return Err("Failed to convert surface pixels to YUV 4:2:0".to_string());
            }
            Ok(())
        })
    }

    /// Reads the surface back as semi-planar NV12 (BT.601, limited range)
    /// without an intermediate RGBA copy, matching hardware encoders (`h264_qsv` / `h264_vaapi`).
    pub fn extract_nv12(&mut self, buffer: &mut [u8]) -> Result<(), String> {
        let (w, h) = (self.width as usize, self.height as usize);
        if w == 0 || h == 0 || !w.is_multiple_of(2) || !h.is_multiple_of(2) {
            return Err("YUV 4:2:0 output needs even frame dimensions".to_string());
        }
        #[cfg(feature = "gpu-vulkan")]
        if let RenderSurfaceMode::GpuVulkan(ref mut vk) = self.mode {
            if vk.try_readback_yuv(&mut self.surface, w, h, true, buffer)? {
                return Ok(());
            }
        }
        self.with_surface_pixels(|bytes, w, h, order| {
            if !crate::yuv::rgba_to_nv12(bytes, w, h, order, buffer) {
                return Err("Failed to convert surface pixels to NV12".to_string());
            }
            Ok(())
        })
    }

    /// Reads the surface back as planar YUVA 4:2:0 (BT.601, limited range
    /// plus a full-resolution alpha plane), the format the VP9/WebM
    /// encoder consumes when transparency is requested.
    pub fn extract_yuva420p(&mut self, buffer: &mut [u8]) -> Result<(), String> {
        self.with_surface_pixels(|bytes, w, h, order| {
            if !crate::yuv::rgba_to_yuva420p(bytes, w, h, order, buffer) {
                return Err("Failed to convert surface pixels to YUVA 4:2:0".to_string());
            }
            Ok(())
        })
    }

    /// Peeks at CPU surface pixels in place, or reads back GPU surface pixels
    /// into a reusable scratch buffer, and hands them to `f`.
    fn with_surface_pixels<R>(
        &mut self,
        f: impl FnOnce(&[u8], usize, usize, crate::yuv::SourceOrder) -> Result<R, String>,
    ) -> Result<R, String> {
        let (w, h) = (self.width as usize, self.height as usize);
        if w == 0 || h == 0 || !w.is_multiple_of(2) || !h.is_multiple_of(2) {
            return Err("YUV 4:2:0 output needs even frame dimensions".to_string());
        }
        if let Some(pixmap) = self.surface.peek_pixels() {
            let order = match pixmap.info().color_type() {
                skia_safe::ColorType::BGRA8888 => crate::yuv::SourceOrder::Bgra,
                skia_safe::ColorType::RGBA8888 => crate::yuv::SourceOrder::Rgba,
                other => {
                    return Err(format!(
                        "Unsupported surface colour type for YUV conversion: {:?}",
                        other
                    ))
                }
            };
            let bytes = pixmap
                .bytes()
                .ok_or_else(|| "Skia surface has no pixel data".to_string())?;
            return f(bytes, w, h, order);
        }

        // GPU surfaces cannot be peeked directly; read back into reusable RGBA scratch buffer.
        let needed = w * h * 4;
        if self.readback_rgba_scratch.len() < needed {
            self.readback_rgba_scratch.resize(needed, 0);
        }
        let info = ImageInfo::new(
            (self.width, self.height),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Premul,
            None,
        );
        let row_bytes = w * 4;
        let success = self.surface.read_pixels(
            &info,
            &mut self.readback_rgba_scratch[..needed],
            row_bytes,
            (0, 0),
        );
        if !success {
            return Err("Failed to read pixels from GPU Skia surface".to_string());
        }
        f(
            &self.readback_rgba_scratch[..needed],
            w,
            h,
            crate::yuv::SourceOrder::Rgba,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        render_project_frame, FontRegistry, ImageCache, LottieCache, MathCache, QrMatrixCache,
        SvgCache, VideoCache,
    };
    use j2v_timeline::types::{ResolvedProject, ResolvedScene, ResolvedTransition};
    use j2v_types::TransitionKind;

    #[test]
    fn test_render_context_scaled_dimensions_and_transition() {
        let ctx_25 = RenderContext::new_scaled(1920, 1080, 0.25).unwrap();
        assert_eq!((ctx_25.width, ctx_25.height), (480, 270));
        assert_eq!((ctx_25.logical_width, ctx_25.logical_height), (1920, 1080));

        let ctx_50 = RenderContext::new_scaled(1920, 1080, 0.50).unwrap();
        assert_eq!((ctx_50.width, ctx_50.height), (960, 540));

        let ctx_75 = RenderContext::new_scaled(1920, 1080, 0.75).unwrap();
        assert_eq!((ctx_75.width, ctx_75.height), (1440, 810));

        let project = ResolvedProject {
            width: 320,
            height: 180,
            fps: 30,
            total_duration: 2.0,
            background: "#112233".to_string(),
            warnings: vec![],
            scenes: vec![
                ResolvedScene {
                    id: "s1".to_string(),
                    start_time: 0.0,
                    duration: 1.5,
                    background: Some("#ff0000".to_string()),
                    transition: None,
                    nodes: vec![],
                },
                ResolvedScene {
                    id: "s2".to_string(),
                    start_time: 1.0,
                    duration: 1.0,
                    background: Some("#0000ff".to_string()),
                    transition: Some(ResolvedTransition {
                        preset: TransitionKind::Fade,
                        duration: 0.5,
                        easing: "linear".to_string(),
                        count: None,
                        angle: None,
                        feather: None,
                        direction: None,
                        intensity: None,
                        color: None,
                        seed: 1,
                        src: None,
                        glsl: None,
                        gl_transition: None,
                        uniforms: None,
                    }),
                    nodes: vec![],
                },
            ],
            outro: None,
            overlays: vec![],
            keyframes: Default::default(),
        };

        let fonts = FontRegistry::new();
        let images = ImageCache::new();
        let videos = VideoCache::new();
        let lotties = LottieCache::new();
        let svgs = SvgCache::new();
        let qrs = QrMatrixCache::new();
        let audios = j2v_audio::AudioCache::new();
        let maths = MathCache::new();

        let mut ctx_scaled = RenderContext::new_scaled(320, 180, 0.25).unwrap();
        assert_eq!((ctx_scaled.width, ctx_scaled.height), (80, 45));
        render_project_frame(
            &project,
            1.25,
            &mut ctx_scaled,
            &fonts,
            &images,
            &videos,
            &lotties,
            &svgs,
            &qrs,
            &audios,
            &maths,
        );
        let mut buf = vec![0u8; 80 * 45 * 4];
        ctx_scaled.extract_pixels(&mut buf).unwrap();
        // Midpoint of red -> blue linear fade should have both red and blue channels populated.
        let r = buf[0];
        let b = buf[2];
        assert!(r > 100 && b > 100, "expected blended R/B, got R={r} B={b}");
    }

    #[test]
    fn test_new_scaled_clamps_scale_and_rejects_oversized_outputs() {
        let ctx_max = RenderContext::new_scaled(100, 50, 9.0).unwrap();
        assert_eq!((ctx_max.width, ctx_max.height), (400, 200));
        assert!((ctx_max.render_scale - 4.0).abs() < 1e-6);

        let ctx_min = RenderContext::new_scaled(1000, 500, 0.001).unwrap();
        assert_eq!((ctx_min.width, ctx_min.height), (100, 50));
        assert!((ctx_min.render_scale - 0.1).abs() < 1e-6);

        // 5000 * 4 = 20000 > MAX_IMAGE_EXPORT_DIMENSION (16384)
        let too_wide = RenderContext::new_scaled(5000, 100, 4.0);
        assert!(too_wide.is_err(), "dimension cap must reject oversized output");

        // 10000 x 10000 = 100M pixels > MAX_IMAGE_EXPORT_PIXELS (64M)
        let too_many_pixels = RenderContext::new_scaled(10_000, 10_000, 1.0);
        assert!(too_many_pixels.is_err(), "pixel cap must reject oversized output");
    }

    #[test]
    fn test_encode_surface_image_formats_and_jpeg_flatten() {
        let mut ctx = RenderContext::new(8, 8).unwrap();
        ctx.surface.canvas().clear(skia_safe::Color::TRANSPARENT);
        let mut paint = skia_safe::Paint::default();
        paint.set_color(skia_safe::Color::RED);
        ctx.surface
            .canvas()
            .draw_rect(skia_safe::Rect::from_xywh(2.0, 2.0, 4.0, 4.0), &paint);

        let png = ctx.encode_surface_image(ImageOutputFormat::Png, 100).unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']), "PNG magic");
        let decoded = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
            .unwrap()
            .to_rgba8();
        assert_eq!(decoded.get_pixel(0, 0).0[3], 0, "PNG keeps alpha");
        assert_eq!(decoded.get_pixel(4, 4).0[3], 255, "PNG keeps opaque pixels");

        let webp = ctx.encode_surface_image(ImageOutputFormat::Webp, 80).unwrap();
        assert_eq!(&webp[..4], b"RIFF");
        assert_eq!(&webp[8..12], b"WEBP");

        let jpeg = ctx.encode_surface_image(ImageOutputFormat::Jpeg, 92).unwrap();
        assert_eq!(&jpeg[..3], &[0xFF, 0xD8, 0xFF], "JPEG magic");
        let decoded_jpeg = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg)
            .unwrap()
            .to_rgb8();
        let corner = decoded_jpeg.get_pixel(0, 0).0;
        assert!(
            corner[0] < 16 && corner[1] < 16 && corner[2] < 16,
            "transparent pixels must flatten to black on JPEG, got {:?}",
            corner
        );
        let center = decoded_jpeg.get_pixel(4, 4).0;
        assert!(center[0] > 200, "opaque red pixels survive JPEG encode, got {:?}", center);
    }

    #[test]
    fn test_extract_pixels_premul_scaled_downscale() {
        let mut ctx = RenderContext::new(4, 4).unwrap();
        ctx.surface.canvas().clear(skia_safe::Color::RED);
        let mut buf = vec![0u8; 2 * 2 * 4];
        ctx.extract_pixels_premul_scaled(&mut buf, 2, 2).unwrap();
        assert_eq!(&buf[..4], &[255, 0, 0, 255]);
    }

    #[cfg(feature = "gpu-vulkan")]
    #[test]
    fn test_extract_pixels_premul_scaled_downscale_gpu_if_available() {
        if RenderContext::probe_gpu_support().is_err() {
            return;
        }
        let mut ctx = RenderContext::new_gpu(4, 4).unwrap();
        assert!(matches!(ctx.mode, RenderSurfaceMode::GpuVulkan(_)));
        ctx.surface.canvas().clear(skia_safe::Color::RED);
        let mut buf = vec![0u8; 2 * 2 * 4];
        ctx.extract_pixels_premul_scaled(&mut buf, 2, 2).unwrap();
        assert_eq!(&buf[..4], &[255, 0, 0, 255]);
    }
}
