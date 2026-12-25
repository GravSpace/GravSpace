use crate::admin::federation_handlers::broadcast_federation_event;
use crate::db::telegram_accounts::{
    delete_account, get_account, get_effective_api_creds, get_settings, list_accounts,
    update_account_config, update_settings, upsert_account, TelegramSettingsPatch,
    UpsertTelegramAccount, PREMIUM_PART_MAX_BYTES, STANDARD_PART_MAX_BYTES,
};
use crate::db::telegram_files::{count_multipart_files, list_files};
use crate::db::telegram_keys::count_encrypted_files;
use crate::error::AppError;
use crate::storage::FileStorage;
use crate::telegram::mtproto_client::{
    auth_send_code, auth_verify_code, auth_verify_password, account_session_path, MtprotoTransport,
};
use crate::telegram::router::TelegramRoutingStrategy;
use crate::telegram::transport::{TelegramTransport, TransportError};
use crate::vault::crypto::encrypt_secret;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::json;

pub async fn get_overview(State(storage): State<FileStorage>) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let settings = get_settings(&conn, &storage.config).await?;
    let accounts = list_accounts(&conn).await?;
    let key_status = storage.telegram_keys.status(&conn).await?;
    let files = list_files(&conn, "", None, None).await.unwrap_or_default();
    let total_files = files.iter().filter(|f| !f.is_folder).count();
    let total_plaintext_bytes: i64 = files.iter().filter(|f| !f.is_folder).map(|f| f.plaintext_size).sum();
    let total_encrypted_bytes: i64 = files.iter().filter(|f| !f.is_folder).map(|f| f.encrypted_size).sum();
    let encrypted_files = count_encrypted_files(&conn).await.unwrap_or(0);
    let multipart_files = count_multipart_files(&conn).await.unwrap_or(0);
    let active_accounts = accounts.iter().filter(|a| a.enabled && a.status != "auth_error").count();

    Ok(Json(json!({
        "summary": {
            "total_accounts": accounts.len(),
            "active_accounts": active_accounts,
            "total_files": total_files,
            "encrypted_files": encrypted_files,
            "multipart_files": multipart_files,
            "total_plaintext_bytes": total_plaintext_bytes,
            "total_encrypted_bytes": total_encrypted_bytes,
        },
        "settings": settings,
        "key_status": key_status,
        "accounts": accounts,
    }))
    .into_response())
}

#[derive(Deserialize)]
pub struct UpdateTelegramSettingsPayload {
    pub routing_strategy: Option<String>,
    pub api_id: Option<i32>,
    pub api_hash: Option<String>,
    pub default_part_max_bytes: Option<i64>,
    pub key_storage_mode: Option<String>,
    pub idle_lock_minutes: Option<i64>,
}

pub async fn update_pool_settings(
    State(storage): State<FileStorage>,
    Json(payload): Json<UpdateTelegramSettingsPayload>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let strat = payload.routing_strategy.as_deref().map(|s| TelegramRoutingStrategy::parse(s).as_str());
    update_settings(
        &conn,
        &TelegramSettingsPatch {
            routing_strategy: strat,
            api_id: payload.api_id,
            api_hash: payload.api_hash.as_deref(),
            default_part_max_bytes: payload.default_part_max_bytes,
            key_storage_mode: payload.key_storage_mode.as_deref(),
            idle_lock_minutes: payload.idle_lock_minutes,
        },
    )
    .await?;

    if let Some(ref mode) = payload.key_storage_mode {
        let s = get_settings(&conn, &storage.config).await?;
        let _ = storage.telegram_keys.set_storage_mode(&conn, mode, s.idle_lock_minutes).await;
    }

    let updated = get_settings(&conn, &storage.config).await?;
    Ok(Json(updated).into_response())
}

#[derive(Deserialize)]
pub struct SendCodePayload {
    pub phone: String,
    pub api_id: Option<i32>,
    pub api_hash: Option<String>,
}

pub async fn send_code(
    State(storage): State<FileStorage>,
    Json(payload): Json<SendCodePayload>,
) -> Result<Response, AppError> {
    if payload.phone.trim().is_empty() {
        return Err(AppError::BadRequest("Phone number is required".to_string()));
    }
    let conn = storage.telegram_conn()?;
    if payload.api_id.is_some() || payload.api_hash.as_deref().is_some_and(|s| !s.trim().is_empty()) {
        update_settings(
            &conn,
            &TelegramSettingsPatch {
                routing_strategy: None,
                api_id: payload.api_id,
                api_hash: payload.api_hash.as_deref(),
                default_part_max_bytes: None,
                key_storage_mode: None,
                idle_lock_minutes: None,
            },
        ).await?;
    }
    let (api_id, api_hash) = get_effective_api_creds(&conn, &storage.config).await?;
    let auth_id = auth_send_code(&storage.root, api_id, &api_hash, &payload.phone)
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    Ok(Json(json!({ "auth_id": auth_id, "status": "code_sent" })).into_response())
}

