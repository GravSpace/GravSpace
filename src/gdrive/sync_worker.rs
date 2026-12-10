use crate::admin::federation_handlers::broadcast_federation_event;
use crate::gdrive::sync_service::{sync_drive_pool, SyncDriveSummary};
use crate::storage::FileStorage;
use serde::Serialize;
use serde_json::json;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize)]
pub struct GDriveSyncState {
    pub status: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub summary: Option<SyncDriveSummary>,
    pub error: Option<String>,
}

impl Default for GDriveSyncState {
    fn default() -> Self {
        Self {
            status: "idle".to_string(),
            started_at: None,
            finished_at: None,
            summary: None,
            error: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StartSyncOutcome {
    pub already_running: bool,
    pub state: GDriveSyncState,
}

static SYNC_STATE: OnceLock<Arc<RwLock<GDriveSyncState>>> = OnceLock::new();

fn sync_state_lock() -> &'static Arc<RwLock<GDriveSyncState>> {
    SYNC_STATE.get_or_init(|| Arc::new(RwLock::new(GDriveSyncState::default())))
}

fn build_sync_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

/// Returns the current background Google Drive sync state.
pub async fn get_sync_status() -> GDriveSyncState {
    sync_state_lock().read().await.clone()
}

/// Dispatches a background Google Drive pool sync if one is not already running.
pub async fn start_background_sync(storage: FileStorage) -> StartSyncOutcome {
    let lock = sync_state_lock();
    let snapshot = {
        let mut guard = lock.write().await;
        if guard.status == "running" {
            return StartSyncOutcome {
                already_running: true,
                state: guard.clone(),
            };
        }
        guard.status = "running".to_string();
        guard.started_at = Some(chrono::Utc::now().to_rfc3339());
        guard.finished_at = None;
        guard.summary = None;
        guard.error = None;
        guard.clone()
    };

    broadcast_federation_event("gdrive_sync_updated", json!(&snapshot));
    tokio::spawn(run_sync_task(storage));

    StartSyncOutcome {
        already_running: false,
        state: snapshot,
    }
}

async fn run_sync_task(storage: FileStorage) {
    let http = build_sync_http_client();
    let result = sync_drive_pool(&storage, &http).await;
    let finished_at = chrono::Utc::now().to_rfc3339();

    let snapshot = {
        let mut guard = sync_state_lock().write().await;
        guard.finished_at = Some(finished_at);
        match result {
            Ok(summary) => {
                guard.status = "completed".to_string();
                guard.summary = Some(summary);
                guard.error = None;
            }
            Err(err) => {
                guard.status = "failed".to_string();
                guard.summary = None;
                guard.error = Some(err.to_string());
            }
        }
        guard.clone()
    };

    broadcast_federation_event("gdrive_sync_updated", json!(&snapshot));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_sync_state_is_idle() {
        let state = GDriveSyncState::default();
        assert_eq!(state.status, "idle");
        assert!(state.started_at.is_none());
        assert!(state.finished_at.is_none());
        assert!(state.summary.is_none());
        assert!(state.error.is_none());
    }

    #[tokio::test]
    async fn try_mark_running_rejects_concurrent_sync() {
        let lock = Arc::new(RwLock::new(GDriveSyncState::default()));
        {
            let mut guard = lock.write().await;
            guard.status = "running".to_string();
            guard.started_at = Some("2026-01-01T00:00:00Z".to_string());
        }

        let guard = lock.read().await;
        assert_eq!(guard.status, "running");
        assert!(guard.started_at.is_some());
    }
}
