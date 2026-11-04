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
pub unsafe extern "C" fn j2v_session_audio_scrub(session_ptr: *mut EditorSession, sec: f64) -> i32 {
    if session_ptr.is_null() {
        return -1;
    }
    let session = &mut *session_ptr;
    session.audio_scrub(sec);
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

#[no_mangle]
pub unsafe extern "C" fn j2v_session_apply_patch(
    session_ptr: *mut EditorSession,
    patch_json_ptr: *const c_char,
    description_ptr: *const c_char,
) -> i32 {
    if session_ptr.is_null() || patch_json_ptr.is_null() {
        return -1;
    }
    let patch_json = match CStr::from_ptr(patch_json_ptr).to_str() {
        Ok(s) => s,
        Err(_) => return -1,
    };
    let description = if !description_ptr.is_null() {
        CStr::from_ptr(description_ptr).to_str().unwrap_or("Edit")
    } else {
        "Edit"
    };

    let session = &mut *session_ptr;
    match session.apply_patch(patch_json, description) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("[j2v-editor-core] Apply patch failed: {}", err);
            set_last_error(err);
            -1
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_undo(session_ptr: *mut EditorSession) -> i32 {
    if session_ptr.is_null() {
        return -1;
    }
    let session = &mut *session_ptr;
    match session.undo() {
        Ok(true) => 1,
        Ok(false) => 0,
        Err(err) => {
            eprintln!("[j2v-editor-core] Undo failed: {}", err);
            set_last_error(err);
            -1
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_redo(session_ptr: *mut EditorSession) -> i32 {
    if session_ptr.is_null() {
        return -1;
    }
    let session = &mut *session_ptr;
    match session.redo() {
        Ok(true) => 1,
        Ok(false) => 0,
        Err(err) => {
            eprintln!("[j2v-editor-core] Redo failed: {}", err);
            set_last_error(err);
            -1
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_can_undo(session_ptr: *mut EditorSession) -> i32 {
    if session_ptr.is_null() {
        return 0;
    }
    let session = &*session_ptr;
    if session.can_undo() { 1 } else { 0 }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_can_redo(session_ptr: *mut EditorSession) -> i32 {
    if session_ptr.is_null() {
        return 0;
    }
    let session = &*session_ptr;
    if session.can_redo() { 1 } else { 0 }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_undo_description(session_ptr: *mut EditorSession) -> *mut c_char {
    if session_ptr.is_null() {
        return ptr::null_mut();
    }
    let session = &*session_ptr;
    if let Some(desc) = session.get_undo_description() {
        match CString::new(desc) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        }
    } else {
        ptr::null_mut()
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_redo_description(session_ptr: *mut EditorSession) -> *mut c_char {
    if session_ptr.is_null() {
        return ptr::null_mut();
    }
    let session = &*session_ptr;
    if let Some(desc) = session.get_redo_description() {
        match CString::new(desc) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        }
    } else {
        ptr::null_mut()
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_node_json_pointer(
    session_ptr: *mut EditorSession,
    node_id_ptr: *const c_char,
) -> *mut c_char {
    if session_ptr.is_null() || node_id_ptr.is_null() {
        return ptr::null_mut();
    }
    let node_id = match CStr::from_ptr(node_id_ptr).to_str() {
        Ok(s) => s,
        Err(_) => return ptr::null_mut(),
    };
    let session = &*session_ptr;
    if let Some(pointer) = session.get_node_json_pointer(node_id) {
        match CString::new(pointer) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        }
    } else {
        ptr::null_mut()
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_project_json(session_ptr: *mut EditorSession) -> *mut c_char {
    if session_ptr.is_null() {
        return ptr::null_mut();
    }
    let session = &*session_ptr;
    let json = session.get_project_json();
    match CString::new(json) {
        Ok(c_str) => c_str.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_split_node(
    session_ptr: *mut EditorSession,
    node_id_or_ptr: *const c_char,
    split_time: f64,
    is_global: bool,
) -> i32 {
    if session_ptr.is_null() || node_id_or_ptr.is_null() {
        return -1;
    }
    let target = match CStr::from_ptr(node_id_or_ptr).to_str() {
        Ok(s) => s,
        Err(_) => return -1,
    };
    let session = &mut *session_ptr;
    match session.split_node(target, split_time, is_global) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("[j2v-editor-core] Split node failed: {}", err);
            set_last_error(err);
            -1
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_save_project(session_ptr: *mut EditorSession) -> i32 {
    if session_ptr.is_null() {
        return -1;
    }
    let session = &*session_ptr;
    match session.save_project() {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("[j2v-editor-core] Save project failed: {}", err);
            set_last_error(err);
            -1
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_assets(session_ptr: *mut EditorSession) -> *mut c_char {
    if session_ptr.is_null() {
        return ptr::null_mut();
    }
    let session = &*session_ptr;
    let assets = session.get_project_assets();
    match serde_json::to_string(&assets) {
        Ok(json) => match CString::new(json) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(_) => ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_templates(session_ptr: *mut EditorSession) -> *mut c_char {
    if session_ptr.is_null() {
        return ptr::null_mut();
    }
    let session = &*session_ptr;
    let templates = session.get_project_templates();
    match serde_json::to_string(&templates) {
        Ok(json) => match CString::new(json) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(_) => ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_import_asset(
    session_ptr: *mut EditorSession,
    src_path_ptr: *const c_char,
    subfolder_ptr: *const c_char,
) -> *mut c_char {
    if session_ptr.is_null() || src_path_ptr.is_null() {
        return ptr::null_mut();
    }
    let src_str = match CStr::from_ptr(src_path_ptr).to_str() {
        Ok(s) => s,
        Err(_) => return ptr::null_mut(),
    };
    let subfolder = if !subfolder_ptr.is_null() {
        CStr::from_ptr(subfolder_ptr).to_str().ok()
    } else {
        None
    };

    let session = &*session_ptr;
    match session.import_asset(Path::new(src_str), subfolder) {
        Ok(info) => match serde_json::to_string(&info) {
            Ok(json) => match CString::new(json) {
                Ok(c_str) => c_str.into_raw(),
                Err(_) => ptr::null_mut(),
            },
            Err(_) => ptr::null_mut(),
        },
        Err(err) => {
            eprintln!("[j2v-editor-core] Import asset failed: {}", err);
            set_last_error(err);
            ptr::null_mut()
        }
    }
}

// --- PHASE 6 C-FFI: BUNDLE, SPLIT, CODE SYNC & VIDEO RENDERING ---

pub struct J2vCancelHandle {
    pub flag: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[no_mangle]
pub unsafe extern "C" fn j2v_cancel_handle_new() -> *mut J2vCancelHandle {
    Box::into_raw(Box::new(J2vCancelHandle {
        flag: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn j2v_cancel_handle_cancel(handle_ptr: *mut J2vCancelHandle) {
    if !handle_ptr.is_null() {
        (*handle_ptr)
            .flag
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_cancel_handle_free(handle_ptr: *mut J2vCancelHandle) {
    if !handle_ptr.is_null() {
        drop(Box::from_raw(handle_ptr));
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_export_json(
    session_ptr: *mut EditorSession,
    out_path_ptr: *const c_char,
) -> *mut c_char {
    if session_ptr.is_null() {
        return ptr::null_mut();
    }
    let session = &*session_ptr;
    let out_path = if !out_path_ptr.is_null() {
        CStr::from_ptr(out_path_ptr).to_str().ok().map(Path::new)
    } else {
        None
    };

    match session.export_project_json(out_path) {
        Ok(json) => match CString::new(json) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(err) => {
            eprintln!("[j2v-editor-core] Export JSON failed: {}", err);
            set_last_error(err);
            ptr::null_mut()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_bundle_project(
    session_ptr: *mut EditorSession,
    out_path_ptr: *const c_char,
) -> *mut c_char {
    if session_ptr.is_null() || out_path_ptr.is_null() {
        return ptr::null_mut();
    }
    let out_path_str = match CStr::from_ptr(out_path_ptr).to_str() {
        Ok(s) => s,
        Err(_) => return ptr::null_mut(),
    };

    let session = &*session_ptr;
    match session.bundle_project(Path::new(out_path_str)) {
        Ok(msg) => match CString::new(msg) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(err) => {
            eprintln!("[j2v-editor-core] Bundle failed: {}", err);
            set_last_error(err);
            ptr::null_mut()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_split_project(
    session_ptr: *mut EditorSession,
    scenes_folder_ptr: *const c_char,
    out_project_path_ptr: *const c_char,
) -> i32 {
    if session_ptr.is_null() || scenes_folder_ptr.is_null() || out_project_path_ptr.is_null() {
        return -1;
    }
    let scenes_folder = match CStr::from_ptr(scenes_folder_ptr).to_str() {
        Ok(s) => s,
        Err(_) => return -1,
    };
    let out_project_path = match CStr::from_ptr(out_project_path_ptr).to_str() {
        Ok(s) => s,
        Err(_) => return -1,
    };

    let session = &mut *session_ptr;
    match session.split_project(scenes_folder, Path::new(out_project_path)) {
        Ok(count) => count as i32,
        Err(err) => {
            eprintln!("[j2v-editor-core] Split project failed: {}", err);
            set_last_error(err);
            -1
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_validate_json(raw_json_ptr: *const c_char) -> *mut c_char {
    if raw_json_ptr.is_null() {
        return ptr::null_mut();
    }
    let raw_json = match CStr::from_ptr(raw_json_ptr).to_str() {
        Ok(s) => s,
        Err(_) => return ptr::null_mut(),
    };

    let report = EditorSession::validate_json(raw_json);
    match CString::new(report) {
        Ok(c_str) => c_str.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_apply_raw_json(
    session_ptr: *mut EditorSession,
    raw_json_ptr: *const c_char,
    desc_ptr: *const c_char,
) -> bool {
    if session_ptr.is_null() || raw_json_ptr.is_null() {
        return false;
    }
    let raw_json = match CStr::from_ptr(raw_json_ptr).to_str() {
        Ok(s) => s,
        Err(_) => return false,
    };
    let desc = if !desc_ptr.is_null() {
        CStr::from_ptr(desc_ptr).to_str().unwrap_or("Edit JSON")
    } else {
        "Edit JSON"
    };

    let session = &mut *session_ptr;
    match session.apply_raw_json(raw_json, desc) {
        Ok(()) => true,
        Err(err) => {
            eprintln!("[j2v-editor-core] Apply raw JSON failed: {}", err);
            set_last_error(err);
            false
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn j2v_session_get_raw_json(session_ptr: *mut EditorSession) -> *mut c_char {
    if session_ptr.is_null() {
        return ptr::null_mut();
    }
    let session = &*session_ptr;
    match session.get_raw_json() {
        Ok(json) => match CString::new(json) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(err) => {
            set_last_error(err);
            ptr::null_mut()
        }
    }
}

pub type J2vRenderProgressCallback = unsafe extern "C" fn(
    current_frame: u64,
    total_frames: u64,
    percent: f64,
    fps: f64,
    eta_seconds: f64,
    active_scene: *const c_char,
    user_data: *mut std::ffi::c_void,
);

#[no_mangle]
pub unsafe extern "C" fn j2v_session_render_video(
    session_ptr: *mut EditorSession,
    config_json_ptr: *const c_char,
    progress_cb: Option<J2vRenderProgressCallback>,
    user_data: *mut std::ffi::c_void,
    cancel_handle_ptr: *mut J2vCancelHandle,
) -> *mut c_char {
    if session_ptr.is_null() || config_json_ptr.is_null() {
        return ptr::null_mut();
    }
    let config_str = match CStr::from_ptr(config_json_ptr).to_str() {
        Ok(s) => s,
        Err(_) => return ptr::null_mut(),
    };

    let config: crate::session::RenderJobConfig = match serde_json::from_str(config_str) {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("Invalid render config JSON: {}", e);
            set_last_error(msg);
            return ptr::null_mut();
        }
    };

    let cancel_flag = if !cancel_handle_ptr.is_null() {
        (*cancel_handle_ptr).flag.clone()
    } else {
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false))
    };

    let session = &*session_ptr;

    let user_data_addr = user_data as usize;

    let on_progress = move |p: crate::session::RenderProgressEvent| {
        if let Some(cb) = progress_cb {
            let scene_cstr = CString::new(p.active_scene).unwrap_or_default();
            unsafe {
                cb(
                    p.current_frame,
                    p.total_frames,
                    p.percent,
                    p.fps,
                    p.eta_seconds,
                    scene_cstr.as_ptr(),
                    user_data_addr as *mut std::ffi::c_void,
                );
            }
        }
    };

    match session.render_video(config, on_progress, cancel_flag) {
        Ok(msg) => match CString::new(msg) {
            Ok(c_str) => c_str.into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(err) => {
            eprintln!("[j2v-editor-core] Video render failed: {}", err);
            set_last_error(err);
            ptr::null_mut()
        }
    }
}
