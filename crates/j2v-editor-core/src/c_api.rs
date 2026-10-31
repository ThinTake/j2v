use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::Path;
use std::ptr;

use crate::session::EditorSession;

pub type J2vProgressCallback = unsafe extern "C" fn(
    message: *const c_char,
    progress: f32,
    user_data: *mut std::ffi::c_void,
);

#[no_mangle]
pub unsafe extern "C" fn j2v_session_open_with_progress(
    path_ptr: *const c_char,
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

    let on_progress = |msg: &str, p: f32| {
        if let Some(cb) = callback {
            if let Ok(c_msg) = CString::new(msg) {
                cb(c_msg.as_ptr(), p, user_data);
            }
        }
    };

    match EditorSession::open_with_progress(Path::new(c_str), &on_progress) {
        Ok(session) => Box::into_raw(Box::new(session)),
        Err(err) => {
            eprintln!("[j2v-editor-core] Failed to open project: {}", err);
            ptr::null_mut()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_open(path_ptr: *const c_char) -> *mut EditorSession {
    j2v_session_open_with_progress(path_ptr, None, ptr::null_mut())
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
            Ok(c_string) => c_string.into_raw(),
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
            Ok(c_string) => c_string.into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(_) => ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_free_string(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_render_frame_rgba(
    session_ptr: *mut EditorSession,
    time: f64,
    out_buffer: *mut u8,
    buffer_len: usize,
    out_render_ms: *mut f64,
) -> i32 {
    if session_ptr.is_null() || out_buffer.is_null() {
        return -1;
    }
    let session = &mut *session_ptr;
    let slice = std::slice::from_raw_parts_mut(out_buffer, buffer_len);

    match session.render_frame_rgba(time, slice) {
        Ok(ms) => {
            if !out_render_ms.is_null() {
                *out_render_ms = ms;
            }
            0
        }
        Err(err) => {
            eprintln!("[j2v-editor-core] Render error: {}", err);
            -1
        }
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
