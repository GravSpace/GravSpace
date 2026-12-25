use crate::db::gdrive_accounts::{get_settings, list_accounts};
use crate::db::gdrive_files::{delete_file_record, list_files};
use crate::db::gdrive_shares::{recover_stale_syncing_tasks, GDriveQueueRow};
use crate::error::AppError;
use crate::gdrive::bucket_sync::reconcile_all_enabled_gdrive_shares;
use crate::gdrive::client::delete_drive_file;
use crate::gdrive::oauth::get_valid_access_token;
use crate::gdrive::restore_worker::{build_long_transfer_http_client, start_restore_worker};
use crate::gdrive::sync_service::refresh_account_quota_and_root;
use crate::storage::FileStorage;
use crate::workers::gdrive_upload_runner::process_gdrive_queue_batch;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use tracing::{info, warn};

const POLL_INTERVAL: Duration = Duration::from_secs(3);
const QUOTA_REFRESH_INTERVAL: Duration = Duration::from_secs(300);
const STALE_RECOVERY_INTERVAL: Duration = Duration::from_secs(60);
const STALE_SYNCING_MINUTES: i64 = 10;
const MAX_CONCURRENT_UPLOADS: usize = 3;

/// Starts Google Drive pool sync worker (chunked `Bucket -> gDrive` queue + large `gDrive -> Bucket` restore worker).
pub async fn start_gdrive_worker(storage: FileStorage) {
    if storage.gdrive_db.is_none() {
        return;
    }

    if let Ok(conn) = storage.gdrive_conn() {
        if let Ok(settings) = get_settings(&conn, &storage.config).await {
            let _ = storage
                .gdrive_keys
                .load_from_db(&conn, &settings.key_storage_mode, settings.idle_lock_minutes)
                .await;
        }
        let _ = conn
            .execute(
                "UPDATE gdrive_sync_queue SET status = 'pending', updated_at = datetime('now') WHERE status = 'syncing'",
                (),
            )
            .await;
    }
    let _ = reconcile_all_enabled_gdrive_shares(&storage).await;
    tokio::spawn(start_restore_worker(storage.clone()));

    let http = build_long_transfer_http_client();
    let sem = Arc::new(Semaphore::new(MAX_CONCURRENT_UPLOADS));
    let mut last_quota_sync = Instant::now();
    let mut last_stale_check = Instant::now();
    info!("Started Google Drive multi-account upload, sync & large restore worker");

    loop {
        let had_work = process_gdrive_queue_batch(&storage, &http, &sem).await;

        if last_stale_check.elapsed() >= STALE_RECOVERY_INTERVAL {
            last_stale_check = Instant::now();
            if let Ok(conn) = storage.gdrive_conn() {
                if let Ok(recovered) = recover_stale_syncing_tasks(&conn, STALE_SYNCING_MINUTES).await {
                    if recovered > 0 {
                        warn!("Recovered {recovered} stale syncing gDrive upload task(s)");
                    }
                }
            }
        }

        if last_quota_sync.elapsed() >= QUOTA_REFRESH_INTERVAL {
            last_quota_sync = Instant::now();
            if let Ok(conn) = storage.gdrive_conn() {
                refresh_enabled_quotas(&storage, &conn, &http).await;
            }
            let _ = reconcile_all_enabled_gdrive_shares(&storage).await;
        }
        if !had_work {
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    }
}

pub(crate) async fn execute_delete_task(
    storage: &FileStorage,
    conn: &turso::Connection,
    http: &reqwest::Client,
    task: &GDriveQueueRow,
) -> Result<(Option<i64>, Option<String>), AppError> {
    let vpath = if task.target_subdir.is_empty() {
        task.target_name.clone()
    } else {
        format!("{}/{}", task.target_subdir.trim_matches('/'), task.target_name)
    };
    for file in list_files(conn, "", Some(&task.target_name), None).await? {
        if file.virtual_path == vpath && !file.is_folder {
            let token = get_valid_access_token(conn, &storage.config, http, file.account_id).await?;
            delete_drive_file(http, &token, &file.drive_file_id).await?;
            delete_file_record(conn, file.id).await?;
            return Ok((Some(file.account_id), Some(file.drive_file_id)));
        }
    }
    Ok((None, None))
}

pub(crate) async fn refresh_touched_quotas(
    storage: &FileStorage,
    conn: &turso::Connection,
    http: &reqwest::Client,
    account_ids: &HashSet<i64>,
) {
    let Ok(settings) = get_settings(conn, &storage.config).await else { return; };
    for acc_id in account_ids {
        let _ = refresh_account_quota_and_root(
            conn,
            &storage.config,
            http,
            *acc_id,
            &settings.root_folder_name,
        )
        .await;
    }
}

async fn refresh_enabled_quotas(
    storage: &FileStorage,
    conn: &turso::Connection,
    http: &reqwest::Client,
) {
    let Ok(settings) = get_settings(conn, &storage.config).await else {
        return;
    };
    let Ok(accounts) = list_accounts(conn).await else {
        return;
    };
    for acc in accounts {
        if acc.enabled {
            let _ = refresh_account_quota_and_root(
                conn,
                &storage.config,
                http,
                acc.id,
                &settings.root_folder_name,
            )
            .await;
        }
    }
}
