//! Offscreen 3D rendering pipeline using kiss3d and WGPU.

use crate::scene_desc::{LightDescriptor, LightsParam, ObjectDescriptor, SceneDescriptor};
use glamx::{EulerRot, Quat, Vec3};
use kiss3d::camera::FirstPersonCamera3d;
use kiss3d::light::Light;
use kiss3d::prelude::*;
use kiss3d::window::OffscreenSurface;
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Maximum number of active `OffscreenSurface` instances to retain in the pool.
/// Each `OffscreenSurface::new` compiles all WGPU pipelines (~1.9s on Windows DX12),
/// whereas `resize()` only reallocates textures (<1ms). Keeping 3 surfaces covers
/// multi-viewport scenes and dual-surface overlap without repeated pipeline compilation.
const MAX_CACHED_SURFACES: usize = 3;

struct SurfacePool {
    surfaces: Vec<((u32, u32), OffscreenSurface)>,
    in_flight: usize,
    max_count: usize,
}

impl SurfacePool {
    fn new(max_count: usize) -> Self {
        Self {
            surfaces: Vec::new(),
            in_flight: 0,
            max_count: max_count.max(2),
        }
    }

    fn take_or_create(&mut self, width: u32, height: u32) -> OffscreenSurface {
        let width = width.max(1);
        let height = height.max(1);
        let key = (width, height);
        if let Some(pos) = self.surfaces.iter().rposition(|(k, _)| *k == key) {
            self.in_flight += 1;
            return self.surfaces.remove(pos).1;
        }

        if self.surfaces.len() + self.in_flight >= self.max_count && !self.surfaces.is_empty() {
            let mut recycled = self.surfaces.remove(0).1;
            recycled.resize(width, height);
            self.in_flight += 1;
            return recycled;
        }

        self.in_flight += 1;
        pollster::block_on(OffscreenSurface::new(width, height))
    }

    fn put_back(&mut self, width: u32, height: u32, surface: OffscreenSurface) {
        self.in_flight = self.in_flight.saturating_sub(1);
        let key = (width.max(1), height.max(1));
        while self.surfaces.len() + self.in_flight >= self.max_count && !self.surfaces.is_empty() {
            self.surfaces.remove(0);
        }
        self.surfaces.push((key, surface));
    }

    fn clear(&mut self) {
        self.in_flight = 0;
        self.surfaces.clear();
    }
}

struct CachedObject {
    desc: ObjectDescriptor,
    kind: CachedObjectKind,
}

enum CachedObjectKind {
    Primitive {
        node: SceneNode3d,
        is_cube: bool,
        base_scale: Vec3,
    },
    Gltf {
        model: GltfModel,
    },
}

struct BuiltScene {
    scene: SceneNode3d,
    background: kiss3d::color::Color,
    eye: Vec3,
    at: Vec3,
    fov_rad: f32,
    near: f32,
    far: f32,
    objects: Vec<CachedObject>,
}

