use crate::admin::telegram_sync_handlers::mark_telegram_ui_activity;
use crate::db::telegram_accounts::{
    get_account, get_effective_api_creds, get_settings, list_accounts, set_last_routed_account,
};
use crate::db::telegram_files::{
    delete_file_record, get_file, list_file_parts, list_files, upsert_file, UpsertTelegramFile,
};
use crate::db::telegram_files_query::{list_files_page, FilePageQuery};
use crate::db::telegram_restore::{
    create_restore_job, delete_restore_job, list_restore_jobs, set_restore_job_status,
    NewTelegramRestoreItem,
};
use crate::error::AppError;
use crate::storage::object_stream_ops::open_object_range_stream;
use crate::storage::FileStorage;
use crate::telegram::mtproto_client::MtprotoTransport;
use crate::telegram::multipart_download::download_and_reassemble_file;
use crate::telegram::multipart_upload::{upload_file_multipart, UploadRequest};
use crate::telegram::restore_worker::notify_telegram_restore_worker;
use crate::telegram::router::{pick_account_for_upload, TelegramRoutingStrategy};
use crate::telegram::transport::TelegramTransport;
use axum::{
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::json;
use tokio::io::AsyncWriteExt;

#[derive(Deserialize)]
pub struct ListFilesQuery {
    pub prefix: Option<String>,
    pub search: Option<String>,
    pub account_id: Option<i64>,
    pub origin: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<usize>,
    pub paginated: Option<bool>,
}

pub async fn list_telegram_files(
    State(storage): State<FileStorage>,
    Query(query): Query<ListFilesQuery>,
) -> Result<Response, AppError> {
    mark_telegram_ui_activity();
    let conn = storage.telegram_conn()?;
    let use_page = query.paginated.unwrap_or(false)
        || query.cursor.is_some()
        || query.limit.is_some()
        || query.origin.is_some();
    if use_page {
        let page = list_files_page(
            &conn,
            &FilePageQuery {
                prefix: query.prefix.as_deref().unwrap_or(""),
                search: query.search.as_deref(),
                account_id: query.account_id,
                origin: query.origin.as_deref(),
                cursor: query.cursor.as_deref(),
                limit: query.limit.unwrap_or(50),
            },
        )
        .await?;
        return Ok(Json(page).into_response());
    }
    let files = list_files(
        &conn,
        query.prefix.as_deref().unwrap_or(""),
        query.search.as_deref(),
        query.account_id,
    )
    .await?;
    Ok(Json(files).into_response())
}

#[derive(Deserialize)]
pub struct CreateFolderPayload {
    pub name: String,
    pub parent_prefix: Option<String>,
    pub account_id: Option<i64>,
}

pub async fn create_folder(
    State(storage): State<FileStorage>,
    Json(payload): Json<CreateFolderPayload>,
) -> Result<Response, AppError> {
    let name = payload.name.trim().trim_matches('/');
    if name.is_empty() {
        return Err(AppError::BadRequest("Folder name is required".to_string()));
    }
    let conn = storage.telegram_conn()?;
    let accounts = list_accounts(&conn).await?;
    let acc_id = payload.account_id.or_else(|| accounts.first().map(|a| a.id))
        .ok_or_else(|| AppError::BadRequest("Connect a Telegram account first".to_string()))?;
    let parent = payload.parent_prefix.as_deref().unwrap_or("").trim_matches('/');
    let vpath = if parent.is_empty() { name.to_string() } else { format!("{parent}/{name}") };
    let uid = uuid::Uuid::new_v4().to_string();
    let id = upsert_file(&conn, &UpsertTelegramFile {
        file_uid: &uid, account_id: acc_id, virtual_path: &vpath, name,
        mime_type: "application/x-directory", is_folder: true,
        plaintext_size: 0, encrypted_size: 0, plaintext_sha256: "", total_parts: 0,
        is_encrypted: false, wrapped_dek: "", key_version: 0,
        manifest_msg_id: None, source_bucket: None, source_key: None,
    }).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "virtual_path": vpath }))).into_response())
}

