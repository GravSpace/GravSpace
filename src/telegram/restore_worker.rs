use crate::admin::federation_handlers::broadcast_federation_event;
use crate::db::telegram_accounts::get_effective_api_creds;
use crate::db::telegram_files::get_file;
use crate::db::telegram_restore::{
    claim_pending_restore_items, get_restore_job, mark_restore_item_done, mark_restore_item_failed,
};
use crate::storage::FileStorage;
use crate::telegram::mtproto_client::MtprotoTransport;
use crate::telegram::multipart_download::download_and_reassemble_file;
use serde_json::json;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::Notify;
use tracing::{info, warn};

static RESTORE_NOTIFY: OnceLock<Arc<Notify>> = OnceLock::new();

fn restore_notify() -> &'static Arc<Notify> {
    RESTORE_NOTIFY.get_or_init(|| Arc::new(Notify::new()))
}

pub fn notify_telegram_restore_worker() {
    restore_notify().notify_one();
}

pub async fn start_telegram_restore_worker(storage: FileStorage) {
    if storage.telegram_db.is_none() {
        return;
    }
    info!("Started Telegram Drive restore worker");
    loop {
        let Ok(conn) = storage.telegram_conn() else {
            tokio::time::sleep(Duration::from_secs(5)).await;
            continue;
        };
        let items = claim_pending_restore_items(&conn, 2).await.unwrap_or_default();
        if items.is_empty() {
            tokio::select! {
                _ = restore_notify().notified() => {}
                _ = tokio::time::sleep(Duration::from_secs(5)) => {}
            }
            continue;
        }

        for item in items {
            let Some(job) = get_restore_job(&conn, item.job_id).await.ok().flatten() else {
                continue;
            };
            if matches!(job.status.as_str(), "paused" | "cancelled") {
                continue;
            }
            if !job.overwrite && storage.stat_object(&job.target_bucket, &item.target_key, None).await.is_ok() {
                let _ = mark_restore_item_done(&conn, job.id, item.id, true, 0).await;
                continue;
            }

            let file_opt = get_file(&conn, item.telegram_file_id).await.ok().flatten();
            let Some(file) = file_opt else {
                let _ = mark_restore_item_failed(&conn, job.id, item.id, item.attempts, item.max_attempts, "Telegram file record missing").await;
                continue;
            };
            if file.is_encrypted && !storage.telegram_keys.is_unlocked().await {
                let _ = mark_restore_item_failed(&conn, job.id, item.id, item.attempts.saturating_sub(1), item.max_attempts, "Encryption key is locked").await;
                continue;
            }
            let (api_id, _) = match get_effective_api_creds(&conn, &storage.config).await {
                Ok(c) => c,
                Err(e) => {
                    let _ = mark_restore_item_failed(&conn, job.id, item.id, item.attempts, item.max_attempts, &e.to_string()).await;
                    continue;
                }
            };

            let temp_dir = storage.root.join(".tmp_telegram_transfers");
            let dest_path = temp_dir.join(format!("restore_{}.plain", item.id));
            let transport = MtprotoTransport::new(storage.root.clone(), api_id);
            let res = download_and_reassemble_file(
                &conn, &transport, &storage.telegram_keys, &file, &temp_dir, &dest_path,
            ).await;

            match res {
                Ok(plain_bytes) => {
                    let stream_res = Box::pin(crate::storage::object_stream_ops::open_object_range_stream(dest_path.clone(), 0, plain_bytes));
                    let put_res = storage.put_object_stream_with_options(
                        &job.target_bucket, &item.target_key, stream_res, None, true,
                    ).await;
                    let _ = tokio::fs::remove_file(&dest_path).await;
                    match put_res {
                        Ok(_) => {
                            let _ = mark_restore_item_done(&conn, job.id, item.id, false, plain_bytes as i64).await;
                            broadcast_federation_event("telegram_restore_updated", json!({ "job_id": job.id }));
                        }
                        Err(e) => {
                            warn!("Telegram restore put_object failed: {e}");
                            let _ = mark_restore_item_failed(&conn, job.id, item.id, item.attempts, item.max_attempts, &e.to_string()).await;
                        }
                    }
                }
                Err(e) => {
                    let _ = tokio::fs::remove_file(&dest_path).await;
                    warn!("Telegram restore download failed: {e}");
                    let _ = mark_restore_item_failed(&conn, job.id, item.id, item.attempts, item.max_attempts, &e.to_string()).await;
                    broadcast_federation_event("telegram_restore_updated", json!({ "job_id": job.id }));
                }
            }
        }
    }
}
