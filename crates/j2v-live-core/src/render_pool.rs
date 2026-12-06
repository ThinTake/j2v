use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use j2v_render::{render_project_frame, RenderContext};

use crate::loader::LoadedEngineProject;
use crate::types::{FrameBuffer, PreviewQuality};

const MAX_FRAME_CACHE_BYTES: usize = 128 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct FrameKey {
    frame_index: u64,
    quality_pct: u8,
}

/// Byte-bounded LRU cache for rendered preview frames.
pub struct FrameLruCache {
    max_bytes: usize,
    total_bytes: usize,
    order: VecDeque<FrameKey>,
    entries: HashMap<FrameKey, Arc<FrameBuffer>>,
}

impl FrameLruCache {
    pub fn new(max_bytes: usize) -> Self {
        Self {
            max_bytes: max_bytes.max(1024 * 1024),
            total_bytes: 0,
            order: VecDeque::new(),
            entries: HashMap::new(),
        }
    }

    pub fn get(&mut self, frame_index: u64, quality_pct: u8) -> Option<Arc<FrameBuffer>> {
        let key = FrameKey {
            frame_index,
            quality_pct,
        };
        let buf = self.entries.get(&key)?.clone();
        if let Some(pos) = self.order.iter().position(|k| *k == key) {
            self.order.remove(pos);
        }
        self.order.push_front(key);
        Some(buf)
    }

    pub fn insert(&mut self, buf: Arc<FrameBuffer>, quality_pct: u8) {
        let key = FrameKey {
            frame_index: buf.frame_index,
            quality_pct,
        };
        let bytes = buf.rgba.len();
        if let Some(old) = self.entries.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(old.rgba.len());
            if let Some(pos) = self.order.iter().position(|k| *k == key) {
                self.order.remove(pos);
            }
        }
        self.total_bytes += bytes;
        self.order.push_front(key);
        self.entries.insert(key, buf);

