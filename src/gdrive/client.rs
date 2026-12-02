use crate::error::AppError;
use bytes::Bytes;
use reqwest::header::{AUTHORIZATION, CONTENT_LENGTH, CONTENT_TYPE, LOCATION};
use serde::Deserialize;
use std::path::Path;
use tokio::io::AsyncReadExt;

const DRIVE_API_BASE: &str = "https://www.googleapis.com/drive/v3";
const DRIVE_UPLOAD_BASE: &str = "https://www.googleapis.com/upload/drive/v3";
const FOLDER_MIME: &str = "application/vnd.google-apps.folder";
const MULTIPART_THRESHOLD: u64 = 5 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct DriveAbout {
    pub email: String,
    pub display_name: String,
    pub avatar_url: String,
    pub quota_limit_bytes: i64,
    pub quota_usage_bytes: i64,
    pub quota_drive_bytes: i64,
    pub quota_trash_bytes: i64,
}

#[derive(Debug, Clone)]
pub struct DriveItem {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    pub is_folder: bool,
    pub size_bytes: i64,
    pub md5_checksum: String,
    pub web_view_link: String,
    pub modified_time: String,
    pub parent_id: String,
}

#[derive(Deserialize)]
struct AboutApiResp {
    user: Option<AboutUser>,
    #[serde(rename = "storageQuota")]
    storage_quota: Option<AboutQuota>,
}

#[derive(Deserialize)]
struct AboutUser {
    #[serde(rename = "emailAddress")]
    email_address: Option<String>,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    #[serde(rename = "photoLink")]
    photo_link: Option<String>,
}

#[derive(Deserialize)]
struct AboutQuota {
    limit: Option<String>,
    usage: Option<String>,
    #[serde(rename = "usageInDrive")]
    usage_in_drive: Option<String>,
    #[serde(rename = "usageInDriveTrash")]
    usage_in_drive_trash: Option<String>,
}

#[derive(Deserialize)]
struct FileListResp {
    files: Option<Vec<DriveFileApi>>,
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct DriveFileApi {
    id: String,
    name: String,
    #[serde(rename = "mimeType")]
    mime_type: Option<String>,
    size: Option<String>,
    #[serde(rename = "md5Checksum")]
    md5_checksum: Option<String>,
    #[serde(rename = "webViewLink")]
    web_view_link: Option<String>,
    #[serde(rename = "modifiedTime")]
    modified_time: Option<String>,
    parents: Option<Vec<String>>,
}

fn parse_i64(val: Option<String>) -> i64 {
    val.and_then(|s| s.parse::<i64>().ok()).unwrap_or(0)
}

fn escape_query_literal(val: &str) -> String {
    val.replace('\\', "\\\\").replace('\'', "\\'")
}

pub async fn fetch_about(http: &reqwest::Client, token: &str) -> Result<DriveAbout, AppError> {
    let resp = http
        .get(format!("{DRIVE_API_BASE}/about"))
        .bearer_auth(token)
        .query(&[(
            "fields",
            "user(emailAddress,displayName,photoLink),storageQuota(limit,usage,usageInDrive,usageInDriveTrash)",
        )])
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Google Drive /about request failed: {e}")))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::BadRequest(format!(
            "Google Drive /about failed: {body}"
        )));
    }

    let parsed: AboutApiResp = resp
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("Failed parsing /about response: {e}")))?;
    let user = parsed.user.unwrap_or(AboutUser {
        email_address: None,
        display_name: None,
        photo_link: None,
    });
    let quota = parsed.storage_quota.unwrap_or(AboutQuota {
        limit: None,
        usage: None,
        usage_in_drive: None,
        usage_in_drive_trash: None,
    });

    Ok(DriveAbout {
        email: user.email_address.unwrap_or_default(),
        display_name: user.display_name.unwrap_or_default(),
        avatar_url: user.photo_link.unwrap_or_default(),
        quota_limit_bytes: parse_i64(quota.limit),
        quota_usage_bytes: parse_i64(quota.usage),
        quota_drive_bytes: parse_i64(quota.usage_in_drive),
        quota_trash_bytes: parse_i64(quota.usage_in_drive_trash),
    })
}

pub async fn ensure_folder(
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
        .get(format!("{DRIVE_API_BASE}/files"))
        .bearer_auth(token)
        .query(&[("q", q.as_str()), ("fields", "files(id,name)"), ("pageSize", "1")])
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Google Drive folder lookup failed: {e}")))?;

    if list_resp.status().is_success() {
        if let Ok(body) = list_resp.json::<FileListResp>().await {
            if let Some(first) = body.files.and_then(|mut v| v.drain(..).next()) {
                return Ok(first.id);
            }
        }
    }

    let create_resp = http
        .post(format!("{DRIVE_API_BASE}/files"))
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

    #[derive(Deserialize)]
    struct CreatedId {
        id: String,
    }
    let created: CreatedId = create_resp
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("Failed parsing created folder id: {e}")))?;
    Ok(created.id)
}

