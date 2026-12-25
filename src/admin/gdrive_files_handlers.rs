use crate::db::gdrive_accounts::{get_settings, list_accounts, set_last_routed_account};
use crate::db::gdrive_files::{
    delete_file_record, delete_folder_tree_records, get_file, list_files,
    list_folders_by_virtual_path, set_file_encryption, upsert_file, UpsertGDriveFile,
};
use crate::error::AppError;
use crate::gdrive::client::{
    delete_drive_file, download_file, ensure_folder, upload_bytes_to_folder, DRIVE_API_BASE,
};
use crate::gdrive::folder_registry::{
    ensure_account_folder_at_base, invalidate_account_folder_cache, resolve_nested_folder_path,
};
use crate::gdrive::oauth::get_valid_access_token;
use crate::gdrive::restore_dispatch::{dispatch_restore_to_bucket, RestoreDispatchOutcome};
use crate::gdrive::restore_service::RestoreToBucketRequest;
use crate::gdrive::router::{pick_account_for_upload, RoutingStrategy};
use crate::gdrive::sync_service::refresh_account_quota_and_root;
use crate::gdrive::sync_worker::{get_sync_status, start_background_sync};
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
    let outcome = start_background_sync(storage).await;
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({
            "mode": "async_job",
            "already_running": outcome.already_running,
            "status": outcome.state.status,
            "started_at": outcome.state.started_at,
        })),
    )
        .into_response())
}

pub async fn get_sync_status_handler() -> Result<Response, AppError> {
    let status = get_sync_status().await;
    Ok((StatusCode::OK, Json(status)).into_response())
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
        resolve_nested_folder_path(Some(&conn), &http, &token, target_acc.id, &root_id, parent_prefix).await?
    };

    let (folder_id, _) = ensure_account_folder_at_base(
        DRIVE_API_BASE,
        &http,
        &token,
        target_acc.id,
        &parent_id,
        folder_name,
    )
    .await?;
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
        resolve_nested_folder_path(Some(&conn), &http, &token, picked.id, &root_id, clean_subdir).await?
    };

    let (upload_data, upload_mime, enc_meta) = if settings.encryption_enabled {
        let (ct, meta) = crate::gdrive::file_crypto::encrypt_bytes_for_gdrive(&storage.gdrive_keys, &data).await?;
        (ct, "application/octet-stream".to_string(), Some(meta))
    } else {
        (data, effective_mime.clone(), None)
    };
    let uploaded =
        upload_bytes_to_folder(&http, &token, &parent_id, &clean_name, &upload_mime, upload_data).await?;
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
            mime_type: &effective_mime,
            is_folder: false,
            size_bytes: uploaded.size_bytes,
            md5_checksum: &uploaded.md5_checksum,
            web_view_link: &uploaded.web_view_link,
            modified_time: &uploaded.modified_time,
        },
    )
    .await?;
    if let Some(em) = enc_meta {
        set_file_encryption(
            &conn,
            picked.id,
            &uploaded.id,
            &em.file_uid,
            &em.wrapped_dek,
            em.key_version,
            em.plain_size_bytes,
        )
        .await?;
    }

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
    if file.is_encrypted {
        storage.gdrive_keys.kek_for_version(file.key_version).await?;
        let ct = resp
            .bytes()
            .await
            .map_err(|e| AppError::Internal(format!("Failed reading encrypted gDrive download: {e}")))?;
        let pt = crate::gdrive::file_crypto::decrypt_bytes_for_gdrive(
            &storage.gdrive_keys,
            &file.file_uid,
            &file.wrapped_dek,
            file.key_version,
            &ct,
        )
        .await?;
        return Ok((
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, file.mime_type),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"{safe_name}\""),
                ),
            ],
            Body::from(pt),
        )
            .into_response());
    }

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
    if file.is_folder {
        delete_folder_tree_records(&conn, file.account_id, file.id, &file.virtual_path).await?;
        invalidate_account_folder_cache(file.account_id).await;
    } else {
        delete_file_record(&conn, file.id).await?;
    }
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

#[derive(Deserialize)]
pub struct DeleteFolderQuery {
    pub prefix: String,
    pub account_id: Option<i64>,
}

/// Deletes all Drive folder instances matching `prefix` across connected accounts (or one account).
pub async fn delete_drive_folder_handler(
    State(storage): State<FileStorage>,
    Query(q): Query<DeleteFolderQuery>,
) -> Result<Response, AppError> {
    let clean = q.prefix.trim_matches('/');
    if clean.is_empty() {
        return Err(AppError::BadRequest("Folder prefix is required".to_string()));
    }
    let conn = storage.gdrive_conn()?;
    let folders = list_folders_by_virtual_path(&conn, clean, q.account_id).await?;
    if folders.is_empty() {
        return Err(AppError::NotFound(format!("Folder '/{clean}' not found")));
    }

    let http = build_http_client();
    let settings = get_settings(&conn, &storage.config).await?;
    let mut touched_accounts = std::collections::HashSet::new();
    for folder in folders {
        let token = get_valid_access_token(&conn, &storage.config, &http, folder.account_id).await?;
        delete_drive_file(&http, &token, &folder.drive_file_id).await?;
        delete_folder_tree_records(&conn, folder.account_id, folder.id, &folder.virtual_path).await?;
        invalidate_account_folder_cache(folder.account_id).await;
        touched_accounts.insert(folder.account_id);
    }
    for acc_id in &touched_accounts {
        let _ = refresh_account_quota_and_root(&conn, &storage.config, &http, *acc_id, &settings.root_folder_name).await;
    }
    Ok((StatusCode::OK, Json(json!({ "success": true, "deleted_accounts": touched_accounts.len() }))).into_response())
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
