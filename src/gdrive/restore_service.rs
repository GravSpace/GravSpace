use crate::db;
use crate::db::gdrive_files::{get_file, list_files_under_prefix, GDriveFileRecord};
use crate::error::AppError;
use crate::gdrive::client::download_file;
use crate::gdrive::oauth::get_valid_access_token;
use crate::storage::FileStorage;
use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct RestoreToBucketRequest {
    pub file_id: Option<i64>,
    #[serde(default)]
    pub source_prefix: Option<String>,
    pub target_bucket: String,
    #[serde(default)]
    pub target_prefix: String,
    pub account_id: Option<i64>,
    #[serde(default = "default_true")]
    pub overwrite: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RestoreToBucketSummary {
    pub target_bucket: String,
    pub restored: usize,
    pub skipped: usize,
    pub failed: usize,
    pub restored_bytes: i64,
    pub errors: Vec<String>,
}

/// Maps a gDrive file or recursive folder entry to the destination S3 object key inside `target_bucket`.
pub fn map_restore_target_key(
    target_prefix: &str,
    source_prefix: &str,
    virtual_path: &str,
    file_name: &str,
    is_single_file: bool,
) -> String {
    let dst_pfx = target_prefix.trim_matches('/');
    let rel = if is_single_file {
        file_name.trim_matches('/')
    } else {
        let src_pfx = source_prefix.trim_matches('/');
        if src_pfx.is_empty() {
            virtual_path.trim_matches('/')
        } else {
            let with_slash = format!("{src_pfx}/");
            virtual_path
                .trim_matches('/')
                .strip_prefix(&with_slash)
                .unwrap_or(virtual_path.trim_matches('/'))
                .trim_start_matches('/')
        }
    };

    match (dst_pfx.is_empty(), rel.is_empty()) {
        (true, true) => String::new(),
        (false, true) => dst_pfx.to_string(),
        (true, false) => rel.to_string(),
        (false, false) => format!("{dst_pfx}/{rel}"),
    }
}

/// Streams selected files or recursive folders from connected Google Drive accounts into a GravSpace S3 bucket.
pub async fn restore_gdrive_to_bucket(
    storage: &FileStorage,
    http: &reqwest::Client,
    req: &RestoreToBucketRequest,
) -> Result<RestoreToBucketSummary, AppError> {
    let target_bucket = req.target_bucket.trim();
    if target_bucket.is_empty() {
        return Err(AppError::BadRequest("target_bucket is required".to_string()));
    }

    let meta_conn = storage.conn()?;
    if db::buckets::get_bucket(&meta_conn, target_bucket)
        .await?
        .is_none()
    {
        return Err(AppError::NotFound(format!(
            "Target bucket '{target_bucket}' not found"
        )));
    }

    let g_conn = storage.gdrive_conn()?;
    let (source_prefix, candidates, is_single_file): (String, Vec<GDriveFileRecord>, bool) =
        if let Some(fid) = req.file_id {
            let entry = get_file(&g_conn, fid)
                .await?
                .ok_or_else(|| AppError::NotFound(format!("gDrive file #{fid} not found")))?;
            if entry.is_folder {
                let items =
                    list_files_under_prefix(&g_conn, &entry.virtual_path, req.account_id).await?;
                (entry.virtual_path, items, false)
            } else {
                (String::new(), vec![entry], true)
            }
        } else if let Some(ref pfx) = req.source_prefix {
            let clean = pfx.trim_matches('/').to_string();
            let items = list_files_under_prefix(&g_conn, &clean, req.account_id).await?;
            (clean, items, false)
        } else {
            return Err(AppError::BadRequest(
                "Either file_id or source_prefix is required".to_string(),
            ));
        };

    let mut summary = RestoreToBucketSummary {
        target_bucket: target_bucket.to_string(),
        restored: 0,
        skipped: 0,
        failed: 0,
        restored_bytes: 0,
        errors: Vec::new(),
    };

    for item in candidates {
        if item.mime_type.starts_with("application/vnd.google-apps.") {
            summary.skipped += 1;
            summary.errors.push(format!(
                "Skipped Google Workspace doc '{}' ({})",
                item.virtual_path, item.mime_type
            ));
            continue;
        }

        let target_key = map_restore_target_key(
            &req.target_prefix,
            &source_prefix,
            &item.virtual_path,
            &item.name,
            is_single_file,
        );
        if target_key.is_empty() {
            summary.skipped += 1;
            continue;
        }

        if !req.overwrite
            && db::objects::get_object(&meta_conn, target_bucket, &target_key, "")
                .await?
                .is_some()
        {
            summary.skipped += 1;
            continue;
        }

        let res = async {
            let token =
                get_valid_access_token(&g_conn, &storage.config, http, item.account_id).await?;
            let resp = download_file(http, &token, &item.drive_file_id).await?;
            if item.is_encrypted {
                let ct = resp
                    .bytes()
                    .await
                    .map_err(|e| AppError::Internal(format!("Encrypted restore read failed: {e}")))?;
                let pt = crate::gdrive::file_crypto::decrypt_bytes_for_gdrive(
                    &storage.gdrive_keys,
                    &item.file_uid,
                    &item.wrapped_dek,
                    item.key_version,
                    &ct,
                )
                .await?;
                storage
                    .put_object(target_bucket, &target_key, pt, Some(item.mime_type.as_str()))
                    .await
                    .map(|_| ())
            } else {
                storage
                    .put_object_stream_with_options(
                        target_bucket,
                        &target_key,
                        resp.bytes_stream(),
                        None,
                        true,
                    )
                    .await
                    .map(|_| ())
            }
        }
        .await;

        match res {
            Ok(_) => {
                summary.restored += 1;
                summary.restored_bytes += item.size_bytes.max(0);
            }
            Err(err) => {
                summary.failed += 1;
                summary
                    .errors
                    .push(format!("{}: {err}", item.virtual_path));
            }
        }
    }

    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::AuditLogger;
    use crate::auth::jwt::create_jwt;
    use crate::cache::memory::MemoryCache;
    use crate::config::Config;
    use crate::db::gdrive_files::{upsert_file, UpsertGDriveFile};
    use crate::db::Database;
    use crate::vault::crypto::encrypt_secret;
    use axum::body::Body;
    use axum::http::{header, Request as HttpRequest, StatusCode};
    use http_body_util::BodyExt;
    use std::sync::Arc;
    use tower::ServiceExt;

    #[test]
    fn map_restore_target_key_handles_single_file_and_recursive_folders() {
        assert_eq!(
            map_restore_target_key("restored/drive", "", "photos/2026/a.jpg", "a.jpg", true),
            "restored/drive/a.jpg"
        );
        assert_eq!(
            map_restore_target_key(
                "imported",
                "photos",
                "photos/2026/a.jpg",
                "a.jpg",
                false
            ),
            "imported/2026/a.jpg"
        );
        assert_eq!(
            map_restore_target_key("", "", "docs/readme.md", "readme.md", false),
            "docs/readme.md"
        );
    }

    #[tokio::test]
    async fn restore_to_bucket_skips_native_google_docs_and_existing_objects_when_overwrite_false() {
        let tmp = std::env::temp_dir().join(format!("grav_restore_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();

        let turso = Database::open_turso(tmp.join("turso.db").to_str().unwrap())
            .await
            .unwrap();
        let vault = Database::open_vault(tmp.join("vault.db").to_str().unwrap())
            .await
            .unwrap();
        let fed = Database::open_federation(tmp.join("fed.db").to_str().unwrap())
            .await
            .unwrap();
        let gdrive = Database::open_gdrive(tmp.join("gdrive.db").to_str().unwrap())
            .await
            .unwrap();

        let mut cfg = Config::load();
        cfg.redis_url = None;
        let cfg = Arc::new(cfg);
        let audit = Arc::new(AuditLogger::new(tmp.join("audit.log"), turso.clone()));
        let storage = FileStorage::new(
            tmp.join("data"),
            turso,
            vault,
            fed,
            Arc::new(MemoryCache::default()),
            cfg.clone(),
            Some(audit.clone()),
        )
        .with_gdrive_db(gdrive.clone());

        storage.create_bucket("restored-bucket").await.unwrap();
        storage
            .put_object(
                "restored-bucket",
                "recovered/existing.bin",
                b"existing".to_vec(),
                Some("application/octet-stream"),
            )
            .await
            .unwrap();

        {
            let g_conn = gdrive.conn().unwrap();
            let enc_a = encrypt_secret(b"ya29.tok").unwrap();
            let enc_r = encrypt_secret(b"1//ref").unwrap();
            let acc_id = crate::db::gdrive_accounts::upsert_account(
                &g_conn,
                &crate::db::gdrive_accounts::UpsertGDriveAccount {
                    email: "restore@gmail.com",
                    display_name: "Restore Acct",
                    avatar_url: "",
                    access_token_enc: &enc_a,
                    refresh_token_enc: &enc_r,
                    token_expires_at: 9_999_999_999,
                    root_folder_id: "root_1",
                    quota_limit_bytes: 15_000_000_000,
                    quota_usage_bytes: 1_000_000,
                    quota_drive_bytes: 1_000_000,
                    quota_trash_bytes: 0,
                },
            )
            .await
            .unwrap();

            upsert_file(
                &g_conn,
                &UpsertGDriveFile {
                    account_id: acc_id,
                    drive_file_id: "df_doc",
                    parent_drive_id: "root_1",
                    virtual_path: "archive/spec-doc",
                    name: "spec-doc",
                    mime_type: "application/vnd.google-apps.document",
                    is_folder: false,
                    size_bytes: 0,
                    md5_checksum: "",
                    web_view_link: "",
                    modified_time: "",
                },
            )
            .await
            .unwrap();
            upsert_file(
                &g_conn,
                &UpsertGDriveFile {
                    account_id: acc_id,
                    drive_file_id: "df_existing",
                    parent_drive_id: "root_1",
                    virtual_path: "archive/existing.bin",
                    name: "existing.bin",
                    mime_type: "application/octet-stream",
                    is_folder: false,
                    size_bytes: 8,
                    md5_checksum: "abc",
                    web_view_link: "",
                    modified_time: "",
                },
            )
            .await
            .unwrap();
        }

        let app = crate::admin::routes::admin_router(storage.clone(), cfg.clone(), audit);
        let admin_jwt = create_jwt("admin", &cfg.jwt_secret).unwrap();

        let res = app
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/admin/gdrive/restore")
                    .header(header::AUTHORIZATION, format!("Bearer {admin_jwt}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"source_prefix":"archive","target_bucket":"restored-bucket","target_prefix":"recovered","overwrite":false}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::ACCEPTED);
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let parsed: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(parsed["mode"], "async_job");
        assert_eq!(parsed["job"]["skipped_files"], 1);
        assert_eq!(parsed["job"]["total_files"], 1);

        let job_id = parsed["job"]["id"].as_i64().unwrap();
        let g_conn = gdrive.conn().unwrap();
        let claimed = crate::db::gdrive_restore_state::claim_pending_restore_items(&g_conn, 5)
            .await
            .unwrap();
        assert_eq!(claimed.len(), 1);
        crate::gdrive::restore_worker::process_single_item(
            storage,
            reqwest::Client::new(),
            claimed.into_iter().next().unwrap(),
        )
        .await;
        let done_job = crate::db::gdrive_restore_jobs::get_restore_job(&g_conn, job_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(done_job.skipped_files, 2);
        assert_eq!(done_job.restored_files, 0);
        assert_eq!(done_job.failed_files, 0);
        assert_eq!(done_job.status, "completed");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
