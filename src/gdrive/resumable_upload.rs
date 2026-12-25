use crate::admin::federation_handlers::broadcast_federation_event;
use crate::error::{AppError, DbError};
use crate::gdrive::client::DriveItem;
use crate::gdrive::oauth::get_valid_access_token;
use crate::storage::object_stream_ops::open_object_range_stream;
use crate::config::Config;
use libsql::{params, Connection};
use reqwest::header::{CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, LOCATION, RANGE};
use serde::Deserialize;
use serde_json::json;
use std::path::Path;
use std::time::Duration;

const DRIVE_UPLOAD_FILES: &str = "https://www.googleapis.com/upload/drive/v3/files";
/// 16 MiB chunk (exact multiple of Google Drive's 256 KiB upload quantum).
pub const CHUNK_SIZE_BYTES: u64 = 16 * 1024 * 1024;
const CHUNK_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Deserialize)]
struct UploadItemJson {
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
}

/// Parses Google Drive's `Range: bytes=0-<end>` header and returns the inclusive last received byte.
pub fn parse_drive_range_end(header_val: &str) -> Option<u64> {
    let spec = header_val.trim().strip_prefix("bytes=")?;
    let (_, end_str) = spec.split_once('-')?;
    end_str.trim().parse::<u64>().ok()
}

/// Formats `Content-Range` for a chunked upload (`bytes start-end/total`) or status probe (`bytes */total`).
pub fn format_content_range(start: u64, end_inclusive: u64, total: u64) -> String {
    format!("bytes {start}-{end_inclusive}/{total}")
}

pub async fn persist_upload_progress(
    conn: &Connection,
    task_id: i64,
    account_id: Option<i64>,
    session_uri: Option<&str>,
    uploaded_bytes: i64,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE gdrive_sync_queue
         SET resumable_session_uri = ?1,
             uploaded_bytes = ?2,
             target_account_id = COALESCE(?3, target_account_id),
             updated_at = datetime('now')
         WHERE id = ?4",
        params![session_uri, uploaded_bytes, account_id, task_id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

async fn init_resumable_session(
    http: &reqwest::Client,
    token: &str,
    parent_id: &str,
    filename: &str,
    mime_type: &str,
    total_size: u64,
) -> Result<String, AppError> {
    let resp = http
        .post(DRIVE_UPLOAD_FILES)
        .bearer_auth(token)
        .timeout(CHUNK_TIMEOUT)
        .query(&[
            ("uploadType", "resumable"),
            ("fields", "id,name,mimeType,size,md5Checksum,webViewLink,modifiedTime"),
        ])
        .header("X-Upload-Content-Type", mime_type)
        .header("X-Upload-Content-Length", total_size.to_string())
        .json(&json!({ "name": filename, "parents": [parent_id] }))
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Resumable init failed: {e}")))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!("Resumable init error: {body}")));
    }
    resp.headers()
        .get(LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .ok_or_else(|| AppError::Internal("Google Drive missing Location header".to_string()))
}

enum ProbeResult {
    ResumeFrom(u64),
    Completed(DriveItem),
    Expired,
    TransientError(String),
}

async fn probe_session_offset(
    http: &reqwest::Client,
    session_uri: &str,
    parent_id: &str,
    total_size: u64,
) -> ProbeResult {
    let resp = match http
        .put(session_uri)
        .timeout(CHUNK_TIMEOUT)
        .header(CONTENT_LENGTH, "0")
        .header(CONTENT_RANGE, format!("bytes */{total_size}"))
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => return ProbeResult::TransientError(format!("Session probe failed: {e}")),
    };

    let code = resp.status().as_u16();
    if code == 308 {
        let next = resp
            .headers()
            .get(RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(parse_drive_range_end)
            .map(|end| end.saturating_add(1))
            .unwrap_or(0);
        ProbeResult::ResumeFrom(next.min(total_size))
    } else if resp.status().is_success() {
        match parse_upload_json(resp, parent_id).await {
            Ok(item) => ProbeResult::Completed(item),
            Err(e) => ProbeResult::TransientError(e.to_string()),
        }
    } else if matches!(code, 404 | 410) {
        ProbeResult::Expired
    } else {
        let body = resp.text().await.unwrap_or_default();
        ProbeResult::TransientError(format!("Session probe HTTP {code}: {body}"))
    }
}

async fn parse_upload_json(resp: reqwest::Response, parent_id: &str) -> Result<DriveItem, AppError> {
    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!(
            "Google Drive chunk upload error ({status}): {body}"
        )));
    }
    let f: UploadItemJson = resp
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("Invalid upload response JSON: {e}")))?;
    Ok(DriveItem {
        id: f.id,
        name: f.name,
        mime_type: f.mime_type.unwrap_or_else(|| "application/octet-stream".to_string()),
        is_folder: false,
        size_bytes: f.size.and_then(|s| s.parse::<i64>().ok()).unwrap_or(0),
        md5_checksum: f.md5_checksum.unwrap_or_default(),
        web_view_link: f.web_view_link.unwrap_or_default(),
        modified_time: f.modified_time.unwrap_or_default(),
        parent_id: parent_id.to_string(),
    })
}

