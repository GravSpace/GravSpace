use crate::admin::federation_handlers::broadcast_federation_event;
use crate::db::telegram_shares::{
    enqueue_task, get_share, get_share_synced_states, has_pending_task, list_matching_shares,
    list_shares, refresh_share_status,
};
use crate::error::AppError;
use crate::storage::FileStorage;
use crate::workers::sync_discovery::list_all_objects;
use serde_json::json;
use std::collections::HashSet;
use tracing::warn;

pub fn compute_telegram_destination(
    source_prefix: &str,
    target_subdir: &str,
    clean_key: &str,
) -> (String, String) {
    crate::gdrive::bucket_sync::compute_gdrive_destination(source_prefix, target_subdir, clean_key)
}

fn key_matches_prefix(source_prefix: &str, clean_key: &str) -> bool {
    let pfx = source_prefix.trim_matches('/');
    pfx.is_empty() || clean_key.starts_with(&format!("{pfx}/")) || clean_key == pfx
}

pub async fn reconcile_bucket_share(storage: &FileStorage, share_id: i64) -> Result<usize, AppError> {
    let tg_conn = storage.telegram_conn()?;
    let meta_conn = storage.conn()?;
    let share = get_share(&tg_conn, share_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Telegram share #{share_id} not found")))?;

    let objects = list_all_objects(&meta_conn, &share.source_bucket, &share.source_prefix).await?;
    let synced_states = get_share_synced_states(&tg_conn, share.id).await?;
    let mut active_keys = HashSet::new();
    let mut queued = 0;

    for obj in objects {
        if obj.key.ends_with('/') || obj.content_type.as_deref() == Some("application/x-directory") {
            continue;
        }
        let clean_key = obj.key.trim_start_matches('/');
        if !key_matches_prefix(&share.source_prefix, clean_key) {
            continue;
        }
        active_keys.insert(clean_key.to_string());
        let obj_hash = obj.content_hash.as_deref().unwrap_or("");
        if let Some(prev) = synced_states.get(clean_key) {
            if prev.last_op == "upload" && prev.size_bytes == obj.size && prev.content_hash == obj_hash {
                continue;
            }
        }
        if has_pending_task(&tg_conn, share.id, clean_key, "upload").await.unwrap_or(false) {
            continue;
        }
        let (target_subdir, target_name) =
            compute_telegram_destination(&share.source_prefix, &share.target_subdir, clean_key);
        if target_name.is_empty() { continue; }
        enqueue_task(
            &tg_conn, Some(share.id), &share.source_bucket, clean_key, &target_subdir,
            &target_name, "upload", share.encrypt_enabled, obj.size, obj_hash,
            share.routing_override.as_deref(), None,
        ).await?;
        queued += 1;
    }

    if share.propagate_delete {
        for (prev_key, state) in &synced_states {
            if active_keys.contains(prev_key)
                || state.last_op != "upload"
                || !key_matches_prefix(&share.source_prefix, prev_key)
                || has_pending_task(&tg_conn, share.id, prev_key, "delete").await.unwrap_or(false)
            {
                continue;
            }
            let (target_subdir, target_name) =
                compute_telegram_destination(&share.source_prefix, &share.target_subdir, prev_key);
            if target_name.is_empty() { continue; }
            enqueue_task(
                &tg_conn, Some(share.id), &share.source_bucket, prev_key, &target_subdir,
                &target_name, "delete", share.encrypt_enabled, 0, "",
                share.routing_override.as_deref(), state.file_uid.as_deref(),
            ).await?;
            queued += 1;
        }
    }

    let _ = refresh_share_status(&tg_conn, share.id).await;
    if queued > 0 {
        broadcast_federation_event(
            "telegram_queue_updated",
            json!({ "share_id": share.id, "queued": queued }),
        );
    }
    Ok(queued)
}

pub async fn reconcile_all_enabled_telegram_shares(storage: &FileStorage) -> Result<usize, AppError> {
    let Ok(conn) = storage.telegram_conn() else { return Ok(0); };
    let shares = list_shares(&conn).await?;
    let mut total = 0;
    for share in shares {
        if share.enabled {
            match reconcile_bucket_share(storage, share.id).await {
                Ok(n) => total += n,
                Err(e) => warn!("Telegram share #{} reconcile failed: {e}", share.id),
            }
        }
    }
    Ok(total)
}

pub async fn notify_telegram_bucket_change(
    storage: &FileStorage,
    bucket: &str,
    key: &str,
    action: &str,
    size_bytes: i64,
    content_hash: Option<&str>,
) {
    if storage.telegram_db.is_none() {
        return;
    }
    let conn = match storage.telegram_conn() {
        Ok(c) => c,
        Err(e) => {
            warn!("Telegram change hook skipped for {bucket}/{key}: {e}");
            return;
        }
    };
    let shares = match list_matching_shares(&conn, bucket).await {
        Ok(s) => s,
        Err(e) => {
            warn!("Telegram share lookup failed for {bucket}: {e}");
            return;
        }
    };
    if shares.is_empty() {
        return;
    }

    let op = if action.eq_ignore_ascii_case("DELETE") { "delete" } else { "upload" };
    if key.ends_with('/') {
        if op == "delete" {
            for share in shares {
                if share.propagate_delete {
                    if let Err(e) = reconcile_bucket_share(storage, share.id).await {
                        warn!("Telegram share #{} folder delete reconcile failed: {e}", share.id);
                    }
                }
            }
        }
        return;
    }

    let clean_key = key.trim_start_matches('/');
    let hash_str = content_hash.unwrap_or("");

    for share in shares {
        if !key_matches_prefix(&share.source_prefix, clean_key) { continue; }
        if op == "delete" && !share.propagate_delete { continue; }
        if has_pending_task(&conn, share.id, clean_key, op).await.unwrap_or(false) {
            continue;
        }
        let (target_subdir, target_name) =
            compute_telegram_destination(&share.source_prefix, &share.target_subdir, clean_key);
        if target_name.is_empty() { continue; }
        let file_uid = if op == "delete" {
            get_share_synced_states(&conn, share.id)
                .await
                .ok()
                .and_then(|m| m.get(clean_key).and_then(|s| s.file_uid.clone()))
        } else {
            None
        };
        if let Err(e) = enqueue_task(
            &conn, Some(share.id), bucket, clean_key, &target_subdir, &target_name,
            op, share.encrypt_enabled, size_bytes, hash_str,
            share.routing_override.as_deref(), file_uid.as_deref(),
        ).await {
            warn!("Failed to enqueue Telegram {op} for {bucket}/{clean_key} (share #{}): {e}", share.id);
            continue;
        }
        let _ = refresh_share_status(&conn, share.id).await;
        broadcast_federation_event(
            "telegram_queue_updated",
            json!({ "share_id": share.id, "bucket": bucket, "key": clean_key, "action": op }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::memory::MemoryCache;
    use crate::config::Config;
    use crate::db::telegram_shares::{
        claim_pending_tasks, create_share, list_matching_shares, list_queue, mark_task_completed,
        upsert_share_synced_state,
    };
    use crate::db::Database;
    use std::sync::Arc;

    #[tokio::test]
    async fn telegram_share_reconcile_put_and_delete_should_enqueue_and_claim() {
        let tmp = std::env::temp_dir().join(format!("grav_tg_sync_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();

        let turso = Database::open_turso(tmp.join("turso.db").to_str().unwrap()).await.unwrap();
        let vault = Database::open_vault(tmp.join("vault.db").to_str().unwrap()).await.unwrap();
        let fed = Database::open_federation(tmp.join("fed.db").to_str().unwrap()).await.unwrap();
        let tg = Database::open_telegram(tmp.join("tg.db").to_str().unwrap()).await.unwrap();

        let mut cfg = Config::load();
        cfg.redis_url = None;
        let storage = FileStorage::new(
            tmp.join("data"),
            turso.clone(),
            vault,
            fed,
            Arc::new(MemoryCache::default()),
            Arc::new(cfg),
            None,
        )
        .with_telegram_db(tg.clone());

        let m_conn = turso.conn().unwrap();
        crate::db::buckets::create_bucket(&m_conn, "edge", "admin").await.unwrap();
        storage.put_object_direct("edge", "docs/existing.txt", b"old".to_vec(), None).await.unwrap();
        storage.put_object_direct("edge", "docs/sub/nested.txt", b"nested".to_vec(), None).await.unwrap();

        let tg_conn = tg.conn().unwrap();
        let share_id = create_share(&tg_conn, "tg-bak", "edge", "docs/", "", None, true, true).await.unwrap();
        let matched = list_matching_shares(&tg_conn, "edge").await.unwrap();
        assert_eq!(matched.len(), 1, "expected enabled share to match bucket");

        // Reconcile existing objects
        let queued = reconcile_bucket_share(&storage, share_id).await.unwrap();
        assert_eq!(queued, 2, "expected reconcile to enqueue both existing files");
        let claimed = claim_pending_tasks(&tg_conn, 10).await.unwrap();
        assert_eq!(claimed.len(), 2, "expected newly queued tasks to be claimable immediately");
        for t in &claimed {
            mark_task_completed(&tg_conn, t.id, Some(1), Some(&format!("uid-{}", t.id)), t.size_bytes).await.unwrap();
            upsert_share_synced_state(&tg_conn, share_id, &t.source_key, "upload", t.size_bytes, &t.content_hash, Some(1), Some(&format!("uid-{}", t.id))).await.unwrap();
        }

        // PUT object hook
        storage.put_object("edge", "docs/new.txt", b"hello".to_vec(), None).await.unwrap();
        let q_after_put = list_queue(&tg_conn, 20).await.unwrap();
        assert!(q_after_put.iter().any(|t| t.source_key == "docs/new.txt" && t.action == "upload"), "expected PUT to enqueue upload");

        // DELETE single object hook
        storage.delete_object("edge", "docs/existing.txt", None, false).await.unwrap();
        let q_after_del = list_queue(&tg_conn, 20).await.unwrap();
        assert!(q_after_del.iter().any(|t| t.source_key == "docs/existing.txt" && t.action == "delete"), "expected DELETE to enqueue delete");

        // DELETE folder hook
        storage.delete_object("edge", "docs/sub/", None, false).await.unwrap();
        let q_after_dir_del = list_queue(&tg_conn, 20).await.unwrap();
        assert!(q_after_dir_del.iter().any(|t| t.source_key == "docs/sub/nested.txt" && t.action == "delete"), "expected folder DELETE to enqueue nested delete");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
