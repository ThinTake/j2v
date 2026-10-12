use skia_safe::{surfaces, ImageInfo, Surface};

pub enum RenderSurfaceMode {
    CpuRaster,
}

pub struct RenderContext {
    pub surface: Surface,
    pub mode: RenderSurfaceMode,
    pub width: i32,
    pub height: i32,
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
        })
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

}
