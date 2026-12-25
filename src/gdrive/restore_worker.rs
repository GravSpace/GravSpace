use crate::admin::federation_handlers::broadcast_federation_event;
use crate::db;
use crate::db::gdrive_restore_jobs::get_restore_job;
use crate::db::gdrive_restore_logs::log_and_audit_job_state;
use crate::db::gdrive_restore_state::{
    claim_pending_restore_items, mark_restore_item_done, mark_restore_item_failed,
    recover_interrupted_restore_items, update_restore_item_bytes, RestoreItemRow,
};
use crate::error::AppError;
use crate::gdrive::oauth::get_valid_access_token;
use crate::storage::object_stream_ops::open_object_byte_stream;
use crate::storage::FileStorage;
use futures_util::StreamExt;
use reqwest::header::{AUTHORIZATION, RANGE};
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::sync::Notify;
use tokio::task::JoinSet;
use tracing::{debug, warn};

const DRIVE_API_BASE: &str = "https://www.googleapis.com/drive/v3";
const RESUMABLE_STAGE_THRESHOLD_BYTES: i64 = 64 * 1024 * 1024;
const MAX_CONCURRENT_RESTORES: usize = 3;
const PROGRESS_FLUSH_BYTES: u64 = 16 * 1024 * 1024;
const PROGRESS_FLUSH_INTERVAL: Duration = Duration::from_millis(1500);

static RESTORE_NOTIFY: OnceLock<Arc<Notify>> = OnceLock::new();

fn restore_notify() -> &'static Arc<Notify> {
    RESTORE_NOTIFY.get_or_init(|| Arc::new(Notify::new()))
}

/// Wakes the background restore worker immediately after jobs are queued, resumed, or retried.
pub fn notify_restore_worker() {
    restore_notify().notify_one();
}

/// Builds a streaming HTTP client with connect timeout and no short global cutoff for multi-GB transfers.
pub fn build_long_transfer_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(180))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

pub fn restore_part_path(storage: &FileStorage, item_id: i64) -> PathBuf {
    storage.root.join(".tmp_gdrive_transfers").join(format!("restore_{item_id}.part"))
}

pub async fn remove_part_files(storage: &FileStorage, item_ids: &[i64]) {
    for id in item_ids {
        let _ = tokio::fs::remove_file(restore_part_path(storage, *id)).await;
    }
}

enum RangeDownload {
    Stream { resp: reqwest::Response, is_partial: bool },
    AlreadyComplete,
}

async fn open_range_download(
    http: &reqwest::Client, token: &str, drive_file_id: &str, start_byte: u64,
) -> Result<RangeDownload, AppError> {
    let mut req = http
        .get(format!("{DRIVE_API_BASE}/files/{drive_file_id}"))
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .query(&[("alt", "media")]);
    if start_byte > 0 {
        req = req.header(RANGE, format!("bytes={start_byte}-"));
    }
    let resp = req.send().await.map_err(|e| AppError::Internal(format!("Google Drive download failed: {e}")))?;
    let status = resp.status().as_u16();
    if status == 416 && start_byte > 0 {
        return Ok(RangeDownload::AlreadyComplete);
    }
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!("Google Drive download failed ({status}): {body}")));
    }
    Ok(RangeDownload::Stream {
        is_partial: status == 206,
        resp,
    })
}

async fn should_stop_job(storage: &FileStorage, job_id: i64) -> Option<String> {
    let conn = storage.gdrive_conn().ok()?;
    let job = get_restore_job(&conn, job_id).await.ok().flatten()?;
    if matches!(job.status.as_str(), "paused" | "cancelled") {
        Some(job.status)
    } else {
        None
    }
}

