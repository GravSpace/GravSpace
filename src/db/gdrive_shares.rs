use crate::error::{AppError, DbError};
use libsql::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GDriveBucketShareRow {
    pub id: i64,
    pub name: String,
    pub source_bucket: String,
    pub source_prefix: String,
    pub target_subdir: String,
    pub routing_override: Option<String>,
    pub propagate_delete: bool,
    pub enabled: bool,
    pub status: String,
    pub last_synced_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GDriveQueueRow {
    pub id: i64,
    pub share_id: Option<i64>,
    pub source_bucket: String,
    pub source_key: String,
    pub target_subdir: String,
    pub target_name: String,
    pub action: String,
    pub size_bytes: i64,
    pub content_hash: String,
    pub routing_override: Option<String>,
    pub status: String,
    pub attempts: i64,
    pub max_attempts: i64,
    pub next_retry_at: String,
    pub last_error: Option<String>,
    pub target_account_id: Option<i64>,
    pub target_drive_file_id: Option<String>,
    pub resumable_session_uri: Option<String>,
    pub uploaded_bytes: i64,
    pub created_at: String,
    pub updated_at: String,
}

pub async fn create_share(
    conn: &Connection,
    name: &str,
    source_bucket: &str,
    source_prefix: &str,
    target_subdir: &str,
    routing_override: Option<&str>,
    propagate_delete: bool,
) -> Result<i64, AppError> {
    let mut rows = conn
        .query(
            r#"INSERT INTO gdrive_bucket_shares
               (name, source_bucket, source_prefix, target_subdir, routing_override, propagate_delete)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6)
               RETURNING id"#,
            params![
                name,
                source_bucket,
                source_prefix.trim_matches('/'),
                target_subdir.trim_matches('/'),
                routing_override,
                propagate_delete
            ],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let row = rows
        .next()
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .ok_or_else(|| DbError::Query("Failed returning gdrive share id".to_string()))?;
    Ok(row.get(0).map_err(|e| DbError::Query(e.to_string()))?)
}

fn map_share_row(row: &libsql::Row) -> Result<GDriveBucketShareRow, AppError> {
    Ok(GDriveBucketShareRow {
        id: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
        name: row.get(1).unwrap_or_default(),
        source_bucket: row.get(2).unwrap_or_default(),
        source_prefix: row.get(3).unwrap_or_default(),
        target_subdir: row.get(4).unwrap_or_default(),
        routing_override: row.get(5).ok(),
        propagate_delete: row.get::<bool>(6).unwrap_or(false),
        enabled: row.get::<bool>(7).unwrap_or(true),
        status: row.get(8).unwrap_or_else(|_| "in_sync".to_string()),
        last_synced_at: row.get(9).ok(),
        created_at: row.get(10).unwrap_or_default(),
    })
}

pub async fn list_shares(conn: &Connection) -> Result<Vec<GDriveBucketShareRow>, AppError> {
    let mut rows = conn
        .query(
            "SELECT id, name, source_bucket, source_prefix, target_subdir, routing_override,
                    propagate_delete, enabled, status, last_synced_at, created_at
             FROM gdrive_bucket_shares ORDER BY id DESC",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        out.push(map_share_row(&row)?);
    }
    Ok(out)
}

pub async fn get_share(conn: &Connection, id: i64) -> Result<Option<GDriveBucketShareRow>, AppError> {
    let mut rows = conn
        .query(
            "SELECT id, name, source_bucket, source_prefix, target_subdir, routing_override,
                    propagate_delete, enabled, status, last_synced_at, created_at
             FROM gdrive_bucket_shares WHERE id = ?1",
            params![id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(row) => Ok(Some(map_share_row(&row)?)),
        None => Ok(None),
    }
}

pub async fn list_matching_shares(
    conn: &Connection,
    bucket: &str,
) -> Result<Vec<GDriveBucketShareRow>, AppError> {
    let mut rows = conn
        .query(
            "SELECT id, name, source_bucket, source_prefix, target_subdir, routing_override,
                    propagate_delete, enabled, status, last_synced_at, created_at
             FROM gdrive_bucket_shares WHERE source_bucket = ?1 AND enabled = TRUE",
            params![bucket],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        out.push(map_share_row(&row)?);
    }
    Ok(out)
}

pub async fn mark_share_synced(conn: &Connection, id: i64, status: &str) -> Result<(), AppError> {
    conn.execute(
        "UPDATE gdrive_bucket_shares SET status = ?1, last_synced_at = datetime('now') WHERE id = ?2",
        params![status, id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn delete_share(conn: &Connection, id: i64) -> Result<(), AppError> {
    conn.execute("DELETE FROM gdrive_bucket_shares WHERE id = ?1", params![id])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn enqueue_task(
    conn: &Connection,
    share_id: Option<i64>,
    source_bucket: &str,
    source_key: &str,
    target_subdir: &str,
    target_name: &str,
    action: &str,
    size_bytes: i64,
    content_hash: &str,
    routing_override: Option<&str>,
) -> Result<i64, AppError> {
    let mut rows = conn
        .query(
            r#"INSERT INTO gdrive_sync_queue
               (share_id, source_bucket, source_key, target_subdir, target_name, action,
                size_bytes, content_hash, routing_override)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
               RETURNING id"#,
            params![
                share_id,
                source_bucket,
                source_key,
                target_subdir.trim_matches('/'),
                target_name,
                action,
                size_bytes,
                content_hash,
                routing_override
            ],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let row = rows
        .next()
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .ok_or_else(|| DbError::Query("Failed returning gdrive queue id".to_string()))?;
    Ok(row.get(0).map_err(|e| DbError::Query(e.to_string()))?)
}

pub(crate) fn map_queue_row(row: &libsql::Row) -> Result<GDriveQueueRow, AppError> {
    let id: i64 = row.get(0).map_err(|e| DbError::Query(e.to_string()))?;
    Ok(GDriveQueueRow {
        id,
        share_id: row.get(1).ok(),
        source_bucket: row.get(2).unwrap_or_default(),
        source_key: row.get(3).unwrap_or_default(),
        target_subdir: row.get(4).unwrap_or_default(),
        target_name: row.get(5).unwrap_or_default(),
        action: row.get(6).unwrap_or_else(|_| "upload".to_string()),
        size_bytes: row.get(7).unwrap_or(0),
        content_hash: row.get(8).unwrap_or_default(),
        routing_override: row.get(9).ok(),
        status: row.get(10).unwrap_or_default(),
        attempts: row.get(11).unwrap_or(0),
        max_attempts: row.get(12).unwrap_or(6),
        next_retry_at: row.get(13).unwrap_or_default(),
        last_error: row.get(14).ok(),
        target_account_id: row.get(15).ok(),
        target_drive_file_id: row.get(16).ok(),
        resumable_session_uri: row.get(17).ok(),
        uploaded_bytes: row.get(18).unwrap_or(0),
        created_at: row.get(19).unwrap_or_default(),
        updated_at: row.get(20).unwrap_or_default(),
    })
}

pub async fn claim_pending_tasks(
    conn: &Connection,
    limit: i64,
) -> Result<Vec<GDriveQueueRow>, AppError> {
    let mut rows = conn
        .query(
            "SELECT id, share_id, source_bucket, source_key, target_subdir, target_name,
                    action, size_bytes, content_hash, routing_override, status, attempts,
                    max_attempts, next_retry_at, last_error, target_account_id, target_drive_file_id,
                    resumable_session_uri, uploaded_bytes, created_at, updated_at
             FROM gdrive_sync_queue
             WHERE status = 'pending' AND datetime(next_retry_at) <= datetime('now')
             ORDER BY id ASC LIMIT ?1",
            params![limit],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut list = Vec::new();
    let mut candidates = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        candidates.push(map_queue_row(&row)?);
    }

    for item in candidates {
        let changed = conn
            .execute(
                "UPDATE gdrive_sync_queue SET status = 'syncing', updated_at = datetime('now')
                 WHERE id = ?1 AND status = 'pending'",
                params![item.id],
            )
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        if changed > 0 {
            list.push(item);
        }
    }
    Ok(list)
}

/// Resets tasks stuck in `syncing` past `stale_minutes` (no heartbeat) back to `pending`.
pub async fn recover_stale_syncing_tasks(
    conn: &Connection,
    stale_minutes: i64,
) -> Result<u64, AppError> {
    let mins = stale_minutes.max(1);
    let sql = format!(
        "UPDATE gdrive_sync_queue
         SET status = 'pending', next_retry_at = datetime('now'),
             last_error = COALESCE(last_error, 'Recovered stale syncing task'),
             updated_at = datetime('now')
         WHERE status = 'syncing'
           AND datetime(updated_at) <= datetime('now', '-{mins} minutes')"
    );
    let changed = conn
        .execute(&sql, ())
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(changed)
}

pub async fn mark_task_syncing_heartbeat(
    conn: &Connection,
    task_id: i64,
    account_id: Option<i64>,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE gdrive_sync_queue
         SET target_account_id = COALESCE(?1, target_account_id), updated_at = datetime('now')
         WHERE id = ?2",
        params![account_id, task_id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn mark_task_completed(
    conn: &Connection,
    task_id: i64,
    account_id: Option<i64>,
    drive_file_id: Option<&str>,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE gdrive_sync_queue
         SET status = 'completed', target_account_id = ?1, target_drive_file_id = ?2,
             resumable_session_uri = NULL, last_error = NULL, updated_at = datetime('now')
         WHERE id = ?3",
        params![account_id, drive_file_id, task_id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn mark_task_failed(
    conn: &Connection,
    task_id: i64,
    attempts: i64,
    max_attempts: i64,
    error_msg: &str,
) -> Result<&'static str, AppError> {
    let next_attempts = attempts + 1;
    let final_fail = next_attempts >= max_attempts;
    let status = if final_fail { "failed" } else { "pending" };
    let delay_secs = (2_i64.pow((next_attempts.min(5)) as u32) * 10).min(600);
    let sql = format!(
        "UPDATE gdrive_sync_queue
         SET status = ?1, attempts = ?2, last_error = ?3,
             next_retry_at = datetime('now', '+{delay_secs} seconds'),
             updated_at = datetime('now')
         WHERE id = ?4"
    );
    conn.execute(&sql, params![status, next_attempts, error_msg, task_id])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(status)
}

pub async fn list_queue(conn: &Connection, limit: i64) -> Result<Vec<GDriveQueueRow>, AppError> {
    let mut rows = conn
        .query(
            "SELECT id, share_id, source_bucket, source_key, target_subdir, target_name,
                    action, size_bytes, content_hash, routing_override, status, attempts,
                    max_attempts, next_retry_at, last_error, target_account_id, target_drive_file_id,
                    resumable_session_uri, uploaded_bytes, created_at, updated_at
             FROM gdrive_sync_queue ORDER BY id DESC LIMIT ?1",
            params![limit],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut list = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        list.push(map_queue_row(&row)?);
    }
    Ok(list)
}

pub async fn retry_failed_tasks(conn: &Connection) -> Result<u64, AppError> {
    let changed = conn
        .execute(
            "UPDATE gdrive_sync_queue SET status = 'pending', attempts = 0, next_retry_at = datetime('now'), updated_at = datetime('now') WHERE status = 'failed'",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(changed)
}

pub async fn clear_completed_tasks(conn: &Connection) -> Result<u64, AppError> {
    let changed = conn
        .execute("DELETE FROM gdrive_sync_queue WHERE status = 'completed'", ())
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(changed)
}
