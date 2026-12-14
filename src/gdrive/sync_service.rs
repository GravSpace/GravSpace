use crate::config::Config;
use crate::db::gdrive_accounts::{get_settings, list_accounts, set_account_status, update_quota_and_root};
use crate::db::gdrive_files::{prune_account_files_except, upsert_file, UpsertGDriveFile};
use crate::error::AppError;
use crate::gdrive::client::{ensure_folder, fetch_about, walk_folder_tree};
use crate::gdrive::folder_dedup::consolidate_duplicate_folders;
use crate::gdrive::folder_registry::invalidate_account_folder_cache;
use crate::gdrive::oauth::get_valid_access_token;
use crate::storage::FileStorage;
use serde::Serialize;
use std::collections::HashSet;
use turso::Connection;

pub use super::bucket_sync::{
    compute_gdrive_destination, notify_gdrive_bucket_change, reconcile_bucket_share,
};

#[derive(Debug, Clone, Serialize)]
pub struct SyncDriveSummary {
    pub accounts_synced: usize,
    pub files_upserted: usize,
    pub files_pruned: usize,
    pub folders_deduplicated: usize,
    pub errors: Vec<String>,
}

pub async fn refresh_account_quota_and_root(
    conn: &Connection,
    cfg: &Config,
    http: &reqwest::Client,
    account_id: i64,
    root_folder_name: &str,
) -> Result<String, AppError> {
    let token = get_valid_access_token(conn, cfg, http, account_id).await?;
    let about = fetch_about(http, &token).await?;
    let root_id = ensure_folder(http, &token, "root", root_folder_name).await?;
    update_quota_and_root(
        conn,
        account_id,
        &root_id,
        about.quota_limit_bytes,
        about.quota_usage_bytes,
        about.quota_drive_bytes,
        about.quota_trash_bytes,
    )
    .await?;
    Ok(root_id)
}

pub async fn sync_single_account(
    conn: &Connection,
    cfg: &Config,
    http: &reqwest::Client,
    account_id: i64,
    root_folder_name: &str,
) -> Result<(usize, usize, usize), AppError> {
    let token = get_valid_access_token(conn, cfg, http, account_id).await?;
    let about = fetch_about(http, &token).await?;
    let root_id = ensure_folder(http, &token, "root", root_folder_name).await?;
    update_quota_and_root(
        conn,
        account_id,
        &root_id,
        about.quota_limit_bytes,
        about.quota_usage_bytes,
        about.quota_drive_bytes,
        about.quota_trash_bytes,
    )
    .await?;

    invalidate_account_folder_cache(account_id).await;
    let folders_deduplicated = consolidate_duplicate_folders(http, &token, &root_id)
        .await
        .unwrap_or(0);

    let items = walk_folder_tree(http, &token, &root_id).await?;
    let mut seen = HashSet::with_capacity(items.len());
    for (item, vpath) in &items {
        seen.insert(item.id.clone());
        upsert_file(
            conn,
            &UpsertGDriveFile {
                account_id,
                drive_file_id: &item.id,
                parent_drive_id: &item.parent_id,
                virtual_path: vpath,
                name: &item.name,
                mime_type: &item.mime_type,
                is_folder: item.is_folder,
                size_bytes: item.size_bytes,
                md5_checksum: &item.md5_checksum,
                web_view_link: &item.web_view_link,
                modified_time: &item.modified_time,
            },
        )
        .await?;
    }

    let pruned = prune_account_files_except(conn, account_id, &seen).await?;
    Ok((items.len(), pruned, folders_deduplicated))
}