impl BuiltScene {
    fn build(desc: &SceneDescriptor, time_seconds: f64) -> Result<Self, String> {
        let mut background = desc
            .background
            .as_ref()
            .map(|c| c.to_color())
            .unwrap_or(kiss3d::color::TRANSPARENT);
        if background.a > 0.0 && background.a < 1.0 {
            background.r *= background.a;
            background.g *= background.a;
            background.b *= background.a;
        }

        let cam_desc = desc.camera.clone().unwrap_or_default();
        let eye = Vec3::new(
            cam_desc.position[0],
            cam_desc.position[1],
            cam_desc.position[2],
        );
        let at = if let Some(look) = cam_desc.look_at {
            Vec3::new(look[0], look[1], look[2])
        } else {
            Vec3::ZERO
        };
        let fov_rad = cam_desc.fov.to_radians();

        let mut scene = SceneNode3d::empty();

        match &desc.lights {
            LightsParam::Preset(preset) => match preset.to_lowercase().as_str() {
                "stick_to_camera" => {
                    let mut light_node = scene.add_light(Light::point(100.0).with_intensity(3.0));
                    light_node.set_position(eye);
                }
                "ambient" => {
                    let light = Light::directional(Vec3::new(0.0, -1.0, 0.0))
                        .with_color(kiss3d::color::WHITE)
                        .with_intensity(2.0);
                    scene.add_light(light);
                }
                _ => {
                    add_default_lights(&mut scene);
                }
            },
            LightsParam::Single(l) => {
                add_light_to_scene(&mut scene, l);
            }
            LightsParam::List(list) => {
                if list.is_empty() {
                    add_default_lights(&mut scene);
                } else {
                    for l in list {
                        add_light_to_scene(&mut scene, l);
                    }
                }
            }
        }

        let mut objects = Vec::new();

        if desc.primitive.is_some() || desc.src.is_some() {
            let root_obj = ObjectDescriptor {
                id: None,
                obj_type: desc.primitive.clone(),
                primitive: desc.primitive.clone(),
                src: desc.src.clone(),
                size: desc.size.clone(),
                radius: desc.radius,
                height: desc.height,
                color: desc.color.clone(),
                position: desc.position.clone(),
                rotation: desc.rotation.clone(),
                scale: desc.scale.clone(),
                wireframe: desc.wireframe,
                vertices: None,
                indices: None,
            };
            let built_obj = build_cached_object(
                &mut scene,
                root_obj,
                desc.animation.as_ref(),
                time_seconds,
            )?;
            objects.push(built_obj);
        }

        for obj in &desc.objects {
            let built_obj = build_cached_object(
                &mut scene,
                obj.clone(),
                desc.animation.as_ref(),
                time_seconds,
            )?;
            objects.push(built_obj);
        }

        let mut built = Self {
            scene,
            background,
            eye,
            at,
            fov_rad,
            near: cam_desc.near,
            far: cam_desc.far,
            objects,
        };
        built.update(desc, time_seconds);
        Ok(built)
    }

    fn update(&mut self, desc: &SceneDescriptor, time_seconds: f64) {
        for obj in &mut self.objects {
            match &mut obj.kind {
                CachedObjectKind::Gltf { model } => {
                    if model.player.clip_count() > 0 {
                        let anim_time = (time_seconds as f32) * desc.playback_rate;
                        model.player.seek(anim_time);
                    }
                    update_object_transforms(&mut model.root, &obj.desc, false, Vec3::ONE, time_seconds);
                }
                CachedObjectKind::Primitive {
                    node,
                    is_cube,
                    base_scale,
                } => {
                    update_object_transforms(node, &obj.desc, *is_cube, *base_scale, time_seconds);
                }
            }
        }
    }
}

struct CachedScene {
    desc: Arc<SceneDescriptor>,
    built: Option<BuiltScene>,
}

#[derive(Default)]
struct WorkerProfile {
    jobs: u64,
    scene_builds: u64,
    surface_nanos: u64,
    scene_build_nanos: u64,
    transform_nanos: u64,
    render_nanos: u64,
    readback_nanos: u64,
}

impl WorkerProfile {
    fn report_and_reset(&mut self) {
        if self.jobs > 0 && std::env::var("J2V_3D_PROFILE").is_ok() {
            let ms = |n: u64| n as f64 / 1_000_000.0;
            let abi = if force_legacy_abi() { "v1" } else { "v2" };
            eprintln!(
                "[j2v-3d-profile] abi={} | jobs={} | builds={} | surface {:.2}s | build {:.2}s | update {:.2}s | render {:.2}s (avg {:.2}ms) | readback {:.2}s (avg {:.2}ms)",
                abi,
                self.jobs,
                self.scene_builds,
                ms(self.surface_nanos) / 1000.0,
                ms(self.scene_build_nanos) / 1000.0,
                ms(self.transform_nanos) / 1000.0,
                ms(self.render_nanos) / 1000.0,
                ms(self.render_nanos) / self.jobs as f64,
                ms(self.readback_nanos) / 1000.0,
                ms(self.readback_nanos) / self.jobs as f64,
            );
        }
        *self = Self::default();
    }
}

fn force_legacy_abi() -> bool {
    std::env::var("J2V_3D_ABI").as_deref() == Ok("1")
}

struct OutBuffer {
    ptr: *mut u8,
    len: usize,
}

// SAFETY: `OutBuffer` is only sent to the worker thread while the caller thread blocks
// synchronously on `reply_rx.recv()`, so the pointed-to slice remains valid and uniquely
// borrowed for the entire duration of the worker job.
unsafe impl Send for OutBuffer {}

