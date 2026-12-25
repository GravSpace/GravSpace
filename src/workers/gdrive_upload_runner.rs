use crate::admin::federation_handlers::broadcast_federation_event;
use crate::db::gdrive_accounts::{get_settings, list_accounts, set_last_routed_account};
use crate::db::gdrive_files::{set_file_encryption, upsert_file, UpsertGDriveFile};
use crate::db::gdrive_keys::mark_task_waiting_unlock;
use crate::db::gdrive_share_states::{refresh_share_status, upsert_share_synced_state};
use crate::db::gdrive_shares::{
    claim_pending_tasks, mark_task_completed, mark_task_failed, mark_task_syncing_heartbeat,
    GDriveQueueRow,
};
use crate::error::AppError;
use crate::gdrive::client::{
    upload_bytes_to_folder, upload_file_path_to_folder, DriveItem, DRIVE_API_BASE,
};
use crate::gdrive::file_crypto::{encrypt_bytes_for_gdrive, encrypt_file_for_gdrive, GDriveEncryptionMeta};
use crate::gdrive::folder_registry::{
    ensure_account_folder_at_base, invalidate_account_folder_cache, resolve_nested_folder_path,
};
use crate::gdrive::oauth::get_valid_access_token;
use crate::gdrive::resumable_upload::upload_file_chunked_resumable;
use crate::gdrive::router::{pick_account_for_upload, RoutingStrategy};
use crate::storage::FileStorage;
use crate::workers::gdrive_worker::execute_delete_task;
use serde_json::json;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{debug, warn};

const MULTIPART_CUTOFF: i64 = 5 * 1024 * 1024;
const ENCRYPTED_STAGE_CUTOFF: i64 = 32 * 1024 * 1024;

fn upload_stage_path(storage: &FileStorage, task_id: i64) -> PathBuf {
    storage
        .root
        .join(".tmp_gdrive_transfers")
        .join(format!("up_{task_id}.part"))
}