/// Executes a full "Sync Drive" pass across all enabled accounts, reconciling remote Drive edits/deletions.
pub async fn sync_drive_pool(
    storage: &FileStorage,
    http: &reqwest::Client,
) -> Result<SyncDriveSummary, AppError> {
    let conn = storage.gdrive_conn()?;
    let settings = get_settings(&conn, &storage.config).await?;
    let accounts = list_accounts(&conn).await?;

    let mut summary = SyncDriveSummary {
        accounts_synced: 0,
        files_upserted: 0,
        files_pruned: 0,
        folders_deduplicated: 0,
        errors: Vec::new(),
    };

    for acc in accounts {
        if !acc.enabled {
            continue;
        }
        match sync_single_account(
            &conn,
            &storage.config,
            http,
            acc.id,
            &settings.root_folder_name,
        )
        .await
        {
            Ok((upserted, pruned, deduped)) => {
                summary.accounts_synced += 1;
                summary.files_upserted += upserted;
                summary.files_pruned += pruned;
                summary.folders_deduplicated += deduped;
            }
            Err(err) => {
                let err_str = err.to_string();
                let msg = format!("{}: {err_str}", acc.email);
                let next_status = if matches!(err, AppError::Unauthorized(_))
                    || crate::gdrive::oauth::is_invalid_grant_error(&err_str)
                {
                    "auth_error"
                } else {
                    "error"
                };
                let _ = set_account_status(&conn, acc.id, next_status, Some(&err_str)).await;
                summary.errors.push(msg);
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
    use crate::auth::policy::{Policy, Statement};
    use crate::db::{self, Database};
    use crate::vault::crypto::encrypt_secret;
    use crate::MemoryCache;
    use axum::body::Body;
    use axum::http::{header, Request as HttpRequest, StatusCode};
    use http_body_util::BodyExt;
    use std::sync::Arc;
    use tower::ServiceExt;

    #[test]
    fn compute_gdrive_destination_maps_prefix_and_subdir() {
        assert_eq!(
            compute_gdrive_destination("backups/", "prod-bucket", "backups/2026/db.sql"),
            ("prod-bucket/2026".to_string(), "db.sql".to_string())
        );
        assert_eq!(
            compute_gdrive_destination("", "archive", "report.pdf"),
            ("archive".to_string(), "report.pdf".to_string())
        );
    }

    #[tokio::test]
    async fn gdrive_rbac_overview_prune_and_bucket_share_flow() {
        let tmp = std::env::temp_dir().join(format!("grav_gdrive_{}", uuid::Uuid::new_v4()));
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
            turso.clone(),
            vault,
            fed,
            Arc::new(MemoryCache::default()),
            cfg.clone(),
            Some(audit.clone()),
        )
        .with_gdrive_db(gdrive.clone());

        storage.create_bucket("media").await.unwrap();
        storage
            .put_object(
                "media",
                "photos/a.jpg",
                b"hello".to_vec(),
                Some("image/jpeg"),
            )
            .await
            .unwrap();

        {
            let g_conn = gdrive.conn().unwrap();
            let enc_a = encrypt_secret(b"ya29.secret_access").unwrap();
            let enc_r = encrypt_secret(b"1//secret_refresh").unwrap();
            let acc_id = crate::db::gdrive_accounts::upsert_account(
                &g_conn,
                &crate::db::gdrive_accounts::UpsertGDriveAccount {
                    email: "drive1@gmail.com",
                    display_name: "Drive One",
                    avatar_url: "",
                    access_token_enc: &enc_a,
                    refresh_token_enc: &enc_r,
                    token_expires_at: 9_999_999_999,
                    root_folder_id: "root_gdf_1",
                    quota_limit_bytes: 15_000_000_000,
                    quota_usage_bytes: 5_000_000_000,
                    quota_drive_bytes: 4_500_000_000,
                    quota_trash_bytes: 500_000_000,
                },
            )
            .await
            .unwrap();

            upsert_file(
                &g_conn,
                &UpsertGDriveFile {
                    account_id: acc_id,
                    drive_file_id: "df_keep",
                    parent_drive_id: "root_gdf_1",
                    virtual_path: "keep.txt",
                    name: "keep.txt",
                    mime_type: "text/plain",
                    is_folder: false,
                    size_bytes: 10,
                    md5_checksum: "abc",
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
                    drive_file_id: "df_deleted_in_drive",
                    parent_drive_id: "root_gdf_1",
                    virtual_path: "gone.txt",
                    name: "gone.txt",
                    mime_type: "text/plain",
                    is_folder: false,
                    size_bytes: 12,
                    md5_checksum: "def",
                    web_view_link: "",
                    modified_time: "",
                },
            )
            .await
            .unwrap();

            let mut seen = HashSet::new();
            seen.insert("df_keep".to_string());
            let pruned = prune_account_files_except(&g_conn, acc_id, &seen)
                .await
                .unwrap();
            assert_eq!(pruned, 1);
            let remaining = crate::db::gdrive_files::list_files(&g_conn, "", None, None)
                .await
                .unwrap();
            assert_eq!(remaining.len(), 1);
            assert_eq!(remaining[0].name, "keep.txt");
        }

        // Verify RBAC admin:gdrive + verify tokens never leak in /overview response
        {
            let conn = turso.conn().unwrap();
            db::users::upsert_user(&conn, "bob", "hash").await.unwrap();
            db::users::upsert_user(&conn, "gdrive_mgr", "hash")
                .await
                .unwrap();
            let gdrive_policy = serde_json::to_string(&Policy {
                name: "GDriveOnly".to_string(),
                version: Some("2012-10-17".to_string()),
                statement: vec![Statement {
                    effect: "Allow".to_string(),
                    action: vec!["admin:gdrive".to_string()],
                    resource: vec!["*".to_string()],
                }],
            })
            .unwrap();
            db::policies::upsert_user_policy(&conn, "gdrive_mgr", "GDriveOnly", &gdrive_policy)
                .await
                .unwrap();
        }

        let app = crate::admin::routes::admin_router(storage, cfg.clone(), audit);
        let bob_jwt = create_jwt("bob", &cfg.jwt_secret).unwrap();
        let mgr_jwt = create_jwt("gdrive_mgr", &cfg.jwt_secret).unwrap();
        let admin_jwt = create_jwt("admin", &cfg.jwt_secret).unwrap();

        let denied = app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("GET")
                    .uri("/api/admin/gdrive/overview")
                    .header(header::AUTHORIZATION, format!("Bearer {bob_jwt}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);

        let overview_res = app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("GET")
                    .uri("/api/admin/gdrive/overview")
                    .header(header::AUTHORIZATION, format!("Bearer {mgr_jwt}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(overview_res.status(), StatusCode::OK);
        let overview_bytes = overview_res.into_body().collect().await.unwrap().to_bytes();
        let overview_str = String::from_utf8(overview_bytes.to_vec()).unwrap();
        assert!(overview_str.contains("drive1@gmail.com"));
        assert!(!overview_str.contains("secret_access"));
        assert!(!overview_str.contains("secret_refresh"));

        // Share bucket "media" to gDrive in live mode & check queued item
        let share_res = app
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/admin/buckets/media/share-gdrive")
                    .header(header::AUTHORIZATION, format!("Bearer {admin_jwt}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"source_prefix":"photos/","target_subdir":"media-backup","mode":"live"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(share_res.status(), StatusCode::CREATED);
        let share_body = share_res.into_body().collect().await.unwrap().to_bytes();
        let parsed: serde_json::Value = serde_json::from_slice(&share_body).unwrap();
        assert_eq!(parsed["queued"], 1);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
