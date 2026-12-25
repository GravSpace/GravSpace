use crate::config::Config;
use crate::error::{AppError, DbError};
use crate::vault::crypto::{decrypt_secret, encrypt_secret};
use libsql::{params, Connection};
use serde::{Deserialize, Serialize};

pub const STANDARD_PART_MAX_BYTES: i64 = 1_900 * 1024 * 1024;
pub const PREMIUM_PART_MAX_BYTES: i64 = 3_800 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramSettings {
    pub routing_strategy: String,
    pub api_id: i32,
    pub has_api_hash: bool,
    pub default_part_max_bytes: i64,
    pub key_storage_mode: String,
    pub idle_lock_minutes: i64,
    pub last_routed_account_id: Option<i64>,
    pub credentials_configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramAccountRecord {
    pub id: i64,
    pub tg_user_id: i64,
    pub phone_masked: String,
    pub username: String,
    pub display_name: String,
    pub storage_peer_type: String,
    pub storage_channel_id: i64,
    pub storage_access_hash: i64,
    pub storage_channel_title: String,
    pub is_premium: bool,
    pub max_part_bytes: i64,
    pub used_bytes: i64,
    pub priority_order: i64,
    pub enabled: bool,
    pub status: String,
    pub flood_wait_until: i64,
    pub last_error: Option<String>,
    pub last_synced_at: Option<String>,
    pub created_at: String,
}

pub struct UpsertTelegramAccount<'a> {
    pub tg_user_id: i64,
    pub phone_masked: &'a str,
    pub username: &'a str,
    pub display_name: &'a str,
    pub session_enc: &'a str,
    pub storage_peer_type: &'a str,
    pub storage_channel_id: i64,
    pub storage_access_hash: i64,
    pub storage_channel_title: &'a str,
    pub is_premium: bool,
    pub max_part_bytes: i64,
}

pub struct TelegramSettingsPatch<'a> {
    pub routing_strategy: Option<&'a str>,
    pub api_id: Option<i32>,
    pub api_hash: Option<&'a str>,
    pub default_part_max_bytes: Option<i64>,
    pub key_storage_mode: Option<&'a str>,
    pub idle_lock_minutes: Option<i64>,
}

pub async fn get_settings(conn: &Connection, cfg: &Config) -> Result<TelegramSettings, AppError> {
    let mut rows = conn
        .query(
            "SELECT routing_strategy, api_id, api_hash_enc, default_part_max_bytes,
                    key_storage_mode, idle_lock_minutes, last_routed_account_id
             FROM telegram_settings WHERE id = 1",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let (mut routing, mut api_id, mut hash_enc, mut part_max, mut key_mode, mut idle_min, mut last_id) =
        ("least_used".to_string(), 0_i32, String::new(), STANDARD_PART_MAX_BYTES, "stored".to_string(), 0_i64, None);

    if let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        routing = row.get(0).unwrap_or(routing);
        api_id = row.get(1).unwrap_or(0);
        hash_enc = row.get(2).unwrap_or_default();
        part_max = row.get(3).unwrap_or(STANDARD_PART_MAX_BYTES);
        key_mode = row.get(4).unwrap_or(key_mode);
        idle_min = row.get(5).unwrap_or(0);
        last_id = row.get(6).ok();
    }

    let env_id = cfg.telegram_api_id.unwrap_or(0);
    let env_has_hash = cfg.telegram_api_hash.as_deref().is_some_and(|s| !s.trim().is_empty());
    let eff_id = if api_id > 0 { api_id } else { env_id };
    let has_hash = !hash_enc.is_empty() || env_has_hash;

    Ok(TelegramSettings {
        routing_strategy: routing,
        api_id: eff_id,
        has_api_hash: has_hash,
        default_part_max_bytes: part_max.clamp(1024 * 1024, PREMIUM_PART_MAX_BYTES),
        key_storage_mode: key_mode,
        idle_lock_minutes: idle_min.max(0),
        last_routed_account_id: last_id,
        credentials_configured: eff_id > 0 && has_hash,
    })
}

pub async fn get_effective_api_creds(conn: &Connection, cfg: &Config) -> Result<(i32, String), AppError> {
    let mut rows = conn
        .query("SELECT api_id, api_hash_enc FROM telegram_settings WHERE id = 1", ())
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let (db_id, db_hash_enc) = match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(row) => (row.get::<i32>(0).unwrap_or(0), row.get::<String>(1).unwrap_or_default()),
        None => (0, String::new()),
    };
    let api_id = if db_id > 0 { db_id } else { cfg.telegram_api_id.unwrap_or(0) };
    let api_hash = if !db_hash_enc.is_empty() {
        String::from_utf8(decrypt_secret(&db_hash_enc)?)
            .map_err(|_| AppError::Internal("Invalid UTF-8 in stored Telegram API hash".to_string()))?
    } else {
        cfg.telegram_api_hash.clone().unwrap_or_default()
    };
    if api_id <= 0 || api_hash.trim().is_empty() {
        return Err(AppError::BadRequest(
            "Telegram API ID and API Hash are not configured".to_string(),
        ));
    }
    Ok((api_id, api_hash))
}

