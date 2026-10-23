//! J2V 3D Dynamic Extension powered by Kiss3d & WGPU.

pub mod abi;
pub mod renderer;
pub mod scene_desc;

pub use abi::{j2v_3d_render_frame, j2v_3d_version, J2V_3D_ABI_VERSION};
pub use renderer::{clear_thread_surface, render_scene_frame};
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
}
