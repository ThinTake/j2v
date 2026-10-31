use skia_safe::{surfaces, ImageInfo, Surface};

pub enum RenderSurfaceMode {
    CpuRaster,
}

pub struct RenderContext {
    pub surface: Surface,
    pub mode: RenderSurfaceMode,
    pub width: i32,
    pub height: i32,
    scratch_a: Option<Surface>,
    scratch_b: Option<Surface>,
    scaled_surface: Option<(i32, i32, Surface)>,
    pub layout_cache: crate::layout_bridge::SceneLayoutCache,
    pub paragraph_cache: crate::text::ParagraphCache,
    /// Pre-shaded static backgrounds (gradients), reused across frames.
    pub background_cache: crate::background::BackgroundCache,
}

impl RenderContext {
    pub fn new(width: i32, height: i32) -> Result<Self, String> {
        let surface = surfaces::raster_n32_premul((width, height))
            .ok_or_else(|| "Failed to allocate Skia CPU raster surface".to_string())?;

        Ok(Self {
            surface,
            mode: RenderSurfaceMode::CpuRaster,
            width,
            height,
            scratch_a: None,
            scratch_b: None,
            scaled_surface: None,
            layout_cache: crate::layout_bridge::SceneLayoutCache::new(),
            paragraph_cache: crate::text::ParagraphCache::new(),
            background_cache: crate::background::BackgroundCache::new(),
        })
    }

    /// Two scratch surfaces matching the main surface size, allocated once
    /// and reused for every transition overlap (snapshot A/B compositing).
    pub fn scratch_pair(&mut self) -> Result<(&mut Surface, &mut Surface), String> {
        let (w, h) = (self.width, self.height);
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
            let surf = surfaces::raster_n32_premul((target_w, target_h))
                .ok_or_else(|| "Failed to allocate scaled raster surface".to_string())?;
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
        self.with_surface_pixels(|bytes, w, h, order| {
            if !crate::yuv::rgba_to_i420(bytes, w, h, order, buffer) {
                return Err("Failed to convert surface pixels to YUV 4:2:0".to_string());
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

    /// Peeks at the surface pixels in place and hands them to `f` together
    /// with the dimensions and the channel order.
    ///
    /// Peeking avoids copying the frame into an intermediate RGBA buffer:
    /// the colour conversion reads the premultiplied surface directly and
    /// un-premultiplies per pixel.
    fn with_surface_pixels<R>(
        &mut self,
        f: impl FnOnce(&[u8], usize, usize, crate::yuv::SourceOrder) -> Result<R, String>,
    ) -> Result<R, String> {
        let (w, h) = (self.width as usize, self.height as usize);
        if w == 0 || h == 0 || !w.is_multiple_of(2) || !h.is_multiple_of(2) {
            return Err("YUV 4:2:0 output needs even frame dimensions".to_string());
        }
        let pixmap = self
            .surface
            .peek_pixels()
            .ok_or_else(|| "Failed to peek at Skia surface pixels".to_string())?;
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
        f(bytes, w, h, order)
    }
}
