//! Offscreen 3D rendering pipeline using kiss3d and WGPU.

use crate::scene_desc::{LightDescriptor, LightsParam, ObjectDescriptor, SceneDescriptor};
use glamx::{EulerRot, Quat, Vec3};
use kiss3d::camera::FirstPersonCamera3d;
use kiss3d::light::Light;
use kiss3d::prelude::*;
use kiss3d::window::OffscreenSurface;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

/// Maximum number of active `OffscreenSurface` instances to retain in the pool.
const MAX_CACHED_SURFACES: usize = 4;

struct SurfacePool {
    surfaces: HashMap<(u32, u32), OffscreenSurface>,
    order: VecDeque<(u32, u32)>,
    max_count: usize,
}

impl SurfacePool {
    fn new(max_count: usize) -> Self {
        Self {
            surfaces: HashMap::new(),
            order: VecDeque::new(),
            max_count,
        }
    }

    fn get_or_create(&mut self, width: u32, height: u32) -> Result<&mut OffscreenSurface, String> {
        let key = (width, height);
        if self.surfaces.contains_key(&key) {
            if let Some(pos) = self.order.iter().position(|k| *k == key) {
                self.order.remove(pos);
            }
            self.order.push_back(key);
            return Ok(self.surfaces.get_mut(&key).unwrap());
        }

        while self.surfaces.len() >= self.max_count && !self.order.is_empty() {
            if let Some(oldest) = self.order.pop_front() {
                self.surfaces.remove(&oldest);
            }
        }

        let surface = pollster::block_on(OffscreenSurface::new(width, height));
        self.surfaces.insert(key, surface);
        self.order.push_back(key);
        Ok(self.surfaces.get_mut(&key).unwrap())
    }

    fn clear(&mut self) {
        self.order.clear();
        self.surfaces.clear();
    }
}

enum WorkerCommand {
    Render(RenderJob),
    Clear(Sender<()>),
}

struct RenderJob {
    desc: Arc<SceneDescriptor>,
    time_seconds: f64,
    width: u32,
    height: u32,
    reply: Sender<Result<Vec<u8>, String>>,
}

static WORKER_HANDLE: Mutex<Option<Sender<WorkerCommand>>> = Mutex::new(None);

