use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use regex::RegexBuilder;
use rhai::{Array, Dynamic, Engine, EvalAltResult, ImmutableString};

use crate::error::AgentScriptError;

const DEFAULT_MAX_FILE_BYTES: usize = 16 * 1024 * 1024;
const DEFAULT_MAX_WORKSPACE_BYTES: u64 = 500 * 1024 * 1024;
const DEFAULT_MAX_WORKSPACE_FILES: usize = 2_000;

static TRASH_SEQ: AtomicU64 = AtomicU64::new(0);

/// Guardrails for workspace-jailed filesystem access.
#[derive(Debug, Clone)]
pub struct FsPolicy {
    pub max_file_bytes: usize,
    pub max_workspace_bytes: u64,
    pub max_workspace_files: usize,
    pub soft_delete_to_trash: bool,
}

impl Default for FsPolicy {
    fn default() -> Self {
        Self {
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
            max_workspace_bytes: DEFAULT_MAX_WORKSPACE_BYTES,
            max_workspace_files: DEFAULT_MAX_WORKSPACE_FILES,
            soft_delete_to_trash: true,
        }
    }
}

#[derive(Debug, Default)]
pub struct FsStats {
    pub files_written: AtomicUsize,
    pub bytes_written: AtomicU64,
}

/// Workspace-jailed filesystem binding for Rhai scripts.
#[derive(Clone)]
pub struct WorkspaceFs {
    root_canon: PathBuf,
    policy: FsPolicy,
    stats: Arc<FsStats>,
}

impl WorkspaceFs {
    pub fn new(workspace_root: &Path, policy: FsPolicy) -> Result<Self, AgentScriptError> {
        let root_canon = workspace_root.canonicalize().map_err(|e| {
            AgentScriptError::InvalidWorkspace(format!(
                "cannot canonicalize {:?}: {}",
                workspace_root, e
            ))
        })?;
        if !root_canon.is_dir() {
            return Err(AgentScriptError::InvalidWorkspace(format!(
                "{:?} is not a directory",
                workspace_root
            )));
        }
        Ok(Self {
            root_canon,
            policy,
            stats: Arc::new(FsStats::default()),
        })
    }

    pub fn stats(&self) -> (usize, u64) {
        (
            self.stats.files_written.load(Ordering::Relaxed),
            self.stats.bytes_written.load(Ordering::Relaxed),
        )
    }

    fn normalize_rel(&self, raw: &str, allow_root: bool) -> Result<Vec<String>, AgentScriptError> {
        if raw.is_empty() || raw.contains('\0') || raw.chars().any(|c| c < ' ') {
            return Err(AgentScriptError::PathEscape(raw.to_string()));
        }
        let norm = raw.replace('\\', "/");
        if norm.starts_with('/') {
            return Err(AgentScriptError::PathEscape(raw.to_string()));
        }
        let bytes = norm.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return Err(AgentScriptError::PathEscape(raw.to_string()));
        }

        let mut stack: Vec<String> = Vec::new();
        for seg in norm.split('/') {
            if seg.is_empty() || seg == "." {
                continue;
            }
            if seg == ".." {
                if stack.pop().is_none() {
                    return Err(AgentScriptError::PathEscape(raw.to_string()));
                }
                continue;
            }
            if seg.contains(':') {
                return Err(AgentScriptError::PathEscape(raw.to_string()));
            }
            for comp in Path::new(seg).components() {
                if matches!(comp, Component::Prefix(_) | Component::RootDir) {
                    return Err(AgentScriptError::PathEscape(raw.to_string()));
                }
            }
            if stack.is_empty() && seg.eq_ignore_ascii_case(".git") {
                return Err(AgentScriptError::ProtectedPath(raw.to_string()));
            }
            stack.push(seg.to_string());
        }

