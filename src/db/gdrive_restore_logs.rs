use crate::db::gdrive_restore_jobs::RestoreJobRow;
use crate::db::gdrive_restore_state::refresh_restore_job_progress;
use crate::error::{AppError, DbError};
use libsql::{params, Connection};
use serde::Serialize;

const MAX_UNSCOPED_SYNC_LOGS: i64 = 500;

#[derive(Debug, Clone, Serialize)]
pub struct RestoreLogRow {
    pub id: i64,
    pub job_id: Option<i64>,
    pub item_id: Option<i64>,
    pub level: String,
    pub event_type: String,
    pub source_path: String,
    pub target_key: String,
    pub message: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RestoreJobItemView {
    pub id: i64,
    pub job_id: i64,
    pub virtual_path: String,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub target_key: String,
    pub status: String,
    pub bytes_downloaded: i64,
    pub attempts: i64,
    pub max_attempts: i64,
    pub last_error: Option<String>,
    pub updated_at: String,
}

pub struct NewRestoreLog<'a> {
    pub job_id: Option<i64>,
    pub item_id: Option<i64>,
    pub level: &'a str,
    pub event_type: &'a str,
    pub source_path: &'a str,
    pub target_key: &'a str,
    pub message: &'a str,
}

/// Inserts a restore process log entry and prunes old fast-path logs beyond retention.
pub async fn insert_restore_log(conn: &Connection, entry: &NewRestoreLog<'_>) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO gdrive_restore_logs
         (job_id, item_id, level, event_type, source_path, target_key, message)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            entry.job_id,
            entry.item_id,
            entry.level,
            entry.event_type,
            entry.source_path,
            entry.target_key,
            entry.message
        ],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;

    if entry.job_id.is_none() {
        let _ = conn
            .execute(
                "DELETE FROM gdrive_restore_logs
                 WHERE job_id IS NULL
                   AND id NOT IN (
                       SELECT id FROM gdrive_restore_logs WHERE job_id IS NULL ORDER BY id DESC LIMIT ?1
                   )",
                params![MAX_UNSCOPED_SYNC_LOGS],
            )
            .await;
    }
    Ok(())
}

/// Queries chronological restore process logs with optional `job_id` and `level` filters.
pub async fn list_restore_logs(
    conn: &Connection,
    job_id: Option<i64>,
    level: Option<&str>,
    limit: i64,
) -> Result<Vec<RestoreLogRow>, AppError> {
    let safe_limit = limit.clamp(1, 500);
    let clean_level = level.unwrap_or("").trim();
    let mut rows = conn
        .query(
            "SELECT id, job_id, item_id, level, event_type, source_path, target_key, message, created_at
             FROM gdrive_restore_logs
             WHERE (?1 IS NULL OR job_id = ?1)
               AND (?2 = '' OR (?2 = 'issues' AND level IN ('warn', 'error')) OR level = ?2)
             ORDER BY id DESC LIMIT ?3",
            params![job_id, clean_level, safe_limit],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut out = Vec::new();
    while let Some(r) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        out.push(RestoreLogRow {
            id: r.get(0).map_err(|e| DbError::Query(e.to_string()))?,
            job_id: r.get(1).ok(),
            item_id: r.get(2).ok(),
            level: r.get(3).unwrap_or_else(|_| "info".to_string()),
            event_type: r.get(4).unwrap_or_default(),
            source_path: r.get(5).unwrap_or_default(),
            target_key: r.get(6).unwrap_or_default(),
            message: r.get(7).unwrap_or_default(),
            created_at: r.get(8).unwrap_or_default(),
        });
    }
    Ok(out)
}