enum WorkerCommand {
    CreateScene {
        desc: Arc<SceneDescriptor>,
        reply: Sender<u64>,
    },
    DestroyScene {
        scene_id: u64,
        reply: Sender<bool>,
    },
    RenderScene {
        scene_id: u64,
        time_seconds: f64,
        width: u32,
        height: u32,
        out: OutBuffer,
        reply: Sender<Result<(), String>>,
    },
    RenderAdhoc {
        desc: Arc<SceneDescriptor>,
        time_seconds: f64,
        width: u32,
        height: u32,
        out: OutBuffer,
        reply: Sender<Result<(), String>>,
    },
    Clear(Sender<()>),
}

static WORKER_HANDLE: Mutex<Option<Sender<WorkerCommand>>> = Mutex::new(None);

fn catch_panic_message(panic_payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = panic_payload.downcast_ref::<&'static str>() {
        s.to_string()
    } else if let Some(s) = panic_payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic in 3D worker".to_string()
    }
}

struct RenderSceneJob {
    scene_id: u64,
    time_seconds: f64,
    width: u32,
    height: u32,
    out: OutBuffer,
    reply: Sender<Result<(), String>>,
}

fn prepare_scene_for_job<'a>(
    scenes: &'a mut HashMap<u64, CachedScene>,
    scene_id: u64,
    time_seconds: f64,
    profile: &mut WorkerProfile,
) -> Result<&'a mut BuiltScene, String> {
    let cached = scenes
        .get_mut(&scene_id)
        .ok_or_else(|| format!("Unknown scene_id: {}", scene_id))?;

    if force_legacy_abi() || cached.built.is_none() {
        let tb0 = Instant::now();
        cached.built = Some(BuiltScene::build(&cached.desc, time_seconds)?);
        let tb1 = Instant::now();
        profile.scene_builds += 1;
        profile.scene_build_nanos += (tb1 - tb0).as_nanos() as u64;
    } else if let Some(ref mut built) = cached.built {
        let tu0 = Instant::now();
        built.update(&cached.desc, time_seconds);
        let tu1 = Instant::now();
        profile.transform_nanos += (tu1 - tu0).as_nanos() as u64;
    }

    cached
        .built
        .as_mut()
        .ok_or_else(|| "BuiltScene missing after build".to_string())
}

fn begin_render_scene_job(
    surface: &mut OffscreenSurface,
    scenes: &mut HashMap<u64, CachedScene>,
    job: &RenderSceneJob,
    profile: &mut WorkerProfile,
) -> Result<(), String> {
    let expected_len = (job.width as usize) * (job.height as usize) * 4;
    if job.out.len < expected_len {
        return Err(format!(
            "Output buffer size {} is smaller than expected {}",
            job.out.len, expected_len
        ));
    }
    let built = prepare_scene_for_job(scenes, job.scene_id, job.time_seconds, profile)?;
    surface.set_background_color(built.background);
    let mut camera = FirstPersonCamera3d::new_with_frustum(
        built.fov_rad,
        built.near,
        built.far,
        built.eye,
        built.at,
    );
    let tr0 = Instant::now();
    pollster::block_on(surface.render_3d(&mut built.scene, &mut camera));
    let tr1 = Instant::now();
    profile.render_nanos += (tr1 - tr0).as_nanos() as u64;
    surface.snap_begin();
    Ok(())
}

fn finish_render_scene_job(
    surface: &OffscreenSurface,
    job: &RenderSceneJob,
    profile: &mut WorkerProfile,
) -> Result<(), String> {
    let expected_len = (job.width as usize) * (job.height as usize) * 4;
    let out_slice = unsafe { std::slice::from_raw_parts_mut(job.out.ptr, expected_len) };
    let trb0 = Instant::now();
    if !surface.snap_finish_rgba_into(out_slice, false) {
        return Err("Failed to read back RGBA pixels from 3D surface".to_string());
    }
    let trb1 = Instant::now();
    profile.readback_nanos += (trb1 - trb0).as_nanos() as u64;
    profile.jobs += 1;
    Ok(())
}