pub async fn update_settings(conn: &Connection, patch: &TelegramSettingsPatch<'_>) -> Result<(), AppError> {
    if let Some(strategy) = patch.routing_strategy {
        conn.execute(
            "UPDATE telegram_settings SET routing_strategy = ?1, updated_at = datetime('now') WHERE id = 1",
            params![strategy],
        ).await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    if let Some(id) = patch.api_id {
        conn.execute(
            "UPDATE telegram_settings SET api_id = ?1, updated_at = datetime('now') WHERE id = 1",
            params![id],
        ).await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    if let Some(hash) = patch.api_hash.filter(|h| !h.trim().is_empty()) {
        let enc = encrypt_secret(hash.trim().as_bytes())?;
        conn.execute(
            "UPDATE telegram_settings SET api_hash_enc = ?1, updated_at = datetime('now') WHERE id = 1",
            params![enc],
        ).await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    if let Some(max_bytes) = patch.default_part_max_bytes {
        let clamped = max_bytes.clamp(1024 * 1024, PREMIUM_PART_MAX_BYTES);
        conn.execute(
            "UPDATE telegram_settings SET default_part_max_bytes = ?1, updated_at = datetime('now') WHERE id = 1",
            params![clamped],
        ).await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    if let Some(mode) = patch.key_storage_mode {
        let normalized = if mode == "memory_only" { "memory_only" } else { "stored" };
        conn.execute(
            "UPDATE telegram_settings SET key_storage_mode = ?1, updated_at = datetime('now') WHERE id = 1",
            params![normalized],
        ).await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    if let Some(mins) = patch.idle_lock_minutes {
        conn.execute(
            "UPDATE telegram_settings SET idle_lock_minutes = ?1, updated_at = datetime('now') WHERE id = 1",
            params![mins.max(0)],
        ).await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(())
}

pub async fn set_last_routed_account(conn: &Connection, account_id: i64) -> Result<(), AppError> {
    conn.execute(
        "UPDATE telegram_settings SET last_routed_account_id = ?1, updated_at = datetime('now') WHERE id = 1",
        params![account_id],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn upsert_account(conn: &Connection, acc: &UpsertTelegramAccount<'_>) -> Result<i64, AppError> {
    let mut rows = conn
        .query(
            r#"INSERT INTO telegram_accounts (
                tg_user_id, phone_masked, username, display_name, session_enc,
                storage_peer_type, storage_channel_id, storage_access_hash, storage_channel_title,
                is_premium, max_part_bytes, status, last_error, last_synced_at
               ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'healthy', NULL, datetime('now'))
               ON CONFLICT(tg_user_id) DO UPDATE SET
                 phone_masked = excluded.phone_masked,
                 username = excluded.username,
                 display_name = excluded.display_name,
                 session_enc = excluded.session_enc,
                 storage_peer_type = excluded.storage_peer_type,
                 storage_channel_id = excluded.storage_channel_id,
                 storage_access_hash = excluded.storage_access_hash,
                 storage_channel_title = excluded.storage_channel_title,
                 is_premium = excluded.is_premium,
                 max_part_bytes = excluded.max_part_bytes,
                 status = 'healthy',
                 last_error = NULL,
                 last_synced_at = datetime('now')
               RETURNING id"#,
            params![
                acc.tg_user_id, acc.phone_masked, acc.username, acc.display_name, acc.session_enc,
                acc.storage_peer_type, acc.storage_channel_id, acc.storage_access_hash,
                acc.storage_channel_title, acc.is_premium, acc.max_part_bytes
            ],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let row = rows.next().await.map_err(|e| DbError::Query(e.to_string()))?
        .ok_or_else(|| DbError::Query("Missing telegram account id".to_string()))?;
    Ok(row.get(0).map_err(|e| DbError::Query(e.to_string()))?)
}

fn map_account_row(row: &libsql::Row) -> Result<TelegramAccountRecord, AppError> {
    Ok(TelegramAccountRecord {
        id: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
        tg_user_id: row.get(1).unwrap_or(0),
        phone_masked: row.get(2).unwrap_or_default(),
        username: row.get(3).unwrap_or_default(),
        display_name: row.get(4).unwrap_or_default(),
        storage_peer_type: row.get(5).unwrap_or_else(|_| "channel".to_string()),
        storage_channel_id: row.get(6).unwrap_or(0),
        storage_access_hash: row.get(7).unwrap_or(0),
        storage_channel_title: row.get(8).unwrap_or_default(),
        is_premium: row.get(9).unwrap_or(false),
        max_part_bytes: row.get(10).unwrap_or(STANDARD_PART_MAX_BYTES),
        used_bytes: row.get(11).unwrap_or(0),
        priority_order: row.get(12).unwrap_or(100),
        enabled: row.get(13).unwrap_or(true),
        status: row.get(14).unwrap_or_else(|_| "healthy".to_string()),
        flood_wait_until: row.get(15).unwrap_or(0),
        last_error: row.get(16).ok(),
        last_synced_at: row.get(17).ok(),
        created_at: row.get(18).unwrap_or_default(),
    })
}

pub async fn list_accounts(conn: &Connection) -> Result<Vec<TelegramAccountRecord>, AppError> {
    let mut rows = conn
        .query(
            "SELECT id, tg_user_id, phone_masked, username, display_name, storage_peer_type,
                    storage_channel_id, storage_access_hash, storage_channel_title, is_premium,
                    max_part_bytes, used_bytes, priority_order, enabled, status, flood_wait_until,
                    last_error, last_synced_at, created_at
             FROM telegram_accounts ORDER BY priority_order ASC, id ASC",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        out.push(map_account_row(&row)?);
    }
    Ok(out)
}

pub async fn get_account(conn: &Connection, id: i64) -> Result<Option<TelegramAccountRecord>, AppError> {
    let mut rows = conn
        .query(
            "SELECT id, tg_user_id, phone_masked, username, display_name, storage_peer_type,
                    storage_channel_id, storage_access_hash, storage_channel_title, is_premium,
                    max_part_bytes, used_bytes, priority_order, enabled, status, flood_wait_until,
                    last_error, last_synced_at, created_at
             FROM telegram_accounts WHERE id = ?1",
            params![id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(row) => Ok(Some(map_account_row(&row)?)),
        None => Ok(None),
    }
}

pub async fn get_account_session_enc(conn: &Connection, id: i64) -> Result<String, AppError> {
    let mut rows = conn
        .query("SELECT session_enc FROM telegram_accounts WHERE id = ?1", params![id])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    match rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Some(row) => Ok(row.get(0).unwrap_or_default()),
        None => Err(AppError::NotFound(format!("Telegram account #{id} not found"))),
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn update_account_config(
    conn: &Connection,
    id: i64,
    priority_order: Option<i64>,
    enabled: Option<bool>,
    storage_peer_type: Option<&str>,
    storage_channel_id: Option<i64>,
    storage_access_hash: Option<i64>,
    storage_channel_title: Option<&str>,
) -> Result<(), AppError> {
    if let Some(p) = priority_order {
        conn.execute("UPDATE telegram_accounts SET priority_order = ?1 WHERE id = ?2", params![p, id])
            .await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    if let Some(e) = enabled {
        conn.execute("UPDATE telegram_accounts SET enabled = ?1 WHERE id = ?2", params![e, id])
            .await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    if let Some(pt) = storage_peer_type {
        conn.execute("UPDATE telegram_accounts SET storage_peer_type = ?1 WHERE id = ?2", params![pt, id])
            .await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    if let (Some(cid), Some(ah), Some(title)) = (storage_channel_id, storage_access_hash, storage_channel_title) {
        conn.execute(
            "UPDATE telegram_accounts SET storage_channel_id = ?1, storage_access_hash = ?2, storage_channel_title = ?3 WHERE id = ?4",
            params![cid, ah, title, id],
        ).await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(())
}

pub async fn set_account_status(
    conn: &Connection,
    id: i64,
    status: &str,
    flood_wait_until: i64,
    last_error: Option<&str>,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE telegram_accounts SET status = ?1, flood_wait_until = ?2, last_error = ?3 WHERE id = ?4",
        params![status, flood_wait_until, last_error, id],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn add_account_used_bytes(conn: &Connection, id: i64, delta_bytes: i64) -> Result<(), AppError> {
    conn.execute(
        "UPDATE telegram_accounts SET used_bytes = MAX(0, used_bytes + ?1), last_synced_at = datetime('now') WHERE id = ?2",
        params![delta_bytes, id],
    ).await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn delete_account(conn: &Connection, id: i64) -> Result<(), AppError> {
    conn.execute("DELETE FROM telegram_accounts WHERE id = ?1", params![id])
        .await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}
