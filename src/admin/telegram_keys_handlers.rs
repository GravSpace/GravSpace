use crate::admin::federation_handlers::broadcast_federation_event;
use crate::db::telegram_accounts::{get_settings, update_settings, TelegramSettingsPatch};
use crate::db::telegram_keys::{count_encrypted_files, list_keys};
use crate::db::telegram_shares::wake_waiting_unlock_tasks;
use crate::error::AppError;
use crate::storage::FileStorage;
use axum::{
    extract::State,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::json;

pub async fn get_key_status(State(storage): State<FileStorage>) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let status = storage.telegram_keys.status(&conn).await?;
    let settings = get_settings(&conn, &storage.config).await?;
    let encrypted_files = count_encrypted_files(&conn).await.unwrap_or(0);
    let keys_history: Vec<_> = list_keys(&conn).await.unwrap_or_default().into_iter().map(|k| {
        json!({
            "version": k.version,
            "fingerprint": k.fingerprint,
            "kdf_algo": k.kdf_algo,
            "kdf_iterations": k.kdf_iterations,
            "is_active": k.is_active,
            "stored_at_rest": !k.kek_enc.is_empty(),
            "created_at": k.created_at,
        })
    }).collect();

    Ok(Json(json!({
        "status": status,
        "idle_lock_minutes": settings.idle_lock_minutes,
        "encrypted_files": encrypted_files,
        "history": keys_history,
    })).into_response())
}

#[derive(Deserialize)]
pub struct SetupKeyPayload {
    pub passphrase: String,
    #[serde(default = "default_stored")]
    pub storage_mode: String,
    #[serde(default)]
    pub idle_lock_minutes: i64,
}

fn default_stored() -> String { "stored".to_string() }

pub async fn setup_key(
    State(storage): State<FileStorage>,
    Json(payload): Json<SetupKeyPayload>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let mode = if payload.storage_mode == "memory_only" { "memory_only" } else { "stored" };
    let status = storage
        .telegram_keys
        .setup_initial_key(&conn, &payload.passphrase, mode, payload.idle_lock_minutes)
        .await?;
    update_settings(
        &conn,
        &TelegramSettingsPatch {
            routing_strategy: None, api_id: None, api_hash: None, default_part_max_bytes: None,
            key_storage_mode: Some(mode), idle_lock_minutes: Some(payload.idle_lock_minutes),
        },
    ).await?;
    let _ = wake_waiting_unlock_tasks(&conn).await;
    broadcast_federation_event("telegram_key_updated", json!({ "is_unlocked": true, "version": status.active_version }));
    Ok(Json(status).into_response())
}

#[derive(Deserialize)]
pub struct PassphrasePayload {
    pub passphrase: String,
}

pub async fn unlock_key(
    State(storage): State<FileStorage>,
    Json(payload): Json<PassphrasePayload>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let status = storage.telegram_keys.unlock(&conn, &payload.passphrase).await?;
    let woke = wake_waiting_unlock_tasks(&conn).await.unwrap_or(0);
    broadcast_federation_event("telegram_key_updated", json!({ "is_unlocked": true, "woke_tasks": woke }));
    Ok(Json(json!({ "status": status, "woke_tasks": woke })).into_response())
}

pub async fn lock_key(State(storage): State<FileStorage>) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    storage.telegram_keys.lock().await;
    let status = storage.telegram_keys.status(&conn).await?;
    broadcast_federation_event("telegram_key_updated", json!({ "is_unlocked": false }));
    Ok(Json(status).into_response())
}

pub async fn verify_key(
    State(storage): State<FileStorage>,
    Json(payload): Json<PassphrasePayload>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let valid = storage.telegram_keys.verify_passphrase(&conn, &payload.passphrase).await?;
    Ok(Json(json!({ "valid": valid })).into_response())
}

#[derive(Deserialize)]
pub struct RotateKeyPayload {
    pub old_passphrase: String,
    pub new_passphrase: String,
}

pub async fn rotate_key(
    State(storage): State<FileStorage>,
    Json(payload): Json<RotateKeyPayload>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let (status, rewrapped_files) = storage
        .telegram_keys
        .rotate_key(&conn, &payload.old_passphrase, &payload.new_passphrase)
        .await?;
    broadcast_federation_event("telegram_key_updated", json!({ "is_unlocked": true, "version": status.active_version }));
    Ok(Json(json!({ "status": status, "rewrapped_files": rewrapped_files })).into_response())
}

#[derive(Deserialize)]
pub struct ResetKeyPayload {
    pub new_passphrase: String,
}

pub async fn reset_key(
    State(storage): State<FileStorage>,
    Json(payload): Json<ResetKeyPayload>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let (status, rewrapped_files) = storage
        .telegram_keys
        .reset_key_with_active_kek(&conn, &payload.new_passphrase)
        .await?;
    broadcast_federation_event("telegram_key_updated", json!({ "is_unlocked": true, "version": status.active_version }));
    Ok(Json(json!({ "status": status, "rewrapped_files": rewrapped_files })).into_response())
}
