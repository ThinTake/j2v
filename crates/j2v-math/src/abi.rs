use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::catch_unwind;

pub const J2V_MATH_ABI_VERSION: u32 = 1;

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
    pub svg_ptr: *mut c_char,
    pub error_ptr: *mut c_char,
}

#[no_mangle]
pub extern "C" fn j2v_math_version() -> u32 {
    J2V_MATH_ABI_VERSION
}

#[no_mangle]
pub extern "C" fn j2v_math_compile(
    params: *const J2vMathParams,
    out: *mut J2vMathOutput,
) -> i32 {
    if params.is_null() || out.is_null() {
        return -1;
    }

    let result = catch_unwind(|| {
        let p = unsafe { &*params };
        let formula = unsafe {
            if p.formula_ptr.is_null() {
                ""
            } else {
                CStr::from_ptr(p.formula_ptr).to_str().unwrap_or("")
            }
        };

        crate::compiler::compile_to_svg(
            formula,
            p.font_size,
            p.color_rgba,
            p.display_mode,
        )
    });

    match result {
        Ok(Ok(rendered)) => unsafe {
            let svg_c = CString::new(rendered.svg).unwrap_or_default();
            (*out).width = rendered.width;
            (*out).height = rendered.height;
            (*out).svg_ptr = svg_c.into_raw();
            (*out).error_ptr = std::ptr::null_mut();
            0
        },
        Ok(Err(err)) => unsafe {
            let err_c = CString::new(err).unwrap_or_default();
            (*out).width = 0.0;
            (*out).height = 0.0;
            (*out).svg_ptr = std::ptr::null_mut();
            (*out).error_ptr = err_c.into_raw();
            1
        },
        Err(_) => unsafe {
            let panic_c = CString::new("Panic in Typst math compilation").unwrap_or_default();
            (*out).width = 0.0;
            (*out).height = 0.0;
            (*out).svg_ptr = std::ptr::null_mut();
            (*out).error_ptr = panic_c.into_raw();
            -2
        },
    }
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
    fn test_abi_compile_and_free() {
        let formula = CString::new("$e^(i pi) + 1 = 0$").unwrap();
        let params = J2vMathParams {
            formula_ptr: formula.as_ptr(),
            font_size: 32.0,
            color_rgba: 0xffffffff,
            display_mode: true,
        };

        let mut out = J2vMathOutput {
            width: 0.0,
            height: 0.0,
            svg_ptr: std::ptr::null_mut(),
            error_ptr: std::ptr::null_mut(),
        };

        let status = j2v_math_compile(&params, &mut out);
        assert_eq!(status, 0);
        assert!(out.error_ptr.is_null());
        assert!(!out.svg_ptr.is_null());
        assert!(out.width > 0.0);
        assert!(out.height > 0.0);

        let svg_str = unsafe { CStr::from_ptr(out.svg_ptr).to_str().unwrap() };
        assert!(svg_str.contains("<svg"));

        j2v_math_free_string(out.svg_ptr);
    }
}
