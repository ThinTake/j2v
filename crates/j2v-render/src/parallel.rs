//! Frame-parallel rendering.
//!
//! A video frame is a pure function of its timestamp: nothing in the
//! renderer depends on the previously drawn frame. That makes it possible
//! to render several frames at once on different cores and hand the
//! finished frames to the encoder in timeline order.
//!
//! The workers share the expensive, immutable caches (scene layouts,
//! shaped paragraphs, pre-shaded backgrounds) and the asset caches
//! (fonts, images, videos, SVG, QR, math), so switching to parallel
//! rendering does not duplicate any of that work.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Condvar, Mutex};

use j2v_timeline::types::ResolvedProject;

use crate::assets::ImageCache;
use crate::background::BackgroundCache;
use crate::context::RenderContext;
use crate::fonts::SharedFontRegistry;
use crate::layout_bridge::SceneLayoutCache;
use crate::lottie_node::LottieCache;
use crate::math_node::MathCache;
use crate::qrcode_node::QrMatrixCache;
use crate::renderer::render_project_frame;
use crate::svg::SvgCache;
use crate::text::ParagraphCache;
use crate::video::VideoCache;

/// Shared, read-only resources used by every render worker.
pub struct RenderResources<'a> {
    pub fonts: &'a SharedFontRegistry,
    pub images: &'a ImageCache,
    pub videos: &'a VideoCache,
    pub lotties: &'a LottieCache,
    pub svgs: &'a SvgCache,
    pub qrs: &'a QrMatrixCache,
    pub audios: &'a j2v_audio::AudioCache,
    pub maths: &'a MathCache,
}

/// The pixel format handed to the encoder.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FramePixelFormat {
    /// Straight (un-premultiplied) RGBA, four bytes per pixel.
    Rgba8888,
    /// Planar YUV 4:2:0 in BT.601 limited range: 1.5 bytes per pixel and
    /// ready for the H.264 encoder.
    Yuv420p,
    /// Semi-planar NV12 (Y plane + interleaved UV plane) in BT.601 limited range:
    /// 1.5 bytes per pixel, native input format for Intel QSV / VAAPI.
    Nv12,
    /// Planar YUVA 4:2:0: the same Y/U/V planes followed by a
    /// full-resolution alpha plane (2.5 bytes per pixel), ready for the
    /// VP9/WebM encoder when transparent output is requested.
    Yuva420p,
}

impl FramePixelFormat {
    /// Bytes per frame for the given dimensions.
    pub fn frame_bytes(self, width: i32, height: i32) -> usize {
        let (w, h) = (width.max(0) as usize, height.max(0) as usize);
        match self {
            FramePixelFormat::Rgba8888 => w * h * 4,
            FramePixelFormat::Yuv420p | FramePixelFormat::Nv12 => w * h * 3 / 2,
            FramePixelFormat::Yuva420p => w * h * 5 / 2,
        }
    }
}

/// Tuning knobs for the parallel renderer.
pub struct ParallelRenderOptions {
    /// Number of worker threads. `1` renders on the calling thread.
    pub threads: usize,
    /// How many finished frames may wait for the encoder. Each queued
    /// frame holds a full frame buffer (8 MB at 1080p in RGBA), so this
    /// bounds the renderer's memory use.
    pub queue_depth: usize,
    /// Pixel format of the frames handed to the encoder.
    pub pixel_format: FramePixelFormat,
    /// Contiguous frame batch size claimed by each worker to improve cache
    /// and `<video>` stream locality.
    pub chunk_size: usize,
    /// Opt-in Skia Vulkan GPU rendering on a single dedicated GPU worker thread.
    pub use_gpu: bool,
}

impl Default for ParallelRenderOptions {
    fn default() -> Self {
        let threads = std::thread::available_parallelism()
            .map(|n| (n.get() / 2).max(1))
            .unwrap_or(1);
        Self {
            threads,
            queue_depth: (threads * 2).max(4),
            pixel_format: FramePixelFormat::Rgba8888,
            chunk_size: 8,
            use_gpu: false,
        }
    }
}

/// A finished frame: its index in the output plus the RGBA pixels.
struct RenderedFrame {
    index: usize,
    pixels: Vec<u8>,
}

