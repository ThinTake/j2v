//! Dynamic loader for the J2V 3D Animation extension (`j2v-3d`).
//!
//! Loads `libj2v_3d.so` / `j2v_3d.dll` / `libj2v_3d.dylib` dynamically at runtime
//! using `libloading`. Core `j2v-render` does not link against Kiss3d or WGPU.

use std::ffi::{c_char, CString};
use std::path::PathBuf;
use std::sync::OnceLock;

type VersionFn = unsafe extern "C" fn() -> u32;
type RenderFrameFn =
    unsafe extern "C" fn(*const c_char, f64, u32, u32, *mut u8, usize) -> i32;
type ClearCacheFn = unsafe extern "C" fn() -> i32;

/// Loaded dynamic extension handle for 3D rendering.
pub struct ThreeDPlugin {
    _lib: libloading::Library,
    version_fn: VersionFn,
    render_frame_fn: RenderFrameFn,
    clear_cache_fn: Option<ClearCacheFn>,
}

unsafe impl Send for ThreeDPlugin {}
unsafe impl Sync for ThreeDPlugin {}

impl ThreeDPlugin {
    /// Attempt to locate and dynamically load the `j2v_3d` extension library.
    pub fn load() -> Result<Self, String> {
        let candidate_paths = resolve_candidate_paths();

        let mut errors = Vec::new();
        for path in &candidate_paths {
            if !path.exists() {
                continue;
            }
            match unsafe { libloading::Library::new(path) } {
                Ok(lib) => match unsafe { Self::bind(lib) } {
                    Ok(plugin) => {
                        return Ok(plugin);
                    }
                    Err(e) => {
                        errors.push(format!("{}: {}", path.display(), e));
                    }
                },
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
            "Failed to load 3D animation extension dynamic library (libj2v_3d.so / j2v_3d.dll).\n\
             Searched locations:\n{}\n\
             Errors: {}\n\
             To fix this, place libj2v_3d in the same directory as j2v or in extensions/, \
             or set the J2V_3D_PLUGIN environment variable.",
            searched_locations, err_details
        ))
    }

    unsafe fn bind(lib: libloading::Library) -> Result<Self, String> {
        let version_sym: libloading::Symbol<VersionFn> = lib
            .get(b"j2v_3d_version\0")
            .map_err(|e| format!("Missing symbol j2v_3d_version: {}", e))?;
        let version_fn = *version_sym;

        let version = version_fn();
        if version != 1 {
            return Err(format!("Unsupported 3D extension ABI version: {}", version));
        }

        let render_sym: libloading::Symbol<RenderFrameFn> = lib
            .get(b"j2v_3d_render_frame\0")
            .map_err(|e| format!("Missing symbol j2v_3d_render_frame: {}", e))?;
        let render_frame_fn = *render_sym;

        let clear_cache_fn = lib.get(b"j2v_3d_clear_cache\0").ok().map(|sym| *sym);

        Ok(Self {
            _lib: lib,
            version_fn,
            render_frame_fn,
            clear_cache_fn,
        })
    }

    /// Return the ABI version reported by the dynamic library.
    pub fn abi_version(&self) -> u32 {
        unsafe { (self.version_fn)() }
    }

    /// Render a frame of the 3D scene descriptor JSON into an RGBA8 buffer.
    pub fn render_frame(
        &self,
        descriptor_json: &str,
        time_seconds: f64,
        width: u32,
        height: u32,
        out_rgba_pixels: &mut [u8],
    ) -> Result<(), String> {
        let c_json = CString::new(descriptor_json)
            .map_err(|e| format!("Invalid JSON string for C-ABI: {}", e))?;

        let res = unsafe {
            (self.render_frame_fn)(
                c_json.as_ptr(),
                time_seconds,
                width,
                height,
                out_rgba_pixels.as_mut_ptr(),
                out_rgba_pixels.len(),
            )
        };

        match res {
            0 => Ok(()),
            -1 => Err("Null pointer passed to 3D renderer".to_string()),
            -2 => Err("Invalid UTF-8 or JSON parse error in 3D scene descriptor".to_string()),
            -3 => Err("Output pixel buffer is too small for requested dimensions".to_string()),
            -4 => Err("Internal 3D rendering error occurred".to_string()),
            code => Err(format!("Unknown error code from 3D plugin: {}", code)),
        }
    }

    /// Explicitly clears all cached offscreen GPU surfaces and Kiss3d resource caches.
    pub fn clear_cache(&self) -> Result<(), String> {
        if let Some(f) = self.clear_cache_fn {
            let res = unsafe { f() };
            if res == 0 {
                Ok(())
            } else {
                Err(format!("3D extension clear_cache failed with code {}", res))
            }
        } else {
            Ok(())
        }
    }
}

/// Global lazy singleton for the 3D dynamic plugin.
static GLOBAL_3D_PLUGIN: OnceLock<Result<ThreeDPlugin, String>> = OnceLock::new();

/// Get or initialize the global 3D plugin instance.
pub fn get_three_d_plugin() -> Result<&'static ThreeDPlugin, &'static str> {
    GLOBAL_3D_PLUGIN
        .get_or_init(ThreeDPlugin::load)
        .as_ref()
        .map_err(|s| s.as_str())
}

/// Explicitly clears the global 3D plugin cache (surfaces and Kiss3d WindowCache).
///
/// If the 3D dynamic extension was never loaded (e.g. project contains no 3D nodes),
/// this is an immediate no-op and does NOT attempt to search for or load the library.
pub fn clear_three_d_cache() {
    if let Some(Ok(plugin)) = GLOBAL_3D_PLUGIN.get() {
        let _ = plugin.clear_cache();
    }
}

/// Resolve candidate file paths where the 3D dynamic library might reside.
fn resolve_candidate_paths() -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    // 1. Explicit override via environment variable
    if let Ok(env_path) = std::env::var("J2V_3D_PLUGIN") {
        candidates.push(PathBuf::from(env_path));
    }

    let lib_filenames = if cfg!(target_os = "windows") {
        vec!["j2v_3d.dll"]
    } else if cfg!(target_os = "macos") {
        vec!["libj2v_3d.dylib", "libj2v_3d.so"]
    } else {
        vec!["libj2v_3d.so"]
    };

    // 2. Relative to current executable
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            for lib_name in &lib_filenames {
                candidates.push(exe_dir.join(lib_name));
                candidates.push(exe_dir.join("extensions").join(lib_name));
                candidates.push(exe_dir.join("plugins").join(lib_name));
            }
        }
    }

    // 3. Current working directory
    if let Ok(cwd) = std::env::current_dir() {
        for lib_name in &lib_filenames {
            candidates.push(cwd.join(lib_name));
            candidates.push(cwd.join("extensions").join(lib_name));
            candidates.push(cwd.join("plugins").join(lib_name));
            candidates.push(cwd.join("target").join("release").join(lib_name));
            candidates.push(cwd.join("target").join("debug").join(lib_name));
            candidates.push(cwd.join("rust").join("target").join("release").join(lib_name));
            candidates.push(cwd.join("rust").join("target").join("debug").join(lib_name));
        }
    }

    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clear_without_load_is_noop() {
        // Calling clear when plugin hasn't been loaded should not panic or fail
        clear_three_d_cache();
    }
}
