//! J2V 3D Dynamic Extension powered by Kiss3d & WGPU.

pub mod abi;
pub mod renderer;
pub mod scene_desc;

pub use abi::{j2v_3d_clear_cache, j2v_3d_render_frame, j2v_3d_version, J2V_3D_ABI_VERSION};
pub use renderer::{clear_cache, clear_thread_surface, render_scene_frame};
pub use scene_desc::SceneDescriptor;

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn test_version() {
        assert_eq!(j2v_3d_version(), J2V_3D_ABI_VERSION);
    }

    #[test]
    fn test_render_cube_with_transparency() {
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

        let width = 200u32;
        let height = 150u32;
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
        clear_thread_surface();
    }

    #[test]
    fn test_animated_multi_object_scene() {
        let json = r##"{
            "camera": {
                "position": [0.0, 3.0, 5.0],
                "lookAt": [0.0, 0.0, 0.0]
            },
            "objects": [
                {
                    "type": "sphere",
                    "radius": 0.8,
                    "position": ["cos(time) * 2.0", 0.0, "sin(time) * 2.0"],
                    "color": "#38bdf8"
                },
                {
                    "type": "cube",
                    "size": [0.5, 0.5, 0.5],
                    "rotation": [0.0, "time * 45", 0.0],
                    "color": "#f43f5e"
                }
            ]
        }"##;

        let width = 100u32;
        let height = 100u32;
        let mut pixels = vec![0u8; (width * height * 4) as usize];

        let c_json = CString::new(json).unwrap();
        let res = j2v_3d_render_frame(
            c_json.as_ptr(),
            1.5,
            width,
            height,
            pixels.as_mut_ptr(),
            pixels.len(),
        );

        assert_eq!(res, 0, "Render frame with animated objects must succeed");
        clear_thread_surface();
    }

    #[test]
    fn test_surface_pool_multi_size_and_clear() {
        let json = r##"{
            "background": "transparent",
            "primitive": "cube",
            "size": [1.0, 1.0, 1.0],
            "color": "#00ff00"
        }"##;
        let c_json = CString::new(json).unwrap();

        let w1 = 120u32;
        let h1 = 80u32;
        let mut px1 = vec![0u8; (w1 * h1 * 4) as usize];

        let w2 = 200u32;
        let h2 = 150u32;
        let mut px2 = vec![0u8; (w2 * h2 * 4) as usize];

        // 1. Render size 1
        assert_eq!(
            j2v_3d_render_frame(c_json.as_ptr(), 0.0, w1, h1, px1.as_mut_ptr(), px1.len()),
            0
        );

        // 2. Render size 2
        assert_eq!(
            j2v_3d_render_frame(c_json.as_ptr(), 0.0, w2, h2, px2.as_mut_ptr(), px2.len()),
            0
        );

        // 3. Render size 1 again (should reuse pooled surface without reallocation)
        assert_eq!(
            j2v_3d_render_frame(c_json.as_ptr(), 0.0, w1, h1, px1.as_mut_ptr(), px1.len()),
            0
        );

        // 4. Synchronous clear cache
        assert_eq!(j2v_3d_clear_cache(), 0);

        // 5. Subsequent render succeeds after clear
        assert_eq!(
            j2v_3d_render_frame(c_json.as_ptr(), 0.0, w1, h1, px1.as_mut_ptr(), px1.len()),
            0
        );
        clear_cache().unwrap();
    }

    #[test]
    fn test_semi_transparent_material() {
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
        let w = 80u32;
        let h = 80u32;
        let mut px = vec![0u8; (w * h * 4) as usize];

        assert_eq!(
            j2v_3d_render_frame(c_json.as_ptr(), 0.0, w, h, px.as_mut_ptr(), px.len()),
            0
        );

        // Center pixel should be semi-transparent red (alpha > 0 and alpha < 255)
        let center_idx = ((h / 2 * w + w / 2) * 4) as usize;
        let r = px[center_idx];
        let center_a = px[center_idx + 3];
        assert!(
            center_a >= 100 && center_a <= 155,
            "Alpha must be semi-transparent (~128), got: {center_a}"
        );
        assert!(r > 0, "Red channel must be present: r={r}");
        clear_cache().unwrap();
    }

    #[test]
    fn test_worker_resilience_to_errors() {
        // Invalid JSON descriptor
        let bad_json = CString::new("{ invalid json").unwrap();
        let mut px = vec![0u8; 100 * 100 * 4];
        let res = j2v_3d_render_frame(bad_json.as_ptr(), 0.0, 100, 100, px.as_mut_ptr(), px.len());
        assert_eq!(res, -2); // Parse error

        // Subsequent valid frame must still render properly (worker is unharmed)
        let good_json = CString::new(r#"{"primitive": "cube"}"#).unwrap();
        let res2 =
            j2v_3d_render_frame(good_json.as_ptr(), 0.0, 100, 100, px.as_mut_ptr(), px.len());
        assert_eq!(res2, 0);
        clear_cache().unwrap();
    }
}