pub async fn ensure_nested_folder_path(
    http: &reqwest::Client,
    token: &str,
    root_folder_id: &str,
    subdir_path: &str,
) -> Result<String, AppError> {
    let mut current = root_folder_id.to_string();
    for seg in subdir_path
        .split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        current = ensure_folder(http, token, &current, seg).await?;
    }
    Ok(current)
}

pub async fn walk_folder_tree(
    http: &reqwest::Client,
    token: &str,
    root_folder_id: &str,
) -> Result<Vec<(DriveItem, String)>, AppError> {
    let mut results = Vec::new();
    let mut queue = vec![(root_folder_id.to_string(), String::new())];

    while let Some((folder_id, prefix)) = queue.pop() {
        let mut page_token: Option<String> = None;
        loop {
            let escaped_parent = escape_query_literal(&folder_id);
            let q = format!("'{escaped_parent}' in parents and trashed = false");
            let mut req = http
                .get(format!("{DRIVE_API_BASE}/files"))
                .bearer_auth(token)
                .query(&[
                    ("q", q.as_str()),
                    (
                        "fields",
                        "nextPageToken,files(id,name,mimeType,size,md5Checksum,webViewLink,modifiedTime,parents)",
                    ),
                    ("pageSize", "200"),
                ]);
            if let Some(ref pt) = page_token {
                req = req.query(&[("pageToken", pt.as_str())]);
            }

            let resp = req
                .send()
                .await
                .map_err(|e| AppError::Internal(format!("Google Drive list failed: {e}")))?;
            if !resp.status().is_success() {
                let body = resp.text().await.unwrap_or_default();
                return Err(AppError::Internal(format!("Google Drive list error: {body}")));
            }
            let parsed: FileListResp = resp
                .json()
                .await
                .map_err(|e| AppError::Internal(format!("Invalid Drive file list JSON: {e}")))?;

            for f in parsed.files.unwrap_or_default() {
                let mime = f.mime_type.unwrap_or_else(|| "application/octet-stream".to_string());
                let is_folder = mime == FOLDER_MIME;
                let vpath = if prefix.is_empty() {
                    f.name.clone()
                } else {
                    format!("{prefix}/{}", f.name)
                };
                let item = DriveItem {
                    id: f.id.clone(),
                    name: f.name,
                    mime_type: mime,
                    is_folder,
                    size_bytes: parse_i64(f.size),
                    md5_checksum: f.md5_checksum.unwrap_or_default(),
                    web_view_link: f.web_view_link.unwrap_or_default(),
                    modified_time: f.modified_time.unwrap_or_default(),
                    parent_id: f.parents.and_then(|mut p| p.drain(..).next()).unwrap_or_else(|| folder_id.clone()),
                };
                if is_folder {
                    queue.push((f.id, vpath.clone()));
                }
                results.push((item, vpath));
            }

            match parsed.next_page_token {
                Some(pt) if !pt.is_empty() => page_token = Some(pt),
                _ => break,
            }
        }
    }

    Ok(results)
}

pub async fn upload_bytes_to_folder(
    http: &reqwest::Client,
    token: &str,
    parent_id: &str,
    filename: &str,
    mime_type: &str,
    data: Vec<u8>,
) -> Result<DriveItem, AppError> {
    if (data.len() as u64) <= MULTIPART_THRESHOLD {
        let boundary = format!("grav_boundary_{}", uuid::Uuid::new_v4().simple());
        let meta = serde_json::json!({ "name": filename, "parents": [parent_id] }).to_string();

        let mut body = Vec::with_capacity(meta.len() + data.len() + 256);
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n")
                .as_bytes(),
        );
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Type: {mime_type}\r\n\r\n").as_bytes(),
        );
        body.extend_from_slice(&data);
        body.extend_from_slice(format!("\r\n--{boundary}--").as_bytes());

        let resp = http
            .post(format!("{DRIVE_UPLOAD_BASE}/files"))
            .bearer_auth(token)
            .query(&[
                ("uploadType", "multipart"),
                ("fields", "id,name,mimeType,size,md5Checksum,webViewLink,modifiedTime,parents"),
            ])
            .header(CONTENT_TYPE, format!("multipart/related; boundary={boundary}"))
            .body(body)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("Google Drive multipart upload failed: {e}")))?;

        return parse_uploaded_item(resp, parent_id).await;
    }

    let len = data.len() as u64;
    let session_url = start_resumable_session(http, token, parent_id, filename, mime_type, len).await?;
    let resp = http
        .put(session_url)
        .header(CONTENT_LENGTH, len.to_string())
        .header(CONTENT_TYPE, mime_type)
        .body(data)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Google Drive resumable upload failed: {e}")))?;
    parse_uploaded_item(resp, parent_id).await
}