/// Lists per-file queue items for a restore job with optional status filtering.
pub async fn list_restore_job_items(
    conn: &Connection,
    job_id: i64,
    status: Option<&str>,
    limit: i64,
) -> Result<Vec<RestoreJobItemView>, AppError> {
    let safe_limit = limit.clamp(1, 500);
    let clean_status = status.unwrap_or("").trim();
    let mut rows = conn
        .query(
            "SELECT id, job_id, virtual_path, file_name, mime_type, size_bytes, target_key,
                    status, bytes_downloaded, attempts, max_attempts, last_error, updated_at
             FROM gdrive_restore_items
             WHERE job_id = ?1 AND (?2 = '' OR status = ?2)
             ORDER BY CASE status
                 WHEN 'failed' THEN 0
                 WHEN 'downloading' THEN 1
                 WHEN 'pending' THEN 2
                 WHEN 'skipped' THEN 3
                 ELSE 4
             END, id ASC LIMIT ?3",
            params![job_id, clean_status, safe_limit],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut out = Vec::new();
    while let Some(r) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        out.push(RestoreJobItemView {
            id: r.get(0).map_err(|e| DbError::Query(e.to_string()))?,
            job_id: r.get(1).unwrap_or(job_id),
            virtual_path: r.get(2).unwrap_or_default(),
            file_name: r.get(3).unwrap_or_default(),
            mime_type: r.get(4).unwrap_or_default(),
            size_bytes: r.get(5).unwrap_or(0),
            target_key: r.get(6).unwrap_or_default(),
            status: r.get(7).unwrap_or_default(),
            bytes_downloaded: r.get(8).unwrap_or(0),
            attempts: r.get(9).unwrap_or(0),
            max_attempts: r.get(10).unwrap_or(5),
            last_error: r.get(11).ok(),
            updated_at: r.get(12).unwrap_or_default(),
        });
    }
    Ok(out)
}

/// Re-queues a single failed restore item and returns the refreshed job state.
pub async fn retry_single_restore_item(
    conn: &Connection,
    job_id: i64,
    item_id: i64,
) -> Result<Option<RestoreJobRow>, AppError> {
    conn.execute(
        "UPDATE gdrive_restore_items
         SET status = 'pending', attempts = 0, next_retry_at = datetime('now'),
             last_error = NULL, updated_at = datetime('now')
         WHERE id = ?1 AND job_id = ?2 AND status = 'failed'",
        params![item_id, job_id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;

    conn.execute(
        "UPDATE gdrive_restore_jobs
         SET status = 'queued', finished_at = NULL, last_error = NULL, updated_at = datetime('now')
         WHERE id = ?1 AND status IN ('completed_with_errors', 'paused')",
        params![job_id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;

    refresh_restore_job_progress(conn, job_id).await
}

/// Logs item/job lifecycle events and finalizes audit trails when a restore job finishes.
#[allow(clippy::too_many_arguments)]
pub async fn log_and_audit_job_state(
    conn: &Connection,
    audit: Option<&crate::audit::SharedAuditLogger>,
    job_id: Option<i64>,
    item_id: Option<i64>,
    level: &str,
    event_type: &str,
    source_path: &str,
    target_key: &str,
    message: &str,
    finished_job: Option<&RestoreJobRow>,
) {
    let _ = insert_restore_log(
        conn,
        &NewRestoreLog { job_id, item_id, level, event_type, source_path, target_key, message },
    )
    .await;

    if let Some(job) = finished_job {
        if job.finished_at.is_some() {
            let done_lvl = if job.failed_files > 0 { "warn" } else { "info" };
            let msg = format!(
                "Job #{} finished ({}): {} restored, {} skipped, {} failed ({} bytes)",
                job.id, job.status, job.restored_files, job.skipped_files, job.failed_files, job.restored_bytes
            );
            let _ = insert_restore_log(
                conn,
                &NewRestoreLog {
                    job_id: Some(job.id),
                    item_id: None,
                    level: done_lvl,
                    event_type: "job_completed",
                    source_path: &job.source_prefix,
                    target_key: &job.target_bucket,
                    message: &msg,
                },
            )
            .await;
            if let Some(a) = audit {
                a.log(
                    Some("system"),
                    "gdrive:RestoreComplete",
                    &format!("s3://{}", job.target_bucket),
                    &job.status,
                    None,
                    None,
                    Some(&msg),
                )
                .await;
            }
        }
    }
}
