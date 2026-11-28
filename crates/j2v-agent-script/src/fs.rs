use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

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
    /// Cached `(entry_count, total_bytes)` (counting files and directories) to avoid O(N^2) scans.
    cached_usage: Arc<Mutex<Option<(usize, u64)>>>,
    deadline: Option<(Instant, u64)>,
}

fn is_j2v_root(segs: &[String]) -> bool {
    !segs.is_empty() && segs[0].eq_ignore_ascii_case(".j2v")
}

fn is_trash_path(segs: &[String]) -> bool {
    segs.len() >= 2
        && segs[0].eq_ignore_ascii_case(".j2v")
        && segs[1].eq_ignore_ascii_case(".trash")
}

impl WorkspaceFs {
    pub fn new(workspace_root: &Path, policy: FsPolicy) -> Result<Self, AgentScriptError> {
        Self::new_with_deadline(workspace_root, policy, None)
    }

    pub fn new_with_deadline(
        workspace_root: &Path,
        policy: FsPolicy,
        deadline: Option<(Instant, u64)>,
    ) -> Result<Self, AgentScriptError> {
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
            cached_usage: Arc::new(Mutex::new(None)),
            deadline,
        })
    }

    pub fn stats(&self) -> (usize, u64) {
        (
            self.stats.files_written.load(Ordering::Relaxed),
            self.stats.bytes_written.load(Ordering::Relaxed),
        )
    }

    fn check_deadline(&self) -> Result<(), AgentScriptError> {
        if let Some((dl, timeout_ms)) = self.deadline {
            if Instant::now() > dl {
                return Err(AgentScriptError::Timeout(timeout_ms));
            }
        }
        Ok(())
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
            if seg.eq_ignore_ascii_case(".git") {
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
            let canon = candidate
                .canonicalize()
                .map_err(|_| AgentScriptError::PathEscape(raw.to_string()))?;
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

    /// Returns `(segs, resolved_path, missing_dir_count)` for creates/writes.
    fn resolve_for_create(
        &self,
        raw: &str,
        check_extension: bool,
        creating_dir_leaf: bool,
    ) -> Result<(Vec<String>, PathBuf, usize), AgentScriptError> {
        let segs = self.normalize_rel(raw, false)?;
        if is_trash_path(&segs) {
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
        let missing_segments = segs.len().saturating_sub(idx);
        let new_dirs = if creating_dir_leaf {
            missing_segments
        } else {
            missing_segments.saturating_sub(1)
        };
        for seg in &segs[idx..] {
            candidate.push(seg);
        }
        Ok((segs, candidate, new_dirs))
    }

    fn workspace_usage(&self) -> Result<(usize, u64), AgentScriptError> {
        let mut entries = 0usize;
        let mut bytes = 0u64;
        let mut stack = vec![self.root_canon.clone()];
        while let Some(dir) = stack.pop() {
            self.check_deadline()?;
            let rd = fs::read_dir(&dir).map_err(|e| AgentScriptError::Io {
                path: dir.to_string_lossy().to_string(),
                reason: e.to_string(),
            })?;
            for entry in rd.flatten() {
                self.check_deadline()?;
                let path = entry.path();
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case(".git"))
                {
                    continue;
                }
                let Ok(meta) = fs::symlink_metadata(&path) else {
                    continue;
                };
                if meta.file_type().is_symlink() {
                    continue;
                }
                if meta.is_dir() {
                    entries = entries.saturating_add(1);
                    stack.push(path);
                } else if meta.is_file() {
                    entries = entries.saturating_add(1);
                    bytes = bytes.saturating_add(meta.len());
                }
            }
        }
        Ok((entries, bytes))
    }

    fn current_usage(&self) -> Result<(usize, u64), AgentScriptError> {
        if let Ok(guard) = self.cached_usage.lock() {
            if let Some(u) = *guard {
                return Ok(u);
            }
        }
        let fresh = self.workspace_usage()?;
        if let Ok(mut guard) = self.cached_usage.lock() {
            *guard = Some(fresh);
        }
        Ok(fresh)
    }

    fn record_usage_delta(&self, delta_entries: isize, delta_bytes: i64) {
        if let Ok(mut guard) = self.cached_usage.lock() {
            if let Some((e, b)) = *guard {
                let next_e = if delta_entries >= 0 {
                    e.saturating_add(delta_entries as usize)
                } else {
                    e.saturating_sub((-delta_entries) as usize)
                };
                let next_b = if delta_bytes >= 0 {
                    b.saturating_add(delta_bytes as u64)
                } else {
                    b.saturating_sub((-delta_bytes) as u64)
                };
                *guard = Some((next_e, next_b));
            }
        }
    }

    fn invalidate_usage_cache(&self) {
        if let Ok(mut guard) = self.cached_usage.lock() {
            *guard = None;
        }
    }

    fn check_quota_for_create(
        &self,
        new_entries: usize,
        delta_bytes: i64,
    ) -> Result<(), AgentScriptError> {
        let (existing_entries, existing_bytes) = self.current_usage()?;
        let projected_entries = existing_entries.saturating_add(new_entries);
        if projected_entries > self.policy.max_workspace_files {
            return Err(AgentScriptError::QuotaExceeded {
                reason: format!(
                    "workspace entry count {} exceeds maximum {}",
                    projected_entries, self.policy.max_workspace_files
                ),
            });
        }
        let projected_bytes = if delta_bytes >= 0 {
            existing_bytes.saturating_add(delta_bytes as u64)
        } else {
            existing_bytes.saturating_sub((-delta_bytes) as u64)
        };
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
        self.check_deadline()?;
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
        self.check_deadline()?;
        if content.len() > self.policy.max_file_bytes {
            return Err(AgentScriptError::FileTooLarge {
                path: raw_path.to_string(),
                bytes: content.len(),
                limit: self.policy.max_file_bytes,
            });
        }
        let (_, target, new_dirs) = self.resolve_for_create(raw_path, true, false)?;
        let (is_existing_file, old_len) = match fs::symlink_metadata(&target) {
            Ok(meta) if meta.is_dir() => {
                return Err(AgentScriptError::Io {
                    path: raw_path.to_string(),
                    reason: "target exists and is a directory".to_string(),
                });
            }
            Ok(meta) if meta.is_file() => (true, meta.len()),
            _ => (false, 0u64),
        };
        let added_entries = new_dirs.saturating_add(usize::from(!is_existing_file));
        let delta_bytes = (content.len() as i64).saturating_sub(old_len as i64);
        self.check_quota_for_create(added_entries, delta_bytes)?;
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
        self.record_usage_delta(added_entries as isize, delta_bytes);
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
        self.check_deadline()?;
        let (_, target, new_dirs) = self.resolve_for_create(raw_path, false, true)?;
        if new_dirs > 0 {
            self.check_quota_for_create(new_dirs, 0)?;
        }
        fs::create_dir_all(&target).map_err(|e| AgentScriptError::Io {
            path: raw_path.to_string(),
            reason: e.to_string(),
        })?;
        if new_dirs > 0 {
            self.record_usage_delta(new_dirs as isize, 0);
        }
        Ok(())
    }

    pub fn list(&self, raw_dir: &str) -> Result<Vec<String>, AgentScriptError> {
        self.check_deadline()?;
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
            self.check_deadline()?;
            let name = entry.file_name().to_string_lossy().to_string();
            if name.eq_ignore_ascii_case(".git") {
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
        self.check_deadline()?;
        if pattern.is_empty() || pattern.contains('\0') {
            return Err(AgentScriptError::PathEscape(pattern.to_string()));
        }
        let norm = pattern.replace('\\', "/");
        if norm.starts_with('/')
            || (norm.len() >= 2 && norm.as_bytes()[0].is_ascii_alphabetic() && norm.as_bytes()[1] == b':')
            || norm.split('/').any(|s| s == ".." || s.contains(':') || s.eq_ignore_ascii_case(".git"))
        {
            return Err(AgentScriptError::PathEscape(pattern.to_string()));
        }

        let re = compile_glob_regex(&norm).map_err(AgentScriptError::Runtime)?;
        let mut out = Vec::new();
        let mut stack: Vec<(PathBuf, Vec<String>)> = vec![(self.root_canon.clone(), Vec::new())];
        while let Some((dir, segs)) = stack.pop() {
            self.check_deadline()?;
            let rd = fs::read_dir(&dir).map_err(|e| AgentScriptError::Io {
                path: pattern.to_string(),
                reason: e.to_string(),
            })?;
            for entry in rd.flatten() {
                self.check_deadline()?;
                let name = entry.file_name().to_string_lossy().to_string();
                let in_j2v_trash = segs.len() == 1
                    && segs[0].eq_ignore_ascii_case(".j2v")
                    && name.eq_ignore_ascii_case(".trash");
                if name.eq_ignore_ascii_case(".git") || in_j2v_trash {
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
        self.check_deadline()?;
        let (_, src_canon) = self.resolve_existing(src_raw, false)?;
        let src_meta = fs::symlink_metadata(&src_canon).map_err(|e| AgentScriptError::Io {
            path: src_raw.to_string(),
            reason: e.to_string(),
        })?;
        if src_meta.is_file() {
            if src_meta.len() > self.policy.max_file_bytes as u64 {
                return Err(AgentScriptError::FileTooLarge {
                    path: src_raw.to_string(),
                    bytes: src_meta.len() as usize,
                    limit: self.policy.max_file_bytes,
                });
            }
            let (_, dst_target, new_dirs) = self.resolve_for_create(dst_raw, true, false)?;
            let (is_existing_file, old_len) = match fs::symlink_metadata(&dst_target) {
                Ok(meta) if meta.is_file() => (true, meta.len()),
                Ok(meta) if meta.is_dir() => {
                    return Err(AgentScriptError::Io {
                        path: dst_raw.to_string(),
                        reason: "destination exists and is a directory".to_string(),
                    });
                }
                _ => (false, 0u64),
            };
            let added_entries = new_dirs.saturating_add(usize::from(!is_existing_file));
            let delta_bytes = (src_meta.len() as i64).saturating_sub(old_len as i64);
            self.check_quota_for_create(added_entries, delta_bytes)?;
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
            self.record_usage_delta(added_entries as isize, delta_bytes);
            self.stats.files_written.fetch_add(1, Ordering::Relaxed);
            self.stats.bytes_written.fetch_add(copied, Ordering::Relaxed);
            return Ok(());
        }

        if src_meta.is_dir() {
            let (dst_segs, _, _) = self.resolve_for_create(dst_raw, false, true)?;
            self.mkdir(dst_raw)?;
            let mut stack = vec![(src_canon, dst_segs)];
            while let Some((cur_src, cur_dst_segs)) = stack.pop() {
                self.check_deadline()?;
                let rd = fs::read_dir(&cur_src).map_err(|e| AgentScriptError::Io {
                    path: src_raw.to_string(),
                    reason: e.to_string(),
                })?;
                for entry in rd.flatten() {
                    self.check_deadline()?;
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.eq_ignore_ascii_case(".git") {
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
                        if meta.len() > self.policy.max_file_bytes as u64 {
                            return Err(AgentScriptError::FileTooLarge {
                                path: child_rel,
                                bytes: meta.len() as usize,
                                limit: self.policy.max_file_bytes,
                            });
                        }
                        let (_, child_target, child_dirs) =
                            self.resolve_for_create(&child_rel, true, false)?;
                        let (is_existing_file, old_len) = match fs::symlink_metadata(&child_target) {
                            Ok(m) if m.is_file() => (true, m.len()),
                            _ => (false, 0u64),
                        };
                        let added_entries =
                            child_dirs.saturating_add(usize::from(!is_existing_file));
                        let delta_bytes = (meta.len() as i64).saturating_sub(old_len as i64);
                        self.check_quota_for_create(added_entries, delta_bytes)?;
                        let copied =
                            fs::copy(&path, &child_target).map_err(|e| AgentScriptError::Io {
                                path: child_rel,
                                reason: e.to_string(),
                            })?;
                        self.record_usage_delta(added_entries as isize, delta_bytes);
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
        self.check_deadline()?;
        let segs = self.normalize_rel(raw_path, false)?;
        if (segs.len() == 1 && is_j2v_root(&segs)) || is_trash_path(&segs) {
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

        let result = if self.policy.soft_delete_to_trash && !is_j2v_root(&segs) {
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
            fs::rename(&canon, &trash_dst).map_err(|e| AgentScriptError::Io {
                path: raw_path.to_string(),
                reason: e.to_string(),
            })
        } else if canon.is_dir() {
            fs::remove_dir_all(&canon).map_err(|e| AgentScriptError::Io {
                path: raw_path.to_string(),
                reason: e.to_string(),
            })
        } else {
            fs::remove_file(&canon).map_err(|e| AgentScriptError::Io {
                path: raw_path.to_string(),
                reason: e.to_string(),
            })
        };
        if result.is_ok() {
            self.invalidate_usage_cache();
        }
        result
    }
}

/// Best-effort workspace hygiene denylist for executable/interpreter extensions.
/// Not a host security boundary on its own (OS/container sandboxing enforces execution isolation).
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
                | "js"
                | "mjs"
                | "cjs"
                | "rb"
                | "pl"
                | "php"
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
