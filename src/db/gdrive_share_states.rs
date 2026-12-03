use crate::db::federation_recovery::QueueCounts;
use crate::db::gdrive_shares::{map_queue_row, mark_share_synced, GDriveQueueRow};
use crate::error::{AppError, DbError};
use libsql::{params, params_from_iter, Connection, Value};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct GDriveSyncState {
    pub last_op: String,
    pub size_bytes: i64,
    pub content_hash: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PaginatedGDriveQueue {
    pub items: Vec<GDriveQueueRow>,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
    pub total_pages: i64,
    pub counts: QueueCounts,
    pub pending_bytes: i64,
}

pub struct UpdateGDriveShareConfig<'a> {
    pub name: Option<&'a str>,
    pub source_prefix: Option<&'a str>,
    pub target_subdir: Option<&'a str>,
    pub routing_override: Option<Option<&'a str>>,
    pub propagate_delete: Option<bool>,
    pub enabled: Option<bool>,
}

/// Updates any editable metadata or flag fields on a `gdrive_bucket_shares` rule.
pub async fn update_share_config(
    conn: &Connection,
    id: i64,
    cfg: UpdateGDriveShareConfig<'_>,
) -> Result<(), AppError> {
    let mut sets = Vec::new();
    let mut vals: Vec<Value> = Vec::new();
    let mut push_set = |col: &str, val: Value| {
        vals.push(val);
        sets.push(format!("{col} = ?{}", vals.len()));
    };

    if let Some(name) = cfg.name {
        push_set("name", name.trim().into());
    }
    if let Some(pfx) = cfg.source_prefix {
        push_set("source_prefix", pfx.trim_matches('/').into());
    }
    if let Some(subdir) = cfg.target_subdir {
        push_set("target_subdir", subdir.trim_matches('/').into());
    }
    if let Some(ro) = cfg.routing_override {
        let v: Value = ro.map(str::to_string).into();
        push_set("routing_override", v);
    }
    if let Some(pd) = cfg.propagate_delete {
        push_set("propagate_delete", pd.into());
    }
    if let Some(en) = cfg.enabled {
        push_set("enabled", en.into());
    }

    if sets.is_empty() {
        return Ok(());
    }
    vals.push(id.into());
    let sql = format!(
        "UPDATE gdrive_bucket_shares SET {} WHERE id = ?{}",
        sets.join(", "),
        vals.len()
    );
    conn.execute(&sql, params_from_iter(vals))
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Returns whether a pending or syncing task already exists for the given share, key, and action.
pub async fn has_pending_task(
    conn: &Connection,
    share_id: i64,
    source_key: &str,
    action: &str,
) -> Result<bool, AppError> {
    let mut rows = conn
        .query(
            "SELECT 1 FROM gdrive_sync_queue
             WHERE share_id = ?1 AND source_key = ?2 AND action = ?3
               AND status IN ('pending', 'syncing')
             LIMIT 1",
            params![share_id, source_key, action],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(rows
        .next()
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .is_some())
}

/// Loads the last completed object states for incremental reconciliation of a share rule.
pub async fn get_share_synced_states(
    conn: &Connection,
    share_id: i64,
) -> Result<HashMap<String, GDriveSyncState>, AppError> {
    let mut rows = conn
        .query(
            "SELECT source_key, last_op, size_bytes, content_hash
             FROM gdrive_share_states WHERE share_id = ?1",
            params![share_id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut out = HashMap::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        if let Ok(key) = row.get::<String>(0) {
            out.insert(
                key,
                GDriveSyncState {
                    last_op: row.get(1).unwrap_or_else(|_| "upload".to_string()),
                    size_bytes: row.get(2).unwrap_or(0),
                    content_hash: row.get(3).unwrap_or_default(),
                },
            );
        }
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_share_synced_state(
    conn: &Connection,
    share_id: i64,
    source_key: &str,
    last_op: &str,
    size_bytes: i64,
    content_hash: &str,
    target_account_id: Option<i64>,
    target_drive_file_id: Option<&str>,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO gdrive_share_states
            (share_id, source_key, last_op, size_bytes, content_hash, target_account_id, target_drive_file_id, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, datetime('now'))
         ON CONFLICT(share_id, source_key) DO UPDATE SET
            last_op = excluded.last_op,
            size_bytes = excluded.size_bytes,
            content_hash = excluded.content_hash,
            target_account_id = excluded.target_account_id,
            target_drive_file_id = excluded.target_drive_file_id,
            updated_at = datetime('now')",
        params![
            share_id,
            source_key,
            last_op,
            size_bytes,
            content_hash,
            target_account_id,
            target_drive_file_id
        ],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Recomputes share status from remaining queued tasks so active batches stay `syncing`.
pub async fn refresh_share_status(conn: &Connection, share_id: i64) -> Result<(), AppError> {
    let mut rows = conn
        .query(
            "SELECT
                COALESCE(SUM(CASE WHEN status = 'failed' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status IN ('pending', 'syncing') THEN 1 ELSE 0 END), 0)
             FROM gdrive_sync_queue WHERE share_id = ?1",
            params![share_id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let status = if let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        let failed: i64 = row.get(0).unwrap_or(0);
        let active: i64 = row.get(1).unwrap_or(0);
        if active > 0 {
            "syncing"
        } else if failed > 0 {
            "error"
        } else {
            "in_sync"
        }
    } else {
        "in_sync"
    };
    mark_share_synced(conn, share_id, status).await
}

pub async fn list_queue_paginated(
    conn: &Connection,
    status_filter: Option<&str>,
    search: Option<&str>,
    share_id: Option<i64>,
    page: i64,
    limit: i64,
) -> Result<PaginatedGDriveQueue, AppError> {
    let (counts, pending_bytes) = compute_gdrive_queue_stats(conn).await?;

    let mut clauses = Vec::new();
    let mut filter_params: Vec<Value> = Vec::new();

    match status_filter.map(str::trim).unwrap_or("") {
        "retrying" => clauses.push("status = 'pending' AND attempts > 0".to_string()),
        "pending" => clauses.push("status = 'pending' AND attempts = 0".to_string()),
        s @ ("failed" | "syncing" | "completed") => {
            filter_params.push(s.to_string().into());
            clauses.push(format!("status = ?{}", filter_params.len()));
        }
        _ => {}
    }

    if let Some(sid) = share_id {
        filter_params.push(sid.into());
        clauses.push(format!("share_id = ?{}", filter_params.len()));
    }

    if let Some(q) = search.map(str::trim).filter(|s| !s.is_empty()) {
        let pat = format!("%{}%", q.to_lowercase());
        filter_params.push(pat.into());
        let p = filter_params.len();
        clauses.push(format!(
            "(LOWER(source_key) LIKE ?{p} OR LOWER(source_bucket) LIKE ?{p} OR LOWER(target_subdir) LIKE ?{p} OR LOWER(target_name) LIKE ?{p} OR LOWER(COALESCE(last_error, '')) LIKE ?{p})"
        ));
    }

    let where_sql = if clauses.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", clauses.join(" AND "))
    };

    let count_sql = format!("SELECT COUNT(*) FROM gdrive_sync_queue {where_sql}");
    let mut cnt_rows = conn
        .query(&count_sql, params_from_iter(filter_params.clone()))
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let total: i64 = cnt_rows
        .next()
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .and_then(|r| r.get(0).ok())
        .unwrap_or(0);

    let safe_limit = limit.clamp(1, 100);
    let total_pages = ((total + safe_limit - 1) / safe_limit).max(1);
    let clamped_page = page.clamp(1, total_pages);
    let offset = (clamped_page - 1) * safe_limit;

    let limit_idx = filter_params.len() + 1;
    let offset_idx = filter_params.len() + 2;
    let mut query_params = filter_params;
    query_params.push(safe_limit.into());
    query_params.push(offset.into());

    let items_sql = format!(
        "SELECT id, share_id, source_bucket, source_key, target_subdir, target_name,
                action, size_bytes, content_hash, routing_override, status, attempts,
                max_attempts, next_retry_at, last_error, target_account_id, target_drive_file_id,
                resumable_session_uri, uploaded_bytes, created_at, updated_at
         FROM gdrive_sync_queue {where_sql}
         ORDER BY id DESC LIMIT ?{limit_idx} OFFSET ?{offset_idx}"
    );
    let mut rows = conn
        .query(&items_sql, params_from_iter(query_params))
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut items = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        items.push(map_queue_row(&row)?);
    }

    Ok(PaginatedGDriveQueue {
        items,
        total,
        page: clamped_page,
        limit: safe_limit,
        total_pages,
        counts,
        pending_bytes,
    })
}

async fn compute_gdrive_queue_stats(conn: &Connection) -> Result<(QueueCounts, i64), AppError> {
    let mut rows = conn
        .query(
            "SELECT
                COUNT(*),
                COALESCE(SUM(CASE WHEN status = 'pending' AND attempts = 0 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status = 'pending' AND attempts > 0 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status = 'failed' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status = 'syncing' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status = 'completed' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status IN ('pending', 'syncing', 'failed') THEN size_bytes ELSE 0 END), 0)
             FROM gdrive_sync_queue",
            params![],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut counts = QueueCounts::default();
    let mut pending_bytes: i64 = 0;
    if let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        counts.all = row.get(0).unwrap_or(0);
        counts.pending = row.get(1).unwrap_or(0);
        counts.retrying = row.get(2).unwrap_or(0);
        counts.failed = row.get(3).unwrap_or(0);
        counts.syncing = row.get(4).unwrap_or(0);
        counts.completed = row.get(5).unwrap_or(0);
        pending_bytes = row.get(6).unwrap_or(0);
    }
    Ok((counts, pending_bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::memory::MemoryCache;
    use crate::config::Config;
    use crate::db::gdrive_shares::{create_share, enqueue_task, get_share, mark_task_completed};
    use crate::db::Database;
    use crate::gdrive::bucket_sync::reconcile_bucket_share;
    use crate::storage::FileStorage;
    use std::sync::Arc;

    #[tokio::test]
    async fn incremental_reconcile_skips_unchanged_and_paginates_queue() {
        let tmp = std::env::temp_dir().join(format!("grav_gdrive_sync_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();

        let turso = Database::open_turso(tmp.join("turso.db").to_str().unwrap())
            .await
            .unwrap();
        let vault = Database::open_vault(tmp.join("vault.db").to_str().unwrap())
            .await
            .unwrap();
        let fed = Database::open_federation(tmp.join("fed.db").to_str().unwrap())
            .await
            .unwrap();
        let gdrive = Database::open_gdrive(tmp.join("gdrive.db").to_str().unwrap())
            .await
            .unwrap();

        let mut cfg = Config::load();
        cfg.redis_url = None;
        let storage = FileStorage::new(
            tmp.join("data"),
            turso,
            vault,
            fed,
            Arc::new(MemoryCache::default()),
            Arc::new(cfg),
            None,
        )
        .with_gdrive_db(gdrive.clone());

        storage.create_bucket("assets").await.unwrap();
        storage
            .put_object("assets", "docs/readme.txt", b"hello v1".to_vec(), Some("text/plain"))
            .await
            .unwrap();

        let g_conn = gdrive.conn().unwrap();
        let sid = create_share(&g_conn, "Assets Sync", "assets", "docs/", "assets-docs", None, true)
            .await
            .unwrap();

        // First reconcile queues the existing object once
        let first_queued = reconcile_bucket_share(&storage, sid).await.unwrap();
        assert_eq!(first_queued, 1);
        assert!(has_pending_task(&g_conn, sid, "docs/readme.txt", "upload").await.unwrap());

        // Second reconcile before completion skips duplicate pending task
        let second_queued = reconcile_bucket_share(&storage, sid).await.unwrap();
        assert_eq!(second_queued, 0);

        // Mark completed + record synced state; third reconcile still skips unchanged object
        let page = list_queue_paginated(&g_conn, None, None, Some(sid), 1, 10)
            .await
            .unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.counts.pending, 1);
        let q_item = &page.items[0];
        mark_task_completed(&g_conn, q_item.id, Some(1), Some("df_1"))
            .await
            .unwrap();
        upsert_share_synced_state(
            &g_conn,
            sid,
            &q_item.source_key,
            "upload",
            q_item.size_bytes,
            &q_item.content_hash,
            Some(1),
            Some("df_1"),
        )
        .await
        .unwrap();
        refresh_share_status(&g_conn, sid).await.unwrap();
        assert_eq!(get_share(&g_conn, sid).await.unwrap().unwrap().status, "in_sync");

        let third_queued = reconcile_bucket_share(&storage, sid).await.unwrap();
        assert_eq!(third_queued, 0);

        // Update share config works
        update_share_config(
            &g_conn,
            sid,
            UpdateGDriveShareConfig {
                name: Some("Assets Sync Renamed"),
                source_prefix: Some("docs/"),
                target_subdir: Some("team-docs"),
                routing_override: Some(Some("round_robin")),
                propagate_delete: Some(true),
                enabled: Some(true),
            },
        )
        .await
        .unwrap();
        let updated = get_share(&g_conn, sid).await.unwrap().unwrap();
        assert_eq!(updated.name, "Assets Sync Renamed");
        assert_eq!(updated.target_subdir, "team-docs");
        assert_eq!(updated.routing_override.as_deref(), Some("round_robin"));

        // Deletion via delete_object immediately queues a deduplicated delete task (reconcile skips duplicate)
        storage
            .delete_object("assets", "docs/readme.txt", None, true)
            .await
            .unwrap();
        assert!(has_pending_task(&g_conn, sid, "docs/readme.txt", "delete").await.unwrap());
        let del_queued = reconcile_bucket_share(&storage, sid).await.unwrap();
        assert_eq!(del_queued, 0);

        // Simulate offline deletion missed by real-time hook: reconcile catches missing key and enqueues delete
        let _ = enqueue_task(&g_conn, Some(sid), "assets", "docs/offline-gone.txt", "team-docs", "offline-gone.txt", "upload", 4, "h", None).await.unwrap();
        upsert_share_synced_state(&g_conn, sid, "docs/offline-gone.txt", "upload", 4, "h", Some(1), Some("df_2"))
            .await
            .unwrap();
        let offline_del_queued = reconcile_bucket_share(&storage, sid).await.unwrap();
        assert_eq!(offline_del_queued, 1);
        assert!(has_pending_task(&g_conn, sid, "docs/offline-gone.txt", "delete").await.unwrap());

        let _ = enqueue_task(&g_conn, Some(sid), "assets", "extra.txt", "team-docs", "extra.txt", "upload", 4, "h", None).await.unwrap();
        let search_page = list_queue_paginated(&g_conn, Some("pending"), Some("extra"), Some(sid), 1, 10)
            .await
            .unwrap();
        assert_eq!(search_page.total, 1);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}

