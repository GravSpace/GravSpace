use crate::error::{AppError, DbError};
use libsql::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramRestoreJobRow {
    pub id: i64,
    pub source_prefix: String,
    pub target_bucket: String,
    pub target_prefix: String,
    pub account_id: Option<i64>,
    pub overwrite: bool,
    pub status: String,
    pub total_files: i64,
    pub total_bytes: i64,
    pub restored_files: i64,
    pub skipped_files: i64,
    pub failed_files: i64,
    pub restored_bytes: i64,
    pub current_file: Option<String>,
    pub last_error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramRestoreItemRow {
    pub id: i64,
    pub job_id: i64,
    pub telegram_file_id: i64,
    pub file_uid: String,
    pub account_id: i64,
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
}

pub struct NewTelegramRestoreItem<'a> {
    pub telegram_file_id: i64,
    pub file_uid: &'a str,
    pub account_id: i64,
    pub virtual_path: &'a str,
    pub file_name: &'a str,
    pub mime_type: &'a str,
    pub size_bytes: i64,
    pub target_key: &'a str,
}

fn map_job(row: &libsql::Row) -> Result<TelegramRestoreJobRow, AppError> {
    Ok(TelegramRestoreJobRow {
        id: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
        source_prefix: row.get(1).unwrap_or_default(),
        target_bucket: row.get(2).unwrap_or_default(),
        target_prefix: row.get(3).unwrap_or_default(),
        account_id: row.get(4).ok(),
        overwrite: row.get(5).unwrap_or(true),
        status: row.get(6).unwrap_or_default(),
        total_files: row.get(7).unwrap_or(0),
        total_bytes: row.get(8).unwrap_or(0),
        restored_files: row.get(9).unwrap_or(0),
        skipped_files: row.get(10).unwrap_or(0),
        failed_files: row.get(11).unwrap_or(0),
        restored_bytes: row.get(12).unwrap_or(0),
        current_file: row.get(13).ok(),
        last_error: row.get(14).ok(),
        created_at: row.get(15).unwrap_or_default(),
        updated_at: row.get(16).unwrap_or_default(),
        finished_at: row.get(17).ok(),
    })
}

