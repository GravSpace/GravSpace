use crate::db::gdrive_files::{upsert_file, UpsertGDriveFile};
use crate::error::AppError;
use crate::gdrive::client::DRIVE_API_BASE;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use tokio::sync::Mutex;
use turso::Connection;

const FOLDER_MIME: &str = "application/vnd.google-apps.folder";

type FolderLockMap = Mutex<HashMap<(String, String), Arc<Mutex<()>>>>;
type FolderIdCache = Mutex<HashMap<(i64, String, String), String>>;

static FOLDER_LOCKS: OnceLock<FolderLockMap> = OnceLock::new();
static FOLDER_CACHE: OnceLock<FolderIdCache> = OnceLock::new();

fn lock_map() -> &'static FolderLockMap {
    FOLDER_LOCKS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cache_map() -> &'static FolderIdCache {
    FOLDER_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Returns the per-`(parent_id, folder_name)` async mutex so concurrent tasks cannot race on folder creation.
pub async fn acquire_folder_lock(parent_id: &str, folder_name: &str) -> Arc<Mutex<()>> {
    let key = (parent_id.to_string(), folder_name.to_string());
    let mut map = lock_map().lock().await;
    map.entry(key)
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

pub async fn invalidate_account_folder_cache(account_id: i64) {
    let mut cache = cache_map().lock().await;
    cache.retain(|(aid, _, _), _| *aid != account_id);
}

pub async fn invalidate_folder_id(folder_id: &str) {
    let mut cache = cache_map().lock().await;
    cache.retain(|(_, parent, _), val| parent != folder_id && val != folder_id);
}

#[derive(Deserialize)]
struct FolderListResp {
    files: Option<Vec<FolderMeta>>,
}

#[derive(Deserialize)]
struct FolderMeta {
    id: String,
}

#[derive(Deserialize)]
struct CreatedFolderId {
    id: String,
}

fn escape_query_literal(val: &str) -> String {
    val.replace('\\', "\\\\").replace('\'', "\\'")
}

/// Serialized lookup-or-create for a single Google Drive folder under `parent_id`.
pub async fn ensure_folder_at_base(
    api_base: &str,
    http: &reqwest::Client,
    token: &str,
    parent_id: &str,
    folder_name: &str,
) -> Result<String, AppError> {
    let lock = acquire_folder_lock(parent_id, folder_name).await;
    let _guard = lock.lock().await;
    ensure_folder_unlocked(api_base, http, token, parent_id, folder_name).await
}

async fn ensure_folder_unlocked(
    api_base: &str,
    http: &reqwest::Client,
    token: &str,
    parent_id: &str,
    folder_name: &str,
) -> Result<String, AppError> {
    let escaped_name = escape_query_literal(folder_name);
    let escaped_parent = escape_query_literal(parent_id);
    let q = format!(
        "name = '{escaped_name}' and '{escaped_parent}' in parents and mimeType = '{FOLDER_MIME}' and trashed = false"
    );

    let list_resp = http
        .get(format!("{api_base}/files"))
        .bearer_auth(token)
        .query(&[
            ("q", q.as_str()),
            ("fields", "files(id,name)"),
            ("orderBy", "createdTime asc"),
            ("pageSize", "10"),
        ])
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Google Drive folder lookup failed: {e}")))?;

    if list_resp.status().is_success() {
        if let Ok(body) = list_resp.json::<FolderListResp>().await {
            if let Some(first) = body.files.and_then(|mut v| v.drain(..).next()) {
                return Ok(first.id);
            }
        }
    }

    let create_resp = http
        .post(format!("{api_base}/files"))
        .bearer_auth(token)
        .query(&[("fields", "id")])
        .json(&serde_json::json!({
            "name": folder_name,
            "mimeType": FOLDER_MIME,
            "parents": [parent_id]
        }))
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Google Drive folder create failed: {e}")))?;

    if !create_resp.status().is_success() {
        let body = create_resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!(
            "Google Drive failed creating folder '{folder_name}': {body}"
        )));
    }

    let created: CreatedFolderId = create_resp
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("Failed parsing created folder id: {e}")))?;
    Ok(created.id)
}

/// Account-scoped serialized + cached folder lookup/create. Returns `(folder_id, fetched_from_api)`.
pub async fn ensure_account_folder_at_base(
    api_base: &str,
    http: &reqwest::Client,
    token: &str,
    account_id: i64,
    parent_id: &str,
    folder_name: &str,
) -> Result<(String, bool), AppError> {
    let lock = acquire_folder_lock(parent_id, folder_name).await;
    let _guard = lock.lock().await;

    let key = (account_id, parent_id.to_string(), folder_name.to_string());
    if let Some(cached) = cache_map().lock().await.get(&key).cloned() {
        return Ok((cached, false));
    }

    let folder_id = ensure_folder_unlocked(api_base, http, token, parent_id, folder_name).await?;
    cache_map().lock().await.insert(key, folder_id.clone());
    Ok((folder_id, true))
}

/// Resolves and caches every intermediate folder segment under `root_id`, indexing newly resolved folders.
pub async fn resolve_nested_folder_path(
    conn: Option<&Connection>,
    http: &reqwest::Client,
    token: &str,
    account_id: i64,
    root_id: &str,
    subdir_path: &str,
) -> Result<String, AppError> {
    let mut current = root_id.to_string();
    let mut vpath = String::new();
    for seg in subdir_path.split('/').map(str::trim).filter(|s| !s.is_empty()) {
        vpath = if vpath.is_empty() {
            seg.to_string()
        } else {
            format!("{vpath}/{seg}")
        };
        let (folder_id, from_api) = ensure_account_folder_at_base(
            DRIVE_API_BASE,
            http,
            token,
            account_id,
            &current,
            seg,
        )
        .await?;
        if from_api {
            if let Some(c) = conn {
                let _ = upsert_file(
                    c,
                    &UpsertGDriveFile {
                        account_id,
                        drive_file_id: &folder_id,
                        parent_drive_id: &current,
                        virtual_path: &vpath,
                        name: seg,
                        mime_type: FOLDER_MIME,
                        is_folder: true,
                        size_bytes: 0,
                        md5_checksum: "",
                        web_view_link: "",
                        modified_time: "",
                    },
                )
                .await;
            }
        }
        current = folder_id;
    }
    Ok(current)
}