fn spawn_worker_thread() -> Sender<WorkerCommand> {
    let (tx, rx) = channel::<WorkerCommand>();
    std::thread::Builder::new()
        .name("j2v-3d-gpu-worker".to_string())
        .spawn(move || {
            let mut pool = SurfacePool::new(MAX_CACHED_SURFACES);
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    WorkerCommand::Render(job) => {
                        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            let surf = pool.get_or_create(job.width, job.height)?;
                            render_on_surface(
                                surf,
                                &job.desc,
                                job.time_seconds,
                                job.width,
                                job.height,
                            )
                        }));

                        match res {
                            Ok(render_res) => {
                                let _ = job.reply.send(render_res);
                            }
                            Err(panic_payload) => {
                                let msg =
                                    if let Some(s) = panic_payload.downcast_ref::<&'static str>() {
                                        s.to_string()
                                    } else if let Some(s) = panic_payload.downcast_ref::<String>() {
                                        s.clone()
                                    } else {
                                        "unknown panic in 3D worker".to_string()
                                    };
                                eprintln!("3D render worker caught panic: {}", msg);
                                pool.clear();
                                let _ = job.reply.send(Err(format!("3D worker panicked: {}", msg)));
                            }
                        }
                    }
                    WorkerCommand::Clear(reply) => {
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
        let send_res = worker.send(WorkerCommand::Render(RenderJob {
            desc: Arc::clone(&desc_arc),
            time_seconds,
            width,
            height,
            reply: reply_tx,
        }));

        match send_res {
            Ok(()) => match reply_rx.recv() {
                Ok(render_res) => {
                    let pixels = render_res?;
                    let px_slice = pixels.get(..expected_len).ok_or_else(|| {
                        format!(
                            "Rendered pixel buffer size {} is smaller than expected {}",
                            pixels.len(),
                            expected_len
                        )
                    })?;
                    let out_len = out_rgba.len();
                    let out_slice = out_rgba.get_mut(..expected_len).ok_or_else(|| {
                        format!(
                            "Output buffer size {} is smaller than expected {}",
                            out_len, expected_len
                        )
                    })?;
                    out_slice.copy_from_slice(px_slice);
                    return Ok(());
                }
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

fn render_on_surface(
    surface: &mut OffscreenSurface,
    desc: &SceneDescriptor,
    time_seconds: f64,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let expected_len = (width as usize) * (height as usize) * 4;

    // 2. Clear color / background
    let mut bg = desc
        .background
        .as_ref()
        .map(|c| c.to_color())
        .unwrap_or(kiss3d::color::TRANSPARENT);
    if bg.a > 0.0 && bg.a < 1.0 {
        bg.r *= bg.a;
        bg.g *= bg.a;
        bg.b *= bg.a;
    }
    surface.set_background_color(bg);

    // 3. Camera setup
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
    let mut camera =
        FirstPersonCamera3d::new_with_frustum(fov_rad, cam_desc.near, cam_desc.far, eye, at);

    // 4. Scene graph setup
    let mut scene = SceneNode3d::empty();

    // 5. Lighting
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

    // 6. Objects & Models
    // First check root convenience attributes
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
        add_object_to_scene(
            &mut scene,
            &root_obj,
            desc.animation.as_ref(),
            desc.playback_rate,
            time_seconds,
        )?;
    }

    // Next add child objects
    for obj in &desc.objects {
        add_object_to_scene(
            &mut scene,
            obj,
            desc.animation.as_ref(),
            desc.playback_rate,
            time_seconds,
        )?;
    }

    // 7. Render frame
    pollster::block_on(surface.render_3d(&mut scene, &mut camera));

    // 8. Capture RGBA pixels
    let img = surface.snap_image_rgba();
    let mut raw = img.into_raw();
    if raw.len() < expected_len {
        return Err(format!(
            "Rendered buffer size {} is smaller than required {}",
            raw.len(),
            expected_len
        ));
    }
    if raw.len() > expected_len {
        raw.truncate(expected_len);
    }

    Ok(raw)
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

fn add_object_to_scene(
    scene: &mut SceneNode3d,
    obj: &ObjectDescriptor,
    default_anim: Option<&serde_json::Value>,
    playback_rate: f32,
    time_seconds: f64,
) -> Result<(), String> {
    // If model file is specified (e.g. .glb or .gltf)
    if let Some(ref path_str) = obj.src {
        let p = Path::new(path_str);
        if p.exists() {
            let mut model = scene.add_gltf(p, Vec3::ONE);
            if model.player.clip_count() > 0 {
                // Determine animation clip to play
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

                let anim_time = (time_seconds as f32) * playback_rate;
                model.player.seek(anim_time);
            }

            apply_object_transforms(&mut model.root, obj, time_seconds);
            return Ok(());
        }
    }

    // Otherwise determine primitive shape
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

    let mut node = match prim_type.as_str() {
        "cube" | "box" => {
            let size = obj
                .size
                .as_ref()
                .map(|s| s.evaluate(time_seconds))
                .unwrap_or(Vec3::splat(1.0));
            scene.add_cube(size.x, size.y, size.z)
        }
        "sphere" => {
            let radius = obj.radius.unwrap_or(0.5);
            scene.add_sphere(radius)
        }
        "cylinder" => {
            let radius = obj.radius.unwrap_or(0.5);
            let height = obj.height.unwrap_or(1.0);
            scene.add_cylinder(radius, height)
        }
        "cone" => {
            let radius = obj.radius.unwrap_or(0.5);
            let height = obj.height.unwrap_or(1.0);
            scene.add_cone(radius, height)
        }
        _ => {
            // Default to cube
            scene.add_cube(1.0, 1.0, 1.0)
        }
    };

    apply_object_transforms(&mut node, obj, time_seconds);

    Ok(())
}

fn apply_object_transforms(node: &mut SceneNode3d, obj: &ObjectDescriptor, time_seconds: f64) {
    if let Some(pos) = &obj.position {
        node.set_position(pos.evaluate(time_seconds));
    }

    if let Some(rot) = &obj.rotation {
        let r = rot.evaluate(time_seconds);
        let q = Quat::from_euler(
            EulerRot::XYZ,
            r.x.to_radians(),
            r.y.to_radians(),
            r.z.to_radians(),
        );
        node.set_rotation(q);
    }

    if let Some(scale) = &obj.scale {
        let s = scale.evaluate(time_seconds);
        node.set_local_scale(s.x, s.y, s.z);
    }

    if let Some(col) = &obj.color {
        node.set_color(col.to_color());
    }
}