async fn download_staged_part(
    storage: &FileStorage,
    http: &reqwest::Client,
    item: &RestoreItemRow,
    part_path: &PathBuf,
) -> Result<Result<i64, &'static str>, AppError> {
    if let Some(parent) = part_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| AppError::Internal(format!("Failed creating staging dir: {e}")))?;
    }
    let existing = tokio::fs::metadata(part_path).await.map(|m| m.len()).unwrap_or(0);
    let conn = storage.gdrive_conn()?;
    let token = get_valid_access_token(&conn, &storage.config, http, item.account_id).await?;

    let mut written = existing;
    match open_range_download(http, &token, &item.drive_file_id, existing).await? {
        RangeDownload::AlreadyComplete => {}
        RangeDownload::Stream { resp, is_partial } => {
            let mut file = if is_partial && existing > 0 {
                let msg = format!("Resumed HTTP Range download from byte {existing} of {}", item.size_bytes);
                log_and_audit_job_state(&conn, storage.audit.as_ref(), Some(item.job_id), Some(item.id), "info", "item_resumed", &item.virtual_path, &item.target_key, &msg, None).await;
                tokio::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(part_path)
                    .await
                    .map_err(|e| AppError::Internal(format!("Failed opening part file: {e}")))?
            } else {
                written = 0;
                tokio::fs::File::create(part_path)
                    .await
                    .map_err(|e| AppError::Internal(format!("Failed creating part file: {e}")))?
            };

            let mut stream = resp.bytes_stream();
            let mut since_flush = 0u64;
            let mut last_flush = Instant::now();
            while let Some(chunk) = stream.next().await {
                let bytes = chunk
                    .map_err(|e| AppError::Internal(format!("Restore stream read error: {e}")))?;
                file.write_all(&bytes)
                    .await
                    .map_err(|e| AppError::Internal(format!("Part write failed: {e}")))?;
                written += bytes.len() as u64;
                since_flush += bytes.len() as u64;

                if since_flush >= PROGRESS_FLUSH_BYTES
                    || (since_flush > 0 && last_flush.elapsed() >= PROGRESS_FLUSH_INTERVAL)
                {
                    since_flush = 0;
                    last_flush = Instant::now();
                    let _ = file.flush().await;
                    let _ = update_restore_item_bytes(
                        &conn,
                        item.id,
                        item.job_id,
                        written as i64,
                        &item.virtual_path,
                    )
                    .await;
                    broadcast_federation_event(
                        "gdrive_restore_updated",
                        json!({ "job_id": item.job_id, "status": "running" }),
                    );
                    if let Some(stop_status) = should_stop_job(storage, item.job_id).await {
                        return Ok(Err(if stop_status == "paused" { "paused" } else { "cancelled" }));
                    }
                }
            }
            file.flush()
                .await
                .map_err(|e| AppError::Internal(format!("Part flush failed: {e}")))?;
        }
    }
    Ok(Ok(written as i64))
}

async fn reset_item_status(conn: &turso::Connection, item_id: i64, status: &str) {
    let _ = conn
        .execute(
            "UPDATE gdrive_restore_items SET status = ?1, updated_at = datetime('now') WHERE id = ?2",
            libsql::params![status, item_id],
        )
        .await;
}