fn run_single_render_scene(
    pool: &mut SurfacePool,
    scenes: &mut HashMap<u64, CachedScene>,
    job: RenderSceneJob,
    profile: &mut WorkerProfile,
) {
    let t0 = Instant::now();
    let mut surf = pool.take_or_create(job.width, job.height);
    let t1 = Instant::now();
    profile.surface_nanos += (t1 - t0).as_nanos() as u64;

    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let expected_len = (job.width as usize) * (job.height as usize) * 4;
        if job.out.len < expected_len {
            return Err(format!(
                "Output buffer size {} is smaller than expected {}",
                job.out.len, expected_len
            ));
        }
        let out_slice = unsafe { std::slice::from_raw_parts_mut(job.out.ptr, expected_len) };
        let built = prepare_scene_for_job(scenes, job.scene_id, job.time_seconds, profile)?;
        render_built_scene(&mut surf, built, out_slice, profile)
    }));

    match res {
        Ok(render_res) => {
            pool.put_back(job.width, job.height, surf);
            let _ = job.reply.send(render_res);
        }
        Err(panic_payload) => {
            let msg = catch_panic_message(panic_payload);
            eprintln!("3D render worker caught panic: {}", msg);
            scenes.remove(&job.scene_id);
            pool.clear();
            let _ = job.reply.send(Err(format!("3D worker panicked: {}", msg)));
        }
    }
}

