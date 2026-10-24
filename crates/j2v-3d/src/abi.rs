//! C-ABI exports for dynamic library extension (`cdylib`).

use crate::renderer::{
    clear_cache, create_scene_from_json, destroy_scene, render_scene_frame, render_scene_id_frame,
};
use crate::scene_desc::SceneDescriptor;
use std::ffi::CStr;
use std::os::raw::c_char;

/// ABI Version constant for compatibility verification.
/// Version 2 adds explicit scene handle lifecycle functions (`j2v_3d_scene_create`,
/// `j2v_3d_scene_render`, `j2v_3d_scene_destroy`) while retaining all v1 symbols.
pub const J2V_3D_ABI_VERSION: u32 = 2;

/// Returns the C-ABI version of this 3D extension.
#[no_mangle]
pub extern "C" fn j2v_3d_version() -> u32 {
    J2V_3D_ABI_VERSION
}

/// Parses a 3D scene descriptor JSON string and creates a cached scene on the
/// GPU worker thread.
///
/// # Return values
/// - `> 0`: Valid scene handle ID
/// - `0`: Null pointer, invalid UTF-8/JSON, or worker error
#[no_mangle]
pub extern "C" fn j2v_3d_scene_create(descriptor_json: *const c_char) -> u64 {
    if descriptor_json.is_null() {
        return 0;
    }

    let json_str = match unsafe { CStr::from_ptr(descriptor_json) }.to_str() {
        Ok(s) => s,
        Err(_) => return 0,
    };

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        create_scene_from_json(json_str)
    }));

    match result {
        Ok(Ok(id)) => id,
        Ok(Err(err)) => {
            eprintln!("j2v-3d: scene_create error: {}", err);
            0
        }
        Err(payload) => {
            eprintln!("j2v-3d: Panic caught during scene_create: {:?}", payload);
            0
        }
    }
}

/// Renders a previously created scene handle (`scene_id`) at timestamp `time_seconds`
/// directly into an output RGBA8 pixel buffer (`width * height * 4` bytes).
///
/// # Return values
/// - `0`: Success
/// - `-1`: Null pointer provided
/// - `-3`: Output buffer too small
/// - `-4`: Internal rendering error
/// - `-5`: Unknown scene handle ID
#[no_mangle]
pub extern "C" fn j2v_3d_scene_render(
    scene_id: u64,
    time_seconds: f64,
    width: u32,
    height: u32,
    out_rgba_pixels: *mut u8,
    out_rgba_len: usize,
) -> i32 {
    if out_rgba_pixels.is_null() {
        return -1;
    }
    if scene_id == 0 {
        return -5;
    }

    let expected_len = (width as usize) * (height as usize) * 4;
    if out_rgba_len < expected_len {
        return -3;
    }

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let buffer = unsafe { std::slice::from_raw_parts_mut(out_rgba_pixels, out_rgba_len) };
        render_scene_id_frame(scene_id, time_seconds, width, height, buffer)
    }));

    match result {
        Ok(Ok(())) => 0,
        Ok(Err(err)) => {
            if err.starts_with("Unknown scene_id:") {
                -5
            } else {
                eprintln!("j2v-3d: scene_render error: {}", err);
                -4
            }
        }
        Err(payload) => {
            eprintln!(
                "j2v-3d: Panic caught during 3D scene_render: {:?}",
                payload
            );
            -4
        }
    }
}

/// Destroys a previously created scene handle (`scene_id`) on the GPU worker.
///
/// # Return values
/// - `0`: Success
/// - `-4`: Worker error
/// - `-5`: Unknown scene handle ID
#[no_mangle]
pub extern "C" fn j2v_3d_scene_destroy(scene_id: u64) -> i32 {
    if scene_id == 0 {
        return -5;
    }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| destroy_scene(scene_id))) {
        Ok(Ok(true)) => 0,
        Ok(Ok(false)) => -5,
        Ok(Err(err)) => {
            eprintln!("j2v-3d: scene_destroy error: {}", err);
            -4
        }
        Err(payload) => {
            eprintln!("j2v-3d: Panic caught during scene_destroy: {:?}", payload);
            -4
        }
    }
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
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(clear_cache)) {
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