pub(crate) async fn process_single_item(storage: FileStorage, http: reqwest::Client, item: RestoreItemRow) {
    let Ok(g_conn) = storage.gdrive_conn() else { return; };
    if let Some(stop) = should_stop_job(&storage, item.job_id).await {
        reset_item_status(&g_conn, item.id, if stop == "paused" { "pending" } else { "cancelled" }).await;
        return;
    }
    if !item.overwrite {
        if let Ok(mc) = storage.conn() {
            if db::objects::get_object(&mc, &item.target_bucket, &item.target_key, "").await.ok().flatten().is_some() {
                let job = mark_restore_item_done(&g_conn, item.id, item.job_id, "skipped", 0, None).await.ok().flatten();
                let msg = format!("Skipped '{}' (object already exists and overwrite=false)", item.target_key);
                log_and_audit_job_state(&g_conn, storage.audit.as_ref(), Some(item.job_id), Some(item.id), "warn", "item_skipped", &item.virtual_path, &item.target_key, &msg, job.as_ref()).await;
                broadcast_federation_event("gdrive_restore_updated", json!({ "job_id": item.job_id }));
                return;
            }
        }
    }

    let res: Result<Result<i64, &'static str>, AppError> = async {
        let gfile = crate::db::gdrive_files::get_file_by_drive_id(&g_conn, item.account_id, &item.drive_file_id)
            .await
            .ok()
            .flatten();
        let is_encrypted = gfile.as_ref().is_some_and(|f| f.is_encrypted);

        if is_encrypted || item.size_bytes > RESUMABLE_STAGE_THRESHOLD_BYTES {
            let part_path = restore_part_path(&storage, item.id);
            match download_staged_part(&storage, &http, &item, &part_path).await? {
                Ok(written) => {
                    let out_bytes = if let Some(f) = gfile.as_ref().filter(|f| f.is_encrypted) {
                        let dec_path = part_path.with_extension("dec");
                        let dec_len = crate::gdrive::file_crypto::decrypt_file_for_gdrive(
                            &storage.gdrive_keys,
                            &f.file_uid,
                            &f.wrapped_dek,
                            f.key_version,
                            &part_path,
                            &dec_path,
                        )
                        .await?;
                        let put_res = storage
                            .put_object_stream_with_options(
                                &item.target_bucket,
                                &item.target_key,
                                Box::pin(open_object_byte_stream(dec_path.clone())),
                                None,
                                true,
                            )
                            .await;
                        let _ = tokio::fs::remove_file(&dec_path).await;
                        put_res?;
                        dec_len as i64
                    } else {
                        storage
                            .put_object_stream_with_options(
                                &item.target_bucket,
                                &item.target_key,
                                Box::pin(open_object_byte_stream(part_path.clone())),
                                None,
                                true,
                            )
                            .await?;
                        written
                    };
                    let _ = tokio::fs::remove_file(&part_path).await;
                    Ok(Ok(out_bytes))
                }
                Err(stop) => {
                    if stop == "cancelled" { let _ = tokio::fs::remove_file(&part_path).await; }
                    Ok(Err(stop))
                }
            }
        } else {
            let token = get_valid_access_token(&g_conn, &storage.config, &http, item.account_id).await?;
            if let RangeDownload::Stream { resp, .. } = open_range_download(&http, &token, &item.drive_file_id, 0).await? {
                storage
                    .put_object_stream_with_options(&item.target_bucket, &item.target_key, resp.bytes_stream(), None, true)
                    .await?;
            }
            Ok(Ok(item.size_bytes.max(0)))
        }
    }
    .await;

    match res {
        Ok(Ok(bytes)) => {
            let job = mark_restore_item_done(&g_conn, item.id, item.job_id, "completed", bytes, None).await.ok().flatten();
            let msg = format!("Restored '{}' -> s3://{}/{} ({bytes} bytes)", item.virtual_path, item.target_bucket, item.target_key);
            log_and_audit_job_state(&g_conn, storage.audit.as_ref(), Some(item.job_id), Some(item.id), "info", "item_completed", &item.virtual_path, &item.target_key, &msg, job.as_ref()).await;
            debug!("Restore item #{} ({}) finished", item.id, item.target_key);
        }
        Ok(Err(stop)) => reset_item_status(&g_conn, item.id, if stop == "paused" { "pending" } else { "cancelled" }).await,
        Err(err) => {
            let msg = err.to_string();
            warn!("Restore item #{} ({}) error: {msg}", item.id, item.virtual_path);
            let job = mark_restore_item_failed(&g_conn, item.id, item.job_id, item.attempts, item.max_attempts, &msg).await.ok().flatten();
            let is_final = item.attempts + 1 >= item.max_attempts;
            let ev = if is_final { "item_failed" } else { "item_retry" };
            let lvl = if is_final { "error" } else { "warn" };
            let lmsg = format!("Attempt {}/{} failed: {msg}", item.attempts + 1, item.max_attempts);
            log_and_audit_job_state(&g_conn, storage.audit.as_ref(), Some(item.job_id), Some(item.id), lvl, ev, &item.virtual_path, &item.target_key, &lmsg, job.as_ref()).await;
        }
    }
    broadcast_federation_event("gdrive_restore_updated", json!({ "job_id": item.job_id }));
}

/// Starts a non-blocking sliding-window background worker for `gDrive -> Bucket` restore jobs.
pub async fn start_restore_worker(storage: FileStorage) {
    if storage.gdrive_db.is_none() {
        return;
    }
    if let Ok(conn) = storage.gdrive_conn() {
        let _ = recover_interrupted_restore_items(&conn).await;
    }
    let http = build_long_transfer_http_client();
    let notify = restore_notify().clone();
    let mut active: JoinSet<()> = JoinSet::new();

    loop {
        let free_slots = MAX_CONCURRENT_RESTORES.saturating_sub(active.len()) as i64;
        if free_slots > 0 {
            if let Ok(conn) = storage.gdrive_conn() {
                for item in claim_pending_restore_items(&conn, free_slots).await.unwrap_or_default() {
                    let st = storage.clone();
                    let cl = http.clone();
                    active.spawn(async move { process_single_item(st, cl, item).await });
                }
            }
        }
        tokio::select! {
            _ = active.join_next(), if !active.is_empty() => {}
            _ = notify.notified() => {}
            _ = tokio::time::sleep(Duration::from_secs(2)) => {}
        }
    }
}
