use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use chrono::Utc;
use tokio::sync::{Mutex, RwLock};
use uuid::Uuid;

use crate::auth::AuthConfig;
use crate::models::{JobRecord, JobStatus, ServerStats, SubmitJobRequest, SubmitJobResponse};

#[derive(Clone)]
pub struct JobQueue {
    pub jobs: Arc<RwLock<HashMap<String, JobRecord>>>,
    pub order: Arc<RwLock<Vec<String>>>,
    pub pending: Arc<Mutex<VecDeque<String>>>,
    pub cancel_senders: Arc<RwLock<HashMap<String, tokio::sync::oneshot::Sender<()>>>>,
    pub active_renders: Arc<AtomicUsize>,
    pub max_concurrency: usize,
    pub artifacts_dir: PathBuf,
    pub assets_dir: PathBuf,
    pub start_time: Instant,
    pub auth: Arc<AuthConfig>,
    pub notify_tx: tokio::sync::mpsc::Sender<()>,
    pub j2v_binary: PathBuf,
}

impl JobQueue {
    pub fn new(
        artifacts_dir: impl AsRef<Path>,
        assets_dir: impl AsRef<Path>,
        max_concurrency: usize,
        auth: AuthConfig,
        notify_tx: tokio::sync::mpsc::Sender<()>,
        j2v_binary: PathBuf,
    ) -> Self {
        let artifacts_path = artifacts_dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&artifacts_path).ok();

        let assets_path = assets_dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&assets_path).ok();

        Self {
            jobs: Arc::new(RwLock::new(HashMap::new())),
            order: Arc::new(RwLock::new(Vec::new())),
            pending: Arc::new(Mutex::new(VecDeque::new())),
            cancel_senders: Arc::new(RwLock::new(HashMap::new())),
            active_renders: Arc::new(AtomicUsize::new(0)),
            max_concurrency: max_concurrency.max(1),
            artifacts_dir: artifacts_path,
            assets_dir: assets_path,
            start_time: Instant::now(),
            auth: Arc::new(auth),
            notify_tx,
            j2v_binary,
        }
    }

    pub async fn submit_job(&self, req: SubmitJobRequest) -> Result<SubmitJobResponse, String> {
        let job_id = format!("job_{}", &Uuid::new_v4().to_string()[..8]);

        // Validate that either inline project JSON or project_path was given
        if req.project.is_none() && req.project_path.is_none() {
            return Err("Must provide either 'project' JSON object or 'projectPath' file path.".to_string());
        }

        // Extract or default title
        let title = if let Some(ref val) = req.project {
            val.get("meta")
                .and_then(|m| m.get("title"))
                .and_then(|t| t.as_str())
                .unwrap_or("video")
                .to_string()
        } else if let Some(ref path) = req.project_path {
            Path::new(path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("video")
                .to_string()
        } else {
            "video".to_string()
        };

        let safe_title = title
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect::<String>();

        let ext = if req.params.alpha.unwrap_or(false) { "webm" } else { "mp4" };
        let output_filename = format!("{}.{}", safe_title, ext);

        // Create job artifact folder
        let job_dir = self.artifacts_dir.join(&job_id);
        std::fs::create_dir_all(&job_dir).map_err(|e| format!("Failed to create job directory: {}", e))?;

        // Save project JSON to disk
        let project_json_path = job_dir.join("project.json");
        if let Some(ref val) = req.project {
            let json_str = serde_json::to_string_pretty(val)
                .map_err(|e| format!("Failed to serialize project JSON: {}", e))?;
            std::fs::write(&project_json_path, json_str)
                .map_err(|e| format!("Failed to write project JSON: {}", e))?;
        } else if let Some(ref src_path) = req.project_path {
            std::fs::copy(src_path, &project_json_path)
                .map_err(|e| format!("Failed to copy project from '{}': {}", src_path, e))?;
        }

        let record = JobRecord {
            id: job_id.clone(),
            title,
            status: JobStatus::Queued,
            progress: 0.0,
            current_frame: 0,
            total_frames: 0,
            fps: 0.0,
            created_at: Utc::now(),
            started_at: None,
            completed_at: None,
            elapsed_seconds: 0.0,
            video_url: None,
            video_path: None,
            video_size_bytes: None,
            error: None,
            params: req.params,
            output_filename,
        };

        // Insert into storage
        {
            let mut jobs = self.jobs.write().await;
            jobs.insert(job_id.clone(), record);
        }
        {
            let mut order = self.order.write().await;
            order.push(job_id.clone());
        }

        let queue_pos = {
            let mut pending = self.pending.lock().await;
            pending.push_back(job_id.clone());
            pending.len()
        };

        // Notify worker to process
        let _ = self.notify_tx.try_send(());

        Ok(SubmitJobResponse {
            job_id: job_id.clone(),
            status: JobStatus::Queued,
            queue_position: queue_pos,
            message: format!("Job successfully queued at position #{}", queue_pos),
            check_url: format!("/api/jobs/{}", job_id),
            estimated_duration_seconds: None,
        })
    }

    pub async fn get_job(&self, id: &str) -> Option<JobRecord> {
        let jobs = self.jobs.read().await;
        jobs.get(id).cloned()
    }

    pub async fn list_jobs(&self) -> Vec<JobRecord> {
        let jobs = self.jobs.read().await;
        let order = self.order.read().await;

        let mut res = Vec::new();
        // Return in reverse chronological order (newest first)
        for id in order.iter().rev() {
            if let Some(j) = jobs.get(id) {
                res.push(j.clone());
            }
        }
        res
    }

    pub async fn cancel_job(&self, id: &str) -> Result<bool, String> {
        let mut cancelled = false;

        // 1. Remove from pending queue if not yet started
        {
            let mut pending = self.pending.lock().await;
            if let Some(pos) = pending.iter().position(|x| x == id) {
                pending.remove(pos);
                cancelled = true;
            }
        }

        // 2. Trigger cancellation channel if actively rendering
        {
            let mut cancel_map = self.cancel_senders.write().await;
            if let Some(sender) = cancel_map.remove(id) {
                let _ = sender.send(());
                cancelled = true;
            }
        }

        // 3. Mark status in storage
        {
            let mut jobs = self.jobs.write().await;
            if let Some(job) = jobs.get_mut(id) {
                if job.status == JobStatus::Queued || job.status == JobStatus::Rendering {
                    job.status = JobStatus::Cancelled;
                    job.completed_at = Some(Utc::now());
                    job.error = Some("Cancelled by user request".to_string());
                    cancelled = true;
                }
            } else {
                return Err(format!("Job '{}' not found", id));
            }
        }

        Ok(cancelled)
    }

    pub async fn get_stats(&self) -> ServerStats {
        let jobs = self.jobs.read().await;
        let pending = self.pending.lock().await;

        let mut queued = 0;
        let mut active = 0;
        let mut completed = 0;
        let mut failed = 0;

        for j in jobs.values() {
            match j.status {
                JobStatus::Queued => queued += 1,
                JobStatus::Rendering => active += 1,
                JobStatus::Completed => completed += 1,
                JobStatus::Failed | JobStatus::Cancelled => failed += 1,
            }
        }

        ServerStats {
            uptime_seconds: self.start_time.elapsed().as_secs(),
            total_jobs: jobs.len(),
            queued_jobs: pending.len().max(queued),
            active_jobs: self.active_renders.load(Ordering::Relaxed).max(active),
            completed_jobs: completed,
            failed_jobs: failed,
            max_concurrency: self.max_concurrency,
            auth_required: self.auth.is_required(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            services: None,
        }
    }
}