/// Streams uploaded multipart file directly to temp disk (never buffers 2GB+ in RAM), encrypts & splits across Telegram parts.
pub async fn upload_file(
    State(storage): State<FileStorage>,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    let mut subdir = String::new();
    let mut encrypt = true;
    let mut file_name = "upload.bin".to_string();
    let mut mime_type = "application/octet-stream".to_string();
    let temp_dir = storage.root.join(".tmp_telegram_transfers");
    tokio::fs::create_dir_all(&temp_dir).await.map_err(|e| AppError::Internal(e.to_string()))?;
    let temp_src = temp_dir.join(format!("web_up_{}.tmp", uuid::Uuid::new_v4()));
    let mut got_file = false;

    while let Some(mut field) = multipart.next_field().await.map_err(|e| AppError::BadRequest(e.to_string()))? {
        match field.name() {
            Some("subdir") => subdir = field.text().await.unwrap_or_default(),
            Some("encrypt") => {
                let txt = field.text().await.unwrap_or_default().to_ascii_lowercase();
                encrypt = !matches!(txt.as_str(), "false" | "0" | "no");
            }
            Some("file") => {
                file_name = field.file_name().unwrap_or("upload.bin").to_string();
                if let Some(ct) = field.content_type() { mime_type = ct.to_string(); }
                let mut out = tokio::fs::File::create(&temp_src).await.map_err(|e| AppError::Internal(e.to_string()))?;
                while let Some(chunk) = field.chunk().await.map_err(|e| AppError::BadRequest(e.to_string()))? {
                    out.write_all(&chunk).await.map_err(|e| AppError::Internal(e.to_string()))?;
                }
                out.flush().await.map_err(|e| AppError::Internal(e.to_string()))?;
                got_file = true;
            }
            _ => {}
        }
    }

    if !got_file {
        return Err(AppError::BadRequest("Missing 'file' field".to_string()));
    }
    if encrypt && !storage.telegram_keys.is_unlocked().await {
        let _ = tokio::fs::remove_file(&temp_src).await;
        return Err(AppError::BadRequest("Unlock the Telegram encryption key before uploading encrypted files".to_string()));
    }

    let conn = storage.telegram_conn()?;
    let settings = get_settings(&conn, &storage.config).await?;
    let (api_id, _) = get_effective_api_creds(&conn, &storage.config).await?;
    let accounts = list_accounts(&conn).await?;
    let picked = pick_account_for_upload(
        TelegramRoutingStrategy::parse(&settings.routing_strategy),
        &accounts, settings.last_routed_account_id, chrono::Utc::now().timestamp(),
    )?.clone();

    let clean_name = std::path::Path::new(&file_name).file_name().and_then(|n| n.to_str()).unwrap_or("upload.bin").to_string();
    let vpath = if subdir.trim_matches('/').is_empty() { clean_name.clone() } else { format!("{}/{clean_name}", subdir.trim_matches('/')) };
    let transport = MtprotoTransport::new(storage.root.clone(), api_id);
    let res = upload_file_multipart(
        &conn, &transport, &storage.telegram_keys, &picked,
        &UploadRequest {
            file_uid: None, virtual_path: &vpath, file_name: &clean_name, mime_type: &mime_type,
            source_path: &temp_src, temp_dir: &temp_dir, encrypt, source_bucket: None, source_key: None,
        },
        |_| {},
    ).await;
    let _ = tokio::fs::remove_file(&temp_src).await;
    let outcome = res?;
    let _ = set_last_routed_account(&conn, picked.id).await;
    Ok((StatusCode::CREATED, Json(json!({
        "file_id": outcome.file_id, "file_uid": outcome.file_uid,
        "total_parts": outcome.total_parts, "plaintext_size": outcome.plaintext_size,
        "encrypted_size": outcome.encrypted_size,
    }))).into_response())
}

pub async fn download_file(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let file = get_file(&conn, id).await?
        .ok_or_else(|| AppError::NotFound(format!("Telegram file #{id} not found")))?;
    if file.is_folder {
        return Err(AppError::BadRequest("Cannot download a virtual folder".to_string()));
    }
    let (api_id, _) = get_effective_api_creds(&conn, &storage.config).await?;
    let temp_dir = storage.root.join(".tmp_telegram_transfers");
    let dest = temp_dir.join(format!("dl_{}.plain", uuid::Uuid::new_v4()));
    let transport = MtprotoTransport::new(storage.root.clone(), api_id);
    let plain_len = download_and_reassemble_file(&conn, &transport, &storage.telegram_keys, &file, &temp_dir, &dest).await?;

    let stream = open_object_range_stream(dest.clone(), 0, plain_len);
    let safe_name = file.name.replace('"', "");
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, file.mime_type)
        .header(header::CONTENT_LENGTH, plain_len.to_string())
        .header(header::CONTENT_DISPOSITION, format!("attachment; filename=\"{safe_name}\""))
        .body(Body::from_stream(stream))
        .map_err(|e| AppError::Internal(e.to_string()))
}

