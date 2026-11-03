use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::Path;
use std::ptr;

use crate::session::{EditorSession, EditorSessionOptions};

static LAST_ERROR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn set_last_error(msg: String) {
    if let Ok(mut lock) = LAST_ERROR.lock() {
        *lock = Some(msg);
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_last_error() -> *mut c_char {
    let msg = match LAST_ERROR.lock() {
        Ok(guard) => guard.clone().unwrap_or_default(),
        Err(_) => String::new(),
    };
    if msg.is_empty() {
        return ptr::null_mut();
    }
    match CString::new(msg) {
        Ok(c_str) => c_str.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

pub type J2vProgressCallback = unsafe extern "C" fn(
    stage_id: u32,
    progress: f32,
    user_data: *mut std::ffi::c_void,
);

#[no_mangle]
pub unsafe extern "C" fn j2v_session_open_with_options(
    path_ptr: *const c_char,
    options_json_ptr: *const c_char,
    callback: Option<J2vProgressCallback>,
    user_data: *mut std::ffi::c_void,
) -> *mut EditorSession {
    if path_ptr.is_null() {
        return ptr::null_mut();
    }

    let c_str = match CStr::from_ptr(path_ptr).to_str() {
        Ok(s) => s,
        Err(_) => return ptr::null_mut(),
    };

    let options: Option<EditorSessionOptions> = if !options_json_ptr.is_null() {
        if let Ok(opts_str) = CStr::from_ptr(options_json_ptr).to_str() {
            if !opts_str.trim().is_empty() {
                serde_json::from_str(opts_str).ok()
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    let on_progress = |stage_id: u32, p: f32| {
        if let Some(cb) = callback {
            cb(stage_id, p, user_data);
        }
    };

    match EditorSession::open_with_progress_and_options(
        Path::new(c_str),
        options.as_ref(),
        &on_progress,
    ) {
        Ok(session) => Box::into_raw(Box::new(session)),
        Err(err) => {
            eprintln!("[j2v-editor-core] Failed to open project: {}", err);
            set_last_error(err);
            ptr::null_mut()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_open_with_progress(
    path_ptr: *const c_char,
    callback: Option<J2vProgressCallback>,
    user_data: *mut std::ffi::c_void,
) -> *mut EditorSession {
    j2v_session_open_with_options(path_ptr, ptr::null(), callback, user_data)
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_open(path_ptr: *const c_char) -> *mut EditorSession {
    j2v_session_open_with_options(path_ptr, ptr::null(), None, ptr::null_mut())
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_close(session_ptr: *mut EditorSession) {
    if !session_ptr.is_null() {
        drop(Box::from_raw(session_ptr));
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_dimensions(
    session_ptr: *mut EditorSession,
    out_w: *mut u32,
    out_h: *mut u32,
) -> i32 {
    if session_ptr.is_null() || out_w.is_null() || out_h.is_null() {
        return -1;
    }
    let session = &*session_ptr;
    *out_w = session.resolved.width;
    *out_h = session.resolved.height;
    0
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_set_render_scale(session_ptr: *mut EditorSession, scale: f32) -> i32 {
    if session_ptr.is_null() {
        return -1;
    }
    let session = &mut *session_ptr;
    session.set_render_scale(scale);
    0
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_render_scale(session_ptr: *mut EditorSession) -> f32 {
    if session_ptr.is_null() {
        return 1.0;
    }
    let session = &*session_ptr;
    session.get_render_scale()
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_render_dimensions(
    session_ptr: *mut EditorSession,
    out_w: *mut u32,
    out_h: *mut u32,
) -> i32 {
    if session_ptr.is_null() || out_w.is_null() || out_h.is_null() {
        return -1;
    }
    let session = &*session_ptr;
    let (w, h) = session.get_render_dimensions();
    *out_w = w;
    *out_h = h;
    0
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_metadata_json(
    session_ptr: *mut EditorSession,
) -> *mut c_char {
    if session_ptr.is_null() {
        return ptr::null_mut();
    }
    let session = &*session_ptr;
    let meta = session.get_metadata();
    match serde_json::to_string(&meta) {
        Ok(json_str) => match CString::new(json_str) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(_) => ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_frame_info_json(
    session_ptr: *mut EditorSession,
    time: f64,
) -> *mut c_char {
    if session_ptr.is_null() {
        return ptr::null_mut();
    }
    let session = &*session_ptr;
    let info = session.get_frame_info(time);
    match serde_json::to_string(&info) {
        Ok(json_str) => match CString::new(json_str) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(_) => ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_seek(
    session_ptr: *mut EditorSession,
    time: f64,
) -> *mut c_char {
    if session_ptr.is_null() {
        return ptr::null_mut();
    }
    let session = &mut *session_ptr;
    let info = session.seek(time);
    match serde_json::to_string(&info) {
        Ok(json_str) => match CString::new(json_str) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(_) => ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_render_frame_rgba(
    session_ptr: *mut EditorSession,
    time: f64,
    buffer_ptr: *mut u8,
    buffer_len: usize,
    out_render_ms: *mut f64,
) -> i32 {
    if session_ptr.is_null() || buffer_ptr.is_null() {
        return -1;
    }
    let session = &mut *session_ptr;
    let buffer = std::slice::from_raw_parts_mut(buffer_ptr, buffer_len);
    match session.render_frame_rgba(time, buffer) {
        Ok(elapsed_ms) => {
            if !out_render_ms.is_null() {
                *out_render_ms = elapsed_ms;
            }
            0
        }
        Err(err) => {
            eprintln!("[j2v-editor-core] render_frame_rgba error: {}", err);
            -2
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_free_string(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_audio_play(session_ptr: *mut EditorSession, start_sec: f64) -> i32 {
    if session_ptr.is_null() {
        return -1;
    }
    let session = &mut *session_ptr;
    session.audio_play(start_sec);
    0
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_audio_pause(session_ptr: *mut EditorSession) -> i32 {
    if session_ptr.is_null() {
        return -1;
    }
    let session = &mut *session_ptr;
    session.audio_pause();
    0
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_audio_seek(session_ptr: *mut EditorSession, sec: f64) -> i32 {
    if session_ptr.is_null() {
        return -1;
    }
    let session = &mut *session_ptr;
    session.audio_seek(sec);
    0
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_audio_set_volume(session_ptr: *mut EditorSession, volume: f32) -> i32 {
    if session_ptr.is_null() {
        return -1;
    }
    let session = &mut *session_ptr;
    session.audio_set_volume(volume);
    0
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_audio_get_volume(session_ptr: *mut EditorSession) -> f32 {
    if session_ptr.is_null() {
        return 0.0;
    }
    let session = &*session_ptr;
    session.audio_get_volume()
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_audio_has_audio(session_ptr: *mut EditorSession) -> i32 {
    if session_ptr.is_null() {
        return 0;
    }
    let session = &*session_ptr;
    if session.audio_has_audio() { 1 } else { 0 }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_project_timeline_json(
    session_ptr: *mut EditorSession,
) -> *mut c_char {
    if session_ptr.is_null() {
        return ptr::null_mut();
    }
    let session = &*session_ptr;
    let data = session.get_timeline_data();
    match serde_json::to_string(&data) {
        Ok(json_str) => match CString::new(json_str) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(_) => ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_node_bounds_json(
    session_ptr: *mut EditorSession,
    time: f64,
) -> *mut c_char {
    if session_ptr.is_null() {
        return ptr::null_mut();
    }
    let session = &*session_ptr;
    let bounds = session.get_visible_node_bounds(time);
    match serde_json::to_string(&bounds) {
        Ok(json_str) => match CString::new(json_str) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(_) => ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_node_details_json(
    session_ptr: *mut EditorSession,
    node_id_ptr: *const c_char,
    time: f64,
) -> *mut c_char {
    if session_ptr.is_null() || node_id_ptr.is_null() {
        return ptr::null_mut();
    }
    let node_id = match CStr::from_ptr(node_id_ptr).to_str() {
        Ok(s) => s,
        Err(_) => return ptr::null_mut(),
    };
    let session = &*session_ptr;
    if let Some(details) = session.get_node_details(node_id, time) {
        match serde_json::to_string(&details) {
            Ok(json_str) => match CString::new(json_str) {
                Ok(c_str) => c_str.into_raw(),
                Err(_) => ptr::null_mut(),
            },
            Err(_) => ptr::null_mut(),
        }
    } else {
        ptr::null_mut()
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_hit_test(
    session_ptr: *mut EditorSession,
    time: f64,
    x: f32,
    y: f32,
) -> *mut c_char {
    if session_ptr.is_null() {
        return ptr::null_mut();
    }
    let session = &*session_ptr;
    if let Some(node_id) = session.hit_test(time, x, y) {
        match CString::new(node_id) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        }
    } else {
        ptr::null_mut()
    }
}