        if stack.is_empty() && !allow_root {
            return Err(AgentScriptError::ProtectedPath(raw.to_string()));
        }
        Ok(stack)
    }

    fn resolve_existing(
        &self,
        raw: &str,
        allow_root: bool,
    ) -> Result<(Vec<String>, PathBuf), AgentScriptError> {
        let segs = self.normalize_rel(raw, allow_root)?;
        let candidate = segs.iter().fold(self.root_canon.clone(), |p, s| p.join(s));
        let meta = fs::symlink_metadata(&candidate).map_err(|e| AgentScriptError::Io {
            path: raw.to_string(),
            reason: e.to_string(),
        })?;
        if meta.file_type().is_symlink() {
            // Canonicalize symlink target and require it stays strictly inside root_canon.
            let canon = candidate.canonicalize().map_err(|_| {
                AgentScriptError::PathEscape(raw.to_string())
            })?;
            if !canon.starts_with(&self.root_canon) {
                return Err(AgentScriptError::PathEscape(raw.to_string()));
            }
            return Ok((segs, canon));
        }
        let canon = candidate.canonicalize().map_err(|e| AgentScriptError::Io {
            path: raw.to_string(),
            reason: e.to_string(),
        })?;
        if !canon.starts_with(&self.root_canon) {
            return Err(AgentScriptError::PathEscape(raw.to_string()));
        }
        Ok((segs, canon))
    }

    fn resolve_for_create(
        &self,
        raw: &str,
        check_extension: bool,
    ) -> Result<(Vec<String>, PathBuf), AgentScriptError> {
        let segs = self.normalize_rel(raw, false)?;
        if segs.len() >= 2 && segs[0] == ".j2v" && segs[1] == ".trash" {
            return Err(AgentScriptError::ProtectedPath(raw.to_string()));
        }
        if check_extension {
            check_writable_extension(raw, segs.last().map(String::as_str).unwrap_or(""))?;
        }

        let mut candidate = self.root_canon.clone();
        let mut idx = 0usize;
        while idx < segs.len() {
            let next = candidate.join(&segs[idx]);
            match fs::symlink_metadata(&next) {
                Ok(meta) => {
                    if meta.file_type().is_symlink() {
                        return Err(AgentScriptError::ProtectedPath(format!(
                            "{} (refusing to write through symlink)",
                            raw
                        )));
                    }
                    candidate = next.canonicalize().map_err(|e| AgentScriptError::Io {
                        path: raw.to_string(),
                        reason: e.to_string(),
                    })?;
                    if !candidate.starts_with(&self.root_canon) {
                        return Err(AgentScriptError::PathEscape(raw.to_string()));
                    }
                    idx += 1;
                }
                Err(_) => break,
            }
        }
        for seg in &segs[idx..] {
            candidate.push(seg);
        }
        Ok((segs, candidate))
    }

    fn workspace_usage(&self) -> Result<(usize, u64), AgentScriptError> {
        let mut files = 0usize;
        let mut bytes = 0u64;
        let mut stack = vec![self.root_canon.clone()];
        while let Some(dir) = stack.pop() {
            let rd = fs::read_dir(&dir).map_err(|e| AgentScriptError::Io {
                path: dir.to_string_lossy().to_string(),
                reason: e.to_string(),
            })?;
            for entry in rd.flatten() {
                let path = entry.path();
                if path.file_name().and_then(|n| n.to_str()) == Some(".git") {
                    continue;
                }
                let Ok(meta) = fs::symlink_metadata(&path) else {
                    continue;
                };
                if meta.file_type().is_symlink() {
                    continue;
                }
                if meta.is_dir() {
                    stack.push(path);
                } else if meta.is_file() {
                    files += 1;
                    bytes = bytes.saturating_add(meta.len());
                }
            }
        }
        Ok((files, bytes))
    }

    fn check_quota_for_write(&self, target: &Path, new_len: u64) -> Result<(), AgentScriptError> {
        let (existing_files, existing_bytes) = self.workspace_usage()?;
        let (delta_files, old_len) = match fs::symlink_metadata(target) {
            Ok(meta) if meta.is_file() => (0usize, meta.len()),
            _ => (1usize, 0u64),
        };
        let projected_files = existing_files.saturating_add(delta_files);
        if projected_files > self.policy.max_workspace_files {
            return Err(AgentScriptError::QuotaExceeded {
                reason: format!(
                    "workspace file count {} exceeds maximum {}",
                    projected_files, self.policy.max_workspace_files
                ),
            });
        }
        let projected_bytes = existing_bytes
            .saturating_sub(old_len)
            .saturating_add(new_len);
        if projected_bytes > self.policy.max_workspace_bytes {
            return Err(AgentScriptError::QuotaExceeded {
                reason: format!(
                    "workspace size {} bytes exceeds maximum {} bytes",
                    projected_bytes, self.policy.max_workspace_bytes
                ),
            });
        }
        Ok(())
    }

    pub fn read_text(&self, raw_path: &str) -> Result<String, AgentScriptError> {
        let (_, canon) = self.resolve_existing(raw_path, false)?;
        let meta = fs::metadata(&canon).map_err(|e| AgentScriptError::Io {
            path: raw_path.to_string(),
            reason: e.to_string(),
        })?;
        if !meta.is_file() {
            return Err(AgentScriptError::Io {
                path: raw_path.to_string(),
                reason: "target is not a regular file".to_string(),
            });
        }
        if meta.len() > self.policy.max_file_bytes as u64 {
            return Err(AgentScriptError::FileTooLarge {
                path: raw_path.to_string(),
                bytes: meta.len() as usize,
                limit: self.policy.max_file_bytes,
            });
        }
        fs::read_to_string(&canon).map_err(|e| AgentScriptError::Io {
            path: raw_path.to_string(),
            reason: e.to_string(),
        })
    }

    pub fn write_text(&self, raw_path: &str, content: &str) -> Result<(), AgentScriptError> {
        if content.len() > self.policy.max_file_bytes {
            return Err(AgentScriptError::FileTooLarge {
                path: raw_path.to_string(),
                bytes: content.len(),
                limit: self.policy.max_file_bytes,
            });
        }
        let (_, target) = self.resolve_for_create(raw_path, true)?;
        if target.exists() && target.is_dir() {
            return Err(AgentScriptError::Io {
                path: raw_path.to_string(),
                reason: "target exists and is a directory".to_string(),
            });
        }
        self.check_quota_for_write(&target, content.len() as u64)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| AgentScriptError::Io {
                path: raw_path.to_string(),
                reason: e.to_string(),
            })?;
        }
        fs::write(&target, content.as_bytes()).map_err(|e| AgentScriptError::Io {
            path: raw_path.to_string(),
            reason: e.to_string(),
        })?;
        self.stats.files_written.fetch_add(1, Ordering::Relaxed);
        self.stats
            .bytes_written
            .fetch_add(content.len() as u64, Ordering::Relaxed);
        Ok(())
    }

    pub fn exists(&self, raw_path: &str) -> bool {
        self.resolve_existing(raw_path, true).is_ok()
    }

    pub fn is_file(&self, raw_path: &str) -> bool {
        self.resolve_existing(raw_path, false)
            .map(|(_, p)| p.is_file())
            .unwrap_or(false)
    }

    pub fn is_dir(&self, raw_path: &str) -> bool {
        self.resolve_existing(raw_path, true)
            .map(|(_, p)| p.is_dir())
            .unwrap_or(false)
    }

    pub fn mkdir(&self, raw_path: &str) -> Result<(), AgentScriptError> {
        let (_, target) = self.resolve_for_create(raw_path, false)?;
        fs::create_dir_all(&target).map_err(|e| AgentScriptError::Io {
            path: raw_path.to_string(),
            reason: e.to_string(),
        })
    }

    pub fn list(&self, raw_dir: &str) -> Result<Vec<String>, AgentScriptError> {
        let dir_arg = if raw_dir.trim().is_empty() { "." } else { raw_dir };
        let (base_segs, canon) = self.resolve_existing(dir_arg, true)?;
        if !canon.is_dir() {
            return Err(AgentScriptError::Io {
                path: raw_dir.to_string(),
                reason: "target is not a directory".to_string(),
            });
        }
        let mut entries = Vec::new();
        let rd = fs::read_dir(&canon).map_err(|e| AgentScriptError::Io {
            path: raw_dir.to_string(),
            reason: e.to_string(),
        })?;
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name == ".git" {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            let mut rel = base_segs.clone();
            rel.push(name);
            entries.push(rel.join("/"));
        }
        entries.sort();
        Ok(entries)
    }

    pub fn glob(&self, pattern: &str) -> Result<Vec<String>, AgentScriptError> {
        if pattern.is_empty() || pattern.contains('\0') {
            return Err(AgentScriptError::PathEscape(pattern.to_string()));
        }
        let norm = pattern.replace('\\', "/");
        if norm.starts_with('/')
            || (norm.len() >= 2 && norm.as_bytes()[0].is_ascii_alphabetic() && norm.as_bytes()[1] == b':')
            || norm.split('/').any(|s| s == ".." || s.contains(':'))
        {
            return Err(AgentScriptError::PathEscape(pattern.to_string()));
        }

        let re = compile_glob_regex(&norm).map_err(|e| AgentScriptError::Runtime(e))?;
        let mut out = Vec::new();
        let mut stack: Vec<(PathBuf, Vec<String>)> = vec![(self.root_canon.clone(), Vec::new())];
        while let Some((dir, segs)) = stack.pop() {
            let rd = fs::read_dir(&dir).map_err(|e| AgentScriptError::Io {
                path: pattern.to_string(),
                reason: e.to_string(),
            })?;
            for entry in rd.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name == ".git" || (segs.as_slice() == [".j2v"] && name == ".trash") {
                    continue;
                }
                let path = entry.path();
                let Ok(meta) = fs::symlink_metadata(&path) else {
                    continue;
                };
                if meta.file_type().is_symlink() {
                    continue;
                }
                let mut child_segs = segs.clone();
                child_segs.push(name);
                let rel_str = child_segs.join("/");
                if meta.is_dir() {
                    stack.push((path, child_segs));
                } else if meta.is_file() && re.is_match(&rel_str) {
                    out.push(rel_str);
                }
            }
        }
        out.sort();
        Ok(out)
    }

    pub fn copy(&self, src_raw: &str, dst_raw: &str) -> Result<(), AgentScriptError> {
        let (_, src_canon) = self.resolve_existing(src_raw, false)?;
        let src_meta = fs::symlink_metadata(&src_canon).map_err(|e| AgentScriptError::Io {
            path: src_raw.to_string(),
            reason: e.to_string(),
        })?;
        if src_meta.is_file() {
            let (_, dst_target) = self.resolve_for_create(dst_raw, true)?;
            if src_meta.len() > self.policy.max_file_bytes as u64 {
                return Err(AgentScriptError::FileTooLarge {
                    path: src_raw.to_string(),
                    bytes: src_meta.len() as usize,
                    limit: self.policy.max_file_bytes,
                });
            }
            self.check_quota_for_write(&dst_target, src_meta.len())?;
            if let Some(parent) = dst_target.parent() {
                fs::create_dir_all(parent).map_err(|e| AgentScriptError::Io {
                    path: dst_raw.to_string(),
                    reason: e.to_string(),
                })?;
            }
            let copied = fs::copy(&src_canon, &dst_target).map_err(|e| AgentScriptError::Io {
                path: dst_raw.to_string(),
                reason: e.to_string(),
            })?;
            self.stats.files_written.fetch_add(1, Ordering::Relaxed);
            self.stats.bytes_written.fetch_add(copied, Ordering::Relaxed);
            return Ok(());
        }

        if src_meta.is_dir() {
            let (dst_segs, dst_root) = self.resolve_for_create(dst_raw, false)?;
            fs::create_dir_all(&dst_root).map_err(|e| AgentScriptError::Io {
                path: dst_raw.to_string(),
                reason: e.to_string(),
            })?;
            let mut stack = vec![(src_canon, dst_segs)];
            while let Some((cur_src, cur_dst_segs)) = stack.pop() {
                let rd = fs::read_dir(&cur_src).map_err(|e| AgentScriptError::Io {
                    path: src_raw.to_string(),
                    reason: e.to_string(),
                })?;
                for entry in rd.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name == ".git" {
                        continue;
                    }
                    let path = entry.path();
                    let Ok(meta) = fs::symlink_metadata(&path) else {
                        continue;
                    };
                    if meta.file_type().is_symlink() {
                        continue;
                    }
                    let mut child_segs = cur_dst_segs.clone();
                    child_segs.push(name);
                    let child_rel = child_segs.join("/");
                    if meta.is_dir() {
                        self.mkdir(&child_rel)?;
                        stack.push((path, child_segs));
                    } else if meta.is_file() {
                        let (_, child_target) = self.resolve_for_create(&child_rel, true)?;
                        if meta.len() > self.policy.max_file_bytes as u64 {
                            return Err(AgentScriptError::FileTooLarge {
                                path: child_rel,
                                bytes: meta.len() as usize,
                                limit: self.policy.max_file_bytes,
                            });
                        }
                        self.check_quota_for_write(&child_target, meta.len())?;
                        let copied = fs::copy(&path, &child_target).map_err(|e| AgentScriptError::Io {
                            path: child_rel,
                            reason: e.to_string(),
                        })?;
                        self.stats.files_written.fetch_add(1, Ordering::Relaxed);
                        self.stats.bytes_written.fetch_add(copied, Ordering::Relaxed);
                    }
                }
            }
            return Ok(());
        }

        Err(AgentScriptError::Io {
            path: src_raw.to_string(),
            reason: "unsupported source file type".to_string(),
        })
    }

    pub fn remove(&self, raw_path: &str) -> Result<(), AgentScriptError> {
        let segs = self.normalize_rel(raw_path, false)?;
        if segs == [".j2v"] || (segs.len() >= 2 && segs[0] == ".j2v" && segs[1] == ".trash") {
            return Err(AgentScriptError::ProtectedPath(raw_path.to_string()));
        }
        let candidate = segs.iter().fold(self.root_canon.clone(), |p, s| p.join(s));
        let meta = fs::symlink_metadata(&candidate).map_err(|e| AgentScriptError::Io {
            path: raw_path.to_string(),
            reason: e.to_string(),
        })?;
        // Verify parent directory stays inside workspace even if target itself is a symlink.
        if let Some(parent) = candidate.parent() {
            let parent_canon = parent.canonicalize().map_err(|e| AgentScriptError::Io {
                path: raw_path.to_string(),
                reason: e.to_string(),
            })?;
            if !parent_canon.starts_with(&self.root_canon) {
                return Err(AgentScriptError::PathEscape(raw_path.to_string()));
            }
        }
        if meta.file_type().is_symlink() {
            return fs::remove_file(&candidate).map_err(|e| AgentScriptError::Io {
                path: raw_path.to_string(),
                reason: e.to_string(),
            });
        }

        let canon = candidate.canonicalize().map_err(|e| AgentScriptError::Io {
            path: raw_path.to_string(),
            reason: e.to_string(),
        })?;
        if !canon.starts_with(&self.root_canon) || canon == self.root_canon {
            return Err(AgentScriptError::PathEscape(raw_path.to_string()));
        }

        if self.policy.soft_delete_to_trash && segs[0] != ".j2v" {
            let trash_dir = self.root_canon.join(".j2v").join(".trash");
            fs::create_dir_all(&trash_dir).map_err(|e| AgentScriptError::Io {
                path: raw_path.to_string(),
                reason: e.to_string(),
            })?;
            let millis = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let seq = TRASH_SEQ.fetch_add(1, Ordering::Relaxed);
            let leaf = segs.last().map(String::as_str).unwrap_or("item");
            let trash_dst = trash_dir.join(format!("{}-{}-{}", millis, seq, leaf));
            return fs::rename(&canon, &trash_dst).map_err(|e| AgentScriptError::Io {
                path: raw_path.to_string(),
                reason: e.to_string(),
            });
        }

        if canon.is_dir() {
            fs::remove_dir_all(&canon).map_err(|e| AgentScriptError::Io {
                path: raw_path.to_string(),
                reason: e.to_string(),
            })
        } else {
            fs::remove_file(&canon).map_err(|e| AgentScriptError::Io {
                path: raw_path.to_string(),
                reason: e.to_string(),
            })
        }
    }
}

