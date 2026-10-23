//! C-ABI exports for dynamic library extension (`cdylib`).

use crate::renderer::render_scene_frame;
use crate::scene_desc::SceneDescriptor;
use std::ffi::CStr;
use std::os::raw::c_char;

/// ABI Version constant for compatibility verification.
pub const J2V_3D_ABI_VERSION: u32 = 1;

/// Returns the C-ABI version of this 3D extension.
#[no_mangle]
pub extern "C" fn j2v_3d_version() -> u32 {
    J2V_3D_ABI_VERSION
}

/// Renders a 3D scene descriptor (JSON string) at timestamp `time_seconds`
/// into an output RGBA8 pixel buffer (`width * height * 4` bytes).
///
/// # Return values
/// - `0`: Success
/// - `-1`: Null pointer provided
/// - `-2`: Invalid UTF-8 or JSON parse error
/// - `-3`: Output buffer too small
/// - `-4`: Internal rendering error
#[no_mangle]
pub extern "C" fn j2v_3d_render_frame(
    descriptor_json: *const c_char,
    time_seconds: f64,
    width: u32,
    height: u32,
    out_rgba_pixels: *mut u8,
    out_rgba_len: usize,
) -> i32 {
    if descriptor_json.is_null() || out_rgba_pixels.is_null() {
        return -1;
    }

    let expected_len = (width as usize) * (height as usize) * 4;
    if out_rgba_len < expected_len {
        return -3;
    }

    let json_str = match unsafe { CStr::from_ptr(descriptor_json) }.to_str() {
        Ok(s) => s,
        Err(_) => return -2,
    };

    let desc: SceneDescriptor = match serde_json::from_str(json_str) {
        Ok(d) => d,
        Err(err) => {
            eprintln!("j2v-3d: Failed to parse 3D scene descriptor JSON: {}", err);
            return -2;
        }
    };

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let buffer = unsafe { std::slice::from_raw_parts_mut(out_rgba_pixels, out_rgba_len) };
        render_scene_frame(&desc, time_seconds, width, height, buffer)
    }));

    match result {
        Ok(Ok(())) => 0,
        Ok(Err(err)) => {
            eprintln!("j2v-3d: Rendering error: {}", err);
            -4
        }
        Err(payload) => {
            eprintln!(
                "j2v-3d: Panic caught during 3D frame rendering: {:?}",
                payload
            );
            -4
        }
    }
}

/// Explicitly clears all cached offscreen GPU surfaces and resource caches.
///
/// # Return values
/// - `0`: Success
/// - `-1`: Internal error during cache clear
#[no_mangle]
pub extern "C" fn j2v_3d_clear_cache() -> i32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(crate::renderer::clear_cache)) {
        Ok(Ok(())) => 0,
        Ok(Err(err)) => {
            eprintln!("j2v-3d: clear_cache error: {}", err);
            -1
        }
        Err(payload) => {
            eprintln!("j2v-3d: Panic caught during clear_cache: {:?}", payload);
            -1
        }
    }
}