async fn resolve_target_folder(
    conn: &turso::Connection,
    http: &reqwest::Client,
    token: &str,
    account_id: i64,
    root_folder_id: &str,
    root_folder_name: &str,
    target_subdir: &str,
) -> Result<String, AppError> {
    let subdir = target_subdir.trim_matches('/');
    let root_id = if root_folder_id.is_empty() {
        ensure_account_folder_at_base(
            DRIVE_API_BASE,
            http,
            token,
            account_id,
            "root",
            root_folder_name,
        )
        .await?
        .0
    } else {
        root_folder_id.to_string()
    };
    if subdir.is_empty() {
        Ok(root_id)
    } else {
        resolve_nested_folder_path(Some(conn), http, token, account_id, &root_id, subdir).await
    }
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
    let session = if task.target_account_id == Some(target.account_id) {
        task.resumable_session_uri.as_deref()
    } else {
        None
    };
    upload_file_chunked_resumable(
        conn, &storage.config, http, task.id, task.share_id, target.account_id, target.parent_id,
        &task.target_name, target.mime_type, target.path, target.total_size, session,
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
) -> Result<(Option<i64>, Option<String>), AppError> {
    let settings = get_settings(conn, &storage.config).await?;
    let accounts = list_accounts(conn).await?;
    let strategy = RoutingStrategy::parse(
        task.routing_override
            .as_deref()
            .unwrap_or(&settings.routing_strategy),
    );
    let has_session = task.resumable_session_uri.as_deref().is_some_and(|s| !s.is_empty());
    let picked = if has_session {
        task.target_account_id
            .and_then(|aid| accounts.iter().find(|a| a.id == aid && a.enabled && a.status != "auth_error"))
    } else {
        None
    };
    let picked = match picked {
        Some(acc) => acc,
        None => pick_account_for_upload(
            strategy,
            task.size_bytes,
            &accounts,
            settings.last_routed_account_id,
        )?,
    };
    let session_for_account = if has_session && task.target_account_id == Some(picked.id) {
        task.resumable_session_uri.as_deref()
    } else {
        None
    };
    let _ = mark_task_syncing_heartbeat(conn, task.id, Some(picked.id)).await;
    broadcast_federation_event(
        "gdrive_queue_updated",
        json!({ "task_id": task.id, "share_id": task.share_id, "status": "syncing", "uploaded_bytes": task.uploaded_bytes }),
    );
    let token = get_valid_access_token(conn, &storage.config, http, picked.id).await?;
    let parent_id = resolve_target_folder(
        conn,
        http,
        &token,
        picked.id,
        &picked.root_folder_id,
        &settings.root_folder_name,
        &task.target_subdir,
    )
    .await?;

    let mut enc_meta: Option<GDriveEncryptionMeta> = None;
    let upload_res = if settings.encryption_enabled {
        // Require unlocked active KEK before touching Google Drive so plaintext never leaks.
        storage.gdrive_keys.active_kek().await?;
        let enc_stage = upload_stage_path(storage, task.id);
        let raw_opt = storage
            .resolve_raw_object_path(&task.source_bucket, &task.source_key, None)
            .await?;
        match raw_opt {
            Some((file_path, raw_len, meta)) => {
                let (enc_len, em) = encrypt_file_for_gdrive(
                    &storage.gdrive_keys,
                    &file_path,
                    &enc_stage,
                    raw_len as u64,
                )
                .await?;
                enc_meta = Some(em);
                if enc_len as i64 > MULTIPART_CUTOFF {
                    send_chunked_task_file(storage, conn, http, task, ChunkUploadTarget {
                        account_id: picked.id,
                        parent_id: &parent_id,
                        mime_type: "application/octet-stream",
                        path: &enc_stage,
                        total_size: enc_len,
                    }).await
                } else {
                    let _ = meta;
                    upload_file_path_to_folder(
                        http, &token, &parent_id, &task.target_name, "application/octet-stream", &enc_stage,
                    ).await
                }
            }
            None => {
                let (bytes, _meta, _) = storage
                    .get_object(&task.source_bucket, &task.source_key, None, None)
                    .await?;
                let (enc_bytes, em) = encrypt_bytes_for_gdrive(&storage.gdrive_keys, &bytes).await?;
                enc_meta = Some(em);
                upload_bytes_to_folder(
                    http, &token, &parent_id, &task.target_name, "application/octet-stream", enc_bytes,
                ).await
            }
        }
    } else {
        match storage
            .resolve_raw_object_path(&task.source_bucket, &task.source_key, None)
            .await?
        {
            Some((file_path, raw_len, meta)) if raw_len > MULTIPART_CUTOFF => {
                upload_file_chunked_resumable(
                    conn, &storage.config, http, task.id, task.share_id, picked.id, &parent_id,
                    &task.target_name, &meta.content_type, &file_path, raw_len as u64, session_for_account,
                ).await
            }
            Some((file_path, _, meta)) => {
                upload_file_path_to_folder(http, &token, &parent_id, &task.target_name, &meta.content_type, &file_path).await
            }
            None if task.size_bytes > ENCRYPTED_STAGE_CUTOFF => {
                upload_large_nonraw_staged(storage, conn, http, task, picked.id, &parent_id).await
            }
            None => {
                let (bytes, meta, _) = storage
                    .get_object(&task.source_bucket, &task.source_key, None, None)
                    .await?;
                upload_bytes_to_folder(http, &token, &parent_id, &task.target_name, &meta.content_type, bytes)
                    .await
            }
        }
    };
    let uploaded = match upload_res {
        Ok(item) => item,
        Err(err) => {
            let msg = err.to_string();
            if msg.contains("404") || msg.contains("File not found") {
                invalidate_account_folder_cache(picked.id).await;
            }
            return Err(err);
        }
    };

    let _ = set_last_routed_account(conn, picked.id).await;
    let vpath = if task.target_subdir.trim().is_empty() {
        uploaded.name.clone()
    } else {
        format!("{}/{}", task.target_subdir.trim_matches('/'), uploaded.name)
    };
    if let Err(err) = upsert_file(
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
    .await
    {
        warn!("Failed indexing uploaded gDrive file {} ({}): {err}", uploaded.name, uploaded.id);
    } else if let Some(em) = enc_meta {
        let _ = set_file_encryption(
            conn,
            picked.id,
            &uploaded.id,
            &em.file_uid,
            &em.wrapped_dek,
            em.key_version,
            em.plain_size_bytes,
        )
        .await;
    }

    Ok((Some(picked.id), Some(uploaded.id)))
}

async fn process_queue_item(
    storage: FileStorage,
    http: reqwest::Client,
    task: GDriveQueueRow,
) -> Option<i64> {
    let Ok(conn) = storage.gdrive_conn() else {
        return None;
    };
    let res = if task.action == "delete" {
        execute_delete_task(&storage, &conn, &http, &task).await
    } else {
        execute_upload_task(&storage, &conn, &http, &task).await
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
            if msg.contains("encryption key is locked") || msg.contains("encryption key v") {
                let _ = mark_task_waiting_unlock(&conn, task.id, &msg).await;
                if let Some(sid) = task.share_id {
                    let _ = refresh_share_status(&conn, sid).await;
                }
                broadcast_federation_event(
                    "gdrive_queue_updated",
                    json!({ "task_id": task.id, "share_id": task.share_id, "status": "waiting_unlock" }),
                );
                return None;
            }
            warn!("gDrive sync task #{} ({}/{}) failed: {msg}", task.id, task.source_bucket, task.source_key);
            if task.attempts + 1 >= task.max_attempts {
                let _ = tokio::fs::remove_file(upload_stage_path(&storage, task.id)).await;
            }
            let next_status = mark_task_failed(&conn, task.id, task.attempts, task.max_attempts, &msg)
                .await
                .unwrap_or("failed");
            if let Some(sid) = task.share_id {
                let _ = refresh_share_status(&conn, sid).await;
            }
            broadcast_federation_event(
                "gdrive_queue_updated",
                json!({ "task_id": task.id, "share_id": task.share_id, "status": next_status }),
            );
            None
        }
    }
}

/// Dispatches pending `gdrive_sync_queue` items asynchronously without head-of-line batch blocking.
pub async fn process_gdrive_queue_batch(
    storage: &FileStorage,
    http: &reqwest::Client,
    sem: &Arc<Semaphore>,
) -> bool {
    let available = sem.available_permits();
    if available == 0 {
        return false;
    }
    let Ok(conn) = storage.gdrive_conn() else {
        return false;
    };
    let tasks = claim_pending_tasks(&conn, available as i64).await.unwrap_or_default();
    if tasks.is_empty() {
        return false;
    }

    for task in tasks {
        let Ok(permit) = sem.clone().try_acquire_owned() else {
            let _ = mark_task_failed(&conn, task.id, task.attempts.saturating_sub(1), task.max_attempts, "Worker slot busy").await;
            continue;
        };
        let st = storage.clone();
        let cl = http.clone();
        tokio::spawn(async move {
            let _p = permit;
            let touched = process_queue_item(st.clone(), cl.clone(), task).await;
            if let Some(acc_id) = touched {
                if let Ok(c) = st.gdrive_conn() {
                    let mut set = HashSet::new();
                    set.insert(acc_id);
                    crate::workers::gdrive_worker::refresh_touched_quotas(&st, &c, &cl, &set).await;
                }
            }
        });
    }
    true
}