fn spawn_worker_thread() -> Sender<WorkerCommand> {
    let (tx, rx) = channel::<WorkerCommand>();
    std::thread::Builder::new()
        .name("j2v-3d-gpu-worker".to_string())
        .spawn(move || {
            let mut pool = SurfacePool::new(MAX_CACHED_SURFACES);
            let mut scenes: HashMap<u64, CachedScene> = HashMap::new();
            let mut next_scene_id: u64 = 1;
            let mut profile = WorkerProfile::default();
            let mut pending_cmd: Option<WorkerCommand> = None;

            loop {
                let cmd = match pending_cmd.take() {
                    Some(c) => c,
                    None => match rx.recv() {
                        Ok(c) => c,
                        Err(_) => break,
                    },
                };
                match cmd {
                    WorkerCommand::CreateScene { desc, reply } => {
                        let id = next_scene_id;
                        next_scene_id = next_scene_id.wrapping_add(1).max(1);
                        scenes.insert(id, CachedScene { desc, built: None });
                        let _ = reply.send(id);
                    }
                    WorkerCommand::DestroyScene { scene_id, reply } => {
                        let existed = scenes.remove(&scene_id).is_some();
                        let _ = reply.send(existed);
                    }
                    WorkerCommand::RenderScene {
                        scene_id,
                        time_seconds,
                        width,
                        height,
                        out,
                        reply,
                    } => {
                        let job1 = RenderSceneJob {
                            scene_id,
                            time_seconds,
                            width,
                            height,
                            out,
                            reply,
                        };
                        let second_job = match rx.try_recv() {
                            Ok(WorkerCommand::RenderScene {
                                scene_id,
                                time_seconds,
                                width,
                                height,
                                out,
                                reply,
                            }) => Some(RenderSceneJob {
                                scene_id,
                                time_seconds,
                                width,
                                height,
                                out,
                                reply,
                            }),
                            Ok(other) => {
                                pending_cmd = Some(other);
                                None
                            }
                            Err(_) => None,
                        };

                        if let Some(job2) = second_job {
                            // Overlap two GPU render + staging copy operations across two surfaces.
                            let t0 = Instant::now();
                            let mut surf0 = pool.take_or_create(job1.width, job1.height);
                            let mut surf1 = pool.take_or_create(job2.width, job2.height);
                            let t1 = Instant::now();
                            profile.surface_nanos += (t1 - t0).as_nanos() as u64;

                            let b1 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                begin_render_scene_job(&mut surf0, &mut scenes, &job1, &mut profile)
                            }));
                            let b2 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                begin_render_scene_job(&mut surf1, &mut scenes, &job2, &mut profile)
                            }));

                            let mut panicked = false;
                            match b1 {
                                Ok(Ok(())) => {
                                    let f1 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                        finish_render_scene_job(&surf0, &job1, &mut profile)
                                    }));
                                    match f1 {
                                        Ok(res) => {
                                            let _ = job1.reply.send(res);
                                        }
                                        Err(p) => {
                                            panicked = true;
                                            let msg = catch_panic_message(p);
                                            eprintln!("3D render worker caught panic: {}", msg);
                                            scenes.remove(&job1.scene_id);
                                            let _ = job1.reply.send(Err(format!("3D worker panicked: {}", msg)));
                                        }
                                    }
                                }
                                Ok(Err(e)) => {
                                    let _ = job1.reply.send(Err(e));
                                }
                                Err(p) => {
                                    panicked = true;
                                    let msg = catch_panic_message(p);
                                    eprintln!("3D render worker caught panic: {}", msg);
                                    scenes.remove(&job1.scene_id);
                                    let _ = job1.reply.send(Err(format!("3D worker panicked: {}", msg)));
                                }
                            }

                            match b2 {
                                Ok(Ok(())) => {
                                    let f2 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                        finish_render_scene_job(&surf1, &job2, &mut profile)
                                    }));
                                    match f2 {
                                        Ok(res) => {
                                            let _ = job2.reply.send(res);
                                        }
                                        Err(p) => {
                                            panicked = true;
                                            let msg = catch_panic_message(p);
                                            eprintln!("3D render worker caught panic: {}", msg);
                                            scenes.remove(&job2.scene_id);
                                            let _ = job2.reply.send(Err(format!("3D worker panicked: {}", msg)));
                                        }
                                    }
                                }
                                Ok(Err(e)) => {
                                    let _ = job2.reply.send(Err(e));
                                }
                                Err(p) => {
                                    panicked = true;
                                    let msg = catch_panic_message(p);
                                    eprintln!("3D render worker caught panic: {}", msg);
                                    scenes.remove(&job2.scene_id);
                                    let _ = job2.reply.send(Err(format!("3D worker panicked: {}", msg)));
                                }
                            }

                            if panicked {
                                pool.clear();
                            } else {
                                pool.put_back(job1.width, job1.height, surf0);
                                pool.put_back(job2.width, job2.height, surf1);
                            }
                        } else {
                            run_single_render_scene(&mut pool, &mut scenes, job1, &mut profile);
                        }
                    }
                    WorkerCommand::RenderAdhoc {
                        desc,
                        time_seconds,
                        width,
                        height,
                        out,
                        reply,
                    } => {
                        let t0 = Instant::now();
                        let mut surf = pool.take_or_create(width, height);
                        let t1 = Instant::now();
                        profile.surface_nanos += (t1 - t0).as_nanos() as u64;

                        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            let expected_len = (width as usize) * (height as usize) * 4;
                            if out.len < expected_len {
                                return Err(format!(
                                    "Output buffer size {} is smaller than expected {}",
                                    out.len, expected_len
                                ));
                            }
                            let out_slice =
                                unsafe { std::slice::from_raw_parts_mut(out.ptr, expected_len) };

                            let tb0 = Instant::now();
                            let mut built = BuiltScene::build(&desc, time_seconds)?;
                            let tb1 = Instant::now();
                            profile.scene_builds += 1;
                            profile.scene_build_nanos += (tb1 - tb0).as_nanos() as u64;

                            render_built_scene(&mut surf, &mut built, out_slice, &mut profile)
                        }));

                        match res {
                            Ok(render_res) => {
                                pool.put_back(width, height, surf);
                                let _ = reply.send(render_res);
                            }
                            Err(panic_payload) => {
                                let msg = catch_panic_message(panic_payload);
                                eprintln!("3D render worker caught panic: {}", msg);
                                scenes.clear();
                                pool.clear();
                                let _ = reply.send(Err(format!("3D worker panicked: {}", msg)));
                            }
                        }
                    }
                    WorkerCommand::Clear(reply) => {
                        profile.report_and_reset();
                        scenes.clear();
                        pool.clear();
                        let _ = reply.send(());
                    }
                }
            }
        })
        .expect("Failed to spawn 3d worker thread");
    tx
}

fn get_or_spawn_worker() -> Sender<WorkerCommand> {
    let mut lock = WORKER_HANDLE.lock().unwrap();
    if let Some(ref sender) = *lock {
        sender.clone()
    } else {
        let sender = spawn_worker_thread();
        *lock = Some(sender.clone());
        sender
    }
}