pub async fn create_restore_job(
    conn: &Connection, source_prefix: &str, target_bucket: &str, target_prefix: &str,
    account_id: Option<i64>, overwrite: bool, items: &[NewTelegramRestoreItem<'_>],
) -> Result<TelegramRestoreJobRow, AppError> {
    let total_files = items.len() as i64;
    let total_bytes: i64 = items.iter().map(|i| i.size_bytes.max(0)).sum();
    let mut rows = conn.query(
        "INSERT INTO telegram_restore_jobs (source_prefix,target_bucket,target_prefix,account_id,overwrite,total_files,total_bytes)
         VALUES (?1,?2,?3,?4,?5,?6,?7) RETURNING id",
        params![source_prefix, target_bucket, target_prefix, account_id, overwrite, total_files, total_bytes],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    let job_id: i64 = rows.next().await.map_err(|e| DbError::Query(e.to_string()))?
        .ok_or_else(|| DbError::Query("Missing telegram restore job id".to_string()))?
        .get(0).map_err(|e| DbError::Query(e.to_string()))?;

    for item in items {
        conn.execute(
            "INSERT INTO telegram_restore_items
             (job_id,telegram_file_id,file_uid,account_id,virtual_path,file_name,mime_type,size_bytes,target_key)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![job_id, item.telegram_file_id, item.file_uid, item.account_id, item.virtual_path, item.file_name, item.mime_type, item.size_bytes, item.target_key],
        ).await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    get_restore_job(conn, job_id).await?.ok_or_else(|| AppError::Internal("Created restore job missing".to_string()))
}

pub async fn get_restore_job(conn: &Connection, id: i64) -> Result<Option<TelegramRestoreJobRow>, AppError> {
    let mut rows = conn.query(
        "SELECT id,source_prefix,target_bucket,target_prefix,account_id,overwrite,status,total_files,total_bytes,
                restored_files,skipped_files,failed_files,restored_bytes,current_file,last_error,created_at,updated_at,finished_at
         FROM telegram_restore_jobs WHERE id = ?1", params![id],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(row) => Ok(Some(map_job(&row)?)),
        None => Ok(None),
    }
}

pub async fn list_restore_jobs(conn: &Connection, limit: i64) -> Result<Vec<TelegramRestoreJobRow>, AppError> {
    let mut rows = conn.query(
        "SELECT id,source_prefix,target_bucket,target_prefix,account_id,overwrite,status,total_files,total_bytes,
                restored_files,skipped_files,failed_files,restored_bytes,current_file,last_error,created_at,updated_at,finished_at
         FROM telegram_restore_jobs ORDER BY id DESC LIMIT ?1", params![limit],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    let mut list = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        list.push(map_job(&row)?);
    }
    Ok(list)
}

pub async fn claim_pending_restore_items(conn: &Connection, limit: i64) -> Result<Vec<TelegramRestoreItemRow>, AppError> {
    let mut rows = conn.query(
        "SELECT i.id,i.job_id,i.telegram_file_id,i.file_uid,i.account_id,i.virtual_path,i.file_name,
                i.mime_type,i.size_bytes,i.target_key,i.status,i.bytes_downloaded,i.attempts,i.max_attempts,i.last_error
         FROM telegram_restore_items i
         JOIN telegram_restore_jobs j ON j.id = i.job_id
         WHERE j.status IN ('queued','running') AND i.status = 'pending' AND datetime(i.next_retry_at) <= datetime('now')
         ORDER BY i.id ASC LIMIT ?1", params![limit],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        let item = TelegramRestoreItemRow {
            id: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
            job_id: row.get(1).unwrap_or(0),
            telegram_file_id: row.get(2).unwrap_or(0),
            file_uid: row.get(3).unwrap_or_default(),
            account_id: row.get(4).unwrap_or(0),
            virtual_path: row.get(5).unwrap_or_default(),
            file_name: row.get(6).unwrap_or_default(),
            mime_type: row.get(7).unwrap_or_default(),
            size_bytes: row.get(8).unwrap_or(0),
            target_key: row.get(9).unwrap_or_default(),
            status: row.get(10).unwrap_or_default(),
            bytes_downloaded: row.get(11).unwrap_or(0),
            attempts: row.get(12).unwrap_or(0),
            max_attempts: row.get(13).unwrap_or(5),
            last_error: row.get(14).ok(),
        };
        let changed = conn.execute(
            "UPDATE telegram_restore_items SET status = 'downloading', updated_at = datetime('now') WHERE id = ?1 AND status = 'pending'",
            params![item.id],
        ).await.map_err(|e| DbError::Query(e.to_string()))?;
        if changed > 0 {
            let _ = conn.execute(
                "UPDATE telegram_restore_jobs SET status = 'running', current_file = ?1, updated_at = datetime('now') WHERE id = ?2",
                params![item.virtual_path.clone(), item.job_id],
            ).await;
            out.push(item);
        }
    }
    Ok(out)
}

pub async fn mark_restore_item_done(conn: &Connection, job_id: i64, item_id: i64, skipped: bool, bytes: i64) -> Result<(), AppError> {
    let status = if skipped { "skipped" } else { "completed" };
    conn.execute(
        "UPDATE telegram_restore_items SET status = ?1, bytes_downloaded = ?2, last_error = NULL, updated_at = datetime('now') WHERE id = ?3",
        params![status, bytes, item_id],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    recompute_job_status(conn, job_id).await
}

pub async fn mark_restore_item_failed(conn: &Connection, job_id: i64, item_id: i64, attempts: i64, max_attempts: i64, err: &str) -> Result<(), AppError> {
    let next = attempts + 1;
    let status = if next >= max_attempts { "failed" } else { "pending" };
    let sql = format!(
        "UPDATE telegram_restore_items SET status = ?1, attempts = ?2, last_error = ?3,
         next_retry_at = datetime('now', '+{} seconds'), updated_at = datetime('now') WHERE id = ?4",
        (next * 15).min(300)
    );
    conn.execute(&sql, params![status, next, err, item_id]).await.map_err(|e| DbError::Query(e.to_string()))?;
    recompute_job_status(conn, job_id).await
}

pub async fn recompute_job_status(conn: &Connection, job_id: i64) -> Result<(), AppError> {
    let mut rows = conn.query(
        "SELECT SUM(CASE WHEN status = 'completed' THEN 1 ELSE 0 END),
                SUM(CASE WHEN status = 'skipped' THEN 1 ELSE 0 END),
                SUM(CASE WHEN status = 'failed' THEN 1 ELSE 0 END),
                SUM(CASE WHEN status IN ('pending','downloading') THEN 1 ELSE 0 END),
                SUM(CASE WHEN status = 'completed' THEN bytes_downloaded ELSE 0 END)
         FROM telegram_restore_items WHERE job_id = ?1", params![job_id],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    let (done, skipped, failed, active, bytes) = match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(r) => (r.get::<i64>(0).unwrap_or(0), r.get::<i64>(1).unwrap_or(0), r.get::<i64>(2).unwrap_or(0), r.get::<i64>(3).unwrap_or(0), r.get::<i64>(4).unwrap_or(0)),
        None => (0, 0, 0, 0, 0),
    };
    let status = if active > 0 { "running" } else if failed > 0 { "completed_with_errors" } else { "completed" };
    let finished = if active == 0 { "datetime('now')" } else { "NULL" };
    let sql = format!(
        "UPDATE telegram_restore_jobs SET restored_files=?1, skipped_files=?2, failed_files=?3, restored_bytes=?4,
         status=?5, finished_at={finished}, current_file=CASE WHEN ?6 = 0 THEN NULL ELSE current_file END, updated_at=datetime('now')
         WHERE id=?7 AND status NOT IN ('paused','cancelled')"
    );
    conn.execute(&sql, params![done, skipped, failed, bytes, status, active, job_id])
        .await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn set_restore_job_status(conn: &Connection, id: i64, status: &str) -> Result<(), AppError> {
    conn.execute("UPDATE telegram_restore_jobs SET status = ?1, updated_at = datetime('now') WHERE id = ?2", params![status, id])
        .await.map_err(|e| DbError::Query(e.to_string()))?;
    if status == "queued" {
        conn.execute("UPDATE telegram_restore_items SET status = 'pending', attempts = 0, next_retry_at = datetime('now') WHERE job_id = ?1 AND status = 'failed'", params![id])
            .await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(())
}

pub async fn delete_restore_job(conn: &Connection, id: i64) -> Result<(), AppError> {
    conn.execute("DELETE FROM telegram_restore_jobs WHERE id = ?1", params![id])
        .await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}
