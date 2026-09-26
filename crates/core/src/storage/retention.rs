use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tracing::{error, info};

use super::manager::StorageManager;

pub const DEFAULT_RETENTION_MAX_AGE: Duration = Duration::from_secs(24 * 3600);
pub const DEFAULT_RETENTION_INTERVAL: Duration = Duration::from_secs(6 * 3600);

/// Spawns a background Tokio task running periodic retention cleanup.
/// Runs an immediate purge on startup, then every `interval`.
pub fn spawn_retention_worker(
    storage: Arc<Mutex<StorageManager>>,
    interval: Duration,
    max_age: Duration,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval_timer = tokio::time::interval(interval);

        loop {
            interval_timer.tick().await;
            let mut guard = storage.lock().await;
            match guard.purge_expired(max_age) {
                Ok(stats) => {
                    if stats.files_removed > 0 {
                        info!(
                            "Retention cleanup: purged {} expired files ({} bytes reclaimed)",
                            stats.files_removed, stats.bytes_reclaimed
                        );
                    }
                }
                Err(err) => {
                    error!("Retention worker error: {}", err);
                }
            }
        }
    })
}