/// Uploads a local file path to Google Drive in resilient 16 MiB `Content-Range` chunks with DB session recovery.
#[allow(clippy::too_many_arguments)]
pub async fn upload_file_chunked_resumable(
    conn: &Connection,
    cfg: &Config,
    http: &reqwest::Client,
    task_id: i64,
    share_id: Option<i64>,
    account_id: i64,
    parent_id: &str,
    filename: &str,
    mime_type: &str,
    file_path: &Path,
    total_size: u64,
    existing_session_uri: Option<&str>,
) -> Result<DriveItem, AppError> {
    let mut session_uri: Option<String> = None;
    let mut offset: u64 = 0;

    if let Some(prev_uri) = existing_session_uri.filter(|s| !s.is_empty()) {
        match probe_session_offset(http, prev_uri, parent_id, total_size).await {
            ProbeResult::Completed(item) => {
                let _ = persist_upload_progress(conn, task_id, Some(account_id), None, total_size as i64).await;
                return Ok(item);
            }
            ProbeResult::ResumeFrom(next_off) => {
                session_uri = Some(prev_uri.to_string());
                offset = next_off;
            }
            ProbeResult::Expired => {
                let _ = persist_upload_progress(conn, task_id, Some(account_id), None, 0).await;
            }
            ProbeResult::TransientError(msg) => {
                return Err(AppError::Internal(msg));
            }
        }
    }

    let mut uri = match session_uri {
        Some(u) => u,
        None => {
            let token = get_valid_access_token(conn, cfg, http, account_id).await?;
            let u = init_resumable_session(http, &token, parent_id, filename, mime_type, total_size).await?;
            let _ = persist_upload_progress(conn, task_id, Some(account_id), Some(&u), 0).await;
            u
        }
    };

    if total_size == 0 {
        let resp = http
            .put(&uri)
            .timeout(CHUNK_TIMEOUT)
            .header(CONTENT_LENGTH, "0")
            .header(CONTENT_TYPE, mime_type)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("Google Drive empty upload failed: {e}")))?;
        let item = parse_upload_json(resp, parent_id).await?;
        let _ = persist_upload_progress(conn, task_id, Some(account_id), None, 0).await;
        return Ok(item);
    }

    let mut restarted_after_expiry = false;
    let mut chunk_retries: u32 = 0;

    while offset < total_size {
        let end = (offset + CHUNK_SIZE_BYTES).min(total_size) - 1;
        let chunk_len = (end - offset) + 1;
        let stream = open_object_range_stream(file_path.to_path_buf(), offset, chunk_len);
        let resp = match http
            .put(&uri)
            .timeout(CHUNK_TIMEOUT)
            .header(CONTENT_LENGTH, chunk_len.to_string())
            .header(CONTENT_TYPE, mime_type)
            .header(CONTENT_RANGE, format_content_range(offset, end, total_size))
            .body(reqwest::Body::wrap_stream(stream))
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) if chunk_retries < 2 => {
                let _ = e;
                chunk_retries += 1;
                tokio::time::sleep(Duration::from_secs(2_u64.pow(chunk_retries))).await;
                continue;
            }
            Err(e) => return Err(AppError::Internal(format!("Google Drive chunk upload failed: {e}"))),
        };

        let status = resp.status().as_u16();
        if status == 308 {
            chunk_retries = 0;
            offset = resp
                .headers()
                .get(RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_drive_range_end)
                .map(|last| last.saturating_add(1))
                .unwrap_or(end + 1);
            let _ = persist_upload_progress(conn, task_id, Some(account_id), Some(&uri), offset as i64).await;
            broadcast_federation_event(
                "gdrive_queue_updated",
                json!({ "task_id": task_id, "share_id": share_id, "status": "syncing", "uploaded_bytes": offset }),
            );
            continue;
        }
        if matches!(status, 429 | 500 | 502 | 503 | 504) && chunk_retries < 2 {
            chunk_retries += 1;
            tokio::time::sleep(Duration::from_secs(2_u64.pow(chunk_retries))).await;
            continue;
        }
        if matches!(status, 404 | 410) {
            let _ = persist_upload_progress(conn, task_id, Some(account_id), None, 0).await;
            if !restarted_after_expiry {
                restarted_after_expiry = true;
                offset = 0;
                chunk_retries = 0;
                let token = get_valid_access_token(conn, cfg, http, account_id).await?;
                uri = init_resumable_session(http, &token, parent_id, filename, mime_type, total_size).await?;
                let _ = persist_upload_progress(conn, task_id, Some(account_id), Some(&uri), 0).await;
                continue;
            }
            return Err(AppError::Internal(format!("Google Drive resumable session expired ({status})")));
        }
        let item = parse_upload_json(resp, parent_id).await?;
        let _ = persist_upload_progress(conn, task_id, Some(account_id), None, total_size as i64).await;
        return Ok(item);
    }

    Err(AppError::Internal("Resumable upload ended without completion metadata".to_string()))
}