fn check_writable_extension(raw_path: &str, filename: &str) -> Result<(), AgentScriptError> {
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    let blocked = matches!(
        ext.as_deref(),
        Some(
            "exe"
                | "dll"
                | "so"
                | "dylib"
                | "bat"
                | "cmd"
                | "ps1"
                | "psm1"
                | "psd1"
                | "sh"
                | "bash"
                | "zsh"
                | "py"
                | "pyw"
                | "pyc"
                | "vbs"
                | "vbe"
                | "com"
                | "msi"
                | "scr"
                | "hta"
                | "cpl"
                | "jar"
                | "app"
        )
    );
    if blocked {
        return Err(AgentScriptError::ForbiddenExtension(raw_path.to_string()));
    }
    Ok(())
}

fn compile_glob_regex(pattern: &str) -> Result<regex::Regex, String> {
    let mut rx = String::from("^");
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        match chars[i] {
            '*' => {
                if i + 1 < chars.len() && chars[i + 1] == '*' {
                    if i + 2 < chars.len() && chars[i + 2] == '/' {
                        rx.push_str("(?:.*/)?");
                        i += 3;
                        continue;
                    }
                    rx.push_str(".*");
                    i += 2;
                } else {
                    rx.push_str("[^/]*");
                    i += 1;
                }
            }
            '?' => {
                rx.push_str("[^/]");
                i += 1;
            }
            '.' | '+' | '(' | ')' | '|' | '^' | '$' | '{' | '}' | '[' | ']' | '\\' => {
                rx.push('\\');
                rx.push(chars[i]);
                i += 1;
            }
            c => {
                rx.push(c);
                i += 1;
            }
        }
    }
    rx.push('$');
    RegexBuilder::new(&rx)
        .size_limit(1 << 20)
        .dfa_size_limit(1 << 20)
        .build()
        .map_err(|e| format!("invalid glob pattern '{}': {}", pattern, e))
}