async fn save_logged_in_account(
    storage: &FileStorage,
    conn: &libsql::Connection,
    api_id: i32,
    login: crate::telegram::mtproto_client::AuthLoginResult,
    peer_type: &str,
    channel_title: Option<&str>,
) -> Result<i64, AppError> {
    let max_part_bytes = if login.is_premium { PREMIUM_PART_MAX_BYTES } else { STANDARD_PART_MAX_BYTES };
    let session_enc = encrypt_secret(format!("file:acct_{}.session", login.tg_user_id).as_bytes())?;
    let temp_acc = crate::db::telegram_accounts::TelegramAccountRecord {
        id: 0, tg_user_id: login.tg_user_id, phone_masked: login.phone_masked.clone(),
        username: login.username.clone(), display_name: login.display_name.clone(),
        storage_peer_type: peer_type.to_string(), storage_channel_id: 0, storage_access_hash: 0,
        storage_channel_title: String::new(), is_premium: login.is_premium, max_part_bytes,
        used_bytes: 0, priority_order: 100, enabled: true, status: "healthy".to_string(),
        flood_wait_until: 0, last_error: None, last_synced_at: None, created_at: String::new(),
    };
    let (cid, ah, title, final_peer) = if peer_type == "saved_messages" {
        (0, 0, "Saved Messages".to_string(), "saved_messages")
    } else {
        let transport = MtprotoTransport::new(storage.root.clone(), api_id);
        let ch_name = channel_title.filter(|s| !s.trim().is_empty()).unwrap_or("GravSpace Backup");
        match transport.create_backup_channel(&temp_acc, ch_name).await {
            Ok(info) => (info.channel_id, info.access_hash, info.title, "channel"),
            Err(_) => (0, 0, "Saved Messages".to_string(), "saved_messages"),
        }
    };
    let id = upsert_account(
        conn,
        &UpsertTelegramAccount {
            tg_user_id: login.tg_user_id, phone_masked: &login.phone_masked,
            username: &login.username, display_name: &login.display_name,
            session_enc: &session_enc, storage_peer_type: final_peer,
            storage_channel_id: cid, storage_access_hash: ah, storage_channel_title: &title,
            is_premium: login.is_premium, max_part_bytes,
        },
    ).await?;
    broadcast_federation_event("telegram_accounts_updated", json!({ "account_id": id }));
    Ok(id)
}

#[derive(Deserialize)]
pub struct VerifyCodePayload {
    pub auth_id: String,
    pub code: String,
    #[serde(default = "default_channel")]
    pub storage_peer_type: String,
    pub channel_title: Option<String>,
}

fn default_channel() -> String { "channel".to_string() }

pub async fn verify_code(
    State(storage): State<FileStorage>,
    Json(payload): Json<VerifyCodePayload>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let (api_id, _) = get_effective_api_creds(&conn, &storage.config).await?;
    match auth_verify_code(&storage.root, &payload.auth_id, &payload.code).await {
        Ok(login) => {
            let id = save_logged_in_account(&storage, &conn, api_id, login, &payload.storage_peer_type, payload.channel_title.as_deref()).await?;
            Ok((StatusCode::CREATED, Json(json!({ "status": "connected", "account_id": id }))).into_response())
        }
        Err(TransportError::PasswordRequired) => {
            Ok(Json(json!({ "status": "password_required", "auth_id": payload.auth_id })).into_response())
        }
        Err(e) => Err(AppError::BadRequest(e.to_string())),
    }
}

#[derive(Deserialize)]
pub struct VerifyPasswordPayload {
    pub auth_id: String,
    pub password: String,
    #[serde(default = "default_channel")]
    pub storage_peer_type: String,
    pub channel_title: Option<String>,
}

pub async fn verify_password(
    State(storage): State<FileStorage>,
    Json(payload): Json<VerifyPasswordPayload>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let (api_id, _) = get_effective_api_creds(&conn, &storage.config).await?;
    let login = auth_verify_password(&storage.root, &payload.auth_id, &payload.password)
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    let id = save_logged_in_account(&storage, &conn, api_id, login, &payload.storage_peer_type, payload.channel_title.as_deref()).await?;
    Ok((StatusCode::CREATED, Json(json!({ "status": "connected", "account_id": id }))).into_response())
}

#[derive(Deserialize)]
pub struct UpdateAccountPayload {
    pub priority_order: Option<i64>,
    pub enabled: Option<bool>,
    pub storage_peer_type: Option<String>,
}

pub async fn update_account(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateAccountPayload>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    update_account_config(&conn, id, payload.priority_order, payload.enabled, payload.storage_peer_type.as_deref(), None, None, None).await?;
    broadcast_federation_event("telegram_accounts_updated", json!({ "account_id": id }));
    Ok(Json(json!({ "ok": true })).into_response())
}

pub async fn remove_account(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    if let Some(acc) = get_account(&conn, id).await? {
        let _ = tokio::fs::remove_file(account_session_path(&storage.root, acc.tg_user_id)).await;
    }
    delete_account(&conn, id).await?;
    broadcast_federation_event("telegram_accounts_updated", json!({ "account_id": id }));
    Ok(Json(json!({ "deleted": true })).into_response())
}

#[derive(Deserialize)]
pub struct CreateChannelPayload {
    pub title: String,
}

pub async fn create_account_channel(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
    Json(payload): Json<CreateChannelPayload>,
) -> Result<Response, AppError> {
    let title = payload.title.trim();
    if title.is_empty() {
        return Err(AppError::BadRequest("Channel title is required".to_string()));
    }
    let conn = storage.telegram_conn()?;
    let acc = get_account(&conn, id).await?
        .ok_or_else(|| AppError::NotFound(format!("Telegram account #{id} not found")))?;
    let (api_id, _) = get_effective_api_creds(&conn, &storage.config).await?;
    let transport = MtprotoTransport::new(storage.root.clone(), api_id);
    let info = transport.create_backup_channel(&acc, title).await
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    update_account_config(&conn, id, None, None, Some("channel"), Some(info.channel_id), Some(info.access_hash), Some(&info.title)).await?;
    Ok(Json(json!({ "channel_id": info.channel_id, "title": info.title })).into_response())
}
