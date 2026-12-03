use crate::error::{AppError, DbError};
use libsql::{params, Connection, Row};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize)]
pub struct RestoreJobRow {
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

#[derive(Debug, Clone, Serialize)]
pub struct RestoreScopeEstimate {
    pub source_prefix: String,
    pub file_count: i64,
    pub native_docs_count: i64,
    pub total_bytes: i64,
}

pub struct NewRestoreItemInput {
    pub gdrive_file_id: i64,
    pub account_id: i64,
    pub drive_file_id: String,
    pub virtual_path: String,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub target_key: String,
    pub initial_status: &'static str,
    pub initial_error: Option<String>,
}

pub(crate) fn map_job_row(row: &Row) -> Result<RestoreJobRow, AppError> {
    Ok(RestoreJobRow {
        id: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
        source_prefix: row.get(1).unwrap_or_default(),
        target_bucket: row.get(2).unwrap_or_default(),
        target_prefix: row.get(3).unwrap_or_default(),
        account_id: row.get(4).ok(),
        overwrite: row.get::<bool>(5).unwrap_or(true),
        status: row.get(6).unwrap_or_else(|_| "queued".to_string()),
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

pub(crate) const JOB_COLS: &str = "id, source_prefix, target_bucket, target_prefix, account_id, overwrite, \
    status, total_files, total_bytes, restored_files, skipped_files, failed_files, restored_bytes, \
    current_file, last_error, created_at, updated_at, finished_at";

/// Lists distinct indexed `/gDrive` folder prefixes for restore source selection.
pub async fn list_indexed_folders(
    conn: &Connection,
    account_id: Option<i64>,
) -> Result<Vec<String>, AppError> {
    let mut rows = conn
        .query(
            "SELECT virtual_path, is_folder FROM gdrive_files
             WHERE (?1 IS NULL OR account_id = ?1)",
            params![account_id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut set = BTreeSet::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        let vpath: String = row.get(0).unwrap_or_default();
        let is_folder = row.get::<bool>(1).unwrap_or(false);
        let clean = vpath.trim_matches('/');
        if clean.is_empty() {
            continue;
        }
        if is_folder {
            set.insert(clean.to_string());
        } else if let Some((parent, _)) = clean.rsplit_once('/') {
            let mut acc = String::new();
            for seg in parent.split('/').filter(|s| !s.is_empty()) {
                acc = if acc.is_empty() { seg.to_string() } else { format!("{acc}/{seg}") };
                set.insert(acc.clone());
            }
        }
    }
    Ok(set.into_iter().collect())
}

/// Estimates matching binary files, native Google Docs to skip, and total byte size under `prefix`.
pub async fn estimate_restore_scope(
    conn: &Connection,
    prefix: &str,
    account_id: Option<i64>,
) -> Result<RestoreScopeEstimate, AppError> {
    let clean = prefix.trim_matches('/').to_string();
    let like_pat = if clean.is_empty() { "%".to_string() } else { format!("{clean}/%") };
    let mut rows = conn
        .query(
            r#"SELECT
                   COALESCE(SUM(CASE WHEN mime_type NOT LIKE 'application/vnd.google-apps.%' THEN 1 ELSE 0 END), 0),
                   COALESCE(SUM(CASE WHEN mime_type LIKE 'application/vnd.google-apps.%' THEN 1 ELSE 0 END), 0),
                   COALESCE(SUM(CASE WHEN mime_type NOT LIKE 'application/vnd.google-apps.%' THEN MAX(size_bytes, 0) ELSE 0 END), 0)
               FROM gdrive_files
               WHERE is_folder = FALSE
                 AND (?1 IS NULL OR account_id = ?1)
                 AND (?2 = '' OR virtual_path = ?2 OR virtual_path LIKE ?3)"#,
            params![account_id, clean.as_str(), like_pat],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let row = rows
        .next()
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .ok_or_else(|| DbError::Query("Missing restore estimate row".to_string()))?;

    Ok(RestoreScopeEstimate {
        source_prefix: clean,
        file_count: row.get(0).unwrap_or(0),
        native_docs_count: row.get(1).unwrap_or(0),
        total_bytes: row.get(2).unwrap_or(0),
    })
}

/// Persists a restore job and its child queue items inside `db/gdrive.db`.
pub async fn create_restore_job(
    conn: &Connection,
    source_prefix: &str,
    target_bucket: &str,
    target_prefix: &str,
    account_id: Option<i64>,
    overwrite: bool,
    items: &[NewRestoreItemInput],
) -> Result<RestoreJobRow, AppError> {
    let runnable: Vec<&NewRestoreItemInput> =
        items.iter().filter(|i| i.initial_status == "pending").collect();
    let skipped_init = items.iter().filter(|i| i.initial_status == "skipped").count() as i64;
    let total_bytes: i64 = runnable.iter().map(|i| i.size_bytes.max(0)).sum();
    let initial_status = if runnable.is_empty() { "completed" } else { "queued" };
    let finished_expr = if runnable.is_empty() { "datetime('now')" } else { "NULL" };

    conn.execute("BEGIN IMMEDIATE", ())
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let tx_res: Result<RestoreJobRow, AppError> = async {
        let job = {
            let mut rows = conn
                .query(
                    &format!(
                        "INSERT INTO gdrive_restore_jobs
                         (source_prefix, target_bucket, target_prefix, account_id, overwrite, status,
                          total_files, total_bytes, skipped_files, finished_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, {finished_expr})
                         RETURNING {JOB_COLS}"
                    ),
                    params![
                        source_prefix.trim_matches('/'),
                        target_bucket,
                        target_prefix.trim_matches('/'),
                        account_id,
                        overwrite,
                        initial_status,
                        runnable.len() as i64,
                        total_bytes,
                        skipped_init
                    ],
                )
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;

            map_job_row(
                &rows
                    .next()
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))?
                    .ok_or_else(|| DbError::Query("Failed creating restore job".to_string()))?,
            )?
        };

        for item in items {
            conn.execute(
                "INSERT INTO gdrive_restore_items
                 (job_id, gdrive_file_id, account_id, drive_file_id, virtual_path, file_name,
                  mime_type, size_bytes, target_key, status, last_error)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    job.id,
                    item.gdrive_file_id,
                    item.account_id,
                    item.drive_file_id.as_str(),
                    item.virtual_path.as_str(),
                    item.file_name.as_str(),
                    item.mime_type.as_str(),
                    item.size_bytes,
                    item.target_key.as_str(),
                    item.initial_status,
                    item.initial_error.as_deref(),
                ],
            )
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

            if item.initial_status == "skipped" {
                conn.execute(
                    "INSERT INTO gdrive_restore_logs
                     (job_id, item_id, level, event_type, source_path, target_key, message)
                     VALUES (?1, NULL, 'warn', 'item_skipped', ?2, ?3, ?4)",
                    params![
                        job.id,
                        item.virtual_path.as_str(),
                        item.target_key.as_str(),
                        item.initial_error.as_deref().unwrap_or("Skipped item at enqueue"),
                    ],
                )
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;
            }
        }
        Ok(job)
    }
    .await;

    match tx_res {
        Ok(job) => {
            conn.execute("COMMIT", ())
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;
            Ok(job)
        }
        Err(e) => {
            let _ = conn.execute("ROLLBACK", ()).await;
            Err(e)
        }
    }
}

pub async fn list_restore_jobs(conn: &Connection, limit: i64) -> Result<Vec<RestoreJobRow>, AppError> {
    let mut rows = conn
        .query(&format!("SELECT {JOB_COLS} FROM gdrive_restore_jobs ORDER BY id DESC LIMIT ?1"), params![limit])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut out = Vec::new();
    while let Some(r) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        out.push(map_job_row(&r)?);
    }
    Ok(out)
}

pub async fn get_restore_job(conn: &Connection, job_id: i64) -> Result<Option<RestoreJobRow>, AppError> {
    let mut rows = conn
        .query(&format!("SELECT {JOB_COLS} FROM gdrive_restore_jobs WHERE id = ?1"), params![job_id])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(r) => Ok(Some(map_job_row(&r)?)),
        None => Ok(None),
    }
}
