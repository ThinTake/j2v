//! Dynamic loader for the J2V RaTeX math extension (`j2v-math`).
//!
//! The plugin parses LaTeX, lays it out with RaTeX, and returns a versioned
//! DisplayList JSON document. Core `j2v-render` does not link against RaTeX.

use std::ffi::{c_char, CStr, CString};
use std::path::PathBuf;
use std::sync::OnceLock;

pub const MATH_ABI_VERSION: u32 = 2;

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
    display_list_json: *mut c_char,
    error_msg: *mut c_char,
}

type VersionFn = unsafe extern "C" fn() -> u32;
type CompileFn = unsafe extern "C" fn(*const MathCompileParamsC, *mut MathCompileResultC) -> i32;
type FreeStringFn = unsafe extern "C" fn(*mut c_char);
type FontDataFn = unsafe extern "C" fn(*const c_char, *mut *const u8, *mut usize) -> i32;

/// Loaded dynamic extension handle for RaTeX math rendering.
pub struct MathPlugin {
    _lib: libloading::Library,
    version_fn: VersionFn,
    compile_fn: CompileFn,
    free_string_fn: FreeStringFn,
    font_data_fn: FontDataFn,
}

// Function pointers and Library are thread-safe. RaTeX compilation uses only
// per-call state and immutable shared metric tables.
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
                Ok(lib) => match unsafe { Self::bind(lib) } {
                    Ok(plugin) => return Ok(plugin),
                    Err(e) => errors.push(format!("{}: {}", path.display(), e)),
                },
                Err(e) => errors.push(format!("{}: {}", path.display(), e)),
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
            "Failed to load RaTeX math extension dynamic library (libj2v_math.so / j2v_math.dll).\n\
             Searched locations:\n{}\n\
             Errors: {}\n\
             To fix this, place libj2v_math in the same directory as j2v or in extensions/, \
             or set the J2V_RATEX_PLUGIN environment variable.",
            searched_locations, err_details
        ))
    }

    unsafe fn bind(lib: libloading::Library) -> Result<Self, String> {
        let version_sym: libloading::Symbol<VersionFn> = lib
            .get(b"j2v_math_version\0")
            .map_err(|e| format!("Missing symbol j2v_math_version: {}", e))?;
        let version_fn = *version_sym;

        let version = version_fn();
        if version != MATH_ABI_VERSION {
            return Err(format!(
                "Unsupported math extension ABI version: {} (expected {})",
                version, MATH_ABI_VERSION
            ));
        }

        let compile_sym: libloading::Symbol<CompileFn> = lib
            .get(b"j2v_math_compile\0")
            .map_err(|e| format!("Missing symbol j2v_math_compile: {}", e))?;
        let compile_fn = *compile_sym;

        let free_sym: libloading::Symbol<FreeStringFn> = lib
            .get(b"j2v_math_free_string\0")
            .map_err(|e| format!("Missing symbol j2v_math_free_string: {}", e))?;
        let free_string_fn = *free_sym;

        let font_sym: libloading::Symbol<FontDataFn> = lib
            .get(b"j2v_math_font_data\0")
            .map_err(|e| format!("Missing symbol j2v_math_font_data: {}", e))?;
        let font_data_fn = *font_sym;

        Ok(Self {
            _lib: lib,
            version_fn,
            compile_fn,
            free_string_fn,
            font_data_fn,
        })
    }

    /// Return the ABI version reported by the dynamic library.
    pub fn abi_version(&self) -> u32 {
        unsafe { (self.version_fn)() }
    }

    /// Compile a LaTeX formula to DisplayList JSON with intrinsic dimensions.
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
            display_list_json: std::ptr::null_mut(),
            error_msg: std::ptr::null_mut(),
        };

        let status = unsafe { (self.compile_fn)(&params, &mut result) };

        if status == 0 && !result.display_list_json.is_null() {
            let json = unsafe { CStr::from_ptr(result.display_list_json) }
                .to_string_lossy()
                .into_owned();
            let width = result.width;
            let height = result.height;
            unsafe { (self.free_string_fn)(result.display_list_json) };
            Ok((json, width, height))
        } else {
            let err_msg = if !result.error_msg.is_null() {
                let msg = unsafe { CStr::from_ptr(result.error_msg) }
                    .to_string_lossy()
                    .into_owned();
                unsafe { (self.free_string_fn)(result.error_msg) };
                msg
            } else {
                format!("RaTeX math compilation failed with status {}", status)
            };
            Err(err_msg)
        }
    }

    /// Retrieve immutable embedded font bytes for a RaTeX font ID.
    pub fn font_data(&self, font_id: &str) -> Result<&'static [u8], String> {
        let c_id =
            CString::new(font_id).map_err(|e| format!("Invalid font ID (interior null): {}", e))?;
        let mut data = std::ptr::null();
        let mut len = 0usize;
        let status = unsafe { (self.font_data_fn)(c_id.as_ptr(), &mut data, &mut len) };
        match status {
            0 if !data.is_null() && len > 0 => Ok(unsafe { std::slice::from_raw_parts(data, len) }),
            0 => Err("RaTeX math plugin returned empty font data".to_string()),
            1 => Err(format!(
                "RaTeX math plugin has no embedded font '{font_id}'"
            )),
            _ => Err(format!(
                "RaTeX math plugin font query failed with status {status}"
            )),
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

    // 1. Explicit environment variables. `J2V_RATEX_PLUGIN` is preferred;
    // `J2V_MATH_PLUGIN` remains accepted because the artifact name is stable.
    if let Ok(path_str) = std::env::var("J2V_RATEX_PLUGIN") {
        candidates.push(PathBuf::from(path_str));
    }
    if let Ok(path_str) = std::env::var("J2V_MATH_PLUGIN") {
        candidates.push(PathBuf::from(path_str));
    }

    // 2. Next to current executable & extensions/ subfolder.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            candidates.push(exe_dir.join(file_name));
            candidates.push(exe_dir.join("extensions").join(file_name));
            candidates.push(exe_dir.join("plugins").join(file_name));
            candidates.push(exe_dir.join("lib").join(file_name));
        }
    }

    // 3. Current working directory & subfolders.
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join(file_name));
        candidates.push(cwd.join("extensions").join(file_name));
        candidates.push(cwd.join("plugins").join(file_name));
        candidates.push(cwd.join("target").join("release").join(file_name));
        candidates.push(cwd.join("target").join("debug").join(file_name));
        candidates.push(
            cwd.join("rust")
                .join("target")
                .join("release")
                .join(file_name),
        );
        candidates.push(
            cwd.join("rust")
                .join("target")
                .join("debug")
                .join(file_name),
        );
        candidates.push(
            cwd.join("..")
                .join("target")
                .join("release")
                .join(file_name),
        );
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
