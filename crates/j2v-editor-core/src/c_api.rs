use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::Path;
use std::ptr;

use crate::session::EditorSession;

#[no_mangle]
pub unsafe extern "C" fn j2v_session_open(path_ptr: *const c_char) -> *mut EditorSession {
    if path_ptr.is_null() {
        return ptr::null_mut();
    }

    let c_str = match CStr::from_ptr(path_ptr).to_str() {
        Ok(s) => s,
        Err(_) => return ptr::null_mut(),
    };

    match EditorSession::open(Path::new(c_str)) {
        Ok(session) => Box::into_raw(Box::new(session)),
        Err(err) => {
            eprintln!("[j2v-editor-core] Failed to open project: {}", err);
            ptr::null_mut()
        }
    }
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
