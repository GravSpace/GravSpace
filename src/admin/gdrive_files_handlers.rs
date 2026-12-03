use crate::db::gdrive_accounts::{get_settings, list_accounts, set_last_routed_account};
use crate::db::gdrive_files::{
    delete_file_record, get_file, list_files, upsert_file, UpsertGDriveFile,
};
use crate::error::AppError;
use crate::gdrive::client::{
    delete_drive_file, download_file, ensure_folder, ensure_nested_folder_path,
    upload_bytes_to_folder,
};
use crate::gdrive::oauth::get_valid_access_token;
use crate::gdrive::restore_dispatch::{dispatch_restore_to_bucket, RestoreDispatchOutcome};
use crate::gdrive::restore_service::RestoreToBucketRequest;
use crate::gdrive::router::{pick_account_for_upload, RoutingStrategy};
use crate::gdrive::sync_service::{refresh_account_quota_and_root, sync_drive_pool};
use crate::storage::FileStorage;
use axum::{
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::json;

fn build_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

pub async fn sync_drive(State(storage): State<FileStorage>) -> Result<Response, AppError> {
    let http = build_http_client();
    let summary = sync_drive_pool(&storage, &http).await?;
    Ok((StatusCode::OK, Json(summary)).into_response())
}

#[derive(Deserialize)]
pub struct ListFilesQuery {
    pub prefix: Option<String>,
    pub search: Option<String>,
    pub account_id: Option<i64>,
}

pub async fn list_drive_files(
    State(storage): State<FileStorage>,
    Query(query): Query<ListFilesQuery>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let prefix = query.prefix.as_deref().unwrap_or("");
    let files = list_files(&conn, prefix, query.search.as_deref(), query.account_id).await?;
    Ok((StatusCode::OK, Json(files)).into_response())
}

#[derive(Deserialize)]
pub struct CreateFolderPayload {
    pub name: String,
    pub parent_prefix: Option<String>,
    pub account_id: Option<i64>,
}

pub async fn create_drive_folder(
    State(storage): State<FileStorage>,
    Json(payload): Json<CreateFolderPayload>,
) -> Result<Response, AppError> {
    let folder_name = payload.name.trim().trim_matches('/');
    if folder_name.is_empty() || folder_name.contains('/') {
        return Err(AppError::BadRequest("Provide a single valid folder name".to_string()));
    }

    let conn = storage.gdrive_conn()?;
    let settings = get_settings(&conn, &storage.config).await?;
    let accounts = list_accounts(&conn).await?;
    let target_acc = if let Some(aid) = payload.account_id {
        accounts
            .into_iter()
            .find(|a| a.id == aid)
            .ok_or_else(|| AppError::NotFound(format!("Account {aid} not found")))?
    } else {
        pick_account_for_upload(
            RoutingStrategy::parse(&settings.routing_strategy),
            0,
            &accounts,
            settings.last_routed_account_id,
        )?
        .clone()
    };

    let http = build_http_client();
    let token = get_valid_access_token(&conn, &storage.config, &http, target_acc.id).await?;
    let root_id = if target_acc.root_folder_id.is_empty() {
        ensure_folder(&http, &token, "root", &settings.root_folder_name).await?
    } else {
        target_acc.root_folder_id.clone()
    };
    let parent_prefix = payload.parent_prefix.as_deref().unwrap_or("").trim_matches('/');
    let parent_id = if parent_prefix.is_empty() {
        root_id
    } else {
        ensure_nested_folder_path(&http, &token, &root_id, parent_prefix).await?
    };

    let folder_id = ensure_folder(&http, &token, &parent_id, folder_name).await?;
    let vpath = if parent_prefix.is_empty() {
        folder_name.to_string()
    } else {
        format!("{parent_prefix}/{folder_name}")
    };
    upsert_file(
        &conn,
        &UpsertGDriveFile {
            account_id: target_acc.id,
            drive_file_id: &folder_id,
            parent_drive_id: &parent_id,
            virtual_path: &vpath,
            name: folder_name,
            mime_type: "application/vnd.google-apps.folder",
            is_folder: true,
            size_bytes: 0,
            md5_checksum: "",
            web_view_link: "",
            modified_time: "",
        },
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({ "drive_file_id": folder_id, "virtual_path": vpath, "account_email": target_acc.email })),
    )
        .into_response())
}

