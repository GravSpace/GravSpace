use crate::admin::federation_handlers::broadcast_federation_event;
use crate::db;
use crate::db::gdrive_share_states::{
    get_share_synced_states, has_pending_task, refresh_share_status,
};
use crate::db::gdrive_shares::{enqueue_task, get_share, list_matching_shares, list_shares};
use crate::error::AppError;
use crate::storage::FileStorage;
use serde_json::json;
use std::collections::HashSet;

pub fn compute_gdrive_destination(
    source_prefix: &str,
    target_subdir: &str,
    clean_key: &str,
) -> (String, String) {
    let pfx = source_prefix.trim_matches('/');
    let rel = if pfx.is_empty() {
        clean_key
    } else {
        let with_slash = format!("{pfx}/");
        clean_key
            .strip_prefix(&with_slash)
            .or_else(|| clean_key.strip_prefix(pfx))
            .unwrap_or(clean_key)
            .trim_start_matches('/')
    };

    let (rel_dir, file_name) = match rel.rsplit_once('/') {
        Some((dir, name)) => (dir, name),
        None => ("", rel),
    };

    let base = target_subdir.trim_matches('/');
    let full_subdir = match (base.is_empty(), rel_dir.is_empty()) {
        (true, true) => String::new(),
        (false, true) => base.to_string(),
        (true, false) => rel_dir.to_string(),
        (false, false) => format!("{base}/{rel_dir}"),
    };
    (full_subdir, file_name.to_string())
}

fn key_matches_prefix(source_prefix: &str, clean_key: &str) -> bool {
    let pfx = source_prefix.trim_matches('/');
    pfx.is_empty() || clean_key.starts_with(&format!("{pfx}/")) || clean_key == pfx
}

/// Incrementally reconciles a bucket->gDrive share: skips unchanged/in-flight keys and propagates offline deletions.
pub async fn reconcile_bucket_share(storage: &FileStorage, share_id: i64) -> Result<usize, AppError> {
    let g_conn = storage.gdrive_conn()?;
    let meta_conn = storage.conn()?;
    let share = get_share(&g_conn, share_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("gDrive share #{share_id} not found")))?;

    let objects =
        db::objects::list_objects(&meta_conn, &share.source_bucket, &share.source_prefix).await?;
    let synced_states = get_share_synced_states(&g_conn, share.id).await?;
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
        if has_pending_task(&g_conn, share.id, clean_key, "upload").await.unwrap_or(false) {
            continue;
        }

        let (target_subdir, target_name) =
            compute_gdrive_destination(&share.source_prefix, &share.target_subdir, clean_key);
        if target_name.is_empty() {
            continue;
        }
        enqueue_task(
            &g_conn,
            Some(share.id),
            &share.source_bucket,
            clean_key,
            &target_subdir,
            &target_name,
            "upload",
            obj.size,
            obj_hash,
            share.routing_override.as_deref(),
        )
        .await?;
        queued += 1;
    }

    if share.propagate_delete {
        for (prev_key, state) in &synced_states {
            if active_keys.contains(prev_key)
                || state.last_op != "upload"
                || !key_matches_prefix(&share.source_prefix, prev_key)
                || has_pending_task(&g_conn, share.id, prev_key, "delete")
                    .await
                    .unwrap_or(false)
            {
                continue;
            }
            let (target_subdir, target_name) =
                compute_gdrive_destination(&share.source_prefix, &share.target_subdir, prev_key);
            if target_name.is_empty() {
                continue;
            }
            enqueue_task(
                &g_conn,
                Some(share.id),
                &share.source_bucket,
                prev_key,
                &target_subdir,
                &target_name,
                "delete",
                0,
                "",
                share.routing_override.as_deref(),
            )
            .await?;
            queued += 1;
        }
    }

    let _ = refresh_share_status(&g_conn, share.id).await;
    if queued > 0 {
        broadcast_federation_event(
            "gdrive_queue_updated",
            json!({ "share_id": share.id, "enqueued": queued, "action": "reconcile" }),
        );
    }
    Ok(queued)
}

/// Runs startup/periodic catch-up reconciliation across all enabled gDrive bucket share rules.
pub async fn reconcile_all_enabled_gdrive_shares(storage: &FileStorage) -> Result<usize, AppError> {
    if storage.gdrive_db.is_none() {
        return Ok(0);
    }
    let g_conn = storage.gdrive_conn()?;
    let shares = list_shares(&g_conn).await?;
    let mut total = 0;
    for share in shares {
        if !share.enabled {
            continue;
        }
        if let Ok(cnt) = reconcile_bucket_share(storage, share.id).await {
            total += cnt;
        }
    }
    Ok(total)
}

pub async fn notify_gdrive_bucket_change(
    storage: &FileStorage,
    bucket: &str,
    key: &str,
    action: &str,
    size_bytes: i64,
    content_hash: Option<&str>,
) {
    if storage.gdrive_db.is_none() {
        return;
    }
    let Ok(g_conn) = storage.gdrive_conn() else {
        return;
    };
    let Ok(shares) = list_matching_shares(&g_conn, bucket).await else {
        return;
    };

    if key.ends_with('/') {
        if action == "DELETE" {
            for share in shares {
                if share.propagate_delete {
                    let _ = reconcile_bucket_share(storage, share.id).await;
                }
            }
        }
        return;
    }

    let clean_key = key.trim_start_matches('/');
    let op = if action == "DELETE" { "delete" } else { "upload" };
    let mut queued_any = false;

    for share in shares {
        if !key_matches_prefix(&share.source_prefix, clean_key) {
            continue;
        }
        if op == "delete" && !share.propagate_delete {
            continue;
        }
        if has_pending_task(&g_conn, share.id, clean_key, op)
            .await
            .unwrap_or(false)
        {
            continue;
        }
        let (target_subdir, target_name) =
            compute_gdrive_destination(&share.source_prefix, &share.target_subdir, clean_key);
        if target_name.is_empty() {
            continue;
        }
        if enqueue_task(
            &g_conn,
            Some(share.id),
            bucket,
            clean_key,
            &target_subdir,
            &target_name,
            op,
            size_bytes,
            content_hash.unwrap_or(""),
            share.routing_override.as_deref(),
        )
        .await
        .is_ok()
        {
            let _ = refresh_share_status(&g_conn, share.id).await;
            queued_any = true;
        }
    }

    if queued_any {
        broadcast_federation_event(
            "gdrive_queue_updated",
            json!({ "bucket": bucket, "key": clean_key, "action": op }),
        );
    }
}
