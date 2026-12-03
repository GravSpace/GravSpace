use crate::admin::federation_handlers::broadcast_federation_event;
use crate::db::gdrive_accounts::{get_settings, list_accounts, set_last_routed_account};
use crate::db::gdrive_files::{upsert_file, UpsertGDriveFile};
use crate::db::gdrive_share_states::{refresh_share_status, upsert_share_synced_state};
use crate::db::gdrive_shares::{
    claim_pending_tasks, mark_task_completed, mark_task_failed, GDriveQueueRow,
};
use crate::error::AppError;
use crate::gdrive::client::{
    ensure_folder, ensure_nested_folder_path, upload_bytes_to_folder, upload_file_path_to_folder,
    DriveItem,
};
use crate::gdrive::oauth::get_valid_access_token;
use crate::gdrive::resumable_upload::upload_file_chunked_resumable;
use crate::gdrive::router::{pick_account_for_upload, RoutingStrategy};
use crate::storage::FileStorage;
use crate::workers::gdrive_worker::execute_delete_task;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{Mutex, Semaphore};
use tracing::{debug, warn};

const MULTIPART_CUTOFF: i64 = 5 * 1024 * 1024;
const ENCRYPTED_STAGE_CUTOFF: i64 = 32 * 1024 * 1024;
const MAX_CONCURRENT_UPLOADS: usize = 3;

type FolderCache = Arc<Mutex<HashMap<(i64, String, String), String>>>;

fn upload_stage_path(storage: &FileStorage, task_id: i64) -> PathBuf {
    storage
        .root
        .join(".tmp_gdrive_transfers")
        .join(format!("up_{task_id}.part"))
}

async fn resolve_target_folder(
    http: &reqwest::Client,
    token: &str,
    account_id: i64,
    root_folder_id: &str,
    root_folder_name: &str,
    target_subdir: &str,
    folder_cache: &FolderCache,
) -> Result<String, AppError> {
    let subdir = target_subdir.trim_matches('/').to_string();
    let cache_key = (account_id, root_folder_name.to_string(), subdir.clone());
    if let Some(cached) = folder_cache.lock().await.get(&cache_key).cloned() {
        return Ok(cached);
    }

    let root_id = if root_folder_id.is_empty() {
        ensure_folder(http, token, "root", root_folder_name).await?
    } else {
        root_folder_id.to_string()
    };
    let folder_id = if subdir.is_empty() {
        root_id
    } else {
        ensure_nested_folder_path(http, token, &root_id, &subdir).await?
    };
    folder_cache.lock().await.insert(cache_key, folder_id.clone());
    Ok(folder_id)
}

struct ChunkUploadTarget<'a> {
    account_id: i64,
    parent_id: &'a str,
    mime_type: &'a str,
    path: &'a std::path::Path,
    total_size: u64,
}

async fn send_chunked_task_file(
    storage: &FileStorage,
    conn: &turso::Connection,
    http: &reqwest::Client,
    task: &GDriveQueueRow,
    target: ChunkUploadTarget<'_>,
) -> Result<DriveItem, AppError> {
    upload_file_chunked_resumable(
        conn, &storage.config, http, task.id, task.share_id, target.account_id, target.parent_id,
        &task.target_name, target.mime_type, target.path, target.total_size, task.resumable_session_uri.as_deref(),
    ).await
}

async fn upload_large_nonraw_staged(
    storage: &FileStorage, conn: &turso::Connection, http: &reqwest::Client,
    task: &GDriveQueueRow, account_id: i64, parent_id: &str,
) -> Result<DriveItem, AppError> {
    let stage = upload_stage_path(storage, task.id);
    if !stage.exists() {
        if let Some(dir) = stage.parent() {
            tokio::fs::create_dir_all(dir).await.map_err(|e| AppError::Internal(format!("Staging dir failed: {e}")))?;
        }
        let (bytes, _, _) = storage.get_object(&task.source_bucket, &task.source_key, None, None).await?;
        tokio::fs::write(&stage, &bytes).await.map_err(|e| AppError::Internal(format!("Staging write failed: {e}")))?;
    }
    let meta = storage.stat_object(&task.source_bucket, &task.source_key, None).await?;
    let total_size = tokio::fs::metadata(&stage).await.map_err(|e| AppError::Internal(format!("Staged stat failed: {e}")))?.len();
    send_chunked_task_file(storage, conn, http, task, ChunkUploadTarget {
        account_id, parent_id, mime_type: &meta.content_type, path: &stage, total_size,
    }).await
}

