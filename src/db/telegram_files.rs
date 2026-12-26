use crate::error::{AppError, DbError};
use libsql::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramFileRecord {
    pub id: i64,
    pub file_uid: String,
    pub account_id: i64,
    pub account_label: String,
    pub virtual_path: String,
    pub name: String,
    pub mime_type: String,
    pub is_folder: bool,
    pub plaintext_size: i64,
    pub encrypted_size: i64,
    pub plaintext_sha256: String,
    pub total_parts: i64,
    pub is_encrypted: bool,
    pub wrapped_dek: String,
    pub key_version: i64,
    pub manifest_msg_id: Option<i64>,
    pub source_bucket: Option<String>,
    pub source_key: Option<String>,
    pub origin: String,
    pub tg_msg_date: i64,
    pub synced_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramFilePartRecord {
    pub id: i64,
    pub file_id: i64,
    pub part_index: i64,
    pub total_parts: i64,
    pub account_id: i64,
    pub telegram_message_id: i64,
    pub plaintext_offset: i64,
    pub plaintext_size: i64,
    pub encrypted_size: i64,
    pub part_sha256: String,
    pub status: String,
}

pub struct UpsertTelegramFile<'a> {
    pub file_uid: &'a str,
    pub account_id: i64,
    pub virtual_path: &'a str,
    pub name: &'a str,
    pub mime_type: &'a str,
    pub is_folder: bool,
    pub plaintext_size: i64,
    pub encrypted_size: i64,
    pub plaintext_sha256: &'a str,
    pub total_parts: i64,
    pub is_encrypted: bool,
    pub wrapped_dek: &'a str,
    pub key_version: i64,
    pub manifest_msg_id: Option<i64>,
    pub source_bucket: Option<&'a str>,
    pub source_key: Option<&'a str>,
}

pub struct UpsertFilePart<'a> {
    pub file_id: i64,
    pub part_index: i64,
    pub total_parts: i64,
    pub account_id: i64,
    pub telegram_message_id: i64,
    pub plaintext_offset: i64,
    pub plaintext_size: i64,
    pub encrypted_size: i64,
    pub part_sha256: &'a str,
    pub status: &'a str,
}

fn map_file_row(row: &libsql::Row) -> Result<TelegramFileRecord, AppError> {
    Ok(TelegramFileRecord {
        id: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
        file_uid: row.get(1).unwrap_or_default(),
        account_id: row.get(2).unwrap_or(0),
        account_label: row.get(3).unwrap_or_default(),
        virtual_path: row.get(4).unwrap_or_default(),
        name: row.get(5).unwrap_or_default(),
        mime_type: row.get(6).unwrap_or_else(|_| "application/octet-stream".to_string()),
        is_folder: row.get(7).unwrap_or(false),
        plaintext_size: row.get(8).unwrap_or(0),
        encrypted_size: row.get(9).unwrap_or(0),
        plaintext_sha256: row.get(10).unwrap_or_default(),
        total_parts: row.get(11).unwrap_or(1),
        is_encrypted: row.get(12).unwrap_or(true),
        wrapped_dek: row.get(13).unwrap_or_default(),
        key_version: row.get(14).unwrap_or(0),
        manifest_msg_id: row.get(15).ok(),
        source_bucket: row.get(16).ok(),
        source_key: row.get(17).ok(),
        synced_at: row.get(18).unwrap_or_default(),
        origin: row.get(19).unwrap_or_else(|_| "app".to_string()),
        tg_msg_date: row.get(20).unwrap_or(0),
    })
}

