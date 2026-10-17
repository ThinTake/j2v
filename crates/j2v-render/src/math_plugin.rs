//! Dynamic loader for the J2V Typst Math extension (`j2v-math`).
//!
//! Loads `libj2v_math.so` / `j2v_math.dll` / `libj2v_math.dylib` dynamically at runtime
//! using `libloading`. Core `j2v-render` does not link against Typst or its dependencies.

use std::ffi::{c_char, CStr, CString};
use std::path::PathBuf;
use std::sync::OnceLock;

#[repr(C)]
struct MathCompileParamsC {
    formula: *const c_char,
    font_size: f32,
    color_rgba: u32,
    display_mode: bool,
}

#[repr(C)]
struct MathCompileResultC {
    width: f32,
    height: f32,
    svg_data: *mut c_char,
    error_msg: *mut c_char,
}

type VersionFn = unsafe extern "C" fn() -> u32;
type CompileFn = unsafe extern "C" fn(*const MathCompileParamsC, *mut MathCompileResultC) -> i32;
type FreeStringFn = unsafe extern "C" fn(*mut c_char);

/// Loaded dynamic extension handle for Typst math rendering.
pub struct MathPlugin {
    _lib: libloading::Library,
    version_fn: VersionFn,
    compile_fn: CompileFn,
    free_string_fn: FreeStringFn,
}

// Function pointers and Library are thread-safe
unsafe impl Send for MathPlugin {}
unsafe impl Sync for MathPlugin {}

impl MathPlugin {
    /// Attempt to locate and dynamically load the `j2v_math` extension library.
    pub fn load() -> Result<Self, String> {
        let candidate_paths = resolve_candidate_paths();

        let mut errors = Vec::new();
        for path in &candidate_paths {
            if !path.exists() {
                continue;
            }
            match unsafe { libloading::Library::new(path) } {
                Ok(lib) => {
                    match unsafe { Self::bind(lib) } {
                        Ok(plugin) => {
                            return Ok(plugin);
                        }
                        Err(e) => {
                            errors.push(format!("{}: {}", path.display(), e));
                        }
                    }
                }
                Err(e) => {
                    errors.push(format!("{}: {}", path.display(), e));
                }
            }
        }

        let searched_locations = candidate_paths
            .iter()
            .map(|p| format!("  - {}", p.display()))
            .collect::<Vec<_>>()
            .join("\n");

        let err_details = if errors.is_empty() {
            "No matching library file found in search paths.".to_string()
        } else {
            errors.join("; ")
        };

        Err(format!(
            "Failed to load Typst math extension dynamic library (libj2v_math.so / j2v_math.dll).\n\
             Searched locations:\n{}\n\
             Errors: {}\n\
             To fix this, place libj2v_math in the same directory as j2v or in extensions/, \
             or set the J2V_MATH_PLUGIN environment variable.",
            searched_locations, err_details
        ))
    }

    unsafe fn bind(lib: libloading::Library) -> Result<Self, String> {
        let version_sym: libloading::Symbol<VersionFn> = lib
            .get(b"j2v_math_version\0")
            .map_err(|e| format!("Missing symbol j2v_math_version: {}", e))?;
        let version_fn = *version_sym;

        let version = version_fn();
        if version != 1 {
            return Err(format!("Unsupported math extension ABI version: {}", version));
        }

        let compile_sym: libloading::Symbol<CompileFn> = lib
            .get(b"j2v_math_compile\0")
            .map_err(|e| format!("Missing symbol j2v_math_compile: {}", e))?;
        let compile_fn = *compile_sym;

        let free_sym: libloading::Symbol<FreeStringFn> = lib
            .get(b"j2v_math_free_string\0")
            .map_err(|e| format!("Missing symbol j2v_math_free_string: {}", e))?;
        let free_string_fn = *free_sym;

        Ok(Self {
            _lib: lib,
            version_fn,
            compile_fn,
            free_string_fn,
        })
    }

    /// Return the ABI version reported by the dynamic library.
    pub fn abi_version(&self) -> u32 {
        unsafe { (self.version_fn)() }
    }

    /// Compile a Typst math formula to SVG string with intrinsic width and height.
    pub fn compile(
        &self,
        formula: &str,
        font_size: f32,
        color_rgba: u32,
        display_mode: bool,
    ) -> Result<(String, f32, f32), String> {
        let c_formula = CString::new(formula)
            .map_err(|e| format!("Invalid formula string (interior null): {}", e))?;

        let params = MathCompileParamsC {
            formula: c_formula.as_ptr(),
            font_size,
            color_rgba,
            display_mode,
        };

        let mut result = MathCompileResultC {
            width: 0.0,
            height: 0.0,
            svg_data: std::ptr::null_mut(),
            error_msg: std::ptr::null_mut(),
        };

        let status = unsafe { (self.compile_fn)(&params, &mut result) };

        if status == 0 && !result.svg_data.is_null() {
            let svg_str = unsafe { CStr::from_ptr(result.svg_data) }
                .to_string_lossy()
                .into_owned();
            let width = result.width;
            let height = result.height;
            unsafe { (self.free_string_fn)(result.svg_data) };
            Ok((svg_str, width, height))
        } else {
            let err_msg = if !result.error_msg.is_null() {
                let msg = unsafe { CStr::from_ptr(result.error_msg) }
                    .to_string_lossy()
                    .into_owned();
                unsafe { (self.free_string_fn)(result.error_msg) };
                msg
            } else {
                format!("Math compilation failed with status {}", status)
            };
            Err(err_msg)
        }
    }
}

fn extension_file_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "j2v_math.dll"
    }
    #[cfg(target_os = "macos")]
    {
        "libj2v_math.dylib"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "libj2v_math.so"
    }
}

fn resolve_candidate_paths() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let file_name = extension_file_name();

    // 1. Explicit environment variable
    if let Ok(path_str) = std::env::var("J2V_MATH_PLUGIN") {
        candidates.push(PathBuf::from(path_str));
    }

    // 2. Next to current executable & extensions/ subfolder
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            candidates.push(exe_dir.join(file_name));
            candidates.push(exe_dir.join("extensions").join(file_name));
            candidates.push(exe_dir.join("plugins").join(file_name));
            candidates.push(exe_dir.join("lib").join(file_name));
        }
    }

    // 3. Current working directory & subfolders
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join(file_name));
        candidates.push(cwd.join("extensions").join(file_name));
        candidates.push(cwd.join("plugins").join(file_name));
        candidates.push(cwd.join("target").join("release").join(file_name));
        candidates.push(cwd.join("target").join("debug").join(file_name));
        candidates.push(cwd.join("rust").join("target").join("release").join(file_name));
        candidates.push(cwd.join("rust").join("target").join("debug").join(file_name));
        candidates.push(cwd.join("..").join("target").join("release").join(file_name));
        candidates.push(cwd.join("..").join("target").join("debug").join(file_name));
    }

    candidates
}

static PLUGIN: OnceLock<Result<MathPlugin, String>> = OnceLock::new();

/// Retrieve the loaded `MathPlugin` singleton, loading it if not yet loaded.
pub fn get_math_plugin() -> Result<&'static MathPlugin, &'static str> {
    PLUGIN
        .get_or_init(MathPlugin::load)
        .as_ref()
        .map_err(|e| e.as_str())
}

/// Check if the math extension library is available and loadable.
pub fn is_math_plugin_available() -> bool {
    get_math_plugin().is_ok()
}