fn invalidate_worker() {
    let mut lock = WORKER_HANDLE.lock().unwrap();
    *lock = None;
}

/// Explicitly clears all cached offscreen GPU surfaces and their associated GPU resources.
///
/// This synchronous call drops all active `OffscreenSurface` instances on the worker thread,
/// which in turn resets Kiss3d's shared `WindowCache` (textures, meshes) and WGPU device context.
///
/// Returns `Ok(())` once the worker has completed cache teardown, or immediately if the worker
/// has not yet been spawned.
pub fn clear_cache() -> Result<(), String> {
    let worker_opt = {
        let lock = WORKER_HANDLE.lock().unwrap();
        lock.as_ref().cloned()
    };

    if let Some(worker) = worker_opt {
        let (reply_tx, reply_rx) = channel();
        match worker.send(WorkerCommand::Clear(reply_tx)) {
            Ok(()) => match reply_rx.recv_timeout(std::time::Duration::from_secs(3)) {
                Ok(()) => Ok(()),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    invalidate_worker();
                    Err("Timed out waiting for 3D worker cache teardown".to_string())
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    invalidate_worker();
                    Err("3D worker disconnected during cache teardown".to_string())
                }
            },
            Err(_) => {
                invalidate_worker();
                Err("Failed to send clear command to 3D worker".to_string())
            }
        }
    } else {
        Ok(())
    }
}

/// Compatibility alias for [`clear_cache`].
pub fn clear_thread_surface() {
    let _ = clear_cache();
}

#[cfg(test)]
pub fn test_invalidate_worker() {
    invalidate_worker();
}

/// Parses a scene descriptor JSON string and registers a cached scene on the worker.
pub fn create_scene_from_json(json_str: &str) -> Result<u64, String> {
    let desc: SceneDescriptor = serde_json::from_str(json_str)
        .map_err(|e| format!("Failed to parse 3D scene descriptor JSON: {}", e))?;
    let desc_arc = Arc::new(desc);
    let mut retries = 0;

    loop {
        let (reply_tx, reply_rx) = channel();
        let worker = get_or_spawn_worker();
        if worker
            .send(WorkerCommand::CreateScene {
                desc: Arc::clone(&desc_arc),
                reply: reply_tx,
            })
            .is_ok()
        {
            if let Ok(id) = reply_rx.recv() {
                return Ok(id);
            }
        }

        invalidate_worker();
        if retries < 1 {
            retries += 1;
            continue;
        }
        return Err("Failed to create scene on 3D render worker".to_string());
    }
}

/// Destroys a previously registered scene handle on the worker.
pub fn destroy_scene(scene_id: u64) -> Result<bool, String> {
    let (reply_tx, reply_rx) = channel();
    let worker = get_or_spawn_worker();
    worker
        .send(WorkerCommand::DestroyScene {
            scene_id,
            reply: reply_tx,
        })
        .map_err(|_| "Failed to send destroy_scene command to 3D worker".to_string())?;
    reply_rx
        .recv()
        .map_err(|_| "3D worker disconnected during destroy_scene".to_string())
}

/// Renders a cached scene (`scene_id`) at `time_seconds` directly into `out_rgba`.
pub fn render_scene_id_frame(
    scene_id: u64,
    time_seconds: f64,
    width: u32,
    height: u32,
    out_rgba: &mut [u8],
) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("Render width and height must be positive".to_string());
    }

    let expected_len = (width as usize) * (height as usize) * 4;
    if out_rgba.len() < expected_len {
        return Err(format!(
            "Buffer size {} is smaller than required {}",
            out_rgba.len(),
            expected_len
        ));
    }

    let (reply_tx, reply_rx) = channel();
    let worker = get_or_spawn_worker();
    worker
        .send(WorkerCommand::RenderScene {
            scene_id,
            time_seconds,
            width,
            height,
            out: OutBuffer {
                ptr: out_rgba.as_mut_ptr(),
                len: expected_len,
            },
            reply: reply_tx,
        })
        .map_err(|_| {
            invalidate_worker();
            "Failed to communicate with 3D render worker".to_string()
        })?;

    match reply_rx.recv() {
        Ok(res) => res,
        Err(_) => {
            invalidate_worker();
            Err("3D render worker disconnected unexpectedly".to_string())
        }
    }
}

