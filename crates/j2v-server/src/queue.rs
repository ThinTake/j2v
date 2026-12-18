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
    pub project_sync_locks: Arc<RwLock<HashMap<PathBuf, Arc<Mutex<()>>>>>,
    pub active_renders: Arc<AtomicUsize>,
    pub max_concurrency: usize,
    pub artifacts_dir: PathBuf,
    pub assets_dir: PathBuf,
    pub projects_dir: PathBuf,
    pub start_time: Instant,
    pub auth: Arc<AuthConfig>,
    pub notify_tx: tokio::sync::mpsc::Sender<()>,
    pub j2v_binary: PathBuf,
    pub job_object: Arc<Option<crate::job_object::ServerJobObject>>,
    pub default_render_timeout: u64,
}

pub fn to_absolute_path(p: impl AsRef<Path>) -> PathBuf {
    let p = p.as_ref();
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().map(|cwd| cwd.join(p)).unwrap_or_else(|_| p.to_path_buf())
    }
}

impl JobQueue {
    pub fn new(
        artifacts_dir: impl AsRef<Path>,
        assets_dir: impl AsRef<Path>,
        projects_dir: impl AsRef<Path>,
        max_concurrency: usize,
        auth: AuthConfig,
        notify_tx: tokio::sync::mpsc::Sender<()>,
        j2v_binary: PathBuf,
    ) -> Self {
        let artifacts_path = to_absolute_path(artifacts_dir);
        std::fs::create_dir_all(&artifacts_path).ok();

        let assets_path = to_absolute_path(assets_dir);
        std::fs::create_dir_all(&assets_path).ok();

        let projects_path = to_absolute_path(projects_dir);
        std::fs::create_dir_all(&projects_path).ok();

        let j2v_bin = to_absolute_path(j2v_binary);
        let job_obj = Arc::new(crate::job_object::ServerJobObject::new());
        let default_timeout = std::env::var("J2V_RENDER_TIMEOUT")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(1800)
            .max(10);

        Self {
            jobs: Arc::new(RwLock::new(HashMap::new())),
            order: Arc::new(RwLock::new(Vec::new())),
            pending: Arc::new(Mutex::new(VecDeque::new())),
            cancel_senders: Arc::new(RwLock::new(HashMap::new())),
            project_sync_locks: Arc::new(RwLock::new(HashMap::new())),
            active_renders: Arc::new(AtomicUsize::new(0)),
            max_concurrency: max_concurrency.max(1),
            artifacts_dir: artifacts_path,
            assets_dir: assets_path,
            projects_dir: projects_path,
            start_time: Instant::now(),
            auth: Arc::new(auth),
            notify_tx,
            j2v_binary: j2v_bin,
            job_object: job_obj,
            default_render_timeout: default_timeout,
        }
    }

    /// Set default render watchdog timeout in seconds
    pub fn with_render_timeout(mut self, timeout: u64) -> Self {
        self.default_render_timeout = timeout.max(10);
        self
    }

    /// Returns a per-project mutex used to serialize staging and post-render
    /// TTS cache syncs targeting the same project workspace directory.
    pub async fn project_sync_lock(&self, project_dir: &Path) -> Arc<Mutex<()>> {
        let key = std::fs::canonicalize(project_dir).unwrap_or_else(|_| project_dir.to_path_buf());
        {
            let locks = self.project_sync_locks.read().await;
            if let Some(lock) = locks.get(&key) {
                return Arc::clone(lock);
            }
        }
        let mut locks = self.project_sync_locks.write().await;
        Arc::clone(locks.entry(key).or_insert_with(|| Arc::new(Mutex::new(()))))
    }

    /// Cancel all currently rendering jobs (e.g. during server shutdown).
    pub async fn cancel_all_renders(&self) {
        let mut senders = self.cancel_senders.write().await;
        for (job_id, sender) in senders.drain() {
            tracing::info!("Cancelling render job '{}' for server shutdown", job_id);
            let _ = sender.send(());
        }
    }

