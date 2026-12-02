use crate::admin::federation_handlers::broadcast_federation_event;
use crate::db::gdrive_accounts::{get_settings, list_accounts, set_last_routed_account};
use crate::db::gdrive_files::{delete_file_record, list_files, upsert_file, UpsertGDriveFile};
use crate::db::gdrive_share_states::{refresh_share_status, upsert_share_synced_state};
use crate::db::gdrive_shares::{
    claim_pending_tasks, mark_task_completed, mark_task_failed, GDriveQueueRow,
};
use crate::error::AppError;
use crate::gdrive::bucket_sync::reconcile_all_enabled_gdrive_shares;
use crate::gdrive::client::{
    delete_drive_file, ensure_folder, ensure_nested_folder_path, upload_bytes_to_folder,
    upload_file_path_to_folder,
};
use crate::gdrive::oauth::get_valid_access_token;
use crate::gdrive::router::{pick_account_for_upload, RoutingStrategy};
use crate::gdrive::sync_service::refresh_account_quota_and_root;
use crate::storage::FileStorage;
use serde_json::json;
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};

const POLL_INTERVAL: Duration = Duration::from_secs(3);
const QUOTA_REFRESH_INTERVAL: Duration = Duration::from_secs(300);

pub async fn start_gdrive_worker(storage: FileStorage) {
    if storage.gdrive_db.is_none() {
        return;
    }

    if let Ok(conn) = storage.gdrive_conn() {
        let _ = conn
            .execute(
                "UPDATE gdrive_sync_queue SET status = 'pending', updated_at = datetime('now') WHERE status = 'syncing'",
                (),
            )
            .await;
    }
    let _ = reconcile_all_enabled_gdrive_shares(&storage).await;

    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(600))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let mut last_quota_sync = Instant::now();
    info!("Started Google Drive multi-account upload & sync worker");

    loop {
        if let Ok(conn) = storage.gdrive_conn() {
            if let Ok(tasks) = claim_pending_tasks(&conn, 10).await {
                for task in tasks {
                    process_queue_item(&storage, &conn, &http, &task).await;
                }
            }

            if last_quota_sync.elapsed() >= QUOTA_REFRESH_INTERVAL {
                last_quota_sync = Instant::now();
                refresh_enabled_quotas(&storage, &conn, &http).await;
                let _ = reconcile_all_enabled_gdrive_shares(&storage).await;
            }
        }
        tokio::time::sleep(POLL_INTERVAL).await;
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

async fn process_queue_item(
    storage: &FileStorage,
    conn: &turso::Connection,
    http: &reqwest::Client,
    task: &GDriveQueueRow,
) {
    let result = if task.action == "delete" {
        execute_delete_task(storage, conn, http, task).await
    } else {
        execute_upload_task(storage, conn, http, task).await
    };

    match result {
        Ok((account_id, drive_file_id)) => {
            let _ = mark_task_completed(conn, task.id, account_id, drive_file_id.as_deref()).await;
            if let Some(sid) = task.share_id {
                let is_delete = task.action == "delete";
                let _ = upsert_share_synced_state(
                    conn,
                    sid,
                    &task.source_key,
                    &task.action,
                    if is_delete { 0 } else { task.size_bytes },
                    if is_delete { "" } else { &task.content_hash },
                    account_id,
                    drive_file_id.as_deref(),
                )
                .await;
                let _ = refresh_share_status(conn, sid).await;
            }
            broadcast_federation_event(
                "gdrive_queue_updated",
                json!({ "task_id": task.id, "share_id": task.share_id, "status": "completed" }),
            );
            debug!(
                "gDrive sync task #{} ({}/{}) completed",
                task.id, task.source_bucket, task.source_key
            );
        }
        Err(err) => {
            let msg = err.to_string();
            warn!(
                "gDrive sync task #{} ({}/{}) failed: {msg}",
                task.id, task.source_bucket, task.source_key
            );
            let _ = mark_task_failed(conn, task.id, task.attempts, task.max_attempts, &msg).await;
            if let Some(sid) = task.share_id {
                let _ = refresh_share_status(conn, sid).await;
            }
            broadcast_federation_event(
                "gdrive_queue_updated",
                json!({ "task_id": task.id, "share_id": task.share_id, "status": "failed" }),
            );
        }
    }
}

async fn execute_delete_task(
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
    let matches = list_files(conn, "", Some(&task.target_name), None).await?;
    for file in matches {
        if file.virtual_path == vpath && !file.is_folder {
            let token = get_valid_access_token(conn, &storage.config, http, file.account_id).await?;
            delete_drive_file(http, &token, &file.drive_file_id).await?;
            delete_file_record(conn, file.id).await?;
            return Ok((Some(file.account_id), Some(file.drive_file_id)));
        }
    }
    Ok((None, None))
}

async fn execute_upload_task(
    storage: &FileStorage,
    conn: &turso::Connection,
    http: &reqwest::Client,
    task: &GDriveQueueRow,
) -> Result<(Option<i64>, Option<String>), AppError> {
    let settings = get_settings(conn, &storage.config).await?;
    let accounts = list_accounts(conn).await?;
    let strategy = RoutingStrategy::parse(
        task.routing_override
            .as_deref()
            .unwrap_or(&settings.routing_strategy),
    );

    let picked = pick_account_for_upload(
        strategy,
        task.size_bytes,
        &accounts,
        settings.last_routed_account_id,
    )?;

    let token = get_valid_access_token(conn, &storage.config, http, picked.id).await?;
    let root_id = if picked.root_folder_id.is_empty() {
        ensure_folder(http, &token, "root", &settings.root_folder_name).await?
    } else {
        picked.root_folder_id.clone()
    };

    let parent_id = if task.target_subdir.trim().is_empty() {
        root_id.clone()
    } else {
        ensure_nested_folder_path(http, &token, &root_id, &task.target_subdir).await?
    };

    let uploaded = match storage
        .resolve_raw_object_path(&task.source_bucket, &task.source_key, None)
        .await?
    {
        Some((file_path, _len, meta)) => {
            upload_file_path_to_folder(
                http,
                &token,
                &parent_id,
                &task.target_name,
                &meta.content_type,
                &file_path,
            )
            .await?
        }
        None => {
            let (bytes, meta, _) = storage
                .get_object(&task.source_bucket, &task.source_key, None, None)
                .await?;
            upload_bytes_to_folder(
                http,
                &token,
                &parent_id,
                &task.target_name,
                &meta.content_type,
                bytes,
            )
            .await?
        }
    };

    let _ = set_last_routed_account(conn, picked.id).await;
    let vpath = if task.target_subdir.trim().is_empty() {
        uploaded.name.clone()
    } else {
        format!("{}/{}", task.target_subdir.trim_matches('/'), uploaded.name)
    };
    let _ = upsert_file(
        conn,
        &UpsertGDriveFile {
            account_id: picked.id,
            drive_file_id: &uploaded.id,
            parent_drive_id: &parent_id,
            virtual_path: &vpath,
            name: &uploaded.name,
            mime_type: &uploaded.mime_type,
            is_folder: false,
            size_bytes: uploaded.size_bytes,
            md5_checksum: &uploaded.md5_checksum,
            web_view_link: &uploaded.web_view_link,
            modified_time: &uploaded.modified_time,
        },
    )
    .await;

    let _ = refresh_account_quota_and_root(
        conn,
        &storage.config,
        http,
        picked.id,
        &settings.root_folder_name,
    )
    .await;

    Ok((Some(picked.id), Some(uploaded.id)))
}
