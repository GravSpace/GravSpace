use crate::error::{AppError, DbError};
use libsql::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GDriveFileRecord {
    pub id: i64,
    pub account_id: i64,
    pub account_email: String,
    pub drive_file_id: String,
    pub parent_drive_id: String,
    pub virtual_path: String,
    pub name: String,
    pub mime_type: String,
    pub is_folder: bool,
    pub size_bytes: i64,
    pub md5_checksum: String,
    pub web_view_link: String,
    pub modified_time: String,
    pub synced_at: String,
    pub is_encrypted: bool,
    pub file_uid: String,
    pub wrapped_dek: String,
    pub key_version: i64,
    pub plain_size_bytes: i64,
}

pub struct UpsertGDriveFile<'a> {
    pub account_id: i64,
    pub drive_file_id: &'a str,
    pub parent_drive_id: &'a str,
    pub virtual_path: &'a str,
    pub name: &'a str,
    pub mime_type: &'a str,
    pub is_folder: bool,
    pub size_bytes: i64,
    pub md5_checksum: &'a str,
    pub web_view_link: &'a str,
    pub modified_time: &'a str,
}

pub async fn upsert_file(conn: &Connection, f: &UpsertGDriveFile<'_>) -> Result<(), AppError> {
    conn.execute(
        r#"INSERT INTO gdrive_files (
            account_id, drive_file_id, parent_drive_id, virtual_path, name, mime_type,
            is_folder, size_bytes, md5_checksum, web_view_link, modified_time, synced_at
           ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, datetime('now'))
           ON CONFLICT(account_id, drive_file_id) DO UPDATE SET
             parent_drive_id = excluded.parent_drive_id,
             virtual_path = excluded.virtual_path,
             name = excluded.name,
             mime_type = excluded.mime_type,
             is_folder = excluded.is_folder,
             size_bytes = excluded.size_bytes,
             md5_checksum = excluded.md5_checksum,
             web_view_link = excluded.web_view_link,
             modified_time = excluded.modified_time,
             synced_at = datetime('now')"#,
        params![
            f.account_id,
            f.drive_file_id,
            f.parent_drive_id,
            f.virtual_path,
            f.name,
            f.mime_type,
            f.is_folder,
            f.size_bytes,
            f.md5_checksum,
            f.web_view_link,
            f.modified_time
        ],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Records per-file encryption metadata on an indexed Google Drive file without disturbing Drive sync fields.
pub async fn set_file_encryption(
    conn: &Connection,
    account_id: i64,
    drive_file_id: &str,
    file_uid: &str,
    wrapped_dek: &str,
    key_version: i64,
    plain_size_bytes: i64,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE gdrive_files
         SET is_encrypted = TRUE, file_uid = ?1, wrapped_dek = ?2, key_version = ?3, plain_size_bytes = ?4
         WHERE account_id = ?5 AND drive_file_id = ?6",
        params![file_uid, wrapped_dek, key_version, plain_size_bytes, account_id, drive_file_id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Removes stale local index entries for an account when files were deleted or moved directly in Google Drive.
pub async fn prune_account_files_except(
    conn: &Connection,
    account_id: i64,
    seen_drive_ids: &HashSet<String>,
) -> Result<usize, AppError> {
    let mut rows = conn
        .query(
            "SELECT id, drive_file_id FROM gdrive_files WHERE account_id = ?1",
            params![account_id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut to_delete = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        let id: i64 = row.get(0).map_err(|e| DbError::Query(e.to_string()))?;
        let drive_id: String = row.get(1).unwrap_or_default();
        if !seen_drive_ids.contains(&drive_id) {
            to_delete.push(id);
        }
    }

    let removed = to_delete.len();
    for id in to_delete {
        conn.execute("DELETE FROM gdrive_files WHERE id = ?1", params![id])
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(removed)
}

pub async fn list_files(
    conn: &Connection,
    prefix: &str,
    search: Option<&str>,
    account_id: Option<i64>,
) -> Result<Vec<GDriveFileRecord>, AppError> {
    let clean_prefix = prefix.trim_matches('/');
    let search_pattern = search
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));

    let mut rows = conn
        .query(
            r#"SELECT f.id, f.account_id, COALESCE(a.email, ''), f.drive_file_id, f.parent_drive_id,
                      f.virtual_path, f.name, f.mime_type, f.is_folder, f.size_bytes,
                      f.md5_checksum, f.web_view_link, f.modified_time, f.synced_at,
                      f.is_encrypted, f.file_uid, f.wrapped_dek, f.key_version, f.plain_size_bytes
               FROM gdrive_files f
               LEFT JOIN gdrive_accounts a ON a.id = f.account_id
               WHERE (?1 IS NULL OR f.account_id = ?1)
                 AND (?2 IS NULL OR LOWER(f.name) LIKE ?2 OR LOWER(f.virtual_path) LIKE ?2)
               ORDER BY f.is_folder DESC, LOWER(f.name) ASC"#,
            params![account_id, search_pattern],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        let vpath: String = row.get(5).unwrap_or_default();
        let in_scope = if search.map(|s| !s.trim().is_empty()).unwrap_or(false) {
            true
        } else {
            let parent_dir = match vpath.rsplit_once('/') {
                Some((parent, _)) => parent,
                None => "",
            };
            parent_dir == clean_prefix
        };
        if !in_scope {
            continue;
        }
        out.push(map_file_row(&row)?);
    }
    Ok(out)
}

fn map_file_row(row: &libsql::Row) -> Result<GDriveFileRecord, AppError> {
    Ok(GDriveFileRecord {
        id: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
        account_id: row.get(1).unwrap_or(0),
        account_email: row.get(2).unwrap_or_default(),
        drive_file_id: row.get(3).unwrap_or_default(),
        parent_drive_id: row.get(4).unwrap_or_default(),
        virtual_path: row.get(5).unwrap_or_default(),
        name: row.get(6).unwrap_or_default(),
        mime_type: row.get(7).unwrap_or_default(),
        is_folder: row.get::<bool>(8).unwrap_or(false),
        size_bytes: row.get(9).unwrap_or(0),
        md5_checksum: row.get(10).unwrap_or_default(),
        web_view_link: row.get(11).unwrap_or_default(),
        modified_time: row.get(12).unwrap_or_default(),
        synced_at: row.get(13).unwrap_or_default(),
        is_encrypted: row.get::<bool>(14).unwrap_or(false),
        file_uid: row.get(15).unwrap_or_default(),
        wrapped_dek: row.get(16).unwrap_or_default(),
        key_version: row.get(17).unwrap_or(0),
        plain_size_bytes: row.get(18).unwrap_or(0),
    })
}

pub async fn list_files_under_prefix(
    conn: &Connection,
    prefix: &str,
    account_id: Option<i64>,
) -> Result<Vec<GDriveFileRecord>, AppError> {
    let clean_prefix = prefix.trim_matches('/');
    let like_pattern = if clean_prefix.is_empty() {
        "%".to_string()
    } else {
        format!("{clean_prefix}/%")
    };
    let mut rows = conn
        .query(
            r#"SELECT f.id, f.account_id, COALESCE(a.email, ''), f.drive_file_id, f.parent_drive_id,
                      f.virtual_path, f.name, f.mime_type, f.is_folder, f.size_bytes,
                      f.md5_checksum, f.web_view_link, f.modified_time, f.synced_at,
                      f.is_encrypted, f.file_uid, f.wrapped_dek, f.key_version, f.plain_size_bytes
               FROM gdrive_files f
               LEFT JOIN gdrive_accounts a ON a.id = f.account_id
               WHERE f.is_folder = FALSE
                 AND (?1 IS NULL OR f.account_id = ?1)
                 AND (?2 = '' OR f.virtual_path = ?2 OR f.virtual_path LIKE ?3)
               ORDER BY LOWER(f.virtual_path) ASC"#,
            params![account_id, clean_prefix, like_pattern],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        out.push(map_file_row(&row)?);
    }
    Ok(out)
}

pub async fn get_file_by_drive_id(
    conn: &Connection,
    account_id: i64,
    drive_file_id: &str,
) -> Result<Option<GDriveFileRecord>, AppError> {
    let mut rows = conn
        .query(
            r#"SELECT f.id, f.account_id, COALESCE(a.email, ''), f.drive_file_id, f.parent_drive_id,
                      f.virtual_path, f.name, f.mime_type, f.is_folder, f.size_bytes,
                      f.md5_checksum, f.web_view_link, f.modified_time, f.synced_at,
                      f.is_encrypted, f.file_uid, f.wrapped_dek, f.key_version, f.plain_size_bytes
               FROM gdrive_files f
               LEFT JOIN gdrive_accounts a ON a.id = f.account_id
               WHERE f.account_id = ?1 AND f.drive_file_id = ?2"#,
            params![account_id, drive_file_id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(row) => Ok(Some(map_file_row(&row)?)),
        None => Ok(None),
    }
}

pub async fn get_file(conn: &Connection, id: i64) -> Result<Option<GDriveFileRecord>, AppError> {
    let mut rows = conn
        .query(
            r#"SELECT f.id, f.account_id, COALESCE(a.email, ''), f.drive_file_id, f.parent_drive_id,
                      f.virtual_path, f.name, f.mime_type, f.is_folder, f.size_bytes,
                      f.md5_checksum, f.web_view_link, f.modified_time, f.synced_at,
                      f.is_encrypted, f.file_uid, f.wrapped_dek, f.key_version, f.plain_size_bytes
               FROM gdrive_files f
               LEFT JOIN gdrive_accounts a ON a.id = f.account_id
               WHERE f.id = ?1"#,
            params![id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(row) => Ok(Some(map_file_row(&row)?)),
        None => Ok(None),
    }
}

pub async fn delete_file_record(conn: &Connection, id: i64) -> Result<(), AppError> {
    conn.execute("DELETE FROM gdrive_files WHERE id = ?1", params![id])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Removes a folder record and all indexed descendant paths for that account.
pub async fn delete_folder_tree_records(
    conn: &Connection,
    account_id: i64,
    folder_id: i64,
    virtual_path: &str,
) -> Result<(), AppError> {
    let clean = virtual_path.trim_matches('/');
    let like_pat = format!("{clean}/%");
    conn.execute(
        "DELETE FROM gdrive_files WHERE account_id = ?1 AND (id = ?2 OR virtual_path = ?3 OR virtual_path LIKE ?4)",
        params![account_id, folder_id, clean, like_pat],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Lists all folder records matching an exact `virtual_path` (across all accounts or filtered by `account_id`).
pub async fn list_folders_by_virtual_path(
    conn: &Connection,
    virtual_path: &str,
    account_id: Option<i64>,
) -> Result<Vec<GDriveFileRecord>, AppError> {
    let clean = virtual_path.trim_matches('/');
    let mut rows = conn
        .query(
            r#"SELECT f.id, f.account_id, COALESCE(a.email, ''), f.drive_file_id, f.parent_drive_id,
                      f.virtual_path, f.name, f.mime_type, f.is_folder, f.size_bytes,
                      f.md5_checksum, f.web_view_link, f.modified_time, f.synced_at,
                      f.is_encrypted, f.file_uid, f.wrapped_dek, f.key_version, f.plain_size_bytes
               FROM gdrive_files f
               LEFT JOIN gdrive_accounts a ON a.id = f.account_id
               WHERE f.is_folder = TRUE
                 AND f.virtual_path = ?1
                 AND (?2 IS NULL OR f.account_id = ?2)"#,
            params![clean, account_id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        out.push(map_file_row(&row)?);
    }
    Ok(out)
}