    pub async fn submit_job(&self, req: SubmitJobRequest) -> Result<SubmitJobResponse, String> {
        let job_id = format!("job_{}", &Uuid::new_v4().to_string()[..8]);

        // Validate that either inline project JSON, project_path or project_id was given
        if req.project.is_none() && req.project_path.is_none() && req.project_id.is_none() {
            return Err("Must provide either 'projectId', 'project' JSON object, or 'projectPath' file path.".to_string());
        }

        // Determine base directory for external refs ($ref), templates, scenes, scripts, assets
        let (base_dir, project_id_opt) = if let Some(ref pid) = req.project_id {
            let clean_pid = crate::projects::sanitize_project_id(pid)?;
            let p_dir = self.projects_dir.join(&clean_pid);
            if !p_dir.exists() {
                return Err(format!("Project '{}' not found in projects directory", clean_pid));
            }
            (p_dir, Some(clean_pid))
        } else if let Some(ref src_path) = req.project_path {
            (j2v_types::project_base_dir(Path::new(src_path)).to_path_buf(), None)
        } else {
            (std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")), None)
        };

        // Parse or take raw project JSON value
        let raw_val: serde_json::Value = if let Some(val) = req.project.clone() {
            val
        } else if let Some(ref src_path) = req.project_path {
            let text = std::fs::read_to_string(src_path)
                .map_err(|e| format!("Failed to read project from '{}': {}", src_path, e))?;
            serde_json::from_str(&text)
                .map_err(|e| format!("Failed to parse project JSON from '{}': {}", src_path, e))?
        } else if project_id_opt.is_some() {
            let project_file = base_dir.join("project.json");
            let text = std::fs::read_to_string(&project_file)
                .map_err(|e| format!("Failed to read project.json from '{}': {}", project_file.display(), e))?;
            serde_json::from_str(&text)
                .map_err(|e| format!("Failed to parse project.json from '{}': {}", project_file.display(), e))?
        } else {
            return Err("Must provide either 'projectId', 'project' JSON object, or 'projectPath' file path.".to_string());
        };

        // Extract or default title
        let title = raw_val
            .get("meta")
            .and_then(|m| m.get("title"))
            .and_then(|t| t.as_str())
            .map(|s| s.to_string())
            .or_else(|| {
                req.project_path.as_ref().and_then(|path| {
                    Path::new(path)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .map(|s| s.to_string())
                })
            })
            .or_else(|| req.project_id.clone())
            .unwrap_or_else(|| "video".to_string());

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

        // 1. Bundle $ref external scene files into monolithic structure
        let bundled_val = j2v_types::bundle_project_value(&raw_val, &base_dir)
            .unwrap_or(raw_val);

        // 2. Pre-expand templates so that the queued project in job sandbox is 100% self-contained
        let mut final_val = match j2v_template::expand_project_value_full(bundled_val.clone(), &base_dir) {
            Ok((expanded, _stats)) => expanded,
            Err(e) => {
                tracing::warn!("Template expansion warning during job submission: {}. Continuing with bundled spec.", e);
                bundled_val
            }
        };

        // 3. Remove "templates" registry if all templates were expanded into native primitives
        if let Some(obj) = final_val.as_object_mut() {
            obj.remove("templates");
        }

        // Save self-contained project.json to job directory
        let project_json_path = job_dir.join("project.json");
        let json_str = serde_json::to_string_pretty(&final_val)
            .map_err(|e| format!("Failed to serialize project JSON: {}", e))?;
        std::fs::write(&project_json_path, json_str)
            .map_err(|e| format!("Failed to write project JSON: {}", e))?;

        let project_dir_opt = if (req.project_id.is_some() || req.project_path.is_some())
            && base_dir.is_dir()
        {
            Some(base_dir.clone())
        } else {
            None
        };

        // 4. Additionally stage project subdirectories into job_dir if present,
        // serialized per project_dir so concurrent jobs/syncs see a consistent TTS snapshot.
        let staged_tts_snapshot = if let Some(ref proj_dir) = project_dir_opt {
            let sync_lock = self.project_sync_lock(proj_dir).await;
            let _sync_guard = sync_lock.lock().await;
            for sub in &["templates", "scenes", "scripts", "assets", "shaders"] {
                let src = base_dir.join(sub);
                if src.is_dir() {
                    let dst = job_dir.join(sub);
                    let _ = copy_dir_all(&src, &dst);
                }
            }

            // 4b. Stage project audio/TTS & aligner cache into job_dir if present
            let project_cache = base_dir.join(".j2v").join("cache");
            if project_cache.is_dir() {
                let dst_cache = job_dir.join(".j2v").join("cache");
                let _ = copy_dir_all(&project_cache, &dst_cache);
            }
            Some(crate::worker::snapshot_job_tts_caches(&job_dir))
        } else {
            for sub in &["templates", "scenes", "scripts", "assets", "shaders"] {
                let src = base_dir.join(sub);
                if src.is_dir() {
                    let dst = job_dir.join(sub);
                    let _ = copy_dir_all(&src, &dst);
                }
            }

            // 4b. Stage project audio/TTS & aligner cache into job_dir if present
            let project_cache = base_dir.join(".j2v").join("cache");
            if project_cache.is_dir() {
                let dst_cache = job_dir.join(".j2v").join("cache");
                let _ = copy_dir_all(&project_cache, &dst_cache);
            }
            None
        };

        // 5. If global assets_dir exists, stage any assets into job_dir/assets that aren't already present
        if self.assets_dir.is_dir() {
            let dst_assets = job_dir.join("assets");
            std::fs::create_dir_all(&dst_assets).ok();
            if let Ok(entries) = std::fs::read_dir(&self.assets_dir) {
                for entry in entries.flatten() {
                    let dest = dst_assets.join(entry.file_name());
                    if !dest.exists() {
                        let _ = std::fs::copy(entry.path(), dest);
                    }
                }
            }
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
            shader_errors: None,
            params: req.params,
            output_filename,
            project_dir: project_dir_opt,
            staged_tts_snapshot,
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

pub(crate) fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dest_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dest_path)?;
        } else {
            std::fs::copy(entry.path(), dest_path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_to_absolute_path() {
        let rel = Path::new(".j2v/artifacts");
        let abs = to_absolute_path(rel);
        assert!(abs.is_absolute());
        assert!(abs.ends_with("artifacts"));
    }

    #[tokio::test]
    async fn test_submit_job_absolute_artifacts() {
        let temp_dir = std::path::PathBuf::from(".j2v/test_queue_temp").join(Uuid::new_v4().to_string());
        std::fs::create_dir_all(&temp_dir).unwrap();

        let artifacts = temp_dir.join("artifacts");
        let assets = temp_dir.join("assets");
        let projects = temp_dir.join("projects");

        let (notify_tx, _notify_rx) = tokio::sync::mpsc::channel(10);
        let queue = JobQueue::new(
            &artifacts,
            &assets,
            &projects,
            2,
            AuthConfig::new(None),
            notify_tx,
            PathBuf::from("j2v"),
        );

        assert!(queue.artifacts_dir.is_absolute());
        assert!(queue.artifacts_dir.exists());

        let submit_res = queue
            .submit_job(SubmitJobRequest {
                project_id: None,
                project: Some(json!({
                    "version": "1.0",
                    "meta": { "title": "Absolute Path Test", "width": 640, "height": 360, "fps": 30 },
                    "scenes": [{ "id": "s1", "duration": "1s", "nodes": [] }]
                })),
                project_path: None,
                params: Default::default(),
            })
            .await
            .expect("job should submit successfully");

        let job_dir = queue.artifacts_dir.join(&submit_res.job_id);
        assert!(job_dir.exists());
        let project_json = job_dir.join("project.json");
        assert!(project_json.exists());

        let content = std::fs::read_to_string(&project_json).unwrap();
        assert!(content.contains("Absolute Path Test"));

        // Inline jobs must not bind project_dir to CWD.
        let inline_job = queue.get_job(&submit_res.job_id).await.unwrap();
        assert!(inline_job.project_dir.is_none());

        // Path traversal projectId must be rejected.
        let bad_res = queue
            .submit_job(SubmitJobRequest {
                project_id: Some("../escape".to_string()),
                project: None,
                project_path: None,
                params: Default::default(),
            })
            .await;
        assert!(bad_res.is_err());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