fn fs_err(err: AgentScriptError) -> Box<EvalAltResult> {
    Box::new(EvalAltResult::ErrorRuntime(
        err.to_string().into(),
        rhai::Position::NONE,
    ))
}

/// Registers workspace-jailed filesystem helpers (`fs_*`) on `engine`.
pub fn register_workspace_fs(engine: &mut Engine, wfs: WorkspaceFs) {
    let w = wfs.clone();
    engine.register_fn("fs_read", move |path: ImmutableString| -> Result<ImmutableString, Box<EvalAltResult>> {
        w.read_text(path.as_str()).map(Into::into).map_err(fs_err)
    });

    let w = wfs.clone();
    engine.register_fn("fs_write", move |path: ImmutableString, content: ImmutableString| -> Result<(), Box<EvalAltResult>> {
        w.write_text(path.as_str(), content.as_str()).map_err(fs_err)
    });

    let w = wfs.clone();
    engine.register_fn("fs_exists", move |path: ImmutableString| -> bool {
        w.exists(path.as_str())
    });

    let w = wfs.clone();
    engine.register_fn("fs_is_file", move |path: ImmutableString| -> bool {
        w.is_file(path.as_str())
    });

    let w = wfs.clone();
    engine.register_fn("fs_is_dir", move |path: ImmutableString| -> bool {
        w.is_dir(path.as_str())
    });

    let w = wfs.clone();
    engine.register_fn("fs_mkdir", move |path: ImmutableString| -> Result<(), Box<EvalAltResult>> {
        w.mkdir(path.as_str()).map_err(fs_err)
    });

    let w = wfs.clone();
    engine.register_fn("fs_list", move |dir: ImmutableString| -> Result<Array, Box<EvalAltResult>> {
        let items = w.list(dir.as_str()).map_err(fs_err)?;
        Ok(items.into_iter().map(Dynamic::from).collect())
    });

    let w = wfs.clone();
    engine.register_fn("fs_glob", move |pattern: ImmutableString| -> Result<Array, Box<EvalAltResult>> {
        let items = w.glob(pattern.as_str()).map_err(fs_err)?;
        Ok(items.into_iter().map(Dynamic::from).collect())
    });

    let w = wfs.clone();
    engine.register_fn("fs_copy", move |src: ImmutableString, dst: ImmutableString| -> Result<(), Box<EvalAltResult>> {
        w.copy(src.as_str(), dst.as_str()).map_err(fs_err)
    });

    let w = wfs;
    engine.register_fn("fs_remove", move |path: ImmutableString| -> Result<(), Box<EvalAltResult>> {
        w.remove(path.as_str()).map_err(fs_err)
    });
}
