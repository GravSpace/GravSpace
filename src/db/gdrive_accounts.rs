use crate::config::Config;
use crate::error::{AppError, DbError};
use crate::vault::crypto::{decrypt_secret, encrypt_secret};
use libsql::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GDriveSettings {
    pub routing_strategy: String,
    pub root_folder_name: String,
    pub client_id: String,
    pub has_client_secret: bool,
    pub last_routed_account_id: Option<i64>,
    pub oauth_configured: bool,
    pub encryption_enabled: bool,
    pub key_storage_mode: String,
    pub idle_lock_minutes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GDriveAccountRecord {
    pub id: i64,
    pub email: String,
    pub display_name: String,
    pub avatar_url: String,
    pub root_folder_id: String,
    pub quota_limit_bytes: i64,
    pub quota_usage_bytes: i64,
    pub quota_drive_bytes: i64,
    pub quota_trash_bytes: i64,
    pub priority_order: i64,
    pub enabled: bool,
    pub status: String,
    pub last_error: Option<String>,
    pub last_synced_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct GDriveAccountTokens {
    pub id: i64,
    pub email: String,
    pub access_token_enc: String,
    pub refresh_token_enc: String,
    pub token_expires_at: i64,
    pub root_folder_id: String,
}

pub struct UpsertGDriveAccount<'a> {
    pub email: &'a str,
    pub display_name: &'a str,
    pub avatar_url: &'a str,
    pub access_token_enc: &'a str,
    pub refresh_token_enc: &'a str,
    pub token_expires_at: i64,
    pub root_folder_id: &'a str,
    pub quota_limit_bytes: i64,
    pub quota_usage_bytes: i64,
    pub quota_drive_bytes: i64,
    pub quota_trash_bytes: i64,
}

pub async fn get_settings(conn: &Connection, cfg: &Config) -> Result<GDriveSettings, AppError> {
    let mut rows = conn
        .query(
            "SELECT routing_strategy, root_folder_name, client_id, client_secret_enc, last_routed_account_id,
                    encryption_enabled, key_storage_mode, idle_lock_minutes
             FROM gdrive_settings WHERE id = 1",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let row = rows.next().await.map_err(|e| DbError::Query(e.to_string()))?;
    let (
        routing_strategy,
        root_folder_name,
        db_cid,
        db_csec,
        last_routed,
        encryption_enabled,
        key_storage_mode,
        idle_lock_minutes,
    ) = match row {
        Some(r) => (
            r.get::<String>(0).unwrap_or_else(|_| "most_available".to_string()),
            r.get::<String>(1).unwrap_or_else(|_| "gDrive".to_string()),
            r.get::<String>(2).unwrap_or_default(),
            r.get::<String>(3).unwrap_or_default(),
            r.get::<Option<i64>>(4).ok().flatten(),
            r.get::<bool>(5).unwrap_or(false),
            r.get::<String>(6).unwrap_or_else(|_| "stored".to_string()),
            r.get::<i64>(7).unwrap_or(0),
        ),
        None => (
            "most_available".to_string(),
            "gDrive".to_string(),
            String::new(),
            String::new(),
            None,
            false,
            "stored".to_string(),
            0,
        ),
    };

    let effective_cid = if !db_cid.trim().is_empty() {
        db_cid
    } else {
        cfg.google_client_id.clone().unwrap_or_default()
    };
    let has_csec = !db_csec.trim().is_empty() || cfg.google_client_secret.is_some();

    Ok(GDriveSettings {
        routing_strategy,
        root_folder_name,
        oauth_configured: !effective_cid.trim().is_empty() && has_csec,
        client_id: effective_cid,
        has_client_secret: has_csec,
        last_routed_account_id: last_routed,
        encryption_enabled,
        key_storage_mode,
        idle_lock_minutes,
    })
}

pub async fn get_effective_oauth_creds(
    conn: &Connection,
    cfg: &Config,
) -> Result<(String, String), AppError> {
    let mut rows = conn
        .query(
            "SELECT client_id, client_secret_enc FROM gdrive_settings WHERE id = 1",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let (mut cid, mut csec) = (String::new(), String::new());
    if let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        cid = row.get::<String>(0).unwrap_or_default();
        let enc = row.get::<String>(1).unwrap_or_default();
        if !enc.is_empty() {
            if let Ok(bytes) = decrypt_secret(&enc) {
                csec = String::from_utf8_lossy(&bytes).to_string();
            }
        }
    }

    if cid.trim().is_empty() {
        cid = cfg.google_client_id.clone().unwrap_or_default();
    }
    if csec.trim().is_empty() {
        csec = cfg.google_client_secret.clone().unwrap_or_default();
    }
    if cid.trim().is_empty() || csec.trim().is_empty() {
        return Err(AppError::BadRequest(
            "Google OAuth client_id and client_secret are not configured".to_string(),
        ));
    }
    Ok((cid, csec))
}

pub async fn update_settings(
    conn: &Connection,
    routing_strategy: &str,
    root_folder_name: &str,
    client_id: Option<&str>,
    client_secret: Option<&str>,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE gdrive_settings SET routing_strategy = ?1, root_folder_name = ?2, updated_at = datetime('now') WHERE id = 1",
        params![routing_strategy, root_folder_name],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;

    if let Some(cid) = client_id {
        conn.execute(
            "UPDATE gdrive_settings SET client_id = ?1, updated_at = datetime('now') WHERE id = 1",
            params![cid.trim()],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    }

    if let Some(csec) = client_secret {
        if !csec.trim().is_empty() {
            let enc = encrypt_secret(csec.trim().as_bytes())?;
            conn.execute(
                "UPDATE gdrive_settings SET client_secret_enc = ?1, updated_at = datetime('now') WHERE id = 1",
                params![enc],
            )
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        }
    }

    Ok(())
}

pub async fn update_encryption_settings(
    conn: &Connection,
    encryption_enabled: Option<bool>,
    key_storage_mode: Option<&str>,
    idle_lock_minutes: Option<i64>,
) -> Result<(), AppError> {
    if let Some(enabled) = encryption_enabled {
        conn.execute(
            "UPDATE gdrive_settings SET encryption_enabled = ?1, updated_at = datetime('now') WHERE id = 1",
            params![enabled],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    }
    if let Some(mode) = key_storage_mode {
        let norm = if mode == "memory_only" { "memory_only" } else { "stored" };
        conn.execute(
            "UPDATE gdrive_settings SET key_storage_mode = ?1, updated_at = datetime('now') WHERE id = 1",
            params![norm],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    }
    if let Some(mins) = idle_lock_minutes {
        conn.execute(
            "UPDATE gdrive_settings SET idle_lock_minutes = ?1, updated_at = datetime('now') WHERE id = 1",
            params![mins.max(0)],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(())
}

pub async fn set_last_routed_account(conn: &Connection, account_id: i64) -> Result<(), AppError> {
    conn.execute(
        "UPDATE gdrive_settings SET last_routed_account_id = ?1, updated_at = datetime('now') WHERE id = 1",
        params![account_id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn upsert_account(conn: &Connection, acc: &UpsertGDriveAccount<'_>) -> Result<i64, AppError> {
    let mut rows = conn
        .query(
            r#"INSERT INTO gdrive_accounts (
                email, display_name, avatar_url, access_token_enc, refresh_token_enc, token_expires_at,
                root_folder_id, quota_limit_bytes, quota_usage_bytes, quota_drive_bytes, quota_trash_bytes,
                status, last_error, last_synced_at
               ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'healthy', NULL, datetime('now'))
               ON CONFLICT(email) DO UPDATE SET
                 display_name = excluded.display_name,
                 avatar_url = excluded.avatar_url,
                 access_token_enc = excluded.access_token_enc,
                 refresh_token_enc = CASE WHEN excluded.refresh_token_enc != '' THEN excluded.refresh_token_enc ELSE gdrive_accounts.refresh_token_enc END,
                 token_expires_at = excluded.token_expires_at,
                 root_folder_id = CASE WHEN excluded.root_folder_id != '' THEN excluded.root_folder_id ELSE gdrive_accounts.root_folder_id END,
                 quota_limit_bytes = excluded.quota_limit_bytes,
                 quota_usage_bytes = excluded.quota_usage_bytes,
                 quota_drive_bytes = excluded.quota_drive_bytes,
                 quota_trash_bytes = excluded.quota_trash_bytes,
                 status = 'healthy',
                 last_error = NULL,
                 last_synced_at = datetime('now')
               RETURNING id"#,
            params![
                acc.email,
                acc.display_name,
                acc.avatar_url,
                acc.access_token_enc,
                acc.refresh_token_enc,
                acc.token_expires_at,
                acc.root_folder_id,
                acc.quota_limit_bytes,
                acc.quota_usage_bytes,
                acc.quota_drive_bytes,
                acc.quota_trash_bytes
            ],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let row = rows
        .next()
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .ok_or_else(|| DbError::Query("Failed returning gdrive account id".to_string()))?;
    Ok(row.get(0).map_err(|e| DbError::Query(e.to_string()))?)
}

fn map_account_row(row: &libsql::Row) -> Result<GDriveAccountRecord, AppError> {
    Ok(GDriveAccountRecord {
        id: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
        email: row.get(1).map_err(|e| DbError::Query(e.to_string()))?,
        display_name: row.get(2).unwrap_or_default(),
        avatar_url: row.get(3).unwrap_or_default(),
        root_folder_id: row.get(4).unwrap_or_default(),
        quota_limit_bytes: row.get(5).unwrap_or(0),
        quota_usage_bytes: row.get(6).unwrap_or(0),
        quota_drive_bytes: row.get(7).unwrap_or(0),
        quota_trash_bytes: row.get(8).unwrap_or(0),
        priority_order: row.get(9).unwrap_or(100),
        enabled: row.get::<bool>(10).unwrap_or(true),
        status: row.get(11).unwrap_or_else(|_| "healthy".to_string()),
        last_error: row.get(12).ok(),
        last_synced_at: row.get(13).ok(),
        created_at: row.get(14).unwrap_or_default(),
    })
}

pub async fn list_accounts(conn: &Connection) -> Result<Vec<GDriveAccountRecord>, AppError> {
    let mut rows = conn
        .query(
            "SELECT id, email, display_name, avatar_url, root_folder_id,
                    quota_limit_bytes, quota_usage_bytes, quota_drive_bytes, quota_trash_bytes,
                    priority_order, enabled, status, last_error, last_synced_at, created_at
             FROM gdrive_accounts ORDER BY priority_order ASC, id ASC",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut list = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        list.push(map_account_row(&row)?);
    }
    Ok(list)
}

pub async fn get_account(conn: &Connection, id: i64) -> Result<Option<GDriveAccountRecord>, AppError> {
    let mut rows = conn
        .query(
            "SELECT id, email, display_name, avatar_url, root_folder_id,
                    quota_limit_bytes, quota_usage_bytes, quota_drive_bytes, quota_trash_bytes,
                    priority_order, enabled, status, last_error, last_synced_at, created_at
             FROM gdrive_accounts WHERE id = ?1",
            params![id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(row) => Ok(Some(map_account_row(&row)?)),
        None => Ok(None),
    }
}

pub async fn get_account_tokens(conn: &Connection, id: i64) -> Result<Option<GDriveAccountTokens>, AppError> {
    let mut rows = conn
        .query(
            "SELECT id, email, access_token_enc, refresh_token_enc, token_expires_at, root_folder_id
             FROM gdrive_accounts WHERE id = ?1",
            params![id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(row) => Ok(Some(GDriveAccountTokens {
            id: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
            email: row.get(1).unwrap_or_default(),
            access_token_enc: row.get(2).unwrap_or_default(),
            refresh_token_enc: row.get(3).unwrap_or_default(),
            token_expires_at: row.get(4).unwrap_or(0),
            root_folder_id: row.get(5).unwrap_or_default(),
        })),
        None => Ok(None),
    }
}

pub async fn update_tokens(
    conn: &Connection,
    id: i64,
    access_enc: &str,
    refresh_enc: Option<&str>,
    expires_at: i64,
) -> Result<(), AppError> {
    if let Some(rt_enc) = refresh_enc.filter(|s| !s.is_empty()) {
        conn.execute(
            "UPDATE gdrive_accounts SET access_token_enc = ?1, refresh_token_enc = ?2, token_expires_at = ?3, status = 'healthy', last_error = NULL WHERE id = ?4",
            params![access_enc, rt_enc, expires_at, id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    } else {
        conn.execute(
            "UPDATE gdrive_accounts SET access_token_enc = ?1, token_expires_at = ?2, status = 'healthy', last_error = NULL WHERE id = ?3",
            params![access_enc, expires_at, id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(())
}

pub async fn update_quota_and_root(
    conn: &Connection,
    id: i64,
    root_folder_id: &str,
    limit: i64,
    usage: i64,
    drive: i64,
    trash: i64,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE gdrive_accounts
         SET root_folder_id = ?1, quota_limit_bytes = ?2, quota_usage_bytes = ?3,
             quota_drive_bytes = ?4, quota_trash_bytes = ?5, status = 'healthy',
             last_error = NULL, last_synced_at = datetime('now')
         WHERE id = ?6",
        params![root_folder_id, limit, usage, drive, trash, id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn update_account_config(
    conn: &Connection,
    id: i64,
    enabled: Option<bool>,
    priority_order: Option<i64>,
) -> Result<(), AppError> {
    if let Some(en) = enabled {
        conn.execute("UPDATE gdrive_accounts SET enabled = ?1 WHERE id = ?2", params![en, id])
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
    }
    if let Some(prio) = priority_order {
        conn.execute(
            "UPDATE gdrive_accounts SET priority_order = ?1 WHERE id = ?2",
            params![prio, id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(())
}

pub async fn set_account_status(
    conn: &Connection,
    id: i64,
    status: &str,
    last_error: Option<&str>,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE gdrive_accounts SET status = ?1, last_error = ?2 WHERE id = ?3",
        params![status, last_error, id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn delete_account(conn: &Connection, id: i64) -> Result<(), AppError> {
    conn.execute("DELETE FROM gdrive_accounts WHERE id = ?1", params![id])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}
