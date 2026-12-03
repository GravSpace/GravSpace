use crate::audit::AuditLogger;
use crate::auth::jwt::create_jwt;
use crate::cache::memory::MemoryCache;
use crate::config::Config;
use crate::db::gdrive_files::{upsert_file, UpsertGDriveFile};
use crate::db::gdrive_restore_jobs::{create_restore_job, NewRestoreItemInput};
use crate::db::gdrive_restore_logs::{
    insert_restore_log, list_restore_job_items, list_restore_logs, NewRestoreLog,
};
use crate::db::gdrive_restore_state::mark_restore_item_failed;
use crate::db::Database;
use crate::storage::FileStorage;
use crate::vault::crypto::encrypt_secret;
use axum::body::Body;
use axum::http::{header, Request as HttpRequest, StatusCode};
use http_body_util::BodyExt;
use std::sync::Arc;
use tower::ServiceExt;

#[tokio::test]
async fn restore_logs_items_and_single_item_retry_work_end_to_end() {
    let tmp = std::env::temp_dir().join(format!("grav_rlog_{}", uuid::Uuid::new_v4()));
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

    let (job_id, failed_item_id) = {
        let g = gdrive.conn().unwrap();
        let enc = encrypt_secret(b"tok").unwrap();
        let acc = crate::db::gdrive_accounts::upsert_account(&g, &crate::db::gdrive_accounts::UpsertGDriveAccount {
            email: "logs@gmail.com", display_name: "Logs", avatar_url: "", access_token_enc: &enc, refresh_token_enc: &enc,
            token_expires_at: 9_999_999_999, root_folder_id: "r1", quota_limit_bytes: 1_000_000, quota_usage_bytes: 0,
            quota_drive_bytes: 0, quota_trash_bytes: 0,
        }).await.unwrap();
        upsert_file(&g, &UpsertGDriveFile {
            account_id: acc, drive_file_id: "df1", parent_drive_id: "r1", virtual_path: "logs/a.bin",
            name: "a.bin", mime_type: "application/octet-stream", is_folder: false, size_bytes: 100,
            md5_checksum: "", web_view_link: "", modified_time: "",
        }).await.unwrap();
        let job = create_restore_job(&g, "logs", "bkt", "", Some(acc), true, &[NewRestoreItemInput {
            gdrive_file_id: 1, account_id: acc, drive_file_id: "df1".into(), virtual_path: "logs/a.bin".into(),
            file_name: "a.bin".into(), mime_type: "application/octet-stream".into(), size_bytes: 100,
            target_key: "a.bin".into(), initial_status: "pending", initial_error: None,
        }]).await.unwrap();
        let items = list_restore_job_items(&g, job.id, None, 10).await.unwrap();
        mark_restore_item_failed(&g, items[0].id, job.id, 4, 5, "network reset").await.unwrap();
        insert_restore_log(&g, &NewRestoreLog {
            job_id: Some(job.id), item_id: Some(items[0].id), level: "error", event_type: "item_failed",
            source_path: "logs/a.bin", target_key: "a.bin", message: "Attempt 5/5 failed: network reset",
        }).await.unwrap();
        insert_restore_log(&g, &NewRestoreLog {
            job_id: None, item_id: None, level: "info", event_type: "sync_completed",
            source_path: "logs/fast.txt", target_key: "fast.txt", message: "Fast-path restore ok",
        }).await.unwrap();
        assert_eq!(list_restore_logs(&g, Some(job.id), Some("issues"), 20).await.unwrap().len(), 1);
        (job.id, items[0].id)
    };

    let app = crate::admin::routes::admin_router(storage, cfg.clone(), audit);
    let jwt = create_jwt("admin", &cfg.jwt_secret).unwrap();

    let retry_res = app.clone().oneshot(
        HttpRequest::builder().method("POST")
            .uri(format!("/api/admin/gdrive/restore/jobs/{job_id}/retry?item_id={failed_item_id}"))
            .header(header::AUTHORIZATION, format!("Bearer {jwt}")).body(Body::empty()).unwrap(),
    ).await.unwrap();
    assert_eq!(retry_res.status(), StatusCode::OK);
    let rjson: serde_json::Value = serde_json::from_slice(&retry_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(rjson["failed_files"], 0);

    let logs_res = app.clone().oneshot(
        HttpRequest::builder().method("GET")
            .uri(format!("/api/admin/gdrive/restore/logs?job_id={job_id}"))
            .header(header::AUTHORIZATION, format!("Bearer {jwt}")).body(Body::empty()).unwrap(),
    ).await.unwrap();
    assert_eq!(logs_res.status(), StatusCode::OK);
    let logs: serde_json::Value = serde_json::from_slice(&logs_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(logs.as_array().unwrap().len(), 2);

    let items_res = app.oneshot(
        HttpRequest::builder().method("GET")
            .uri(format!("/api/admin/gdrive/restore/jobs/{job_id}/items"))
            .header(header::AUTHORIZATION, format!("Bearer {jwt}")).body(Body::empty()).unwrap(),
    ).await.unwrap();
    assert_eq!(items_res.status(), StatusCode::OK);
    let items_json: serde_json::Value = serde_json::from_slice(&items_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(items_json[0]["status"], "pending");

    let _ = std::fs::remove_dir_all(&tmp);
}
