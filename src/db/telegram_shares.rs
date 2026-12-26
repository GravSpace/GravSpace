use crate::error::{AppError, DbError};
use libsql::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramBucketShareRow {
    pub id: i64,
    pub name: String,
    pub source_bucket: String,
    pub source_prefix: String,
    pub target_subdir: String,
    pub routing_override: Option<String>,
    pub encrypt_enabled: bool,
    pub propagate_delete: bool,
    pub enabled: bool,
    pub status: String,
    pub last_synced_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramQueueRow {
    pub id: i64,
    pub share_id: Option<i64>,
    pub source_bucket: String,
    pub source_key: String,
    pub target_subdir: String,
    pub target_name: String,
    pub action: String,
    pub encrypt_enabled: bool,
    pub size_bytes: i64,
    pub content_hash: String,
    pub routing_override: Option<String>,
    pub file_uid: Option<String>,
    pub completed_parts: i64,
    pub total_parts: i64,
    pub uploaded_bytes: i64,
    pub status: String,
    pub attempts: i64,
    pub max_attempts: i64,
    pub next_retry_at: String,
    pub last_error: Option<String>,
    pub target_account_id: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct TelegramShareState {
    pub last_op: String,
    pub size_bytes: i64,
    pub content_hash: String,
    pub file_uid: Option<String>,
}

fn map_share(row: &libsql::Row) -> Result<TelegramBucketShareRow, AppError> {
    Ok(TelegramBucketShareRow {
        id: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
        name: row.get(1).unwrap_or_default(),
        source_bucket: row.get(2).unwrap_or_default(),
        source_prefix: row.get(3).unwrap_or_default(),
        target_subdir: row.get(4).unwrap_or_default(),
        routing_override: row.get(5).ok(),
        encrypt_enabled: row.get(6).unwrap_or(true),
        propagate_delete: row.get(7).unwrap_or(false),
        enabled: row.get(8).unwrap_or(true),
        status: row.get(9).unwrap_or_else(|_| "in_sync".to_string()),
        last_synced_at: row.get(10).ok(),
        created_at: row.get(11).unwrap_or_default(),
    })
}

fn map_queue(row: &libsql::Row) -> Result<TelegramQueueRow, AppError> {
    Ok(TelegramQueueRow {
        id: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
        share_id: row.get(1).ok(),
        source_bucket: row.get(2).unwrap_or_default(),
        source_key: row.get(3).unwrap_or_default(),
        target_subdir: row.get(4).unwrap_or_default(),
        target_name: row.get(5).unwrap_or_default(),
        action: row.get(6).unwrap_or_else(|_| "upload".to_string()),
        encrypt_enabled: row.get(7).unwrap_or(true),
        size_bytes: row.get(8).unwrap_or(0),
        content_hash: row.get(9).unwrap_or_default(),
        routing_override: row.get(10).ok(),
        file_uid: row.get(11).ok(),
        completed_parts: row.get(12).unwrap_or(0),
        total_parts: row.get(13).unwrap_or(1),
        uploaded_bytes: row.get(14).unwrap_or(0),
        status: row.get(15).unwrap_or_default(),
        attempts: row.get(16).unwrap_or(0),
        max_attempts: row.get(17).unwrap_or(6),
        next_retry_at: row.get(18).unwrap_or_default(),
        last_error: row.get(19).ok(),
        target_account_id: row.get(20).ok(),
        created_at: row.get(21).unwrap_or_default(),
        updated_at: row.get(22).unwrap_or_default(),
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn create_share(
    conn: &Connection, name: &str, source_bucket: &str, source_prefix: &str,
    target_subdir: &str, routing_override: Option<&str>, encrypt_enabled: bool, propagate_delete: bool,
) -> Result<i64, AppError> {
    let mut rows = conn.query(
        r#"INSERT INTO telegram_bucket_shares
           (name, source_bucket, source_prefix, target_subdir, routing_override, encrypt_enabled, propagate_delete)
           VALUES (?1,?2,?3,?4,?5,?6,?7) RETURNING id"#,
        params![name, source_bucket, source_prefix.trim_matches('/'), target_subdir.trim_matches('/'), routing_override, encrypt_enabled, propagate_delete],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    let row = rows.next().await.map_err(|e| DbError::Query(e.to_string()))?
        .ok_or_else(|| DbError::Query("Missing telegram share id".to_string()))?;
    Ok(row.get(0).map_err(|e| DbError::Query(e.to_string()))?)
}

pub async fn list_shares(conn: &Connection) -> Result<Vec<TelegramBucketShareRow>, AppError> {
    let mut rows = conn.query(
        "SELECT id,name,source_bucket,source_prefix,target_subdir,routing_override,encrypt_enabled,propagate_delete,enabled,status,last_synced_at,created_at
         FROM telegram_bucket_shares ORDER BY id DESC", (),
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    let mut list = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        list.push(map_share(&row)?);
    }
    Ok(list)
}

pub async fn get_share(conn: &Connection, id: i64) -> Result<Option<TelegramBucketShareRow>, AppError> {
    let mut rows = conn.query(
        "SELECT id,name,source_bucket,source_prefix,target_subdir,routing_override,encrypt_enabled,propagate_delete,enabled,status,last_synced_at,created_at
         FROM telegram_bucket_shares WHERE id = ?1", params![id],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(row) => Ok(Some(map_share(&row)?)),
        None => Ok(None),
    }
}

pub async fn list_matching_shares(conn: &Connection, bucket: &str) -> Result<Vec<TelegramBucketShareRow>, AppError> {
    let mut rows = conn.query(
        "SELECT id,name,source_bucket,source_prefix,target_subdir,routing_override,encrypt_enabled,propagate_delete,enabled,status,last_synced_at,created_at
         FROM telegram_bucket_shares WHERE source_bucket = ?1 AND enabled = TRUE", params![bucket],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    let mut list = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        list.push(map_share(&row)?);
    }
    Ok(list)
}

pub async fn update_share(
    conn: &Connection, id: i64, enabled: Option<bool>, encrypt_enabled: Option<bool>,
    propagate_delete: Option<bool>, routing_override: Option<Option<&str>>,
) -> Result<(), AppError> {
    if let Some(e) = enabled {
        conn.execute("UPDATE telegram_bucket_shares SET enabled = ?1 WHERE id = ?2", params![e, id])
            .await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    if let Some(enc) = encrypt_enabled {
        conn.execute("UPDATE telegram_bucket_shares SET encrypt_enabled = ?1 WHERE id = ?2", params![enc, id])
            .await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    if let Some(pd) = propagate_delete {
        conn.execute("UPDATE telegram_bucket_shares SET propagate_delete = ?1 WHERE id = ?2", params![pd, id])
            .await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    if let Some(ro) = routing_override {
        conn.execute("UPDATE telegram_bucket_shares SET routing_override = ?1 WHERE id = ?2", params![ro, id])
            .await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(())
}

pub async fn delete_share(conn: &Connection, id: i64) -> Result<(), AppError> {
    conn.execute("DELETE FROM telegram_bucket_shares WHERE id = ?1", params![id])
        .await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn enqueue_task(
    conn: &Connection, share_id: Option<i64>, source_bucket: &str, source_key: &str,
    target_subdir: &str, target_name: &str, action: &str, encrypt_enabled: bool,
    size_bytes: i64, content_hash: &str, routing_override: Option<&str>, file_uid: Option<&str>,
) -> Result<i64, AppError> {
    let mut rows = conn.query(
        r#"INSERT INTO telegram_sync_queue
           (share_id,source_bucket,source_key,target_subdir,target_name,action,encrypt_enabled,size_bytes,content_hash,routing_override,file_uid)
           VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11) RETURNING id"#,
        params![share_id, source_bucket, source_key, target_subdir.trim_matches('/'), target_name, action, encrypt_enabled, size_bytes, content_hash, routing_override, file_uid],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    let row = rows.next().await.map_err(|e| DbError::Query(e.to_string()))?
        .ok_or_else(|| DbError::Query("Missing telegram queue id".to_string()))?;
    Ok(row.get(0).map_err(|e| DbError::Query(e.to_string()))?)
}

pub async fn claim_pending_tasks(conn: &Connection, limit: i64) -> Result<Vec<TelegramQueueRow>, AppError> {
    let mut rows = conn.query(
        "SELECT id,share_id,source_bucket,source_key,target_subdir,target_name,action,encrypt_enabled,
                size_bytes,content_hash,routing_override,file_uid,completed_parts,total_parts,uploaded_bytes,
                status,attempts,max_attempts,next_retry_at,last_error,target_account_id,created_at,updated_at
         FROM telegram_sync_queue
         WHERE status IN ('pending','waiting_unlock') AND datetime(next_retry_at) <= datetime('now')
         ORDER BY id ASC LIMIT ?1", params![limit],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    let mut candidates = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        candidates.push(map_queue(&row)?);
    }
    let mut claimed = Vec::new();
    for item in candidates {
        let changed = conn.execute(
            "UPDATE telegram_sync_queue SET status = 'syncing', updated_at = datetime('now')
             WHERE id = ?1 AND status IN ('pending','waiting_unlock')", params![item.id],
        ).await.map_err(|e| DbError::Query(e.to_string()))?;
        if changed > 0 { claimed.push(item); }
    }
    Ok(claimed)
}

pub async fn update_queue_progress(
    conn: &Connection, task_id: i64, account_id: Option<i64>, file_uid: Option<&str>,
    completed_parts: i64, total_parts: i64, uploaded_bytes: i64,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE telegram_sync_queue
         SET target_account_id = COALESCE(?1, target_account_id),
             file_uid = COALESCE(?2, file_uid),
             completed_parts = ?3, total_parts = ?4, uploaded_bytes = ?5, updated_at = datetime('now')
         WHERE id = ?6",
        params![account_id, file_uid, completed_parts, total_parts, uploaded_bytes, task_id],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn mark_task_waiting_unlock(conn: &Connection, task_id: i64) -> Result<(), AppError> {
    conn.execute(
        "UPDATE telegram_sync_queue SET status = 'waiting_unlock', last_error = 'Encryption key is locked',
         next_retry_at = datetime('now', '+15 seconds'), updated_at = datetime('now') WHERE id = ?1",
        params![task_id],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn wake_waiting_unlock_tasks(conn: &Connection) -> Result<u64, AppError> {
    Ok(conn.execute(
        "UPDATE telegram_sync_queue SET status = 'pending', last_error = NULL,
         next_retry_at = datetime('now'), updated_at = datetime('now') WHERE status = 'waiting_unlock'",
        (),
    ).await.map_err(|e| DbError::Query(e.to_string()))?)
}

pub async fn mark_task_completed(conn: &Connection, task_id: i64, account_id: Option<i64>, file_uid: Option<&str>, bytes: i64) -> Result<(), AppError> {
    conn.execute(
        "UPDATE telegram_sync_queue SET status = 'completed', target_account_id = ?1, file_uid = ?2,
         uploaded_bytes = ?3, last_error = NULL, updated_at = datetime('now') WHERE id = ?4",
        params![account_id, file_uid, bytes, task_id],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn mark_task_failed(conn: &Connection, task_id: i64, attempts: i64, max_attempts: i64, error_msg: &str) -> Result<&'static str, AppError> {
    let next_attempts = attempts + 1;
    let status = if next_attempts >= max_attempts { "failed" } else { "pending" };
    let delay_secs = (2_i64.pow((next_attempts.min(5)) as u32) * 10).min(600);
    let sql = format!(
        "UPDATE telegram_sync_queue SET status = ?1, attempts = ?2, last_error = ?3,
         next_retry_at = datetime('now', '+{delay_secs} seconds'), updated_at = datetime('now') WHERE id = ?4"
    );
    conn.execute(&sql, params![status, next_attempts, error_msg, task_id])
        .await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(status)
}

pub async fn recover_stale_syncing_tasks(conn: &Connection, stale_minutes: i64) -> Result<u64, AppError> {
    let sql = if stale_minutes <= 0 {
        "UPDATE telegram_sync_queue SET status = 'pending', next_retry_at = datetime('now'),
         updated_at = datetime('now') WHERE status = 'syncing'".to_string()
    } else {
        format!(
            "UPDATE telegram_sync_queue SET status = 'pending', next_retry_at = datetime('now'),
             updated_at = datetime('now') WHERE status = 'syncing' AND datetime(updated_at) <= datetime('now', '-{stale_minutes} minutes')"
        )
    };
    Ok(conn.execute(&sql, ()).await.map_err(|e| DbError::Query(e.to_string()))?)
}

pub async fn list_queue(conn: &Connection, limit: i64) -> Result<Vec<TelegramQueueRow>, AppError> {
    let mut rows = conn.query(
        "SELECT id,share_id,source_bucket,source_key,target_subdir,target_name,action,encrypt_enabled,
                size_bytes,content_hash,routing_override,file_uid,completed_parts,total_parts,uploaded_bytes,
                status,attempts,max_attempts,next_retry_at,last_error,target_account_id,created_at,updated_at
         FROM telegram_sync_queue ORDER BY id DESC LIMIT ?1", params![limit],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    let mut list = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        list.push(map_queue(&row)?);
    }
    Ok(list)
}

pub async fn retry_failed_tasks(conn: &Connection) -> Result<u64, AppError> {
    Ok(conn.execute(
        "UPDATE telegram_sync_queue SET status = 'pending', attempts = 0, next_retry_at = datetime('now'), updated_at = datetime('now') WHERE status = 'failed'",
        (),
    ).await.map_err(|e| DbError::Query(e.to_string()))?)
}

pub async fn clear_completed_tasks(conn: &Connection) -> Result<u64, AppError> {
    Ok(conn.execute("DELETE FROM telegram_sync_queue WHERE status = 'completed'", ())
        .await.map_err(|e| DbError::Query(e.to_string()))?)
}

pub async fn get_share_synced_states(conn: &Connection, share_id: i64) -> Result<HashMap<String, TelegramShareState>, AppError> {
    let mut rows = conn.query(
        "SELECT source_key, last_op, size_bytes, content_hash, file_uid FROM telegram_share_states WHERE share_id = ?1",
        params![share_id],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    let mut map = HashMap::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        let key: String = row.get(0).unwrap_or_default();
        map.insert(key, TelegramShareState {
            last_op: row.get(1).unwrap_or_default(),
            size_bytes: row.get(2).unwrap_or(0),
            content_hash: row.get(3).unwrap_or_default(),
            file_uid: row.get(4).ok(),
        });
    }
    Ok(map)
}

pub async fn has_pending_task(conn: &Connection, share_id: i64, source_key: &str, action: &str) -> Result<bool, AppError> {
    let mut rows = conn.query(
        "SELECT 1 FROM telegram_sync_queue WHERE share_id = ?1 AND source_key = ?2 AND action = ?3 AND status IN ('pending','syncing','waiting_unlock') LIMIT 1",
        params![share_id, source_key, action],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(rows.next().await.map_err(|e| DbError::Query(e.to_string()))?.is_some())
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_share_synced_state(
    conn: &Connection, share_id: i64, source_key: &str, last_op: &str,
    size_bytes: i64, content_hash: &str, account_id: Option<i64>, file_uid: Option<&str>,
) -> Result<(), AppError> {
    conn.execute(
        r#"INSERT INTO telegram_share_states (share_id,source_key,last_op,size_bytes,content_hash,target_account_id,file_uid,updated_at)
           VALUES (?1,?2,?3,?4,?5,?6,?7,datetime('now'))
           ON CONFLICT(share_id, source_key) DO UPDATE SET
             last_op = excluded.last_op, size_bytes = excluded.size_bytes, content_hash = excluded.content_hash,
             target_account_id = excluded.target_account_id, file_uid = excluded.file_uid, updated_at = datetime('now')"#,
        params![share_id, source_key, last_op, size_bytes, content_hash, account_id, file_uid],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn refresh_share_status(conn: &Connection, share_id: i64) -> Result<(), AppError> {
    let mut rows = conn.query(
        "SELECT SUM(CASE WHEN status IN ('pending','syncing','waiting_unlock') THEN 1 ELSE 0 END),
                SUM(CASE WHEN status = 'failed' THEN 1 ELSE 0 END)
         FROM telegram_sync_queue WHERE share_id = ?1", params![share_id],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    let (active, failed) = match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(r) => (r.get::<i64>(0).unwrap_or(0), r.get::<i64>(1).unwrap_or(0)),
        None => (0, 0),
    };
    let status = if active > 0 { "syncing" } else if failed > 0 { "pending_retry" } else { "in_sync" };
    conn.execute(
        "UPDATE telegram_bucket_shares SET status = ?1, last_synced_at = datetime('now') WHERE id = ?2",
        params![status, share_id],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}
