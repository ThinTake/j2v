use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

use chrono::Utc;
use tokio::process::Command;
use tokio::sync::oneshot;
use tracing::{error, info, warn};

use crate::models::JobStatus;
use crate::queue::JobQueue;

pub fn start_worker_pool(queue: JobQueue, mut notify_rx: tokio::sync::mpsc::Receiver<()>) {
    tokio::spawn(async move {
        info!("J2V Render Worker pool initialized (max_concurrency: {})", queue.max_concurrency);

        loop {
            // Check if we can run a job right now
            let can_run = queue.active_renders.load(Ordering::Relaxed) < queue.max_concurrency;

            if can_run {
                let next_job_id = {
                    let mut pending = queue.pending.lock().await;
                    pending.pop_front()
                };

                if let Some(job_id) = next_job_id {
                    let queue_clone = queue.clone();
                    tokio::spawn(async move {
                        run_render_job(queue_clone, job_id).await;
                    });
                    continue;
                }
            }

            // Wait for notification or sleep briefly
            tokio::select! {
                _ = notify_rx.recv() => {},
                _ = tokio::time::sleep(Duration::from_millis(500)) => {},
            }
        }
    });
}

#[derive(Debug, Clone, Copy)]
struct CliProgress {
    frame: u64,
    total: u64,
    fps: f64,
}

