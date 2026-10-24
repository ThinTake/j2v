//! J2V 3D Dynamic Extension powered by Kiss3d & WGPU.

pub mod abi;
pub mod renderer;
pub mod scene_desc;

pub use abi::{
    j2v_3d_clear_cache, j2v_3d_render_frame, j2v_3d_scene_create, j2v_3d_scene_destroy,
    j2v_3d_scene_render, j2v_3d_version, J2V_3D_ABI_VERSION,
};
pub use renderer::{
    clear_cache, clear_thread_surface, create_scene_from_json, destroy_scene, render_scene_frame,
    render_scene_id_frame,
};
pub use scene_desc::SceneDescriptor;

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;
    use std::sync::{Mutex, MutexGuard};

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn lock_test() -> MutexGuard<'static, ()> {
        TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn test_version() {
        assert_eq!(j2v_3d_version(), J2V_3D_ABI_VERSION);
        assert_eq!(J2V_3D_ABI_VERSION, 2);
    }

    #[test]
    fn test_backends_from_env_handling() {
        let _guard = lock_test();
        use kiss3d::wgpu;
        use kiss3d::window::backends_from_env;

        // Test "all"
        std::env::set_var("WGPU_BACKEND", "all");
        assert_eq!(backends_from_env(), Some(wgpu::Backends::all()));

        // Test empty string falls back to None
        std::env::set_var("WGPU_BACKEND", "");
        assert_eq!(backends_from_env(), None);

        // Test whitespace string falls back to None
        std::env::set_var("WGPU_BACKEND", "   ");
        assert_eq!(backends_from_env(), None);

        // Test single valid backend
        std::env::set_var("WGPU_BACKEND", "dx12");
        assert_eq!(backends_from_env(), Some(wgpu::Backends::DX12));

        // Test comma-separated list
        std::env::set_var("WGPU_BACKEND", "dx12,vulkan");
        assert_eq!(
            backends_from_env(),
            Some(wgpu::Backends::DX12 | wgpu::Backends::VULKAN)
        );

        // Test invalid backend falls back to None
        std::env::set_var("WGPU_BACKEND", "invalid_backend_xyz");
        assert_eq!(backends_from_env(), None);

        // Clean up
        std::env::remove_var("WGPU_BACKEND");
    }

    fn check_gpu_available() -> bool {
        let probe = CString::new(r#"{"background": "transparent"}"#).unwrap();
        let mut px = vec![0u8; 16 * 16 * 4];
        let res = j2v_3d_render_frame(probe.as_ptr(), 0.0, 16, 16, px.as_mut_ptr(), px.len());
        if res != 0 {
            eprintln!(
                "Skipping GPU test: no compatible WGPU adapter available (error {})",
                res
            );
            false
        } else {
            true
        }
    }

    #[test]
    fn test_render_cube_with_transparency() {
        let _guard = lock_test();
        if !check_gpu_available() {
            return;
        }

        let json = r##"{
            "background": "transparent",
            "primitive": "cube",
            "size": [1.0, 1.0, 1.0],
            "color": "#ff0000",
            "camera": {
                "position": [0.0, 1.5, 4.0],
                "lookAt": [0.0, 0.0, 0.0],
                "fov": 45.0
            }
        }"##;

        let width = 64u32;
        let height = 64u32;
        let mut pixels = vec![0u8; (width * height * 4) as usize];

        let c_json = CString::new(json).unwrap();
        let res = j2v_3d_render_frame(
            c_json.as_ptr(),
            0.0,
            width,
            height,
            pixels.as_mut_ptr(),
            pixels.len(),
        );

        assert_eq!(res, 0, "Render frame must succeed");

        // Top-left pixel should be transparent background (alpha = 0)
        let alpha_bg = pixels[3];
        assert_eq!(alpha_bg, 0, "Background corner pixel must be transparent");

        // Center pixel should hit the red cube (alpha = 255)
        let center_idx = ((height / 2 * width + width / 2) * 4) as usize;
        let alpha_center = pixels[center_idx + 3];
        assert_eq!(alpha_center, 255, "Center pixel on cube must be opaque");
    }

    #[test]
    fn test_abi_v2_scene_lifecycle_and_animation() {
        let _guard = lock_test();
        if !check_gpu_available() {
            return;
        }

        let json = r##"{
            "background": "transparent",
            "objects": [
                {
                    "type": "cube",
                    "size": [1.2, 1.2, 1.2],
                    "color": "#00aaff",
                    "position": ["time * 1.5", 0.0, 0.0],
                    "rotation": ["time * 45.0", "time * 90.0", 0.0]
                }
            ],
            "camera": {
                "position": [0.0, 1.0, 4.0],
                "lookAt": [0.0, 0.0, 0.0]
            }
        }"##;
        let c_json = CString::new(json).unwrap();
        let id = j2v_3d_scene_create(c_json.as_ptr());
        assert!(id > 0, "Scene create must return non-zero handle");

        let w = 48u32;
        let h = 48u32;
        let mut px_t0_a = vec![0u8; (w * h * 4) as usize];
        let mut px_t0_b = vec![0u8; (w * h * 4) as usize];
        let mut px_t1 = vec![0u8; (w * h * 4) as usize];

        assert_eq!(
            j2v_3d_scene_render(id, 0.0, w, h, px_t0_a.as_mut_ptr(), px_t0_a.len()),
            0
        );
        assert_eq!(
            j2v_3d_scene_render(id, 1.0, w, h, px_t1.as_mut_ptr(), px_t1.len()),
            0
        );
        assert_eq!(
            j2v_3d_scene_render(id, 0.0, w, h, px_t0_b.as_mut_ptr(), px_t0_b.len()),
            0
        );

        assert_eq!(
            px_t0_a, px_t0_b,
            "Cached scene re-rendered at t=0.0 must be pixel-identical"
        );
        assert_ne!(
            px_t0_a, px_t1,
            "Animated transform at t=1.0 must produce different pixels than t=0.0"
        );

        assert_eq!(j2v_3d_scene_destroy(id), 0);
        // Rendering a destroyed scene must return -5 (unknown scene id)
        assert_eq!(
            j2v_3d_scene_render(id, 0.0, w, h, px_t0_a.as_mut_ptr(), px_t0_a.len()),
            -5
        );

        // Verify primitive geometry size and scale compose (geom_scale * scale)
        let json_base = CString::new(
            r##"{"background":"transparent","primitive":"cube","size":[2.0,2.0,2.0],"scale":0.5,"color":"#ff0000"}"##,
        )
        .unwrap();
        let json_unit = CString::new(
            r##"{"background":"transparent","primitive":"cube","size":[1.0,1.0,1.0],"scale":1.0,"color":"#ff0000"}"##,
        )
        .unwrap();
        let mut px_composed = vec![0u8; (w * h * 4) as usize];
        let mut px_unit = vec![0u8; (w * h * 4) as usize];
        assert_eq!(
            j2v_3d_render_frame(
                json_base.as_ptr(),
                0.0,
                w,
                h,
                px_composed.as_mut_ptr(),
                px_composed.len()
            ),
            0
        );
        assert_eq!(
            j2v_3d_render_frame(
                json_unit.as_ptr(),
                0.0,
                w,
                h,
                px_unit.as_mut_ptr(),
                px_unit.len()
            ),
            0
        );
        assert_eq!(
            px_composed, px_unit,
            "Cube with size=2.0 and scale=0.5 must compose to match size=1.0 and scale=1.0"
        );
    }

    #[test]
    fn test_surface_pool_lru_eviction() {
        let _guard = lock_test();
        if !check_gpu_available() {
            return;
        }

        let json = r##"{
            "background": "transparent",
            "primitive": "cube",
            "size": [1.0, 1.0, 1.0],
            "color": "#00ff00"
        }"##;
        let c_json = CString::new(json).unwrap();

        let sizes = [(32u32, 32u32), (34, 34), (36, 36), (38, 38), (40, 40)];

        for &(w, h) in &sizes {
            let mut px = vec![0u8; (w * h * 4) as usize];
            assert_eq!(
                j2v_3d_render_frame(c_json.as_ptr(), 0.0, w, h, px.as_mut_ptr(), px.len()),
                0,
                "Render at size {}x{} must succeed",
                w,
                h
            );
        }

        let mut px_cached = vec![0u8; 34 * 34 * 4];
        assert_eq!(
            j2v_3d_render_frame(
                c_json.as_ptr(),
                0.0,
                34,
                34,
                px_cached.as_mut_ptr(),
                px_cached.len()
            ),
            0,
            "Render hitting cache must succeed"
        );

        let mut px_evicted = vec![0u8; 32 * 32 * 4];
        assert_eq!(
            j2v_3d_render_frame(
                c_json.as_ptr(),
                0.0,
                32,
                32,
                px_evicted.as_mut_ptr(),
                px_evicted.len()
            ),
            0,
            "Render after resize must succeed"
        );

        // Synchronous clear cache teardown
        assert_eq!(j2v_3d_clear_cache(), 0);

        // Subsequent render succeeds after clear
        assert_eq!(
            j2v_3d_render_frame(
                c_json.as_ptr(),
                0.0,
                32,
                32,
                px_evicted.as_mut_ptr(),
                px_evicted.len()
            ),
            0,
            "Render after cache clear must succeed"
        );
    }

    #[test]
    fn test_semi_transparent_material() {
        let _guard = lock_test();
        if !check_gpu_available() {
            return;
        }

        let json = r##"{
            "background": "transparent",
            "objects": [
                {
                    "type": "cube",
                    "size": [1.2, 1.2, 1.2],
                    "color": [1.0, 0.0, 0.0, 0.5]
                }
            ],
            "camera": {
                "position": [0.0, 0.0, 3.0],
                "lookAt": [0.0, 0.0, 0.0]
            }
        }"##;
        let c_json = CString::new(json).unwrap();
        let w = 48u32;
        let h = 48u32;
        let mut px = vec![0u8; (w * h * 4) as usize];

        assert_eq!(
            j2v_3d_render_frame(c_json.as_ptr(), 0.0, w, h, px.as_mut_ptr(), px.len()),
            0
        );

        // Center pixel should be semi-transparent red (alpha ~ 128)
        let center_idx = ((h / 2 * w + w / 2) * 4) as usize;
        let r = px[center_idx];
        let center_a = px[center_idx + 3];
        assert!(
            center_a >= 100 && center_a <= 155,
            "Alpha must be semi-transparent (~128), got: {center_a}"
        );
        assert!(r > 0, "Red channel must be present: r={r}");
    }

    #[test]
    fn test_semi_transparent_background_premul() {
        let _guard = lock_test();
        if !check_gpu_available() {
            return;
        }

        // Background with 50% opacity: [0.2, 0.4, 0.8, 0.5]
        let json = r##"{
            "background": [0.2, 0.4, 0.8, 0.5]
        }"##;
        let c_json = CString::new(json).unwrap();
        let w = 32u32;
        let h = 32u32;
        let mut px = vec![0u8; (w * h * 4) as usize];

        assert_eq!(
            j2v_3d_render_frame(c_json.as_ptr(), 0.0, w, h, px.as_mut_ptr(), px.len()),
            0
        );

        // Check corner pixel (0, 0)
        let (r, g, b, a) = (px[0], px[1], px[2], px[3]);
        assert!(
            a >= 115 && a <= 140,
            "Background alpha must be ~128 (50%), got: {a}"
        );
        assert!(
            r > 0 && g > 0 && b > 0,
            "Color channels must be present: r={r}, g={g}, b={b}"
        );
    }

    #[test]
    fn test_worker_panic_recovery_and_respawn() {
        let _guard = lock_test();
        if !check_gpu_available() {
            return;
        }

        // 1. Worker panic recovery: trigger panic inside worker thread
        let panic_json = CString::new(r#"{"primitive": "test_panic"}"#).unwrap();
        let mut px = vec![0u8; 32 * 32 * 4];
        let panic_res =
            j2v_3d_render_frame(panic_json.as_ptr(), 0.0, 32, 32, px.as_mut_ptr(), px.len());
        assert_eq!(
            panic_res, -4,
            "Panic inside worker must return error code -4"
        );

        // 2. Worker remains healthy: subsequent valid render succeeds
        let valid_json = CString::new(r#"{"primitive": "cube"}"#).unwrap();
        let valid_res =
            j2v_3d_render_frame(valid_json.as_ptr(), 0.0, 32, 32, px.as_mut_ptr(), px.len());
        assert_eq!(
            valid_res, 0,
            "Worker must remain healthy after catching panic"
        );

        // 3. Worker respawn: sever the worker handle to simulate thread disconnect
        crate::renderer::test_invalidate_worker();

        // 4. Next render automatically respawns a fresh worker thread and succeeds
        let respawn_res =
            j2v_3d_render_frame(valid_json.as_ptr(), 0.0, 32, 32, px.as_mut_ptr(), px.len());
        assert_eq!(
            respawn_res, 0,
            "System must auto-respawn worker on disconnect and succeed"
        );
    }
}