pub async fn upsert_file(conn: &Connection, f: &UpsertTelegramFile<'_>) -> Result<i64, AppError> {
    let mut rows = conn
        .query(
            r#"INSERT INTO telegram_files (
                file_uid, account_id, virtual_path, name, mime_type, is_folder,
                plaintext_size, encrypted_size, plaintext_sha256, total_parts,
                is_encrypted, wrapped_dek, key_version, manifest_msg_id,
                source_bucket, source_key, synced_at
               ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,datetime('now'))
               ON CONFLICT(file_uid) DO UPDATE SET
                 virtual_path = excluded.virtual_path,
                 name = excluded.name,
                 mime_type = excluded.mime_type,
                 plaintext_size = excluded.plaintext_size,
                 encrypted_size = excluded.encrypted_size,
                 plaintext_sha256 = excluded.plaintext_sha256,
                 total_parts = excluded.total_parts,
                 is_encrypted = excluded.is_encrypted,
                 wrapped_dek = excluded.wrapped_dek,
                 key_version = excluded.key_version,
                 manifest_msg_id = excluded.manifest_msg_id,
                 synced_at = datetime('now')
               RETURNING id"#,
            params![
                f.file_uid, f.account_id, f.virtual_path, f.name, f.mime_type, f.is_folder,
                f.plaintext_size, f.encrypted_size, f.plaintext_sha256, f.total_parts,
                f.is_encrypted, f.wrapped_dek, f.key_version, f.manifest_msg_id,
                f.source_bucket, f.source_key
            ],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let row = rows.next().await.map_err(|e| DbError::Query(e.to_string()))?
        .ok_or_else(|| DbError::Query("Missing telegram file id".to_string()))?;
    Ok(row.get(0).map_err(|e| DbError::Query(e.to_string()))?)
}