/// Parse a `[j2v-progress] {"frame":..,"total":..,"percent":..,"fps":..}`
/// line emitted by `j2v render --json` when `J2V_PROGRESS=1` is set.
fn parse_progress_line(line: &str) -> Option<CliProgress> {
    let rest = line.trim().strip_prefix("[j2v-progress]")?.trim();
    let val: serde_json::Value = serde_json::from_str(rest).ok()?;
    Some(CliProgress {
        frame: val.get("frame")?.as_u64()?,
        total: val.get("total")?.as_u64()?,
        fps: val.get("fps").and_then(|v| v.as_f64()).unwrap_or(0.0),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CliFailureDetails {
    error: String,
    shader_errors: Option<Vec<serde_json::Value>>,
}

/// Returns `true` when `file_name` matches a J2V-managed TTS WAV artifact:
/// `<nodeId>-hash_<hex>.wav` (>= 8 hex chars) or legacy `<64hex>.wav`.
fn is_managed_tts_wav(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    let Some(stem) = lower.strip_suffix(".wav") else {
        return false;
    };
    if let Some((_prefix, hash)) = stem.rsplit_once("-hash_") {
        return !hash.is_empty() && hash.bytes().all(|b| b.is_ascii_hexdigit()) && hash.len() >= 8;
    }
    stem.len() == 64 && stem.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Returns `true` when `file_name` matches a J2V-managed alignment sidecar (`*.words.json`).
fn is_managed_align_sidecar(file_name: &str) -> bool {
    file_name.to_ascii_lowercase().ends_with(".words.json")
}

/// Captures the set of J2V-managed TTS WAVs and alignment sidecars present in
/// `dir` (and `dir/align`) at job-staging time so post-render sync only deletes
/// files that this job saw and pruned — never files created concurrently.
fn snapshot_tts_cache_dir(
    dir: &Path,
) -> (
    std::collections::HashSet<std::ffi::OsString>,
    std::collections::HashSet<std::ffi::OsString>,
) {
    let mut wavs = std::collections::HashSet::new();
    let mut sidecars = std::collections::HashSet::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(is_managed_tts_wav)
            {
                wavs.insert(entry.file_name());
            }
        }
    }
    let align_dir = dir.join("align");
    if let Ok(entries) = std::fs::read_dir(&align_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(is_managed_align_sidecar)
            {
                sidecars.insert(entry.file_name());
            }
        }
    }
    (wavs, sidecars)
}

/// Snapshots all J2V-managed TTS WAVs and alignment sidecars staged in `job_dir`.
pub(crate) fn snapshot_job_tts_caches(job_dir: &Path) -> crate::models::StagedTtsSnapshot {
    let (assets_tts_wavs, assets_tts_sidecars) =
        snapshot_tts_cache_dir(&job_dir.join("assets").join("tts"));
    let (dot_j2v_wavs, dot_j2v_sidecars) =
        snapshot_tts_cache_dir(&job_dir.join(".j2v").join("cache"));
    crate::models::StagedTtsSnapshot {
        assets_tts_wavs,
        assets_tts_sidecars,
        dot_j2v_wavs,
        dot_j2v_sidecars,
    }
}

/// Syncs a TTS/aligner cache directory (`assets/tts` or `.j2v/cache`) from `src_dir`
/// (ephemeral `job_dir`) back to `dest_dir` (`proj_dir`): copies newly generated WAVs
/// and `align/*.words.json`, and deletes J2V-managed files in `dest_dir` that were
/// present in `staged_wavs`/`staged_sidecars` (if provided) and pruned from `src_dir`,
/// while leaving non-J2V user files and concurrently created files untouched.
fn sync_tts_cache_dir(
    src_dir: &Path,
    dest_dir: &Path,
    staged_wavs: Option<&std::collections::HashSet<std::ffi::OsString>>,
    staged_sidecars: Option<&std::collections::HashSet<std::ffi::OsString>>,
) {
    if !src_dir.is_dir() {
        return;
    }
    if let Err(e) = crate::queue::copy_dir_all(src_dir, dest_dir) {
        warn!(
            "Failed to sync TTS cache directory '{}' -> '{}': {}",
            src_dir.display(),
            dest_dir.display(),
            e
        );
        return;
    }

    if let Ok(entries) = std::fs::read_dir(dest_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let fname = entry.file_name();
            let was_staged = staged_wavs.map_or(true, |set| set.contains(&fname));
            if is_managed_tts_wav(name) && was_staged && !src_dir.join(&fname).is_file() {
                let _ = std::fs::remove_file(&path);
            }
        }
    }

    let dest_align = dest_dir.join("align");
    if dest_align.is_dir() {
        let src_align = src_dir.join("align");
        if let Ok(entries) = std::fs::read_dir(&dest_align) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let fname = entry.file_name();
                let was_staged = staged_sidecars.map_or(true, |set| set.contains(&fname));
                if is_managed_align_sidecar(name) && was_staged && !src_align.join(&fname).is_file() {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
    }
}

/// Syncs generated/pruned TTS audio and word-alignment sidecars from `job_dir`
/// back to `proj_dir` after a successful render job.
#[cfg(test)]
fn sync_job_caches_to_project(job_dir: &Path, proj_dir: &Path) {
    sync_job_caches_to_project_with_snapshot(job_dir, proj_dir, None);
}

/// Snapshot-aware sync of generated/pruned TTS audio and word-alignment sidecars
/// from `job_dir` back to `proj_dir` after a successful render job.
fn sync_job_caches_to_project_with_snapshot(
    job_dir: &Path,
    proj_dir: &Path,
    snapshot: Option<&crate::models::StagedTtsSnapshot>,
) {
    sync_tts_cache_dir(
        &job_dir.join(".j2v").join("cache"),
        &proj_dir.join(".j2v").join("cache"),
        snapshot.map(|s| &s.dot_j2v_wavs),
        snapshot.map(|s| &s.dot_j2v_sidecars),
    );
    sync_tts_cache_dir(
        &job_dir.join("assets").join("tts"),
        &proj_dir.join("assets").join("tts"),
        snapshot.map(|s| &s.assets_tts_wavs),
        snapshot.map(|s| &s.assets_tts_sidecars),
    );
}

fn parse_cli_json_output(stdout_str: &str) -> Option<serde_json::Value> {
    let trimmed = stdout_str.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
        return Some(val);
    }
    trimmed
        .lines()
        .rev()
        .map(str::trim)
        .filter(|line| line.starts_with('{'))
        .find_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
}

fn format_shader_error_item(item: &serde_json::Value) -> Option<String> {
    if let Some(s) = item.as_str() {
        let trimmed = s.trim();
        return (!trimmed.is_empty()).then(|| trimmed.to_string());
    }
    let msg = item
        .get("message")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    if let Some(path) = item
        .get("path")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(format!("[{}] {}", path, msg))
    } else {
        Some(msg.to_string())
    }
}

