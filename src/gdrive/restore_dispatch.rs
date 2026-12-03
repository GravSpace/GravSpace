use crate::admin::federation_handlers::broadcast_federation_event;
use crate::db;
use crate::db::gdrive_files::{get_file, list_files_under_prefix, GDriveFileRecord};
use crate::db::gdrive_restore_jobs::{create_restore_job, NewRestoreItemInput, RestoreJobRow};
use crate::db::gdrive_restore_logs::{insert_restore_log, NewRestoreLog};
use crate::error::AppError;
use crate::gdrive::restore_service::{map_restore_target_key, RestoreToBucketRequest};
use crate::gdrive::restore_worker::notify_restore_worker;
use crate::storage::FileStorage;
use serde::Serialize;
use serde_json::json;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum RestoreDispatchOutcome {
    AsyncJob { job: Box<RestoreJobRow> },
}

/// Validates target bucket, resolves matching files, enqueues an async restore job, and wakes worker immediately.
pub async fn dispatch_restore_to_bucket(
    storage: &FileStorage,
    _http: &reqwest::Client,
    req: &RestoreToBucketRequest,
) -> Result<RestoreDispatchOutcome, AppError> {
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

    let mut queue_items = Vec::with_capacity(candidates.len());
    for item in candidates {
        let target_key = map_restore_target_key(
            &req.target_prefix,
            &source_prefix,
            &item.virtual_path,
            &item.name,
            is_single_file,
        );
        let (initial_status, initial_error) =
            if item.mime_type.starts_with("application/vnd.google-apps.") {
                (
                    "skipped",
                    Some(format!(
                        "Skipped Google Workspace doc '{}' ({})",
                        item.virtual_path, item.mime_type
                    )),
                )
            } else if target_key.is_empty() {
                ("skipped", Some("Empty target object key".to_string()))
            } else {
                ("pending", None)
            };

        queue_items.push(NewRestoreItemInput {
            gdrive_file_id: item.id,
            account_id: item.account_id,
            drive_file_id: item.drive_file_id,
            virtual_path: item.virtual_path,
            file_name: item.name,
            mime_type: item.mime_type,
            size_bytes: item.size_bytes.max(0),
            target_key,
            initial_status,
            initial_error,
        });
    }

    let job = create_restore_job(
        &g_conn,
        &source_prefix,
        target_bucket,
        &req.target_prefix,
        req.account_id,
        req.overwrite,
        &queue_items,
    )
    .await?;

    let queue_msg = format!(
        "Queued restore job #{} -> s3://{}{} ({} files queued, {} bytes, {} skipped)",
        job.id,
        target_bucket,
        if req.target_prefix.trim().is_empty() { String::new() } else { format!("/{}", req.target_prefix.trim_matches('/')) },
        job.total_files,
        job.total_bytes,
        job.skipped_files
    );
    let _ = insert_restore_log(
        &g_conn,
        &NewRestoreLog {
            job_id: Some(job.id), item_id: None, level: "info", event_type: "job_queued",
            source_path: &source_prefix, target_key: target_bucket, message: &queue_msg,
        },
    ).await;
    if let Some(ref audit) = storage.audit {
        audit.log(Some("admin"), "gdrive:RestoreStart", &format!("s3://{target_bucket}"), &job.status, None, None, Some(&queue_msg)).await;
    }

    notify_restore_worker();
    broadcast_federation_event(
        "gdrive_restore_updated",
        json!({ "job_id": job.id, "status": job.status }),
    );
    Ok(RestoreDispatchOutcome::AsyncJob { job: Box::new(job) })
}

#[cfg(test)]
mod tests {
    use crate::audit::AuditLogger;
    use crate::auth::jwt::create_jwt;
    use crate::cache::memory::MemoryCache;
    use crate::config::Config;
    use crate::db::gdrive_files::{upsert_file, UpsertGDriveFile};
    use crate::db::gdrive_restore_jobs::{estimate_restore_scope, list_indexed_folders};
    use crate::db::gdrive_restore_state::recover_interrupted_restore_items;
    use crate::db::Database;
    use crate::storage::FileStorage;
    use crate::vault::crypto::encrypt_secret;
    use axum::body::Body;
    use axum::http::{header, Request as HttpRequest, StatusCode};
    use http_body_util::BodyExt;
    use std::sync::Arc;
    use tower::ServiceExt;