/// Reads the rendered surface back in the requested pixel format.
fn read_frame(
    ctx: &mut RenderContext,
    format: FramePixelFormat,
    out: &mut [u8],
) -> Result<(), String> {
    match format {
        FramePixelFormat::Rgba8888 => ctx.extract_pixels(out),
        FramePixelFormat::Yuv420p => ctx.extract_yuv420p(out),
        FramePixelFormat::Nv12 => ctx.extract_nv12(out),
        FramePixelFormat::Yuva420p => ctx.extract_yuva420p(out),
    }
}

/// Timing breakdown of a parallel render (all values summed over workers).
#[derive(Debug, Default, Clone)]
pub struct ParallelRenderStats {
    /// Time spent rasterising frames (summed over all workers).
    pub render_nanos: u64,
    /// Time spent reading pixels back out of the surfaces.
    pub extract_nanos: u64,
    /// Wall-clock time of the whole render.
    pub wall_nanos: u64,
    /// Deduplicated runtime shader load/compilation errors collected across all workers.
    pub shader_errors: Vec<String>,
}

/// Pool of pixel buffers recycled between workers and the writer, so a
/// 1080p frame does not allocate (and page-fault) a fresh 8 MB buffer
/// every time.
type BufferPool = Arc<Mutex<Vec<Vec<u8>>>>;

fn take_buffer(pool: &BufferPool, size: usize) -> Vec<u8> {
    if let Ok(mut pool) = pool.lock() {
        if let Some(buf) = pool.pop() {
            if buf.len() == size {
                return buf;
            }
        }
    }
    vec![0u8; size]
}

fn recycle_buffer(pool: &BufferPool, buf: Vec<u8>, cap: usize) {
    if let Ok(mut pool) = pool.lock() {
        if pool.len() < cap {
            pool.push(buf);
        }
    }
}

/// Renders `frame_times` (timestamps in seconds) and hands every frame to
/// `on_frame` in timeline order.
///
/// `on_frame` is called from a dedicated writer thread so the encoder can
/// consume frames while the workers are already rendering the next ones.
#[allow(clippy::too_many_arguments)]
pub fn render_frames_parallel<F>(
    project: &ResolvedProject,
    frame_times: &[f64],
    resources: &RenderResources<'_>,
    width: i32,
    height: i32,
    layout_cache: &SceneLayoutCache,
    paragraph_cache: &ParagraphCache,
    background_cache: &BackgroundCache,
    options: &ParallelRenderOptions,
    on_frame: F,
) -> Result<ParallelRenderStats, String>
where
    F: FnMut(usize, &[u8]) -> Result<(), String> + Send,
{
    render_frames_parallel_with_reader(
        project,
        frame_times,
        resources,
        width,
        height,
        layout_cache,
        paragraph_cache,
        background_cache,
        options,
        on_frame,
        |ctx, _index, pixel_format, out| read_frame(ctx, pixel_format, out),
    )
}