pub async fn upload_file_path_to_folder(
    http: &reqwest::Client,
    token: &str,
    parent_id: &str,
    filename: &str,
    mime_type: &str,
    file_path: &Path,
) -> Result<DriveItem, AppError> {
    let meta = tokio::fs::metadata(file_path)
        .await
        .map_err(|e| AppError::Internal(format!("Failed reading object file metadata: {e}")))?;
    let total_size = meta.len();

    if total_size <= MULTIPART_THRESHOLD {
        let bytes = tokio::fs::read(file_path)
            .await
            .map_err(|e| AppError::Internal(format!("Failed reading object file: {e}")))?;
        return upload_bytes_to_folder(http, token, parent_id, filename, mime_type, bytes).await;
    }

    let session_url =
        start_resumable_session(http, token, parent_id, filename, mime_type, total_size).await?;

    let mut file = tokio::fs::File::open(file_path)
        .await
        .map_err(|e| AppError::Internal(format!("Failed opening object file: {e}")))?;
    let stream = async_stream::stream! {
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match file.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => yield Ok::<Bytes, std::io::Error>(Bytes::copy_from_slice(&buf[..n])),
                Err(e) => {
                    yield Err(e);
                    break;
                }
            }
        }
    };

    let resp = http
        .put(session_url)
        .header(CONTENT_LENGTH, total_size.to_string())
        .header(CONTENT_TYPE, mime_type)
        .body(reqwest::Body::wrap_stream(stream))
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Google Drive streaming upload failed: {e}")))?;
    parse_uploaded_item(resp, parent_id).await
}

async fn start_resumable_session(
    http: &reqwest::Client,
    token: &str,
    parent_id: &str,
    filename: &str,
    mime_type: &str,
    total_size: u64,
) -> Result<String, AppError> {
    let resp = http
        .post(format!("{DRIVE_UPLOAD_BASE}/files"))
        .bearer_auth(token)
        .query(&[
            ("uploadType", "resumable"),
            ("fields", "id,name,mimeType,size,md5Checksum,webViewLink,modifiedTime,parents"),
        ])
        .header("X-Upload-Content-Type", mime_type)
        .header("X-Upload-Content-Length", total_size.to_string())
        .json(&serde_json::json!({ "name": filename, "parents": [parent_id] }))
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Failed starting resumable session: {e}")))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!("Resumable init error: {body}")));
    }

    resp.headers()
        .get(LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .ok_or_else(|| AppError::Internal("Google Drive missing upload Location header".to_string()))
}

async fn parse_uploaded_item(resp: reqwest::Response, parent_id: &str) -> Result<DriveItem, AppError> {
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!("Google Drive upload error: {body}")));
    }
    let f: DriveFileApi = resp
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("Invalid upload response JSON: {e}")))?;
    Ok(DriveItem {
        id: f.id,
        name: f.name,
        mime_type: f.mime_type.unwrap_or_else(|| "application/octet-stream".to_string()),
        is_folder: false,
        size_bytes: parse_i64(f.size),
        md5_checksum: f.md5_checksum.unwrap_or_default(),
        web_view_link: f.web_view_link.unwrap_or_default(),
        modified_time: f.modified_time.unwrap_or_default(),
        parent_id: parent_id.to_string(),
    })
}

pub async fn download_file(
    http: &reqwest::Client,
    token: &str,
    file_id: &str,
) -> Result<reqwest::Response, AppError> {
    let resp = http
        .get(format!("{DRIVE_API_BASE}/files/{file_id}"))
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .query(&[("alt", "media")])
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Google Drive download failed: {e}")))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::BadRequest(format!(
            "Google Drive download failed ({status}): {body}"
        )));
    }
    Ok(resp)
}

pub async fn delete_drive_file(
    http: &reqwest::Client,
    token: &str,
    file_id: &str,
) -> Result<(), AppError> {
    let resp = http
        .delete(format!("{DRIVE_API_BASE}/files/{file_id}"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Google Drive delete failed: {e}")))?;

    if !resp.status().is_success() && resp.status().as_u16() != 404 {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::BadRequest(format!(
            "Google Drive delete failed: {body}"
        )));
    }
    Ok(())
}
