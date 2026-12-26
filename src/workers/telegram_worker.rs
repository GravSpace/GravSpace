use crate::admin::federation_handlers::broadcast_federation_event;
use crate::admin::telegram_sync_handlers::{is_telegram_ui_recently_active, run_direct_sync_pass};
use crate::db::telegram_accounts::{
    get_account, get_effective_api_creds, get_settings, list_accounts, set_account_status,
    set_last_routed_account,
};
use crate::db::telegram_files::{delete_file_record, get_file_by_source, get_file_by_uid, list_file_parts};
use crate::db::telegram_shares::{
    claim_pending_tasks, mark_task_completed, mark_task_failed, mark_task_waiting_unlock,
    recover_stale_syncing_tasks, refresh_share_status, update_queue_progress,
    upsert_share_synced_state, TelegramQueueRow,
};
use crate::error::AppError;
use crate::storage::FileStorage;
use crate::telegram::bucket_sync::reconcile_all_enabled_telegram_shares;
use crate::telegram::client_pool::sweep_idle_clients;
use crate::telegram::mtproto_client::MtprotoTransport;
use crate::telegram::multipart_upload::{upload_file_multipart, UploadRequest};
use crate::telegram::restore_worker::start_telegram_restore_worker;
use crate::telegram::router::{pick_account_for_upload, TelegramRoutingStrategy};
use crate::telegram::transport::TelegramTransport;
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use tracing::{debug, info, warn};

const POLL_INTERVAL: Duration = Duration::from_secs(3);
const RECONCILE_INTERVAL: Duration = Duration::from_secs(300);
const STALE_CHECK_INTERVAL: Duration = Duration::from_secs(60);
const DIRECT_SYNC_ACTIVE_INTERVAL: Duration = Duration::from_secs(60);
const DIRECT_SYNC_IDLE_INTERVAL: Duration = Duration::from_secs(180);
const EXTERNAL_RECONCILE_INTERVAL: Duration = Duration::from_secs(900);
const MAX_CONCURRENT_UPLOADS: usize = 2;

fn stage_path(storage: &FileStorage, task_id: i64) -> PathBuf {
    storage.root.join(".tmp_telegram_transfers").join(format!("stage_{task_id}.bin"))
}

