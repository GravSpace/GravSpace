use crate::error::{AppError, DbError};
use libsql::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GDriveKeyRecord {
    pub version: i64,
    pub fingerprint: String,
    pub salt_hex: String,
    pub kdf_algo: String,
    pub kdf_iterations: i64,
    pub check_blob: String,
    pub kek_enc: String,
    pub is_active: bool,
    pub created_at: String,
}

pub struct NewGDriveKey<'a> {
    pub version: i64,
    pub fingerprint: &'a str,
    pub salt_hex: &'a str,
    pub kdf_algo: &'a str,
    pub kdf_iterations: i64,
    pub check_blob: &'a str,
    pub kek_enc: &'a str,
    pub is_active: bool,
}

fn map_key_row(row: &libsql::Row) -> Result<GDriveKeyRecord, AppError> {
    Ok(GDriveKeyRecord {
        version: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
        fingerprint: row.get(1).unwrap_or_default(),
        salt_hex: row.get(2).unwrap_or_default(),
        kdf_algo: row.get(3).unwrap_or_else(|_| "pbkdf2_sha256".to_string()),
        kdf_iterations: row.get(4).unwrap_or(210_000),
        check_blob: row.get(5).unwrap_or_default(),
        kek_enc: row.get(6).unwrap_or_default(),
        is_active: row.get(7).unwrap_or(false),
        created_at: row.get(8).unwrap_or_default(),
    })
}

pub async fn insert_key(conn: &Connection, key: &NewGDriveKey<'_>) -> Result<(), AppError> {
    if key.is_active {
        conn.execute("UPDATE gdrive_keys SET is_active = FALSE", ())
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
    }
    conn.execute(
        r#"INSERT INTO gdrive_keys
           (version, fingerprint, salt_hex, kdf_algo, kdf_iterations, check_blob, kek_enc, is_active)
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"#,
        params![
            key.version,
            key.fingerprint,
            key.salt_hex,
            key.kdf_algo,
            key.kdf_iterations,
            key.check_blob,
            key.kek_enc,
            key.is_active
        ],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn get_active_key(conn: &Connection) -> Result<Option<GDriveKeyRecord>, AppError> {
    let mut rows = conn
        .query(
            "SELECT version, fingerprint, salt_hex, kdf_algo, kdf_iterations,
                    check_blob, kek_enc, is_active, created_at
             FROM gdrive_keys WHERE is_active = TRUE ORDER BY version DESC LIMIT 1",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(row) => Ok(Some(map_key_row(&row)?)),
        None => Ok(None),
    }
}

pub async fn list_keys(conn: &Connection) -> Result<Vec<GDriveKeyRecord>, AppError> {
    let mut rows = conn
        .query(
            "SELECT version, fingerprint, salt_hex, kdf_algo, kdf_iterations,
                    check_blob, kek_enc, is_active, created_at
             FROM gdrive_keys ORDER BY version DESC",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut list = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        list.push(map_key_row(&row)?);
    }
    Ok(list)
}

pub async fn update_key_kek_enc(conn: &Connection, version: i64, kek_enc: &str) -> Result<(), AppError> {
    conn.execute(
        "UPDATE gdrive_keys SET kek_enc = ?1 WHERE version = ?2",
        params![kek_enc, version],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn clear_all_stored_keks(conn: &Connection) -> Result<(), AppError> {
    conn.execute("UPDATE gdrive_keys SET kek_enc = ''", ())
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn next_key_version(conn: &Connection) -> Result<i64, AppError> {
    let mut rows = conn
        .query("SELECT COALESCE(MAX(version), 0) + 1 FROM gdrive_keys", ())
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let row = rows
        .next()
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .ok_or_else(|| DbError::Query("Failed reading next gDrive key version".to_string()))?;
    Ok(row.get(0).unwrap_or(1))
}

pub async fn list_encrypted_file_deks(conn: &Connection) -> Result<Vec<(i64, String, String, i64)>, AppError> {
    let mut rows = conn
        .query(
            "SELECT id, file_uid, wrapped_dek, key_version
             FROM gdrive_files
             WHERE is_encrypted = TRUE AND is_folder = FALSE AND wrapped_dek != ''",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        out.push((
            row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
            row.get(1).unwrap_or_default(),
            row.get(2).unwrap_or_default(),
            row.get(3).unwrap_or(0),
        ));
    }
    Ok(out)
}

pub async fn update_file_wrapped_dek(
    conn: &Connection,
    file_id: i64,
    wrapped_dek: &str,
    key_version: i64,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE gdrive_files SET wrapped_dek = ?1, key_version = ?2 WHERE id = ?3",
        params![wrapped_dek, key_version, file_id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn count_encrypted_files(conn: &Connection) -> Result<i64, AppError> {
    let mut rows = conn
        .query(
            "SELECT COUNT(*) FROM gdrive_files WHERE is_encrypted = TRUE AND is_folder = FALSE",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let row = rows.next().await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(row.map(|r| r.get(0).unwrap_or(0)).unwrap_or(0))
}

pub async fn wake_waiting_unlock_tasks(conn: &Connection) -> Result<usize, AppError> {
    let affected = conn
        .execute(
            "UPDATE gdrive_sync_queue
             SET status = 'pending', next_retry_at = datetime('now'), last_error = NULL, updated_at = datetime('now')
             WHERE status = 'waiting_unlock'",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(affected as usize)
}

pub async fn mark_task_waiting_unlock(conn: &Connection, task_id: i64, msg: &str) -> Result<(), AppError> {
    conn.execute(
        "UPDATE gdrive_sync_queue
         SET status = 'waiting_unlock', last_error = ?1, updated_at = datetime('now')
         WHERE id = ?2",
        params![msg, task_id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}