#[cfg(test)]
mod tests {
    use super::{format_content_range, parse_drive_range_end, persist_upload_progress, CHUNK_SIZE_BYTES};
    use crate::db::gdrive_shares::{claim_pending_tasks, enqueue_task};
    use crate::db::Database;

    #[test]
    fn parses_drive_308_range_header_and_formats_content_range() {
        assert_eq!(parse_drive_range_end("bytes=0-16777215"), Some(16_777_215));
        assert_eq!(parse_drive_range_end("bytes=0-0"), Some(0));
        assert_eq!(parse_drive_range_end("invalid"), None);
        assert_eq!(
            format_content_range(0, CHUNK_SIZE_BYTES - 1, 50_000_000),
            "bytes 0-16777215/50000000"
        );
    }

    #[tokio::test]
    async fn gdrive_queue_persists_resumable_session_and_uploaded_bytes() {
        let tmp = std::env::temp_dir().join(format!("grav_up_res_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let db = Database::open_gdrive(tmp.join("gdrive.db").to_str().unwrap()).await.unwrap();
        let conn = db.conn().unwrap();

        let id = enqueue_task(&conn, None, "b", "huge.iso", "", "huge.iso", "upload", 5_000_000_000, "h", None).await.unwrap();
        persist_upload_progress(&conn, id, Some(42), Some("https://upload.example/sess1"), 33_554_432).await.unwrap();
        let rows = claim_pending_tasks(&conn, 5).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].target_account_id, Some(42));
        assert_eq!(rows[0].resumable_session_uri.as_deref(), Some("https://upload.example/sess1"));
        assert_eq!(rows[0].uploaded_bytes, 33_554_432);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