#[derive(Deserialize, Default)]
pub struct DeleteFileQuery {
    pub delete_remote: Option<bool>,
}

pub async fn delete_file(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
    Query(query): Query<DeleteFileQuery>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let file = get_file(&conn, id).await?
        .ok_or_else(|| AppError::NotFound(format!("Telegram file #{id} not found")))?;
    let default_remote = file.origin != "external";
    let remove_remote = query.delete_remote.unwrap_or(default_remote);
    if !file.is_folder && remove_remote {
        if let Ok((api_id, _)) = get_effective_api_creds(&conn, &storage.config).await {
            if let Ok(Some(acc)) = get_account(&conn, file.account_id).await {
                let mut ids: Vec<i64> = list_file_parts(&conn, file.id).await.unwrap_or_default().into_iter().map(|p| p.telegram_message_id).collect();
                if let Some(mid) = file.manifest_msg_id { ids.push(mid); }
                let transport = MtprotoTransport::new(storage.root.clone(), api_id);
                let _ = transport.delete_messages(&acc, &ids).await;
            }
        }
    }
    delete_file_record(&conn, id).await?;
    Ok(Json(json!({ "deleted": true, "deleted_remote": remove_remote && !file.is_folder })).into_response())
}

#[derive(Deserialize)]
pub struct RestorePayload {
    pub file_id: Option<i64>,
    pub source_prefix: Option<String>,
    pub target_bucket: String,
    #[serde(default)]
    pub target_prefix: String,
    #[serde(default = "default_true")]
    pub overwrite: bool,
}
fn default_true() -> bool { true }

pub async fn start_restore(
    State(storage): State<FileStorage>,
    Json(payload): Json<RestorePayload>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let targets = if let Some(fid) = payload.file_id {
        vec![get_file(&conn, fid).await?.ok_or_else(|| AppError::NotFound("File not found".to_string()))?]
    } else {
        list_files(&conn, payload.source_prefix.as_deref().unwrap_or(""), None, None).await?
            .into_iter().filter(|f| !f.is_folder).collect()
    };
    if targets.is_empty() {
        return Err(AppError::BadRequest("No files matched restore selection".to_string()));
    }
    let tp = payload.target_prefix.trim_matches('/');
    let target_keys: Vec<String> = targets.iter().map(|f| {
        if tp.is_empty() { f.name.clone() } else { format!("{tp}/{}", f.name) }
    }).collect();
    let items: Vec<NewTelegramRestoreItem<'_>> = targets.iter().zip(target_keys.iter()).map(|(f, key)| {
        NewTelegramRestoreItem {
            telegram_file_id: f.id, file_uid: &f.file_uid, account_id: f.account_id,
            virtual_path: &f.virtual_path, file_name: &f.name, mime_type: &f.mime_type,
            size_bytes: f.plaintext_size, target_key: key.as_str(),
        }
    }).collect();
    let job = create_restore_job(
        &conn, payload.source_prefix.as_deref().unwrap_or(""),
        &payload.target_bucket, tp, None, payload.overwrite, &items,
    ).await?;
    notify_telegram_restore_worker();
    Ok((StatusCode::ACCEPTED, Json(job)).into_response())
}

pub async fn list_jobs(State(storage): State<FileStorage>) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    Ok(Json(list_restore_jobs(&conn, 50).await?).into_response())
}

pub async fn control_job(
    State(storage): State<FileStorage>,
    Path((id, action)): Path<(i64, String)>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let next = match action.as_str() {
        "pause" => "paused",
        "resume" | "retry" => "queued",
        "cancel" => "cancelled",
        _ => return Err(AppError::BadRequest(format!("Unknown action: {action}"))),
    };
    set_restore_job_status(&conn, id, next).await?;
    if next == "queued" { notify_telegram_restore_worker(); }
    Ok(Json(json!({ "ok": true, "status": next })).into_response())
}

pub async fn remove_job(State(storage): State<FileStorage>, Path(id): Path<i64>) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    delete_restore_job(&conn, id).await?;
    Ok(Json(json!({ "deleted": true })).into_response())
}
