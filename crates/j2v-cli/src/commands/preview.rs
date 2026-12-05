use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

pub struct PreviewArgs<'a> {
    pub project: &'a Path,
    pub time: Option<&'a str>,
    pub quality: Option<&'a str>,
    pub muted: bool,
}

fn preview_binary_filename() -> &'static str {
    if cfg!(windows) {
        "j2v-preview.exe"
    } else {
        "j2v-preview"
    }
}

/// Resolves the sibling `j2v-preview` executable beside the running `j2v`
/// binary when present, falling back to `PATH`.
pub fn resolve_preview_executable(current_exe: Option<&Path>) -> OsString {
    if let Some(exe) = current_exe {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join(preview_binary_filename());
            if sibling.is_file() {
                return sibling.into_os_string();
            }
        }
    }
    OsString::from(preview_binary_filename())
}

fn is_valid_quality_flag(raw: &str) -> bool {
    let norm = raw.trim().trim_end_matches('%').to_ascii_lowercase();
    matches!(
        norm.as_str(),
        "25" | "0.25" | "50" | "0.5" | "0.50" | "75" | "0.75" | "100" | "1" | "1.0" | "1.00" | "auto"
    )
}

pub fn run_preview_command(args: PreviewArgs<'_>) {
    if !args.project.exists() {
        eprintln!(
            "\n\x1b[1;31m✕ Project file not found: {}\x1b[0m\n",
            args.project.display()
        );
        std::process::exit(1);
    }

    if let Some(q) = args.quality {
        if !is_valid_quality_flag(q) {
            eprintln!(
                "\n\x1b[1;31m✕ Invalid preview quality '{}'. Expected one of: auto, 25, 50, 75, 100.\x1b[0m\n",
                q
            );
            std::process::exit(1);
        }
    }

    let current_exe = std::env::current_exe().ok();
    let bin = resolve_preview_executable(current_exe.as_deref());

    let mut cmd = Command::new(&bin);
    cmd.arg(args.project);
    if let Some(t) = args.time {
        cmd.arg("--time").arg(t);
    }
    if let Some(q) = args.quality {
        cmd.arg("--quality").arg(q);
    }
    if args.muted {
        cmd.arg("--muted");
    }

    match cmd.status() {
        Ok(status) => {
            if !status.success() {
                std::process::exit(status.code().unwrap_or(1));
            }
        }
        Err(err) if err.kind() == ErrorKind::NotFound => {
            eprintln!(
                "\n\x1b[1;31m✕ Preview utility '{}' could not be found.\x1b[0m\n  \
                 Ensure 'j2v-preview' is installed alongside 'j2v' or available on PATH.\n",
                preview_binary_filename()
            );
            std::process::exit(1);
        }
        Err(err) => {
            eprintln!(
                "\n\x1b[1;31m✕ Failed to launch preview utility: {}\x1b[0m\n",
                err
            );
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_quality_flag_validation() {
        for valid in ["auto", "AUTO", "25", "25%", "0.25", "50", "75", "100", "1.0"] {
            assert!(is_valid_quality_flag(valid), "expected valid: {valid}");
        }
        for invalid in ["", "10", "200", "high"] {
            assert!(!is_valid_quality_flag(invalid), "expected invalid: {invalid}");
        }
    }

    #[test]
    fn test_resolve_preview_executable_prefers_sibling_when_present() {
        let dir = tempfile::tempdir().unwrap();
        let j2v_path = dir.path().join("j2v");
        let sibling_path = dir.path().join(preview_binary_filename());
        std::fs::write(&sibling_path, b"").unwrap();

        let resolved = resolve_preview_executable(Some(&j2v_path));
        assert_eq!(PathBuf::from(resolved), sibling_path);
    }

    #[test]
    fn test_resolve_preview_executable_falls_back_to_name_when_missing() {
        let dir = tempfile::tempdir().unwrap();
        let j2v_path = dir.path().join("j2v");
        let resolved = resolve_preview_executable(Some(&j2v_path));
        assert_eq!(resolved, OsString::from(preview_binary_filename()));
    }
}