pub async fn start_telegram_worker(storage: FileStorage) {
    if storage.telegram_db.is_none() {
        return;
    }
    if let Ok(conn) = storage.telegram_conn() {
        if let Ok(settings) = get_settings(&conn, &storage.config).await {
            let _ = storage
                .telegram_keys
                .load_from_db(&conn, &settings.key_storage_mode, settings.idle_lock_minutes)
                .await;
        }
        let _ = recover_stale_syncing_tasks(&conn, 0).await;
    }
    if let Err(e) = reconcile_all_enabled_telegram_shares(&storage).await {
        warn!("Startup Telegram share reconcile failed: {e}");
    }
    tokio::spawn(start_telegram_restore_worker(storage.clone()));

    let sem = Arc::new(Semaphore::new(MAX_CONCURRENT_UPLOADS));
    let mut last_reconcile = Instant::now();
    let mut last_stale = Instant::now();
    let mut last_direct_sync = Instant::now();
    let mut last_ext_reconcile = Instant::now();
    let mut backfill_pending = false;
    info!("Started Telegram Drive encrypted multi-account sync worker");

    loop {
        let had_work = dispatch_queue_batch(&storage, &sem).await;
        if last_stale.elapsed() >= STALE_CHECK_INTERVAL {
            last_stale = Instant::now();
            sweep_idle_clients().await;
            if let Ok(conn) = storage.telegram_conn() {
                let _ = recover_stale_syncing_tasks(&conn, 10).await;
            }
        }
        let sync_interval = if backfill_pending || is_telegram_ui_recently_active(300) {
            DIRECT_SYNC_ACTIVE_INTERVAL
        } else {
            DIRECT_SYNC_IDLE_INTERVAL
        };
        if last_direct_sync.elapsed() >= sync_interval {
            last_direct_sync = Instant::now();
            let do_ext_reconcile = last_ext_reconcile.elapsed() >= EXTERNAL_RECONCILE_INTERVAL;
            if do_ext_reconcile {
                last_ext_reconcile = Instant::now();
            }
            match run_direct_sync_pass(&storage, None, do_ext_reconcile, true).await {
                Ok((reports, _, _)) => {
                    backfill_pending = reports.iter().any(|r| !r.backfill_done && r.flood_wait_secs.is_none());
                }
                Err(e) => warn!("Periodic Telegram direct upload sync failed: {e}"),
            }
        }
        if last_reconcile.elapsed() >= RECONCILE_INTERVAL {
            last_reconcile = Instant::now();
            if let Err(e) = reconcile_all_enabled_telegram_shares(&storage).await {
                warn!("Periodic Telegram share reconcile failed: {e}");
            }
        }
        if !had_work {
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    }
}

async fn dispatch_queue_batch(storage: &FileStorage, sem: &Arc<Semaphore>) -> bool {
    let available = sem.available_permits();
    if available == 0 {
        return false;
    }
    let Ok(conn) = storage.telegram_conn() else {
        return false;
    };
    let tasks = claim_pending_tasks(&conn, available as i64).await.unwrap_or_default();
    if tasks.is_empty() {
        return false;
    }
    for task in tasks {
        let Ok(permit) = sem.clone().try_acquire_owned() else {
            let _ = mark_task_failed(&conn, task.id, task.attempts.saturating_sub(1), task.max_attempts, "Worker busy").await;
            continue;
        };
        let st = storage.clone();
        tokio::spawn(async move {
            let _p = permit;
            process_task(st, task).await;
        });
    }
    true
}

async fn process_task(storage: FileStorage, task: TelegramQueueRow) {
    let Ok(conn) = storage.telegram_conn() else { return; };
    if task.action == "upload" && task.encrypt_enabled && !storage.telegram_keys.is_unlocked().await {
        let _ = mark_task_waiting_unlock(&conn, task.id).await;
        if let Some(sid) = task.share_id { let _ = refresh_share_status(&conn, sid).await; }
        broadcast_federation_event("telegram_queue_updated", json!({ "task_id": task.id, "status": "waiting_unlock" }));
        return;
    }

    broadcast_federation_event("telegram_queue_updated", json!({ "task_id": task.id, "status": "syncing" }));
    let res = if task.action == "delete" {
        execute_delete(&storage, &conn, &task).await
    } else {
        execute_upload(&storage, &conn, &task).await
    };

    match res {
        Ok((acc_id, file_uid, bytes)) => {
            let _ = tokio::fs::remove_file(stage_path(&storage, task.id)).await;
            let _ = mark_task_completed(&conn, task.id, acc_id, file_uid.as_deref(), bytes).await;
            if let Some(sid) = task.share_id {
                let is_del = task.action == "delete";
                let _ = upsert_share_synced_state(
                    &conn, sid, &task.source_key, &task.action,
                    if is_del { 0 } else { task.size_bytes },
                    if is_del { "" } else { &task.content_hash },
                    acc_id, file_uid.as_deref(),
                ).await;
                let _ = refresh_share_status(&conn, sid).await;
            }
            broadcast_federation_event("telegram_queue_updated", json!({ "task_id": task.id, "status": "completed" }));
            debug!("Telegram task #{} completed", task.id);
        }
        Err(err) => {
            let msg = err.to_string();
            warn!("Telegram task #{} ({}/{}) failed: {msg}", task.id, task.source_bucket, task.source_key);
            if let Some(aid) = task.target_account_id {
                if msg.contains("flood wait") {
                    let until = chrono::Utc::now().timestamp() + 60;
                    let _ = set_account_status(&conn, aid, "flood_wait", until, Some(&msg)).await;
                }
            }
            let next_status = mark_task_failed(&conn, task.id, task.attempts, task.max_attempts, &msg)
                .await.unwrap_or("failed");
            if let Some(sid) = task.share_id { let _ = refresh_share_status(&conn, sid).await; }
            broadcast_federation_event("telegram_queue_updated", json!({ "task_id": task.id, "status": next_status }));
        }
    }
}

async fn execute_delete(
    storage: &FileStorage, conn: &turso::Connection, task: &TelegramQueueRow,
) -> Result<(Option<i64>, Option<String>, i64), AppError> {
    let file = match task.file_uid.as_deref().filter(|s| !s.is_empty()) {
        Some(uid) => get_file_by_uid(conn, uid).await?,
        None => get_file_by_source(conn, &task.source_bucket, &task.source_key).await?,
    };
    let Some(file) = file else {
        return Ok((None, None, 0));
    };
    let (api_id, _) = get_effective_api_creds(conn, &storage.config).await?;
    let transport = MtprotoTransport::new(storage.root.clone(), api_id);
    if let Some(acc) = get_account(conn, file.account_id).await? {
        let mut msg_ids: Vec<i64> = list_file_parts(conn, file.id).await?.into_iter().map(|p| p.telegram_message_id).collect();
        if let Some(mid) = file.manifest_msg_id { msg_ids.push(mid); }
        let _ = transport.delete_messages(&acc, &msg_ids).await;
    }
    delete_file_record(conn, file.id).await?;
    Ok((Some(file.account_id), Some(file.file_uid), 0))
}

async fn execute_upload(
    storage: &FileStorage, conn: &turso::Connection, task: &TelegramQueueRow,
) -> Result<(Option<i64>, Option<String>, i64), AppError> {
    let settings = get_settings(conn, &storage.config).await?;
    let (api_id, _) = get_effective_api_creds(conn, &storage.config).await?;
    let accounts = list_accounts(conn).await?;
    let now = chrono::Utc::now().timestamp();
    let picked = if task.file_uid.is_some() && task.target_account_id.is_some() {
        task.target_account_id
            .and_then(|aid| accounts.iter().find(|a| a.id == aid && a.enabled && a.status != "auth_error" && a.flood_wait_until <= now))
    } else {
        None
    };
    let picked = match picked {
        Some(a) => a.clone(),
        None => pick_account_for_upload(
            TelegramRoutingStrategy::parse(task.routing_override.as_deref().unwrap_or(&settings.routing_strategy)),
            &accounts, settings.last_routed_account_id, now,
        )?.clone(),
    };

    let (source_path, mime_type, remove_stage) = match storage
        .resolve_raw_object_path(&task.source_bucket, &task.source_key, None)
        .await?
    {
        Some((p, _, meta)) => (p, meta.content_type, false),
        None => {
            let sp = stage_path(storage, task.id);
            if let Some(dir) = sp.parent() { tokio::fs::create_dir_all(dir).await.map_err(|e| AppError::Internal(e.to_string()))?; }
            let (bytes, meta, _) = storage.get_object(&task.source_bucket, &task.source_key, None, None).await?;
            tokio::fs::write(&sp, &bytes).await.map_err(|e| AppError::Internal(e.to_string()))?;
            (sp, meta.content_type, true)
        }
    };

    let vpath = if task.target_subdir.trim().is_empty() {
        task.target_name.clone()
    } else {
        format!("{}/{}", task.target_subdir.trim_matches('/'), task.target_name)
    };
    let transport = MtprotoTransport::new(storage.root.clone(), api_id);
    let temp_dir = storage.root.join(".tmp_telegram_transfers");
    let task_id = task.id;
    let share_id = task.share_id;
    let acc_id = picked.id;
    let conn_prog = conn.clone();

    let res = upload_file_multipart(
        conn, &transport, &storage.telegram_keys, &picked,
        &UploadRequest {
            file_uid: task.file_uid.as_deref(),
            virtual_path: &vpath, file_name: &task.target_name, mime_type: &mime_type,
            source_path: &source_path, temp_dir: &temp_dir, encrypt: task.encrypt_enabled,
            source_bucket: Some(&task.source_bucket), source_key: Some(&task.source_key),
        },
        |prog| {
            let c = conn_prog.clone();
            let uid = prog.file_uid.clone();
            let cp = i64::from(prog.completed_parts);
            let tp = i64::from(prog.total_parts);
            let ub = prog.uploaded_bytes as i64;
            tokio::spawn(async move {
                let _ = update_queue_progress(&c, task_id, Some(acc_id), Some(&uid), cp, tp, ub).await;
            });
            broadcast_federation_event(
                "telegram_queue_updated",
                json!({ "task_id": task_id, "share_id": share_id, "status": "syncing", "completed_parts": prog.completed_parts, "total_parts": prog.total_parts, "uploaded_bytes": prog.uploaded_bytes }),
            );
        },
    ).await;

    if remove_stage {
        let _ = tokio::fs::remove_file(&source_path).await;
    }
    let out = res?;
    let _ = set_last_routed_account(conn, picked.id).await;
    Ok((Some(picked.id), Some(out.file_uid), out.encrypted_size as i64))
}