async fn execute_upload_task(
    storage: &FileStorage,
    conn: &turso::Connection,
    http: &reqwest::Client,
    task: &GDriveQueueRow,
    folder_cache: &FolderCache,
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
    let parent_id = resolve_target_folder(
        http,
        &token,
        picked.id,
        &picked.root_folder_id,
        &settings.root_folder_name,
        &task.target_subdir,
        folder_cache,
    )
    .await?;

    let uploaded = match storage
        .resolve_raw_object_path(&task.source_bucket, &task.source_key, None)
        .await?
    {
        Some((file_path, raw_len, meta)) if raw_len > MULTIPART_CUTOFF => {
            send_chunked_task_file(storage, conn, http, task, ChunkUploadTarget {
                account_id: picked.id, parent_id: &parent_id, mime_type: &meta.content_type,
                path: &file_path, total_size: raw_len as u64,
            }).await?
        }
        Some((file_path, _, meta)) => {
            upload_file_path_to_folder(http, &token, &parent_id, &task.target_name, &meta.content_type, &file_path).await?
        }
        None if task.size_bytes > ENCRYPTED_STAGE_CUTOFF => {
            upload_large_nonraw_staged(storage, conn, http, task, picked.id, &parent_id).await?
        }
        None => {
            let (bytes, meta, _) = storage
                .get_object(&task.source_bucket, &task.source_key, None, None)
                .await?;
            upload_bytes_to_folder(http, &token, &parent_id, &task.target_name, &meta.content_type, bytes)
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

    Ok((Some(picked.id), Some(uploaded.id)))
}

async fn process_queue_item(
    storage: FileStorage,
    http: reqwest::Client,
    task: GDriveQueueRow,
    folder_cache: FolderCache,
) -> Option<i64> {
    let Ok(conn) = storage.gdrive_conn() else {
        return None;
    };
    let res = if task.action == "delete" {
        execute_delete_task(&storage, &conn, &http, &task).await
    } else {
        execute_upload_task(&storage, &conn, &http, &task, &folder_cache).await
    };

    match res {
        Ok((account_id, drive_file_id)) => {
            let _ = tokio::fs::remove_file(upload_stage_path(&storage, task.id)).await;
            let _ = mark_task_completed(&conn, task.id, account_id, drive_file_id.as_deref()).await;
            if let Some(sid) = task.share_id {
                let is_del = task.action == "delete";
                let _ = upsert_share_synced_state(
                    &conn,
                    sid,
                    &task.source_key,
                    &task.action,
                    if is_del { 0 } else { task.size_bytes },
                    if is_del { "" } else { &task.content_hash },
                    account_id,
                    drive_file_id.as_deref(),
                )
                .await;
                let _ = refresh_share_status(&conn, sid).await;
            }
            broadcast_federation_event(
                "gdrive_queue_updated",
                json!({ "task_id": task.id, "share_id": task.share_id, "status": "completed" }),
            );
            debug!("gDrive sync task #{} ({}/{}) completed", task.id, task.source_bucket, task.source_key);
            account_id
        }
        Err(err) => {
            let msg = err.to_string();
            warn!("gDrive sync task #{} ({}/{}) failed: {msg}", task.id, task.source_bucket, task.source_key);
            if task.attempts + 1 >= task.max_attempts {
                let _ = tokio::fs::remove_file(upload_stage_path(&storage, task.id)).await;
            }
            let _ = mark_task_failed(&conn, task.id, task.attempts, task.max_attempts, &msg).await;
            if let Some(sid) = task.share_id {
                let _ = refresh_share_status(&conn, sid).await;
            }
            broadcast_federation_event(
                "gdrive_queue_updated",
                json!({ "task_id": task.id, "share_id": task.share_id, "status": "failed" }),
            );
            None
        }
    }
}

/// Processes pending `gdrive_sync_queue` items with bounded concurrency (`Semaphore(3)`), folder caching, and batch quota refresh.
pub async fn process_gdrive_queue_batch(storage: &FileStorage, http: &reqwest::Client) -> bool {
    let Ok(conn) = storage.gdrive_conn() else {
        return false;
    };
    let tasks = claim_pending_tasks(&conn, 6).await.unwrap_or_default();
    if tasks.is_empty() {
        return false;
    }

    let folder_cache: FolderCache = Arc::new(Mutex::new(HashMap::new()));
    let sem = Arc::new(Semaphore::new(MAX_CONCURRENT_UPLOADS));
    let mut handles = Vec::with_capacity(tasks.len());

    for task in tasks {
        let Ok(permit) = sem.clone().acquire_owned().await else {
            break;
        };
        let st = storage.clone();
        let cl = http.clone();
        let cache = folder_cache.clone();
        handles.push(tokio::spawn(async move {
            let _p = permit;
            process_queue_item(st, cl, task, cache).await
        }));
    }

    let mut touched_accounts = HashSet::new();
    for h in handles {
        if let Ok(Some(acc_id)) = h.await {
            touched_accounts.insert(acc_id);
        }
    }

    if !touched_accounts.is_empty() {
        crate::workers::gdrive_worker::refresh_touched_quotas(storage, &conn, http, &touched_accounts).await;
    }
    true
}
