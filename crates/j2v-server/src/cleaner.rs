use std::time::{Duration, SystemTime};
use tracing::{info, warn};

use crate::models::JobStatus;
use crate::queue::JobQueue;

pub fn start_ttl_cleaner(queue: JobQueue, ttl_hours: u64) {
    let ttl_duration = Duration::from_secs(ttl_hours * 3600);

    tokio::spawn(async move {
        info!("J2V Artifact TTL Cleaner started (Retention: {} hours)", ttl_hours);

        let mut interval = tokio::time::interval(Duration::from_secs(300)); // Every 5 minutes

        loop {
            interval.tick().await;

            let now = SystemTime::now();
            let mut purged_count = 0;

            if let Ok(entries) = std::fs::read_dir(&queue.artifacts_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_dir() {
                        continue;
                    }

                    let job_id = match path.file_name().and_then(|n| n.to_str()) {
                        Some(name) => name.to_string(),
                        None => continue,
                    };

                    // Check metadata modified time
                    if let Ok(meta) = entry.metadata() {
                        if let Ok(modified) = meta.modified() {
                            if let Ok(age) = now.duration_since(modified) {
                                if age > ttl_duration {
                                    // Remove directory
                                    if let Err(e) = std::fs::remove_dir_all(&path) {
                                        warn!("Failed to purge expired artifact directory '{:?}': {}", path, e);
                                    } else {
                                        purged_count += 1;
                                        // Update job record in memory
                                        let mut jobs = queue.jobs.write().await;
                                        if let Some(j) = jobs.get_mut(&job_id) {
                                            if j.status == JobStatus::Completed {
                                                j.video_url = None;
                                                j.error = Some("Artifact expired and cleaned up by TTL policy".to_string());
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if purged_count > 0 {
                info!("TTL Cleaner purged {} expired job artifacts", purged_count);
            }
        }
    });
}