/// Renders a 3D scene descriptor at a specific timestamp into an RGBA8 buffer.
pub fn render_scene_frame(
    desc: &SceneDescriptor,
    time_seconds: f64,
    width: u32,
    height: u32,
    out_rgba: &mut [u8],
) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("Render width and height must be positive".to_string());
    }

    let expected_len = (width as usize) * (height as usize) * 4;
    if out_rgba.len() < expected_len {
        return Err(format!(
            "Buffer size {} is smaller than required {}",
            out_rgba.len(),
            expected_len
        ));
    }

    let desc_arc = Arc::new(desc.clone());
    let mut retries = 0;

    loop {
        let (reply_tx, reply_rx) = channel();
        let worker = get_or_spawn_worker();
        let send_res = worker.send(WorkerCommand::RenderAdhoc {
            desc: Arc::clone(&desc_arc),
            time_seconds,
            width,
            height,
            out: OutBuffer {
                ptr: out_rgba.as_mut_ptr(),
                len: expected_len,
            },
            reply: reply_tx,
        });

        match send_res {
            Ok(()) => match reply_rx.recv() {
                Ok(render_res) => return render_res,
                Err(_) => {
                    invalidate_worker();
                    if retries < 1 {
                        retries += 1;
                        eprintln!(
                            "3D worker thread disconnected. Respawning worker and retrying..."
                        );
                        continue;
                    }
                    return Err("3D render worker disconnected unexpectedly".to_string());
                }
            },
            Err(_) => {
                invalidate_worker();
                if retries < 1 {
                    retries += 1;
                    eprintln!("3D worker channel broken. Respawning worker and retrying...");
                    continue;
                }
                return Err("Failed to communicate with 3D render worker".to_string());
            }
        }
    }
}

fn render_built_scene(
    surface: &mut OffscreenSurface,
    built: &mut BuiltScene,
    out_rgba: &mut [u8],
    profile: &mut WorkerProfile,
) -> Result<(), String> {
    surface.set_background_color(built.background);
    let mut camera = FirstPersonCamera3d::new_with_frustum(
        built.fov_rad,
        built.near,
        built.far,
        built.eye,
        built.at,
    );

    let tr0 = Instant::now();
    pollster::block_on(surface.render_3d(&mut built.scene, &mut camera));
    let tr1 = Instant::now();
    profile.render_nanos += (tr1 - tr0).as_nanos() as u64;

    let trb0 = Instant::now();
    if !surface.snap_rgba_into(out_rgba) {
        return Err("Failed to read back RGBA pixels from 3D surface".to_string());
    }
    let trb1 = Instant::now();
    profile.readback_nanos += (trb1 - trb0).as_nanos() as u64;
    profile.jobs += 1;

    Ok(())
}

fn add_default_lights(scene: &mut SceneNode3d) {
    let key = Light::directional(Vec3::new(-1.0, -2.0, -1.0))
        .with_color(kiss3d::color::WHITE)
        .with_intensity(3.0);
    scene.add_light(key);

    let fill = Light::point(100.0)
        .with_color(kiss3d::color::Color::new(0.8, 0.85, 1.0, 1.0))
        .with_intensity(2.0);
    let mut fill_node = scene.add_light(fill);
    fill_node.set_position(Vec3::new(2.0, 4.0, 3.0));

    let rim = Light::directional(Vec3::new(1.0, 2.0, 2.0))
        .with_color(kiss3d::color::Color::new(1.0, 0.9, 0.7, 1.0))
        .with_intensity(1.5);
    scene.add_light(rim);
}

fn add_light_to_scene(scene: &mut SceneNode3d, l: &LightDescriptor) {
    let col = l
        .color
        .as_ref()
        .map(|c| c.to_color())
        .unwrap_or(kiss3d::color::WHITE);
    match l.light_type.to_lowercase().as_str() {
        "directional" => {
            let dir = l
                .direction
                .map(|d| Vec3::new(d[0], d[1], d[2]))
                .unwrap_or(Vec3::new(-1.0, -1.0, -1.0));
            let light = Light::directional(dir)
                .with_color(col)
                .with_intensity(l.intensity);
            scene.add_light(light);
        }
        _ => {
            let light = Light::point(100.0)
                .with_color(col)
                .with_intensity(l.intensity);
            let mut node = scene.add_light(light);
            if let Some(pos) = l.position {
                node.set_position(Vec3::new(pos[0], pos[1], pos[2]));
            }
        }
    }
}