pub async fn upload_drive_file(
    State(storage): State<FileStorage>,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    let mut subdir = String::new();
    let mut routing_override: Option<String> = None;
    let mut file_name = String::new();
    let mut mime_type = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Invalid multipart payload: {e}")))?
    {
        match field.name() {
            Some("subdir") => {
                subdir = field.text().await.unwrap_or_default();
            }
            Some("routing_override") => {
                let txt = field.text().await.unwrap_or_default();
                if !txt.trim().is_empty() {
                    routing_override = Some(txt);
                }
            }
            Some("file") => {
                file_name = field.file_name().unwrap_or("upload.bin").to_string();
                mime_type = field
                    .content_type()
                    .unwrap_or("application/octet-stream")
                    .to_string();
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("Failed reading uploaded file: {e}")))?;
                file_bytes = Some(bytes.to_vec());
            }
            _ => {}
        }
    }

    let data = file_bytes.ok_or_else(|| AppError::BadRequest("Missing 'file' field".to_string()))?;
    let size = data.len() as i64;
    let clean_name = std::path::Path::new(&file_name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("upload.bin")
        .to_string();
    let effective_mime = if mime_type.is_empty() || mime_type == "application/octet-stream" {
        mime_guess::from_path(&clean_name)
            .first_or_octet_stream()
            .to_string()
    } else {
        mime_type
    };

    let conn = storage.gdrive_conn()?;
    let settings = get_settings(&conn, &storage.config).await?;
    let accounts = list_accounts(&conn).await?;
    let strategy = RoutingStrategy::parse(
        routing_override
            .as_deref()
            .unwrap_or(&settings.routing_strategy),
    );
    let picked =
        pick_account_for_upload(strategy, size, &accounts, settings.last_routed_account_id)?.clone();

    let http = build_http_client();
    let token = get_valid_access_token(&conn, &storage.config, &http, picked.id).await?;
    let root_id = if picked.root_folder_id.is_empty() {
        ensure_folder(&http, &token, "root", &settings.root_folder_name).await?
    } else {
        picked.root_folder_id.clone()
    };

    let clean_subdir = subdir.trim_matches('/');
    let parent_id = if clean_subdir.is_empty() {
        root_id
    } else {
        ensure_nested_folder_path(&http, &token, &root_id, clean_subdir).await?
    };

    let uploaded =
        upload_bytes_to_folder(&http, &token, &parent_id, &clean_name, &effective_mime, data).await?;
    let _ = set_last_routed_account(&conn, picked.id).await;

    let vpath = if clean_subdir.is_empty() {
        uploaded.name.clone()
    } else {
        format!("{clean_subdir}/{}", uploaded.name)
    };
    upsert_file(
        &conn,
        &UpsertGDriveFile {
            account_id: picked.id,
            drive_file_id: &uploaded.id,
            parent_drive_id: &parent_id,
            virtual_path: &vpath,
            name: &uploaded.name,
            mime_type: &uploaded.mime_type,
            is_folder: false,
            size_bytes: uploaded.size_bytes,
            md5_checksum: &uploaded.md5_checksum,
            web_view_link: &uploaded.web_view_link,
            modified_time: &uploaded.modified_time,
        },
    )
    .await?;

    let _ = refresh_account_quota_and_root(
        &conn,
        &storage.config,
        &http,
        picked.id,
        &settings.root_folder_name,
    )
    .await;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "drive_file_id": uploaded.id,
            "name": uploaded.name,
            "virtual_path": vpath,
            "size_bytes": uploaded.size_bytes,
            "routed_account_id": picked.id,
            "routed_account_email": picked.email,
            "strategy_used": strategy.as_str(),
        })),
    )
        .into_response())
}

pub async fn download_drive_file(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let file = get_file(&conn, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("gDrive file #{id} not found")))?;
    if file.is_folder {
        return Err(AppError::BadRequest("Cannot download a folder".to_string()));
    }

    let http = build_http_client();
    let token = get_valid_access_token(&conn, &storage.config, &http, file.account_id).await?;
    let resp = download_file(&http, &token, &file.drive_file_id).await?;

    let safe_name = file.name.replace('"', "_");
    let stream = resp.bytes_stream();
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, file.mime_type),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{safe_name}\""),
            ),
        ],
        Body::from_stream(stream),
    )
        .into_response())
}

pub async fn delete_drive_file_handler(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let file = get_file(&conn, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("gDrive file #{id} not found")))?;

    let http = build_http_client();
    let token = get_valid_access_token(&conn, &storage.config, &http, file.account_id).await?;
    delete_drive_file(&http, &token, &file.drive_file_id).await?;
    delete_file_record(&conn, file.id).await?;
    let settings = get_settings(&conn, &storage.config).await?;
    let _ = refresh_account_quota_and_root(
        &conn,
        &storage.config,
        &http,
        file.account_id,
        &settings.root_folder_name,
    )
    .await;

    Ok((StatusCode::OK, Json(json!({ "success": true }))).into_response())
}

pub async fn restore_to_bucket(
    State(storage): State<FileStorage>,
    Json(payload): Json<RestoreToBucketRequest>,
) -> Result<Response, AppError> {
    let http = build_http_client();
    let RestoreDispatchOutcome::AsyncJob { job } =
        dispatch_restore_to_bucket(&storage, &http, &payload).await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({ "mode": "async_job", "job": job })),
    )
        .into_response())
}