pub async fn upsert_file_part(conn: &Connection, p: &UpsertFilePart<'_>) -> Result<(), AppError> {
    conn.execute(
        r#"INSERT INTO telegram_file_parts (
            file_id, part_index, total_parts, account_id, telegram_message_id,
            plaintext_offset, plaintext_size, encrypted_size, part_sha256, status
           ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
           ON CONFLICT(file_id, part_index) DO UPDATE SET
             telegram_message_id = excluded.telegram_message_id,
             encrypted_size = excluded.encrypted_size,
             part_sha256 = excluded.part_sha256,
             status = excluded.status"#,
        params![
            p.file_id, p.part_index, p.total_parts, p.account_id, p.telegram_message_id,
            p.plaintext_offset, p.plaintext_size, p.encrypted_size, p.part_sha256, p.status
        ],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn list_file_parts(conn: &Connection, file_id: i64) -> Result<Vec<TelegramFilePartRecord>, AppError> {
    let mut rows = conn
        .query(
            "SELECT id, file_id, part_index, total_parts, account_id, telegram_message_id,
                    plaintext_offset, plaintext_size, encrypted_size, part_sha256, status
             FROM telegram_file_parts WHERE file_id = ?1 ORDER BY part_index ASC",
            params![file_id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        out.push(TelegramFilePartRecord {
            id: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
            file_id: row.get(1).unwrap_or(0),
            part_index: row.get(2).unwrap_or(0),
            total_parts: row.get(3).unwrap_or(1),
            account_id: row.get(4).unwrap_or(0),
            telegram_message_id: row.get(5).unwrap_or(0),
            plaintext_offset: row.get(6).unwrap_or(0),
            plaintext_size: row.get(7).unwrap_or(0),
            encrypted_size: row.get(8).unwrap_or(0),
            part_sha256: row.get(9).unwrap_or_default(),
            status: row.get(10).unwrap_or_default(),
        });
    }
    Ok(out)
}

pub async fn get_file(conn: &Connection, id: i64) -> Result<Option<TelegramFileRecord>, AppError> {
    let mut rows = conn
        .query(
            "SELECT f.id, f.file_uid, f.account_id,
                    COALESCE(NULLIF(a.username, ''), NULLIF(a.display_name, ''), a.phone_masked) AS label,
                    f.virtual_path, f.name, f.mime_type, f.is_folder,
                    f.plaintext_size, f.encrypted_size, f.plaintext_sha256, f.total_parts,
                    f.is_encrypted, f.wrapped_dek, f.key_version, f.manifest_msg_id,
                    f.source_bucket, f.source_key, f.synced_at, f.origin, f.tg_msg_date
             FROM telegram_files f
             LEFT JOIN telegram_accounts a ON a.id = f.account_id
             WHERE f.id = ?1",
            params![id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(row) => Ok(Some(map_file_row(&row)?)),
        None => Ok(None),
    }
}

pub async fn get_file_by_uid(conn: &Connection, file_uid: &str) -> Result<Option<TelegramFileRecord>, AppError> {
    let mut rows = conn
        .query(
            "SELECT f.id, f.file_uid, f.account_id,
                    COALESCE(NULLIF(a.username, ''), NULLIF(a.display_name, ''), a.phone_masked) AS label,
                    f.virtual_path, f.name, f.mime_type, f.is_folder,
                    f.plaintext_size, f.encrypted_size, f.plaintext_sha256, f.total_parts,
                    f.is_encrypted, f.wrapped_dek, f.key_version, f.manifest_msg_id,
                    f.source_bucket, f.source_key, f.synced_at, f.origin, f.tg_msg_date
             FROM telegram_files f
             LEFT JOIN telegram_accounts a ON a.id = f.account_id
             WHERE f.file_uid = ?1",
            params![file_uid],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(row) => Ok(Some(map_file_row(&row)?)),
        None => Ok(None),
    }
}

pub async fn get_file_by_source(conn: &Connection, bucket: &str, key: &str) -> Result<Option<TelegramFileRecord>, AppError> {
    let mut rows = conn
        .query(
            "SELECT f.id, f.file_uid, f.account_id,
                    COALESCE(NULLIF(a.username, ''), NULLIF(a.display_name, ''), a.phone_masked) AS label,
                    f.virtual_path, f.name, f.mime_type, f.is_folder,
                    f.plaintext_size, f.encrypted_size, f.plaintext_sha256, f.total_parts,
                    f.is_encrypted, f.wrapped_dek, f.key_version, f.manifest_msg_id,
                    f.source_bucket, f.source_key, f.synced_at, f.origin, f.tg_msg_date
             FROM telegram_files f
             LEFT JOIN telegram_accounts a ON a.id = f.account_id
             WHERE f.source_bucket = ?1 AND f.source_key = ?2
             ORDER BY f.id DESC LIMIT 1",
            params![bucket, key],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(row) => Ok(Some(map_file_row(&row)?)),
        None => Ok(None),
    }
}

pub async fn list_files(
    conn: &Connection,
    prefix: &str,
    search: Option<&str>,
    account_id: Option<i64>,
) -> Result<Vec<TelegramFileRecord>, AppError> {
    let clean_pfx = prefix.trim_matches('/');
    let mut rows = conn
        .query(
            "SELECT f.id, f.file_uid, f.account_id,
                    COALESCE(NULLIF(a.username, ''), NULLIF(a.display_name, ''), a.phone_masked) AS label,
                    f.virtual_path, f.name, f.mime_type, f.is_folder,
                    f.plaintext_size, f.encrypted_size, f.plaintext_sha256, f.total_parts,
                    f.is_encrypted, f.wrapped_dek, f.key_version, f.manifest_msg_id,
                    f.source_bucket, f.source_key, f.synced_at, f.origin, f.tg_msg_date
             FROM telegram_files f
             LEFT JOIN telegram_accounts a ON a.id = f.account_id
             ORDER BY f.is_folder DESC, f.virtual_path ASC",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let search_lc = search.map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty());
    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        let rec = map_file_row(&row)?;
        if let Some(aid) = account_id {
            if rec.account_id != aid { continue; }
        }
        if let Some(ref q) = search_lc {
            if !rec.name.to_ascii_lowercase().contains(q) && !rec.virtual_path.to_ascii_lowercase().contains(q) {
                continue;
            }
        } else if !clean_pfx.is_empty() && !rec.virtual_path.starts_with(&format!("{clean_pfx}/")) && rec.virtual_path != clean_pfx {
            continue;
        }
        out.push(rec);
    }
    Ok(out)
}

pub async fn delete_file_record(conn: &Connection, id: i64) -> Result<(), AppError> {
    conn.execute("DELETE FROM telegram_files WHERE id = ?1", params![id])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn count_multipart_files(conn: &Connection) -> Result<i64, AppError> {
    let mut rows = conn
        .query("SELECT COUNT(*) FROM telegram_files WHERE is_folder = FALSE AND total_parts > 1", ())
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(rows.next().await.map_err(|e| DbError::Query(e.to_string()))?
        .and_then(|r| r.get(0).ok())
        .unwrap_or(0))
}