fn build_cached_object(
    scene: &mut SceneNode3d,
    obj: ObjectDescriptor,
    default_anim: Option<&serde_json::Value>,
    time_seconds: f64,
) -> Result<CachedObject, String> {
    if let Some(ref path_str) = obj.src {
        let p = Path::new(path_str);
        if p.exists() {
            let mut model = scene.add_gltf(p, Vec3::ONE);
            if model.player.clip_count() > 0 {
                let mut played = false;
                if let Some(anim_val) = default_anim {
                    if let Some(idx) = anim_val.as_u64() {
                        model.player.play_index(idx as usize);
                        played = true;
                    } else if let Some(name) = anim_val.as_str() {
                        played = model.player.play(name);
                    }
                }
                if !played {
                    model.player.play_index(0);
                }
            }

            return Ok(CachedObject {
                desc: obj,
                kind: CachedObjectKind::Gltf { model },
            });
        }
    }

    let prim_type = obj
        .obj_type
        .as_deref()
        .or(obj.primitive.as_deref())
        .unwrap_or("cube")
        .to_lowercase();

    #[cfg(test)]
    if prim_type == "test_panic" {
        panic!("simulated 3D render panic for testing");
    }

    let (mut node, is_cube, base_scale) = match prim_type.as_str() {
        "cube" | "box" => {
            let size = obj
                .size
                .as_ref()
                .map(|s| s.evaluate(time_seconds))
                .unwrap_or(Vec3::splat(1.0));
            (scene.add_cube(size.x, size.y, size.z), true, size)
        }
        "sphere" => {
            let radius = obj.radius.unwrap_or(0.5);
            (scene.add_sphere(radius), false, Vec3::splat(radius * 2.0))
        }
        "cylinder" => {
            let radius = obj.radius.unwrap_or(0.5);
            let height = obj.height.unwrap_or(1.0);
            (
                scene.add_cylinder(radius, height),
                false,
                Vec3::new(radius * 2.0, height, radius * 2.0),
            )
        }
        "cone" => {
            let radius = obj.radius.unwrap_or(0.5);
            let height = obj.height.unwrap_or(1.0);
            (
                scene.add_cone(radius, height),
                false,
                Vec3::new(radius * 2.0, height, radius * 2.0),
            )
        }
        _ => (scene.add_cube(1.0, 1.0, 1.0), false, Vec3::ONE),
    };

    if let Some(col) = &obj.color {
        node.set_color(col.to_color());
    }

    Ok(CachedObject {
        desc: obj,
        kind: CachedObjectKind::Primitive {
            node,
            is_cube,
            base_scale,
        },
    })
}

fn update_object_transforms(
    node: &mut SceneNode3d,
    obj: &ObjectDescriptor,
    is_cube: bool,
    base_scale: Vec3,
    time_seconds: f64,
) {
    let pos = obj
        .position
        .as_ref()
        .map(|p| p.evaluate(time_seconds))
        .unwrap_or(Vec3::ZERO);
    node.set_position(pos);

    let q = if let Some(rot) = &obj.rotation {
        let r = rot.evaluate(time_seconds);
        Quat::from_euler(
            EulerRot::XYZ,
            r.x.to_radians(),
            r.y.to_radians(),
            r.z.to_radians(),
        )
    } else {
        Quat::IDENTITY
    };
    node.set_rotation(q);

    let geom_scale = if is_cube {
        obj.size
            .as_ref()
            .map(|sz| sz.evaluate(time_seconds))
            .unwrap_or(base_scale)
    } else {
        base_scale
    };
    let s = if let Some(scale) = &obj.scale {
        geom_scale * scale.evaluate(time_seconds)
    } else {
        geom_scale
    };
    node.set_local_scale(s.x, s.y, s.z);

    if let Some(col) = &obj.color {
        node.set_color(col.to_color());
    }
}