fn parse_cli_failure(
    stdout_json: Option<&serde_json::Value>,
    stdout_str: &str,
    stderr_str: &str,
    exit_code: Option<i32>,
) -> CliFailureDetails {
    if let Some(val) = stdout_json {
        let shader_errors = val
            .get("shaderErrors")
            .and_then(|v| v.as_array())
            .filter(|arr| !arr.is_empty())
            .cloned();

        let top_error = val
            .get("error")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        if let Some(ref errs) = shader_errors {
            let formatted: Vec<String> = errs.iter().filter_map(format_shader_error_item).collect();
            let err_msg = match (top_error, formatted.is_empty()) {
                (Some(err), false) if formatted.len() == 1 && err == formatted[0] => err,
                (Some(err), false) => {
                    let joined = formatted.join("; ");
                    if joined.contains(&err) {
                        joined
                    } else {
                        format!("{}: {}", err, joined)
                    }
                }
                (Some(err), true) => err,
                (None, false) => formatted.join("; "),
                (None, true) => "Shader validation/compilation failed".to_string(),
            };
            return CliFailureDetails {
                error: err_msg,
                shader_errors,
            };
        }

        if let Some(err) = top_error {
            if err == "Project validation failed" {
                if let Some(first_issue) = val
                    .get("validation")
                    .and_then(|v| v.get("errors"))
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                {
                    if let Some(detail) = format_shader_error_item(first_issue) {
                        return CliFailureDetails {
                            error: format!("{}: {}", err, detail),
                            shader_errors: None,
                        };
                    }
                }
            }
            return CliFailureDetails {
                error: err,
                shader_errors: None,
            };
        }
    }

    let error = if !stderr_str.trim().is_empty() {
        stderr_str.trim().to_string()
    } else if !stdout_str.trim().is_empty() {
        stdout_str.trim().to_string()
    } else {
        format!("Render process exited with code {:?}", exit_code)
    };

    CliFailureDetails {
        error,
        shader_errors: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_progress_line() {
        let p = parse_progress_line(
            "[j2v-progress] {\"frame\":30,\"total\":120,\"percent\":25.0,\"fps\":42.5}",
        )
        .expect("progress line should parse");
        assert_eq!(p.frame, 30);
        assert_eq!(p.total, 120);
        assert!((p.fps - 42.5).abs() < 0.01);

        // Non-progress lines (errors, warnings) must not be mistaken for progress.
        assert!(parse_progress_line("Render failed: boom").is_none());
        assert!(parse_progress_line("[j2v warning] Element overflow").is_none());
        assert!(parse_progress_line("[j2v-progress] not-json").is_none());
        assert!(parse_progress_line("[j2v-progress] {\"frame\":1}").is_none());
    }

    #[test]
    fn test_sync_job_caches_copies_new_tts_and_reflects_pruned_managed_files() {
        let temp = tempfile::Builder::new()
            .prefix("j2v-worker-tts-sync-")
            .tempdir()
            .unwrap();
        let proj_dir = temp.path().join("project");
        let job_dir = temp.path().join("job");

        let proj_tts = proj_dir.join("assets").join("tts");
        let proj_align = proj_tts.join("align");
        let proj_user_sub = proj_tts.join("custom-voice");
        std::fs::create_dir_all(&proj_align).unwrap();
        std::fs::create_dir_all(&proj_user_sub).unwrap();

        // Pre-existing stale J2V-managed files in proj_dir/assets/tts/
        let stale_node_wav = proj_tts.join("vo-old-hash_0123456789abcdef.wav");
        let stale_upper_wav = proj_tts.join("vo-upper-hash_ABCDEF0123456789.WAV");
        let stale_legacy_wav = proj_tts.join(format!("{}.wav", "a".repeat(64)));
        let stale_sidecar = proj_align.join("old-align-key.words.json");
        std::fs::write(&stale_node_wav, b"old-wav").unwrap();
        std::fs::write(&stale_upper_wav, b"old-upper-wav").unwrap();
        std::fs::write(&stale_legacy_wav, b"old-legacy-wav").unwrap();
        std::fs::write(&stale_sidecar, br#"{"words":[]}"#).unwrap();

        // Non-J2V user files that must NEVER be deleted
        let user_wav = proj_tts.join("custom-bgm.wav");
        let user_short_hash = proj_tts.join("my-hash_1234.wav");
        let user_non_hex = proj_tts.join("my-hash_zzzzzzzz.wav");
        let user_note = proj_tts.join("notes.txt");
        let user_align_note = proj_align.join("manual-notes.json");
        let user_sub_file = proj_user_sub.join("take1.wav");
        std::fs::write(&user_wav, b"user-wav").unwrap();
        std::fs::write(&user_short_hash, b"user-short").unwrap();
        std::fs::write(&user_non_hex, b"user-nonhex").unwrap();
        std::fs::write(&user_note, b"keep me").unwrap();
        std::fs::write(&user_align_note, b"{}").unwrap();
        std::fs::write(&user_sub_file, b"sub-wav").unwrap();

        // Job dir after `j2v render`: stale J2V files were pruned, new ones were generated
        let job_tts = job_dir.join("assets").join("tts");
        let job_align = job_tts.join("align");
        std::fs::create_dir_all(&job_align).unwrap();
        let new_node_wav = job_tts.join("vo-new-hash_fedcba9876543210.wav");
        let new_sidecar = job_align.join("new-align-key.words.json");
        std::fs::write(&new_node_wav, b"new-wav-bytes").unwrap();
        std::fs::write(&new_sidecar, br#"{"version":1,"words":[{"text":"hi"}]}"#).unwrap();
        std::fs::write(job_tts.join("custom-bgm.wav"), b"user-wav").unwrap();

        sync_job_caches_to_project(&job_dir, &proj_dir);

        // Newly generated files copied back to proj_dir/assets/tts/
        assert_eq!(
            std::fs::read(proj_tts.join("vo-new-hash_fedcba9876543210.wav")).unwrap(),
            b"new-wav-bytes"
        );
        assert_eq!(
            std::fs::read_to_string(proj_align.join("new-align-key.words.json")).unwrap(),
            r#"{"version":1,"words":[{"text":"hi"}]}"#
        );

        // Pruned J2V-managed files removed from proj_dir/assets/tts/
        assert!(!stale_node_wav.exists(), "stale *-hash_*.wav should be pruned");
        assert!(!stale_upper_wav.exists(), "stale *-hash_*.WAV should be pruned");
        assert!(!stale_legacy_wav.exists(), "stale <64hex>.wav should be pruned");
        assert!(!stale_sidecar.exists(), "stale align/*.words.json should be pruned");

        // Non-J2V user files preserved
        assert!(user_wav.is_file());
        assert!(user_short_hash.is_file());
        assert!(user_non_hex.is_file());
        assert!(user_note.is_file());
        assert!(user_align_note.is_file());
        assert!(user_sub_file.is_file());
    }

    #[tokio::test]
    async fn test_p0_2_queue_stage_and_worker_tts_sync_roundtrip() {
        let temp = tempfile::Builder::new()
            .prefix("j2v-p0-2-roundtrip-")
            .tempdir()
            .unwrap();
        let artifacts = temp.path().join("artifacts");
        let assets = temp.path().join("assets");
        let projects = temp.path().join("projects");
        let proj_dir = projects.join("tts-demo");
        let proj_tts = proj_dir.join("assets").join("tts");
        let proj_align = proj_tts.join("align");
        std::fs::create_dir_all(&proj_align).unwrap();

        std::fs::write(
            proj_dir.join("project.json"),
            r#"{"version":"1.0","meta":{"title":"TTS Demo","width":320,"height":180,"fps":30},"scenes":[{"id":"s1","duration":"1s","nodes":[]}]}"#,
        )
        .unwrap();

        let stale_wav = proj_tts.join("vo-1-hash_1111111111111111.wav");
        let stale_sidecar = proj_align.join("stale_sidecar.words.json");
        let user_file = proj_tts.join("narrator-custom.wav");
        std::fs::write(&stale_wav, b"stale-wav").unwrap();
        std::fs::write(&stale_sidecar, br#"{"words":[]}"#).unwrap();
        std::fs::write(&user_file, b"keep-user-wav").unwrap();

        let (notify_tx, _notify_rx) = tokio::sync::mpsc::channel(4);
        let queue = JobQueue::new(
            &artifacts,
            &assets,
            &projects,
            1,
            crate::auth::AuthConfig::new(None),
            notify_tx,
            PathBuf::from("j2v"),
        );

        let res = queue
            .submit_job(crate::models::SubmitJobRequest {
                project_id: Some("tts-demo".to_string()),
                project: None,
                project_path: None,
                params: Default::default(),
            })
            .await
            .expect("submit_job should succeed");

        let job = queue.get_job(&res.job_id).await.unwrap();
        assert_eq!(
            job.project_dir.as_deref(),
            Some(proj_dir.as_path()),
            "project_id job should record project_dir"
        );

        let job_dir = queue.artifacts_dir.join(&res.job_id);
        let job_tts = job_dir.join("assets").join("tts");
        let job_align = job_tts.join("align");

        // Verify queue.rs staged assets/tts/* and align/*.words.json into job_dir
        assert!(job_tts.join("vo-1-hash_1111111111111111.wav").is_file());
        assert!(job_align.join("stale_sidecar.words.json").is_file());
        assert!(job_tts.join("narrator-custom.wav").is_file());

        // Simulate `j2v render` generating new TTS WAV + sidecar and pruning stale ones
        std::fs::remove_file(job_tts.join("vo-1-hash_1111111111111111.wav")).unwrap();
        std::fs::remove_file(job_align.join("stale_sidecar.words.json")).unwrap();
        std::fs::write(job_tts.join("vo-1-hash_2222222222222222.wav"), b"fresh-wav").unwrap();
        std::fs::write(
            job_align.join("fresh_sidecar.words.json"),
            br#"{"version":1,"words":[{"text":"hello"}]}"#,
        )
        .unwrap();

        sync_job_caches_to_project(&job_dir, job.project_dir.as_deref().unwrap());

        assert_eq!(
            std::fs::read(proj_tts.join("vo-1-hash_2222222222222222.wav")).unwrap(),
            b"fresh-wav"
        );
        assert!(proj_align.join("fresh_sidecar.words.json").is_file());
        assert!(!stale_wav.exists());
        assert!(!stale_sidecar.exists());
        assert!(user_file.is_file());
    }

    #[test]
    fn test_parse_cli_failure_prefers_json_shader_errors_over_stderr_warnings() {
        let stdout = r#"{"success":false,"error":"Invalid GLSL syntax","shaderErrors":[{"path":"/scenes/0/nodes/0/attrs/glsl","message":"Invalid GLSL syntax","scene":"s1","nodeId":"sh1"}]}"#;
        let stderr = "Warning: encoder 'nvenc' fell back to 'libx264' (not available).\n";
        let parsed = parse_cli_json_output(stdout);
        let details = parse_cli_failure(parsed.as_ref(), stdout, stderr, Some(1));

        assert!(details.error.contains("Invalid GLSL syntax"), "got {}", details.error);
        assert!(details.error.contains("/scenes/0/nodes/0/attrs/glsl"), "got {}", details.error);
        assert!(!details.error.contains("nvenc"), "stderr warning masked JSON error: {}", details.error);
        let errs = details.shader_errors.expect("shader_errors should be preserved");
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0]["nodeId"], "sh1");

        // Runtime shader errors (string array) also surface cleanly.
        let rt_stdout = r#"{"success":false,"error":"Runtime shader error in s1","shaderErrors":["Runtime shader error in s1"]}"#;
        let rt_parsed = parse_cli_json_output(rt_stdout);
        let rt_details = parse_cli_failure(rt_parsed.as_ref(), rt_stdout, "Warning: audio", Some(1));
        assert_eq!(rt_details.error, "Runtime shader error in s1");
        assert_eq!(rt_details.shader_errors.as_ref().map(|v| v.len()), Some(1));

        // Non-JSON failures fall back to stderr.
        let plain = parse_cli_failure(None, "", "FFmpeg crashed", Some(1));
        assert_eq!(plain.error, "FFmpeg crashed");
        assert!(plain.shader_errors.is_none());
    }

    #[test]
    fn test_snapshot_sync_preserves_concurrently_created_tts_files() {
        let temp = tempfile::Builder::new()
            .prefix("j2v-worker-tts-concurrent-")
            .tempdir()
            .unwrap();
        let proj_dir = temp.path().join("project");
        let job_dir = temp.path().join("job");

        let proj_tts = proj_dir.join("assets").join("tts");
        let proj_align = proj_tts.join("align");
        std::fs::create_dir_all(&proj_align).unwrap();

        // Pre-existing stale files present when the job was staged.
        let stale_wav = proj_tts.join("vo-old-hash_1111111111111111.wav");
        let stale_sidecar = proj_align.join("old_key.words.json");
        std::fs::write(&stale_wav, b"stale").unwrap();
        std::fs::write(&stale_sidecar, br#"{"words":[]}"#).unwrap();

        // Stage into job_dir and capture the pre-render snapshot.
        let job_tts = job_dir.join("assets").join("tts");
        crate::queue::copy_dir_all(&proj_tts, &job_tts).unwrap();
        let snapshot = snapshot_job_tts_caches(&job_dir);

        // Simulate a concurrent job or `preview_voice` writing new managed files
        // directly into proj_dir/assets/tts/ AFTER this job was staged.
        let concurrent_wav = proj_tts.join("vo-concurrent-hash_3333333333333333.wav");
        let concurrent_sidecar = proj_align.join("concurrent_key.words.json");
        std::fs::write(&concurrent_wav, b"concurrent-wav").unwrap();
        std::fs::write(&concurrent_sidecar, br#"{"words":[{"text":"hi"}]}"#).unwrap();

        // Simulate this job pruning stale files and generating its own fresh file.
        std::fs::remove_file(job_tts.join("vo-old-hash_1111111111111111.wav")).unwrap();
        std::fs::remove_file(job_tts.join("align").join("old_key.words.json")).unwrap();
        std::fs::write(job_tts.join("vo-fresh-hash_2222222222222222.wav"), b"fresh-wav").unwrap();

        sync_job_caches_to_project_with_snapshot(&job_dir, &proj_dir, Some(&snapshot));

        assert!(!stale_wav.exists(), "staged stale WAV removed by render must be deleted");
        assert!(!stale_sidecar.exists(), "staged stale sidecar removed by render must be deleted");
        assert_eq!(
            std::fs::read(proj_tts.join("vo-fresh-hash_2222222222222222.wav")).unwrap(),
            b"fresh-wav"
        );
        assert_eq!(
            std::fs::read(&concurrent_wav).unwrap(),
            b"concurrent-wav",
            "concurrently created WAV not in snapshot must be preserved"
        );
        assert!(
            concurrent_sidecar.is_file(),
            "concurrently created sidecar not in snapshot must be preserved"
        );
    }
}

async fn run_render_job(queue: JobQueue, job_id: String) {
    queue.active_renders.fetch_add(1, Ordering::SeqCst);

    // Update job to Rendering
    let (job_dir, output_file, params, output_filename, project_dir, staged_tts_snapshot) = {
        let mut jobs = queue.jobs.write().await;
        let Some(job) = jobs.get_mut(&job_id) else {
            queue.active_renders.fetch_sub(1, Ordering::SeqCst);
            return;
        };

        if job.status == JobStatus::Cancelled {
            queue.active_renders.fetch_sub(1, Ordering::SeqCst);
            return;
        }

        job.status = JobStatus::Rendering;
        job.started_at = Some(Utc::now());
        // Real progress arrives from the CLI's frame counter; this is just
        // the "spawned, not yet rendering" floor.
        job.progress = 0.01;
        job.current_frame = 0;
        job.total_frames = 0;

        let job_dir = crate::queue::to_absolute_path(queue.artifacts_dir.join(&job_id));
        std::fs::create_dir_all(&job_dir).ok();
        let output_file = job_dir.join(&job.output_filename);

        (
            job_dir,
            output_file,
            job.params.clone(),
            job.output_filename.clone(),
            job.project_dir.clone(),
            job.staged_tts_snapshot.clone(),
        )
    };

    // Setup cancellation channel
    let (cancel_tx, mut cancel_rx) = oneshot::channel::<()>();
    {
        let mut senders = queue.cancel_senders.write().await;
        senders.insert(job_id.clone(), cancel_tx);
    }

    info!("Starting render worker for job '{}' -> {}", job_id, output_filename);

    // Build j2v command inside the isolated job artifact directory
    let mut cmd = Command::new(&queue.j2v_binary);
    cmd.current_dir(&job_dir);
    cmd.kill_on_drop(true);
    cmd.arg("render")
        .arg("project.json")
        .arg("-o")
        .arg(&output_filename)
        .arg("--json");

    if let Some(fps) = params.fps {
        cmd.arg("--fps").arg(fps.to_string());
    }
    if let Some(ref enc) = params.encoder {
        cmd.arg("--encoder").arg(enc);
    }
    if let Some(crf) = params.crf {
        cmd.arg("--crf").arg(crf.to_string());
    }
    if let Some(ref preset) = params.preset {
        cmd.arg("--preset").arg(preset);
    }
    if params.alpha.unwrap_or(false) {
        cmd.arg("--alpha");
    }
    // Ask the CLI for machine-readable progress lines on stderr.
    cmd.env("J2V_PROGRESS", "1");

    // Configure timeout (default: 30 minutes / J2V_RENDER_TIMEOUT, overridden by job params)
    let timeout_secs = params.timeout_seconds.unwrap_or(queue.default_render_timeout);
    let timeout_duration = Duration::from_secs(timeout_secs);

    let start_instant = std::time::Instant::now();

    // Spawn child process (process isolation)
    let child_res = cmd.stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn();

    let mut child = match child_res {
        Ok(c) => c,
        Err(e) => {
            error!("Failed to spawn j2v process for job '{}': {}", job_id, e);
            let mut jobs = queue.jobs.write().await;
            if let Some(j) = jobs.get_mut(&job_id) {
                j.status = JobStatus::Failed;
                j.completed_at = Some(Utc::now());
                j.error = Some(format!("Failed to spawn j2v executable '{:?}': {}", queue.j2v_binary, e));
            }
            queue.active_renders.fetch_sub(1, Ordering::SeqCst);
            let mut senders = queue.cancel_senders.write().await;
            senders.remove(&job_id);
            let _ = queue.notify_tx.try_send(());
            return;
        }
    };

    // Assign process to Windows Job Object so all child processes
    // (including ffmpeg) are guaranteed to terminate if the server process ends.
    if let Some(ref jo) = *queue.job_object {
        jo.assign_child(&child);
    }

    // Take stdout & stderr handles for non-blocking read
    let stdout_fut = child.stdout.take().map(|mut out| {
        tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            let mut buf = Vec::new();
            let _ = out.read_to_end(&mut buf).await;
            buf
        })
    });

    // stderr is streamed line-by-line: the CLI emits `[j2v-progress] {...}`
    // lines while frames are produced, which we turn into live job progress.
    // Any other line is kept for the failure message.
    let stderr_fut = child.stderr.take().map(|err| {
        let queue = queue.clone();
        let job_id = job_id.clone();
        tokio::spawn(async move {
            use tokio::io::{AsyncBufReadExt, BufReader};
            let mut lines = BufReader::new(err).lines();
            let mut kept = String::new();

            while let Ok(Some(line)) = lines.next_line().await {
                if let Some(p) = parse_progress_line(&line) {
                    if p.total > 0 {
                        let mut jobs = queue.jobs.write().await;
                        if let Some(j) = jobs.get_mut(&job_id) {
                            // Cap below 1.0: 100% is only reported once the
                            // process exits and the artifact exists.
                            j.progress =
                                (p.frame as f32 / p.total as f32).clamp(0.0, 0.99);
                            j.current_frame = p.frame;
                            j.total_frames = p.total;
                            if p.fps > 0.0 {
                                j.fps = p.fps;
                            }
                            if let Some(started) = j.started_at {
                                j.elapsed_seconds =
                                    (Utc::now() - started).num_milliseconds().max(0) as f64
                                        / 1000.0;
                            }
                        }
                    }
                    continue;
                }
                if !kept.is_empty() {
                    kept.push('\n');
                }
                kept.push_str(&line);
            }

            kept.into_bytes()
        })
    });

    // Monitor child process with cancellation and watchdog timeout
    let mut killed = false;
    let mut timeout_occurred = false;

    let wait_result = tokio::select! {
        res = child.wait() => {
            Some(res)
        }
        _ = &mut cancel_rx => {
            info!("Cancellation received for job '{}'", job_id);
            let _ = child.kill().await;
            killed = true;
            None
        }
        _ = tokio::time::sleep(timeout_duration) => {
            warn!("Watchdog timeout ({}s) triggered for job '{}'", timeout_secs, job_id);
            let _ = child.kill().await;
            timeout_occurred = true;
            None
        }
    };

    let stdout_bytes = if let Some(handle) = stdout_fut {
        handle.await.unwrap_or_default()
    } else {
        Vec::new()
    };

    let stderr_bytes = if let Some(handle) = stderr_fut {
        handle.await.unwrap_or_default()
    } else {
        Vec::new()
    };

    let elapsed = start_instant.elapsed().as_secs_f64();

    let stdout_str = String::from_utf8_lossy(&stdout_bytes);
    let stderr_str = String::from_utf8_lossy(&stderr_bytes);
    let stdout_json = parse_cli_json_output(&stdout_str);
    let json_reported_failure = stdout_json
        .as_ref()
        .and_then(|v| v.get("success"))
        .and_then(|v| v.as_bool())
        == Some(false);
    let render_succeeded = !killed
        && !timeout_occurred
        && matches!(wait_result, Some(Ok(exit_status)) if exit_status.success())
        && output_file.exists()
        && !json_reported_failure;

    // Sync newly generated TTS audio and word sidecar cache back to project workspace
    // under the per-project mutex BEFORE marking the job Completed so callers see
    // updated caches immediately and concurrent jobs never race or delete each other's files.
    if render_succeeded {
        if let Some(ref proj_dir) = project_dir {
            let sync_lock = queue.project_sync_lock(proj_dir).await;
            let _sync_guard = sync_lock.lock().await;
            sync_job_caches_to_project_with_snapshot(
                &job_dir,
                proj_dir,
                staged_tts_snapshot.as_ref(),
            );
        }
    }

    // Update job status in database
    {
        let mut jobs = queue.jobs.write().await;
        if let Some(j) = jobs.get_mut(&job_id) {
            j.elapsed_seconds = elapsed;
            j.completed_at = Some(Utc::now());

            if killed {
                j.status = JobStatus::Cancelled;
                j.error = Some("Render job cancelled by user".to_string());
            } else if timeout_occurred {
                j.status = JobStatus::Failed;
                j.error = Some(format!("Watchdog timeout: render exceeded limit of {} seconds", timeout_secs));
            } else if let Some(Ok(exit_status)) = wait_result {
                if exit_status.success() && output_file.exists() && !json_reported_failure {
                    let file_size = std::fs::metadata(&output_file).map(|m| m.len()).unwrap_or(0);
                    j.status = JobStatus::Completed;
                    j.progress = 1.0;
                    j.video_size_bytes = Some(file_size);
                    j.video_path = Some(output_file.clone());
                    j.video_url = Some(format!("/artifacts/{}/{}", job_id, output_filename));

                    // Attempt to parse JSON stats output
                    if let Some(ref val) = stdout_json {
                        if let Some(frames) = val.get("totalFrames").and_then(|v| v.as_u64()) {
                            j.total_frames = frames;
                            j.current_frame = frames;
                        }
                        if let Some(render_fps) = val.get("renderFps").and_then(|v| v.as_f64()) {
                            j.fps = render_fps;
                        }
                    }

                    info!("Job '{}' completed successfully in {:.2}s ({:.1} fps)", job_id, elapsed, j.fps);
                } else {
                    if json_reported_failure && output_file.exists() {
                        let _ = std::fs::remove_file(&output_file);
                    }
                    let failure = parse_cli_failure(
                        stdout_json.as_ref(),
                        &stdout_str,
                        &stderr_str,
                        exit_status.code(),
                    );

                    error!("Job '{}' failed: {}", job_id, failure.error);
                    j.status = JobStatus::Failed;
                    j.error = Some(failure.error);
                    j.shader_errors = failure.shader_errors;
                }
            } else if let Some(Err(e)) = wait_result {
                j.status = JobStatus::Failed;
                j.error = Some(format!("Failed to wait for process: {}", e));
            }
        }
    }

    queue.active_renders.fetch_sub(1, Ordering::SeqCst);
    {
        let mut senders = queue.cancel_senders.write().await;
        senders.remove(&job_id);
    }

    // Trigger next pending job
    let _ = queue.notify_tx.try_send(());
}