        while self.total_bytes > self.max_bytes && self.order.len() > 1 {
            if let Some(evict) = self.order.pop_back() {
                if let Some(removed) = self.entries.remove(&evict) {
                    self.total_bytes = self.total_bytes.saturating_sub(removed.rgba.len());
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.total_bytes = 0;
        self.order.clear();
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[derive(Clone, Copy)]
struct RenderJob {
    project_gen: u64,
    frame_index: u64,
    timestamp: f64,
    quality: PreviewQuality,
    is_urgent: bool,
}

struct PoolShared {
    project_gen: u64,
    project: Option<Arc<LoadedEngineProject>>,
    urgent: Option<RenderJob>,
    prefetch: VecDeque<RenderJob>,
    in_flight: Vec<(u64, u64, u8)>,
    cache: FrameLruCache,
    shutdown: bool,
}

/// Multi-threaded Skia CPU raster pool with latest-wins scrubbing and lookahead
/// prefetching for smooth playback.
pub struct RenderPool {
    shared: Arc<(Mutex<PoolShared>, Condvar)>,
    workers: Vec<JoinHandle<()>>,
}

impl RenderPool {
    pub fn new(on_frame_ready: Arc<dyn Fn(FrameBuffer, bool) + Send + Sync>) -> Self {
        Self::new_with_gen(Arc::new(move |_gen, buf, is_urgent| {
            on_frame_ready(buf, is_urgent);
        }))
    }

    pub(crate) fn new_with_gen(
        on_frame_ready: Arc<dyn Fn(u64, FrameBuffer, bool) + Send + Sync>,
    ) -> Self {
        let threads = std::thread::available_parallelism()
            .map(|n| (n.get() / 2).clamp(1, 4))
            .unwrap_or(2);

        let shared = Arc::new((
            Mutex::new(PoolShared {
                project_gen: 0,
                project: None,
                urgent: None,
                prefetch: VecDeque::new(),
                in_flight: Vec::new(),
                cache: FrameLruCache::new(MAX_FRAME_CACHE_BYTES),
                shutdown: false,
            }),
            Condvar::new(),
        ));

        let mut workers = Vec::with_capacity(threads);
        for _ in 0..threads {
            let shared_clone = Arc::clone(&shared);
            let cb = Arc::clone(&on_frame_ready);
            workers.push(thread::spawn(move || worker_loop(shared_clone, cb)));
        }

        Self { shared, workers }
    }

    pub fn set_project(&self, project: Arc<LoadedEngineProject>) {
        let _ = self.set_project_returning_gen(project);
    }

    pub(crate) fn set_project_returning_gen(&self, project: Arc<LoadedEngineProject>) -> u64 {
        let (lock, cv) = &*self.shared;
        if let Ok(mut guard) = lock.lock() {
            guard.project_gen = guard.project_gen.wrapping_add(1);
            guard.project = Some(project);
            guard.urgent = None;
            guard.prefetch.clear();
            guard.in_flight.clear();
            guard.cache.clear();
            cv.notify_all();
            return guard.project_gen;
        }
        0
    }

    /// Requests immediate render of `frame_index` (returns cached frame instantly if hit).
    pub fn request_frame(
        &self,
        frame_index: u64,
        timestamp: f64,
        quality: PreviewQuality,
    ) -> Option<FrameBuffer> {
        let (lock, cv) = &*self.shared;
        let mut guard = lock.lock().ok()?;
        let pct = quality.pct();
        if let Some(hit) = guard.cache.get(frame_index, pct) {
            return Some((*hit).clone());
        }
        let gen = guard.project_gen;
        if guard.in_flight.contains(&(gen, frame_index, pct)) {
            return None;
        }
        guard.urgent = Some(RenderJob {
            project_gen: gen,
            frame_index,
            timestamp,
            quality,
            is_urgent: true,
        });
        cv.notify_all();
        None
    }

    /// Clears queued prefetch jobs (e.g., on seek or quality change).
    pub fn clear_prefetch(&self) {
        let (lock, _) = &*self.shared;
        if let Ok(mut guard) = lock.lock() {
            guard.prefetch.clear();
        }
    }

    /// Enqueues upcoming frames for lookahead pre-rendering during playback.
    pub fn schedule_prefetch(
        &self,
        start_frame: u64,
        total_frames: u64,
        fps: u32,
        quality: PreviewQuality,
        count: u64,
    ) {
        let (lock, cv) = &*self.shared;
        let Ok(mut guard) = lock.lock() else {
            return;
        };
        let gen = guard.project_gen;
        let pct = quality.pct();
        let urgent_frame = guard.urgent.as_ref().map(|u| u.frame_index);
        guard.prefetch.clear();

        let end = (start_frame + count).min(total_frames);
        for f in start_frame..end {
            if urgent_frame == Some(f)
                || guard.cache.get(f, pct).is_some()
                || guard.in_flight.contains(&(gen, f, pct))
            {
                continue;
            }
            guard.prefetch.push_back(RenderJob {
                project_gen: gen,
                frame_index: f,
                timestamp: f as f64 / fps.max(1) as f64,
                quality,
                is_urgent: false,
            });
        }
        if !guard.prefetch.is_empty() {
            cv.notify_all();
        }
    }
}

impl Drop for RenderPool {
    fn drop(&mut self) {
        let (lock, cv) = &*self.shared;
        if let Ok(mut guard) = lock.lock() {
            guard.shutdown = true;
            cv.notify_all();
        }
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

fn worker_loop(
    shared: Arc<(Mutex<PoolShared>, Condvar)>,
    on_frame_ready: Arc<dyn Fn(u64, FrameBuffer, bool) + Send + Sync>,
) {
    let mut ctx_opt: Option<(u64, u8, RenderContext)> = None;

    loop {
        let (job, project) = {
            let (lock, cv) = &*shared;
            let Ok(mut guard) = lock.lock() else {
                return;
            };
            loop {
                if guard.shutdown {
                    return;
                }
                if let Some(proj) = guard.project.clone() {
                    if let Some(urgent) = guard.urgent.take() {
                        guard.in_flight.push((
                            urgent.project_gen,
                            urgent.frame_index,
                            urgent.quality.pct(),
                        ));
                        break (urgent, proj);
                    }
                    if let Some(next) = guard.prefetch.pop_front() {
                        guard.in_flight.push((
                            next.project_gen,
                            next.frame_index,
                            next.quality.pct(),
                        ));
                        break (next, proj);
                    }
                }
                guard = match cv.wait(guard) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
        };

        let pct = job.quality.pct();
        let scale = job.quality.scale_factor(PreviewQuality::Q100);
        let logical_w = project.resolved.width as i32;
        let logical_h = project.resolved.height as i32;

        let needs_new_ctx = match &ctx_opt {
            Some((gen, cached_pct, _)) => *gen != job.project_gen || *cached_pct != pct,
            None => true,
        };

        if needs_new_ctx {
            match RenderContext::new_scaled(logical_w, logical_h, scale) {
                Ok(mut ctx) => {
                    ctx.layout_cache = project.layouts.clone();
                    ctx.paragraph_cache = project.paragraphs.clone();
                    ctx.background_cache = project.backgrounds.clone();
                    ctx_opt = Some((job.project_gen, pct, ctx));
                }
                Err(_) => {
                    finish_in_flight(&shared, job.project_gen, job.frame_index, pct);
                    continue;
                }
            }
        }

        let Some((_, _, ref mut ctx)) = ctx_opt else {
            finish_in_flight(&shared, job.project_gen, job.frame_index, pct);
            continue;
        };

        let t0 = Instant::now();
        render_project_frame(
            &project.resolved,
            job.timestamp,
            ctx,
            project.fonts.inner(),
            &project.images,
            &project.videos,
            &project.lotties,
            &project.svgs,
            &project.qrs,
            &project.audios,
            &project.maths,
        );

        let byte_len = (ctx.width.max(0) as usize) * (ctx.height.max(0) as usize) * 4;
        let mut rgba = vec![0u8; byte_len];
        let ok = ctx.extract_pixels(&mut rgba).is_ok();
        let render_ms = t0.elapsed().as_secs_f32() * 1000.0;

        if ok {
            let buf = FrameBuffer {
                width: ctx.width as u32,
                height: ctx.height as u32,
                timestamp: job.timestamp,
                frame_index: job.frame_index,
                quality_used: job.quality,
                render_ms,
                rgba: Arc::from(rgba),
            };

            let mut is_current_gen = false;
            let (lock, _) = &*shared;
            if let Ok(mut guard) = lock.lock() {
                is_current_gen = guard.project_gen == job.project_gen;
                if is_current_gen {
                    guard.cache.insert(Arc::new(buf.clone()), pct);
                    remove_in_flight(&mut guard.in_flight, job.project_gen, job.frame_index, pct);
                }
            }

            if is_current_gen {
                on_frame_ready(job.project_gen, buf, job.is_urgent);
            }
        } else {
            finish_in_flight(&shared, job.project_gen, job.frame_index, pct);
        }
    }
}

fn finish_in_flight(
    shared: &Arc<(Mutex<PoolShared>, Condvar)>,
    project_gen: u64,
    frame_index: u64,
    pct: u8,
) {
    let (lock, _) = &**shared;
    if let Ok(mut guard) = lock.lock() {
        if guard.project_gen == project_gen {
            remove_in_flight(&mut guard.in_flight, project_gen, frame_index, pct);
        }
    }
}

fn remove_in_flight(
    in_flight: &mut Vec<(u64, u64, u8)>,
    project_gen: u64,
    frame_index: u64,
    pct: u8,
) {
    if let Some(pos) = in_flight
        .iter()
        .position(|&(g, f, p)| g == project_gen && f == frame_index && p == pct)
    {
        in_flight.swap_remove(pos);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_lru_cache_eviction_by_bytes() {
        let mut cache = FrameLruCache::new(2 * 1024 * 1024);
        let mk = |idx: u64| {
            Arc::new(FrameBuffer {
                width: 512,
                height: 512,
                timestamp: idx as f64 / 30.0,
                frame_index: idx,
                quality_used: PreviewQuality::Q100,
                render_ms: 1.0,
                rgba: Arc::from(vec![0u8; 1024 * 1024]),
            })
        };

        cache.insert(mk(0), 100);
        cache.insert(mk(1), 100);
        assert_eq!(cache.len(), 2);

        // Touch frame 0 so frame 1 is LRU, then insert frame 2.
        assert!(cache.get(0, 100).is_some());
        cache.insert(mk(2), 100);
        assert_eq!(cache.len(), 2);
        assert!(cache.get(0, 100).is_some());
        assert!(cache.get(1, 100).is_none());
        assert!(cache.get(2, 100).is_some());
    }

    #[test]
    fn test_stale_project_gen_cannot_remove_new_in_flight_entry() {
        let mut in_flight: Vec<(u64, u64, u8)> = vec![(2, 0, 100)];
        // Stale gen 1 finishing frame 0 must not erase gen 2's entry.
        remove_in_flight(&mut in_flight, 1, 0, 100);
        assert_eq!(in_flight, vec![(2, 0, 100)]);
        // Matching gen 2 removes it cleanly.
        remove_in_flight(&mut in_flight, 2, 0, 100);
        assert!(in_flight.is_empty());
    }
}