#[allow(clippy::too_many_arguments)]
fn render_frames_parallel_with_reader<F, R>(
    project: &ResolvedProject,
    frame_times: &[f64],
    resources: &RenderResources<'_>,
    width: i32,
    height: i32,
    layout_cache: &SceneLayoutCache,
    paragraph_cache: &ParagraphCache,
    background_cache: &BackgroundCache,
    options: &ParallelRenderOptions,
    mut on_frame: F,
    read_fn: R,
) -> Result<ParallelRenderStats, String>
where
    F: FnMut(usize, &[u8]) -> Result<(), String> + Send,
    R: Fn(&mut RenderContext, usize, FramePixelFormat, &mut [u8]) -> Result<(), String> + Sync,
{
    let started = std::time::Instant::now();
    if frame_times.is_empty() {
        return Ok(ParallelRenderStats::default());
    }

    // Compile every discrete equation and adjacent morph plan before workers
    // start, then pre-compute scene layout. This keeps RaTeX and picture
    // recording off the parallel paint path.
    resources.maths.prewarm_project(project);
    layout_cache.prewarm_project(project, resources.fonts);

    let overflow_warnings = crate::overflow::check_project_overflows(project, resources.fonts, layout_cache);
    for warning in &overflow_warnings {
        eprintln!("[j2v warning] Element overflow: {}", warning.message);
    }

    let frame_bytes = options.pixel_format.frame_bytes(width, height);
    let expected = frame_times.len();
    let shader_errors = crate::shader_node::ShaderErrorCollector::new();

    let effective_gpu = if options.use_gpu {
        match RenderContext::probe_gpu_support() {
            Ok(()) => true,
            Err(reason) => {
                eprintln!(
                    "Warning: {} — falling back to CPU raster.",
                    reason
                );
                false
            }
        }
    } else {
        false
    };

    if options.threads <= 1 && !effective_gpu {
        // Sequential path: no worker threads, no copies.
        let mut ctx = RenderContext::new(width, height)?;
        ctx.layout_cache = layout_cache.clone();
        ctx.paragraph_cache = paragraph_cache.clone();
        ctx.background_cache = background_cache.clone();
        ctx.shader_errors = shader_errors.clone();
        let mut pixels = vec![0u8; frame_bytes];
        let mut stats = ParallelRenderStats::default();
        for (index, t) in frame_times.iter().enumerate() {
            let t0 = std::time::Instant::now();
            render_project_frame(
                project,
                *t,
                &mut ctx,
                resources.fonts,
                resources.images,
                resources.videos,
                resources.lotties,
                resources.svgs,
                resources.qrs,
                resources.audios,
                resources.maths,
            );
            let t1 = std::time::Instant::now();
            read_fn(&mut ctx, index, options.pixel_format, &mut pixels)?;
            let t2 = std::time::Instant::now();
            stats.render_nanos += (t1 - t0).as_nanos() as u64;
            stats.extract_nanos += (t2 - t1).as_nanos() as u64;
            on_frame(index, &pixels)?;
        }
        stats.wall_nanos = started.elapsed().as_nanos() as u64;
        stats.shader_errors = shader_errors.take();
        return Ok(stats);
    }

    const MAX_INFLIGHT_BYTES: usize = 384 * 1024 * 1024;
    let worker_count = if effective_gpu { 1 } else { options.threads.max(1) };
    let budget_frames = (MAX_INFLIGHT_BYTES / frame_bytes.max(1)).clamp(4, 48);
    let max_ahead = budget_frames.max(worker_count + 2).min(64);
    let max_chunk_by_window = (max_ahead / 2).max(1);
    let eff_chunk = options
        .chunk_size
        .max(1)
        .min((expected / (worker_count * 2).max(1)).max(1))
        .min(max_chunk_by_window);
    let channel_cap = options
        .queue_depth
        .max(worker_count * eff_chunk)
        .min(max_ahead)
        .max(4);
    let pool_cap = budget_frames
        .min(channel_cap + worker_count + 4)
        .max(worker_count + 2);

    struct ReorderWindow {
        committed_next: usize,
        aborted: bool,
    }
    // Abort guard shared by writer and workers: if the owner exits
    // without disarming (error or panic), wake everyone blocked on the
    // reorder window so they drop their senders and the writer can end.
    struct AbortOnDrop {
        window: Arc<(Mutex<ReorderWindow>, Condvar)>,
        armed: bool,
    }
    impl AbortOnDrop {
        fn new(window: Arc<(Mutex<ReorderWindow>, Condvar)>) -> Self {
            Self { window, armed: true }
        }
        fn disarm(&mut self) {
            self.armed = false;
        }
    }
    impl Drop for AbortOnDrop {
        fn drop(&mut self) {
            if self.armed {
                let (lock, cvar) = &*self.window;
                let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                guard.aborted = true;
                cvar.notify_all();
            }
        }
    }
    let window = Arc::new((
        Mutex::new(ReorderWindow {
            committed_next: 0,
            aborted: false,
        }),
        Condvar::new(),
    ));

    let pool: BufferPool = Arc::new(Mutex::new(Vec::new()));
    let next_frame = Arc::new(AtomicUsize::new(0));
    let render_nanos = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let extract_nanos = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let (tx, rx): (SyncSender<RenderedFrame>, Receiver<RenderedFrame>) =
        sync_channel(channel_cap);
    let read_fn = &read_fn;

    // `thread::scope` lets the workers borrow the project, the frame times
    // and the shared caches instead of requiring 'static data.
    let (worker_error, writer_result) = std::thread::scope(
        |scope| -> Result<(Option<String>, Result<(), String>), String> {
            let mut workers = Vec::new();
            for _ in 0..worker_count {
                let layout_cache = layout_cache.clone();
                let paragraph_cache = paragraph_cache.clone();
                let background_cache = background_cache.clone();
                let shader_errors = shader_errors.clone();
                let pool = Arc::clone(&pool);
                let next_frame = Arc::clone(&next_frame);
                let render_nanos = Arc::clone(&render_nanos);
                let extract_nanos = Arc::clone(&extract_nanos);
                let window = Arc::clone(&window);
                let pixel_format = options.pixel_format;
                let tx = tx.clone();

                workers.push(scope.spawn(move || -> Result<(), String> {
                    let mut abort_guard = AbortOnDrop::new(Arc::clone(&window));
                    let mut ctx = if effective_gpu {
                        RenderContext::new_gpu(width, height)?
                    } else {
                        RenderContext::new(width, height)?
                    };
                    ctx.layout_cache = layout_cache;
                    ctx.paragraph_cache = paragraph_cache;
                    ctx.background_cache = background_cache;
                    ctx.shader_errors = shader_errors;
                    let mut pixels = take_buffer(&pool, frame_bytes);
                    'outer: loop {
                        let start = next_frame.fetch_add(eff_chunk, Ordering::Relaxed);
                        if start >= frame_times.len() {
                            break;
                        }
                        let end = (start + eff_chunk).min(frame_times.len());
                        for index in start..end {
                            {
                                let (lock, cvar) = &*window;
                                let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                                while !guard.aborted && index >= guard.committed_next + max_ahead
                                {
                                    guard = cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
                                }
                                if guard.aborted {
                                    break 'outer;
                                }
                            }
                            let t = frame_times[index];
                            let t0 = std::time::Instant::now();
                            render_project_frame(
                                project,
                                t,
                                &mut ctx,
                                resources.fonts,
                                resources.images,
                                resources.videos,
                                resources.lotties,
                                resources.svgs,
                                resources.qrs,
                                resources.audios,
                                resources.maths,
                            );
                            let t1 = std::time::Instant::now();
                            read_fn(&mut ctx, index, pixel_format, &mut pixels)?;
                            let t2 = std::time::Instant::now();
                            render_nanos.fetch_add((t1 - t0).as_nanos() as u64, Ordering::Relaxed);
                            extract_nanos.fetch_add((t2 - t1).as_nanos() as u64, Ordering::Relaxed);
                            // Hand the filled buffer to the writer and pick up
                            // a recycled one for the next frame.
                            let filled =
                                std::mem::replace(&mut pixels, take_buffer(&pool, frame_bytes));
                            if tx.send(RenderedFrame { index, pixels: filled }).is_err() {
                                // The writer is gone: nothing left to do.
                                break 'outer;
                            }
                        }
                    }
                    recycle_buffer(&pool, pixels, pool_cap);
                    abort_guard.disarm();
                    Ok(())
                }));
            }
            // The writer owns the original sender; drop ours so the channel
            // closes once every worker has finished.
            drop(tx);

            // Writer thread: restore timeline order and hand the frames over.
            let pool = Arc::clone(&pool);
            let window_writer = Arc::clone(&window);
            let writer = scope.spawn(move || -> Result<(), String> {
                let _abort_guard = AbortOnDrop::new(Arc::clone(&window_writer));

                let mut pending: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
                let mut next_index = 0usize;
                for frame in rx {
                    pending.insert(frame.index, frame.pixels);
                    let mut advanced = false;
                    while let Some(pixels) = pending.remove(&next_index) {
                        on_frame(next_index, &pixels)?;
                        next_index += 1;
                        advanced = true;
                        // Hand the buffer back so the workers can reuse it
                        // instead of allocating a fresh multi-megabyte one
                        // for every frame.
                        recycle_buffer(&pool, pixels, pool_cap);
                    }
                    if advanced {
                        let (lock, cvar) = &*window_writer;
                        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                        guard.committed_next = next_index;
                        cvar.notify_all();
                    }
                }
                if next_index != expected {
                    return Err(format!(
                        "Render stopped after {} of {} frames",
                        next_index, expected
                    ));
                }
                Ok(())
            });

            // Join the workers, then the writer.
            let mut worker_error: Option<String> = None;
            for handle in workers {
                match handle.join() {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => worker_error = Some(e),
                    Err(_) => worker_error = Some("Render worker panicked".to_string()),
                }
            }
            let writer_result = writer
                .join()
                .map_err(|_| "Frame writer panicked".to_string())?;
            Ok((worker_error, writer_result))
        },
    )?;

    if let Some(e) = worker_error {
        return Err(e);
    }
    writer_result?;

    Ok(ParallelRenderStats {
        render_nanos: render_nanos.load(Ordering::Relaxed),
        extract_nanos: extract_nanos.load(Ordering::Relaxed),
        wall_nanos: started.elapsed().as_nanos() as u64,
        shader_errors: shader_errors.take(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::FontRegistry;
    use j2v_timeline::types::{ResolvedProject, ResolvedScene};
    use std::time::{Duration, Instant};

    fn minimal_project() -> ResolvedProject {
        ResolvedProject {
            width: 64,
            height: 64,
            fps: 30,
            background: "#112233".to_string(),
            total_duration: 4.0,
            warnings: vec![],
            scenes: vec![ResolvedScene {
                id: "s0".to_string(),
                start_time: 0.0,
                duration: 4.0,
                background: Some("#112233".to_string()),
                transition: None,
                nodes: vec![],
            }],
            outro: None,
            overlays: vec![],
            keyframes: Default::default(),
        }
    }

    fn run_frame0_failure_with_parked_workers(should_panic: bool) -> Result<ParallelRenderStats, String> {
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let project = minimal_project();
            let fonts = SharedFontRegistry::new(FontRegistry::new());
            let images = ImageCache::new();
            let videos = VideoCache::new();
            let lotties = LottieCache::new();
            let svgs = SvgCache::new();
            let qrs = QrMatrixCache::new();
            let audios = j2v_audio::AudioCache::new();
            let maths = MathCache::new();
            let resources = RenderResources {
                fonts: &fonts,
                images: &images,
                videos: &videos,
                lotties: &lotties,
                svgs: &svgs,
                qrs: &qrs,
                audios: &audios,
                maths: &maths,
            };
            let layout_cache = SceneLayoutCache::new();
            let paragraph_cache = ParagraphCache::new();
            let background_cache = BackgroundCache::new();

            // 80 frames with 4 workers & chunk_size=1 at 64x64 RGBA gives max_ahead = 48.
            // Frame 0 holds back until all 47 frames in 1..48 finish and other workers
            // claim indices >= 48 and park on the reorder window condvar.
            let times: Vec<f64> = (0..80).map(|i| i as f64 / 30.0).collect();
            let options = ParallelRenderOptions {
                threads: 4,
                queue_depth: 48,
                chunk_size: 1,
                pixel_format: FramePixelFormat::Rgba8888,
                use_gpu: false,
            };

            let completed_non_zero = AtomicUsize::new(0);
            let res = render_frames_parallel_with_reader(
                &project,
                &times,
                &resources,
                64,
                64,
                &layout_cache,
                &paragraph_cache,
                &background_cache,
                &options,
                |_, _| Ok(()),
                |ctx, index, fmt, out| {
                    if index == 0 {
                        let deadline = Instant::now() + Duration::from_secs(3);
                        while completed_non_zero.load(Ordering::Acquire) < 47
                            && Instant::now() < deadline
                        {
                            std::thread::sleep(Duration::from_millis(2));
                        }
                        // Give the other 3 workers time to claim frames >= max_ahead and park.
                        std::thread::sleep(Duration::from_millis(25));
                        if should_panic {
                            panic!("injected worker panic on frame 0");
                        }
                        return Err("injected worker error on frame 0".to_string());
                    }
                    let r = read_frame(ctx, fmt, out);
                    completed_non_zero.fetch_add(1, Ordering::Release);
                    r
                },
            );
            let _ = done_tx.send(res);
        });

        done_rx
            .recv_timeout(Duration::from_secs(10))
            .expect("parallel render deadlocked instead of aborting parked workers")
    }

    #[test]
    fn single_worker_error_unblocks_workers_parked_past_max_ahead() {
        let res = run_frame0_failure_with_parked_workers(false);
        let err = res.expect_err("expected injected worker error");
        assert!(
            err.contains("injected worker error on frame 0"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn single_worker_panic_unblocks_workers_parked_past_max_ahead() {
        let res = run_frame0_failure_with_parked_workers(true);
        let err = res.expect_err("expected worker panic error");
        assert!(
            err.contains("panicked"),
            "unexpected error: {err}"
        );
    }
}
