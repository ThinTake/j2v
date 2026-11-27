use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::catch_unwind;
use std::ptr;

use crate::compiler::compile_to_display_list;
use crate::fonts::font_bytes;

pub const J2V_MATH_ABI_VERSION: u32 = 2;

#[repr(C)]
pub struct J2vMathParams {
    pub formula_ptr: *const c_char,
    pub font_size: f32,
    pub color_rgba: u32,
    pub display_mode: bool,
}

#[repr(C)]
pub struct J2vMathOutput {
    pub width: f32,
    pub height: f32,
    pub display_list_json_ptr: *mut c_char,
    pub error_ptr: *mut c_char,
}

#[no_mangle]
pub extern "C" fn j2v_math_version() -> u32 {
    J2V_MATH_ABI_VERSION
}

#[no_mangle]
pub unsafe extern "C" fn j2v_math_compile(
    params: *const J2vMathParams,
    out: *mut J2vMathOutput,
) -> i32 {
    if params.is_null() || out.is_null() {
        return -1;
    }

    unsafe {
        (*out).width = 0.0;
        (*out).height = 0.0;
        (*out).display_list_json_ptr = ptr::null_mut();
        (*out).error_ptr = ptr::null_mut();
    }

    let result = catch_unwind(|| {
        let p = unsafe { &*params };
        let formula = if p.formula_ptr.is_null() {
            return Err("formula pointer is null".to_string());
        } else {
            unsafe { CStr::from_ptr(p.formula_ptr) }
                .to_str()
                .map_err(|e| format!("formula is not valid UTF-8: {e}"))?
        };

        compile_to_display_list(formula, p.font_size, p.color_rgba, p.display_mode)
            .map_err(|e| e.to_string())
    });

    match result {
        Ok(Ok(rendered)) => {
            let Ok(json) = CString::new(rendered.json) else {
                unsafe {
                    (*out).error_ptr = CString::new("DisplayList JSON contains an interior NUL")
                        .unwrap_or_default()
                        .into_raw();
                }
                return 1;
            };
            unsafe {
                (*out).width = rendered.width;
                (*out).height = rendered.height;
                (*out).display_list_json_ptr = json.into_raw();
            }
            0
        }
        Ok(Err(err)) => {
            let err_c = CString::new(err.replace('\0', "")).unwrap_or_default();
            unsafe {
                (*out).error_ptr = err_c.into_raw();
            }
            1
        }
        Err(_) => {
            let panic_c = CString::new("Panic in RaTeX math compilation").unwrap_or_default();
            unsafe {
                (*out).error_ptr = panic_c.into_raw();
            }
            -2
        }
    }
}

/// Return a pointer to immutable embedded font bytes. The pointer remains valid
/// for the lifetime of the loaded plugin; the host must copy it into Skia data.
#[no_mangle]
pub unsafe extern "C" fn j2v_math_font_data(
    font_id: *const c_char,
    out_data: *mut *const u8,
    out_len: *mut usize,
) -> i32 {
    if font_id.is_null() || out_data.is_null() || out_len.is_null() {
        return -1;
    }
    unsafe {
        *out_data = ptr::null();
        *out_len = 0;
    }
    let Ok(id) = (unsafe { CStr::from_ptr(font_id) }).to_str() else {
        return -1;
    };
    let Some(bytes) = font_bytes(id) else {
        return 1;
    };
    unsafe {
        *out_data = bytes.as_ptr();
        *out_len = bytes.len();
    }
    0
}

#[no_mangle]
pub extern "C" fn j2v_math_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            let _ = CString::from_raw(ptr);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abi_compiles_latex_and_frees_json() {
        let formula = CString::new(r"e^{i\pi}+1=0").unwrap();
        let params = J2vMathParams {
            formula_ptr: formula.as_ptr(),
            font_size: 32.0,
            color_rgba: 0xffffffff,
            display_mode: true,
        };
        let mut out = J2vMathOutput {
            width: 0.0,
            height: 0.0,
            display_list_json_ptr: ptr::null_mut(),
            error_ptr: ptr::null_mut(),
        };

        let status = unsafe { j2v_math_compile(&params, &mut out) };
        assert_eq!(status, 0);
        assert!(out.error_ptr.is_null());
        assert!(!out.display_list_json_ptr.is_null());
        assert!(out.width > 0.0);
        assert!(out.height > 0.0);

        let json = unsafe { CStr::from_ptr(out.display_list_json_ptr) }
            .to_str()
            .unwrap();
        assert!(json.contains("\"version\":2"));
        assert!(json.contains("GlyphPath"));
        j2v_math_free_string(out.display_list_json_ptr);
    }

    #[test]
    fn abi_exposes_embedded_font_bytes() {
        let id = CString::new("Main-Regular").unwrap();
        let mut data = ptr::null();
        let mut len = 0usize;
        let status = unsafe { j2v_math_font_data(id.as_ptr(), &mut data, &mut len) };
        assert_eq!(status, 0);
        assert!(!data.is_null());
        assert!(len > 10_000);
    }
}