    #[tokio::test]
    async fn large_restore_folders_estimate_and_job_lifecycle_work_end_to_end() {
        let tmp = std::env::temp_dir().join(format!("grav_rjob_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let turso = Database::open_turso(tmp.join("turso.db").to_str().unwrap()).await.unwrap();
        let vault = Database::open_vault(tmp.join("vault.db").to_str().unwrap()).await.unwrap();
        let fed = Database::open_federation(tmp.join("fed.db").to_str().unwrap()).await.unwrap();
        let gdrive = Database::open_gdrive(tmp.join("gdrive.db").to_str().unwrap()).await.unwrap();

        let mut cfg = Config::load();
        cfg.redis_url = None;
        let cfg = Arc::new(cfg);
        let audit = Arc::new(AuditLogger::new(tmp.join("audit.log"), turso.clone()));
        let storage = FileStorage::new(
            tmp.join("data"), turso, vault, fed, Arc::new(MemoryCache::default()), cfg.clone(), Some(audit.clone()),
        ).with_gdrive_db(gdrive.clone());
        storage.create_bucket("target-b").await.unwrap();

        let (big_id, acc_id) = {
            let g = gdrive.conn().unwrap();
            let enc = encrypt_secret(b"tok").unwrap();
            let acc = crate::db::gdrive_accounts::upsert_account(&g, &crate::db::gdrive_accounts::UpsertGDriveAccount {
                email: "big@gmail.com", display_name: "Big", avatar_url: "", access_token_enc: &enc, refresh_token_enc: &enc,
                token_expires_at: 9_999_999_999, root_folder_id: "r1", quota_limit_bytes: 9_000_000_000_000,
                quota_usage_bytes: 0, quota_drive_bytes: 0, quota_trash_bytes: 0,
            }).await.unwrap();
            upsert_file(&g, &UpsertGDriveFile {
                account_id: acc, drive_file_id: "d1", parent_drive_id: "r1", virtual_path: "backups/db/dump.tar.gz",
                name: "dump.tar.gz", mime_type: "application/gzip", is_folder: false, size_bytes: 250 * 1024 * 1024,
                md5_checksum: "", web_view_link: "", modified_time: "",
            }).await.unwrap();
            upsert_file(&g, &UpsertGDriveFile {
                account_id: acc, drive_file_id: "d2", parent_drive_id: "r1", virtual_path: "backups/db/notes",
                name: "notes", mime_type: "application/vnd.google-apps.document", is_folder: false, size_bytes: 0,
                md5_checksum: "", web_view_link: "", modified_time: "",
            }).await.unwrap();

            assert_eq!(list_indexed_folders(&g, Some(acc)).await.unwrap(), vec!["backups", "backups/db"]);
            let est = estimate_restore_scope(&g, "backups/db", Some(acc)).await.unwrap();
            assert_eq!(est.file_count, 1);
            assert_eq!(est.native_docs_count, 1);
            assert_eq!(est.total_bytes, 250 * 1024 * 1024);
            let f1 = crate::db::gdrive_files::list_files_under_prefix(&g, "backups/db", Some(acc)).await.unwrap()[0].id;
            (f1, acc)
        };

        let app = crate::admin::routes::admin_router(storage, cfg.clone(), audit);
        let jwt = create_jwt("admin", &cfg.jwt_secret).unwrap();

        let res = app.clone().oneshot(
            HttpRequest::builder().method("POST").uri("/api/admin/gdrive/restore")
                .header(header::AUTHORIZATION, format!("Bearer {jwt}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(format!(r#"{{"file_id":{big_id},"target_bucket":"target-b","account_id":{acc_id}}}"#)))
                .unwrap(),
        ).await.unwrap();
        let st = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(st, StatusCode::ACCEPTED, "body: {}", String::from_utf8_lossy(&bytes));
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let job_id = body["job"]["id"].as_i64().unwrap();
        assert_eq!(body["mode"], "async_job");

        {
            let g = gdrive.conn().unwrap();
            g.execute("UPDATE gdrive_restore_items SET status = 'downloading' WHERE job_id = ?1", libsql::params![job_id]).await.unwrap();
            assert_eq!(recover_interrupted_restore_items(&g).await.unwrap(), 1);
        }

        for (action, expected_status) in [("pause", "paused"), ("resume", "running"), ("cancel", "cancelled")] {
            let r = app.clone().oneshot(
                HttpRequest::builder().method("POST").uri(format!("/api/admin/gdrive/restore/jobs/{job_id}/{action}"))
                    .header(header::AUTHORIZATION, format!("Bearer {jwt}")).body(Body::empty()).unwrap(),
            ).await.unwrap();
            assert_eq!(r.status(), StatusCode::OK);
            let v: serde_json::Value = serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
            assert_eq!(v["status"], expected_status);
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
