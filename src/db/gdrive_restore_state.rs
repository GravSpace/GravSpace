use crate::db::gdrive_restore_jobs::{get_restore_job, RestoreJobRow};
use crate::error::{AppError, DbError};
use libsql::{params, Connection};

#[derive(Debug, Clone)]
pub struct RestoreItemRow {
    pub id: i64,
    pub job_id: i64,
    pub account_id: i64,
    pub drive_file_id: String,
    pub virtual_path: String,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub target_key: String,
    pub bytes_downloaded: i64,
    pub attempts: i64,
    pub max_attempts: i64,
    pub target_bucket: String,
    pub overwrite: bool,
}

/// Resets interrupted `'downloading'` restore items back to `'pending'` after a server restart.
pub async fn recover_interrupted_restore_items(conn: &Connection) -> Result<u64, AppError> {
    let changed = conn
        .execute(
            "UPDATE gdrive_restore_items SET status = 'pending', updated_at = datetime('now') WHERE status = 'downloading'",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(changed)
}

pub async fn claim_pending_restore_items(conn: &Connection, limit: i64) -> Result<Vec<RestoreItemRow>, AppError> {
    let mut rows = conn
        .query(
            "SELECT i.id, i.job_id, i.account_id, i.drive_file_id, i.virtual_path, i.file_name,
                    i.mime_type, i.size_bytes, i.target_key, i.bytes_downloaded, i.attempts,
                    i.max_attempts, j.target_bucket, j.overwrite
             FROM gdrive_restore_items i
             JOIN gdrive_restore_jobs j ON j.id = i.job_id
             WHERE i.status = 'pending' AND j.status IN ('queued', 'running')
               AND datetime(i.next_retry_at) <= datetime('now')
             ORDER BY i.id ASC LIMIT ?1",
            params![limit],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut out = Vec::new();
    while let Some(r) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        out.push(RestoreItemRow {
            id: r.get(0).map_err(|e| DbError::Query(e.to_string()))?,
            job_id: r.get(1).unwrap_or(0),
            account_id: r.get(2).unwrap_or(0),
            drive_file_id: r.get(3).unwrap_or_default(),
            virtual_path: r.get(4).unwrap_or_default(),
            file_name: r.get(5).unwrap_or_default(),
            mime_type: r.get(6).unwrap_or_default(),
            size_bytes: r.get(7).unwrap_or(0),
            target_key: r.get(8).unwrap_or_default(),
            bytes_downloaded: r.get(9).unwrap_or(0),
            attempts: r.get(10).unwrap_or(0),
            max_attempts: r.get(11).unwrap_or(5),
            target_bucket: r.get(12).unwrap_or_default(),
            overwrite: r.get::<bool>(13).unwrap_or(true),
        });
    }
    drop(rows);
    for item in &out {
        conn.execute(
            "UPDATE gdrive_restore_items SET status = 'downloading', updated_at = datetime('now') WHERE id = ?1",
            params![item.id],
        ).await.map_err(|e| DbError::Query(e.to_string()))?;
        conn.execute(
            "UPDATE gdrive_restore_jobs SET status = 'running', updated_at = datetime('now') WHERE id = ?1 AND status = 'queued'",
            params![item.job_id],
        ).await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(out)
}

/// Updates per-item downloaded byte progress and recalculates parent job `restored_bytes`.
pub async fn update_restore_item_bytes(
    conn: &Connection,
    item_id: i64,
    job_id: i64,
    bytes_downloaded: i64,
    current_file: &str,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE gdrive_restore_items SET bytes_downloaded = ?1, updated_at = datetime('now') WHERE id = ?2",
        params![bytes_downloaded, item_id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;

    conn.execute(
        "UPDATE gdrive_restore_jobs
         SET restored_bytes = (
                 SELECT COALESCE(SUM(CASE WHEN status = 'completed' THEN MAX(size_bytes, bytes_downloaded)
                                          WHEN status IN ('downloading', 'pending') THEN bytes_downloaded
                                          ELSE 0 END), 0)
                 FROM gdrive_restore_items WHERE job_id = ?1
             ),
             current_file = ?2,
             updated_at = datetime('now')
         WHERE id = ?1",
        params![job_id, current_file],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Marks a restore item completed or skipped and refreshes parent job totals.
pub async fn mark_restore_item_done(
    conn: &Connection,
    item_id: i64,
    job_id: i64,
    status: &str,
    bytes_downloaded: i64,
    note: Option<&str>,
) -> Result<Option<RestoreJobRow>, AppError> {
    conn.execute(
        "UPDATE gdrive_restore_items
         SET status = ?1, bytes_downloaded = ?2, last_error = ?3, updated_at = datetime('now')
         WHERE id = ?4",
        params![status, bytes_downloaded, note, item_id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;

    refresh_restore_job_progress(conn, job_id).await
}

/// Applies exponential backoff or marks an item permanently failed after `max_attempts`.
pub async fn mark_restore_item_failed(
    conn: &Connection,
    item_id: i64,
    job_id: i64,
    attempts: i64,
    max_attempts: i64,
    error_msg: &str,
) -> Result<Option<RestoreJobRow>, AppError> {
    let next_attempts = attempts + 1;
    let is_final = next_attempts >= max_attempts;
    let status = if is_final { "failed" } else { "pending" };
    let delay_secs = (2_i64.pow((next_attempts.min(5)) as u32) * 10).min(300);
    let sql = format!(
        "UPDATE gdrive_restore_items
         SET status = ?1, attempts = ?2, last_error = ?3,
             next_retry_at = datetime('now', '+{delay_secs} seconds'),
             updated_at = datetime('now')
         WHERE id = ?4"
    );
    conn.execute(&sql, params![status, next_attempts, error_msg, item_id])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    refresh_restore_job_progress(conn, job_id).await
}

/// Recomputes aggregate counts and transitions terminal job status once no pending items remain.
pub async fn refresh_restore_job_progress(
    conn: &Connection,
    job_id: i64,
) -> Result<Option<RestoreJobRow>, AppError> {
    let stats = {
        let mut rows = conn
            .query(
                r#"SELECT
                       COALESCE(SUM(CASE WHEN status = 'completed' THEN 1 ELSE 0 END), 0),
                       COALESCE(SUM(CASE WHEN status = 'skipped' THEN 1 ELSE 0 END), 0),
                       COALESCE(SUM(CASE WHEN status = 'failed' THEN 1 ELSE 0 END), 0),
                       COALESCE(SUM(CASE WHEN status IN ('pending', 'downloading') THEN 1 ELSE 0 END), 0),
                       COALESCE(SUM(CASE WHEN status = 'completed' THEN MAX(size_bytes, bytes_downloaded)
                                         WHEN status IN ('downloading', 'pending') THEN bytes_downloaded
                                         ELSE 0 END), 0),
                       MAX(CASE WHEN status = 'failed' THEN last_error ELSE NULL END)
                   FROM gdrive_restore_items WHERE job_id = ?1"#,
                params![job_id],
            )
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        rows.next()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?
            .map(|row| {
                (
                    row.get::<i64>(0).unwrap_or(0),
                    row.get::<i64>(1).unwrap_or(0),
                    row.get::<i64>(2).unwrap_or(0),
                    row.get::<i64>(3).unwrap_or(0),
                    row.get::<i64>(4).unwrap_or(0),
                    row.get::<Option<String>>(5).ok().flatten(),
                )
            })
    };

    if let Some((restored, skipped, failed, active, restored_bytes, last_err)) = stats {
        let existing = get_restore_job(conn, job_id).await?;
        let cur_status = existing.as_ref().map(|j| j.status.as_str()).unwrap_or("running");
        let (next_status, finished_sql) = if matches!(cur_status, "paused" | "cancelled") {
            (cur_status, "")
        } else if active == 0 {
            let s = if failed > 0 { "completed_with_errors" } else { "completed" };
            (s, ", finished_at = COALESCE(finished_at, datetime('now')), current_file = NULL")
        } else {
            ("running", "")
        };

        let sql = format!(
            "UPDATE gdrive_restore_jobs
             SET restored_files = ?1, skipped_files = ?2, failed_files = ?3,
                 restored_bytes = ?4, status = ?5, last_error = COALESCE(?6, last_error),
                 updated_at = datetime('now') {finished_sql}
             WHERE id = ?7"
        );
        conn.execute(
            &sql,
            params![restored, skipped, failed, restored_bytes, next_status, last_err, job_id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    }
    get_restore_job(conn, job_id).await
}

/// Applies pause, resume, cancel, or retry-failed transitions to a restore job.
pub async fn control_restore_job(
    conn: &Connection,
    job_id: i64,
    action: &str,
) -> Result<Option<RestoreJobRow>, AppError> {
    match action {
        "pause" => {
            conn.execute(
                "UPDATE gdrive_restore_jobs SET status = 'paused', updated_at = datetime('now')
                 WHERE id = ?1 AND status IN ('queued', 'running')",
                params![job_id],
            ).await.map_err(|e| DbError::Query(e.to_string()))?;
        }
        "resume" => {
            conn.execute(
                "UPDATE gdrive_restore_jobs SET status = 'running', updated_at = datetime('now')
                 WHERE id = ?1 AND status = 'paused'",
                params![job_id],
            ).await.map_err(|e| DbError::Query(e.to_string()))?;
        }
        "cancel" => {
            conn.execute(
                "UPDATE gdrive_restore_items SET status = 'cancelled', updated_at = datetime('now')
                 WHERE job_id = ?1 AND status IN ('pending', 'downloading')",
                params![job_id],
            ).await.map_err(|e| DbError::Query(e.to_string()))?;
            conn.execute(
                "UPDATE gdrive_restore_jobs SET status = 'cancelled', current_file = NULL,
                 finished_at = COALESCE(finished_at, datetime('now')), updated_at = datetime('now')
                 WHERE id = ?1 AND status IN ('queued', 'running', 'paused')",
                params![job_id],
            ).await.map_err(|e| DbError::Query(e.to_string()))?;
        }
        "retry" => {
            conn.execute(
                "UPDATE gdrive_restore_items
                 SET status = 'pending', attempts = 0, next_retry_at = datetime('now'),
                     last_error = NULL, updated_at = datetime('now')
                 WHERE job_id = ?1 AND status = 'failed'",
                params![job_id],
            ).await.map_err(|e| DbError::Query(e.to_string()))?;
            conn.execute(
                "UPDATE gdrive_restore_jobs
                 SET status = 'queued', failed_files = 0, last_error = NULL,
                     finished_at = NULL, updated_at = datetime('now')
                 WHERE id = ?1 AND status IN ('completed_with_errors', 'paused')",
                params![job_id],
            ).await.map_err(|e| DbError::Query(e.to_string()))?;
        }
        _ => return Err(AppError::BadRequest(format!("Unsupported restore action: {action}"))),
    }
    refresh_restore_job_progress(conn, job_id).await
}

pub async fn delete_restore_job(conn: &Connection, job_id: i64) -> Result<bool, AppError> {
    let changed = conn
        .execute("DELETE FROM gdrive_restore_jobs WHERE id = ?1", params![job_id])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(changed > 0)
}
