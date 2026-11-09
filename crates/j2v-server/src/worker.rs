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
}

async fn run_render_job(queue: JobQueue, job_id: String) {
    queue.active_renders.fetch_add(1, Ordering::SeqCst);

    // Update job to Rendering
    let (job_dir, output_file, params, output_filename, project_dir) = {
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

        (job_dir, output_file, job.params.clone(), job.output_filename.clone(), job.project_dir.clone())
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
                let stdout_str = String::from_utf8_lossy(&stdout_bytes);
                let stderr_str = String::from_utf8_lossy(&stderr_bytes);

                if exit_status.success() && output_file.exists() {
                    let file_size = std::fs::metadata(&output_file).map(|m| m.len()).unwrap_or(0);
                    j.status = JobStatus::Completed;
                    j.progress = 1.0;
                    j.video_size_bytes = Some(file_size);
                    j.video_path = Some(output_file.clone());
                    j.video_url = Some(format!("/artifacts/{}/{}", job_id, output_filename));

                    // Attempt to parse JSON stats output
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&stdout_str) {
                        if let Some(frames) = val.get("totalFrames").and_then(|v| v.as_u64()) {
                            j.total_frames = frames;
                            j.current_frame = frames;
                        }
                        if let Some(render_fps) = val.get("renderFps").and_then(|v| v.as_f64()) {
                            j.fps = render_fps;
                        }
                    }

                    info!("Job '{}' completed successfully in {:.2}s ({:.1} fps)", job_id, elapsed, j.fps);

                    // Sync newly generated TTS audio and word sidecar cache back to project workspace
                    if let Some(ref proj_dir) = project_dir {
                        let job_cache = job_dir.join(".j2v").join("cache");
                        if job_cache.is_dir() {
                            let dest_cache = proj_dir.join(".j2v").join("cache");
                            let _ = crate::queue::copy_dir_all(&job_cache, &dest_cache);
                        }
                    }
                } else {
                    let err_msg = if !stderr_str.trim().is_empty() {
                        stderr_str.trim().to_string()
                    } else if !stdout_str.trim().is_empty() {
                        stdout_str.trim().to_string()
                    } else {
                        format!("Render process exited with code {:?}", exit_status.code())
                    };

                    error!("Job '{}' failed: {}", job_id, err_msg);
                    j.status = JobStatus::Failed;
                    j.error = Some(err_msg);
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
