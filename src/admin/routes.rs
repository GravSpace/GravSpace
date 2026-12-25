use super::{
    analytics_handlers, auth_handlers, bucket_handlers, federation_handlers, gdrive_files_handlers,
    gdrive_handlers, gdrive_keys_handlers, gdrive_restore_handlers, gdrive_share_handlers, network_handlers, object_handlers, policy_handlers,
    presign_handlers, s3_explorer_handlers, settings_handlers, trash_handlers, user_handlers,
    webhook_handlers,
};
use crate::vault::{
    env_handlers as vault_env_handlers, export_handlers as vault_export_handlers,
    handlers as vault_handlers, project_handlers as vault_project_handlers,
};
use crate::audit::SharedAuditLogger;
use crate::auth::admin_rbac::admin_rbac_middleware;
use crate::auth::middleware::admin_jwt_middleware;
use crate::config::Config;
use crate::storage::FileStorage;
use axum::{
    middleware,
    routing::{delete, get, patch, post, put},
    Router,
};
use std::sync::Arc;

pub fn admin_router(
    storage: FileStorage,
    config: Arc<Config>,
    audit_logger: SharedAuditLogger,
) -> Router {
    let auth_routes = Router::new()
        .route("/login", post(auth_handlers::login_handler))
        .route("/api/login", post(auth_handlers::login_handler))
        .route("/logout", post(auth_handlers::logout_handler))
        .route("/api/logout", post(auth_handlers::logout_handler))
        .route("/admin/gdrive/oauth/callback", get(gdrive_handlers::oauth_callback))
        .route("/api/admin/gdrive/oauth/callback", get(gdrive_handlers::oauth_callback))
        .with_state(storage.clone());

    let bucket_and_object_routes = Router::new()
        .route("/auth/session", get(auth_handlers::session_handler))
        .route("/auth/verify", post(auth_handlers::verify_admin_password))
        .route("/buckets", get(bucket_handlers::list_buckets))
        .route("/buckets/sync", post(bucket_handlers::sync_all_buckets))
        .route(
            "/buckets/{bucket}",
            put(bucket_handlers::create_bucket).delete(bucket_handlers::delete_bucket),
        )
        .route("/buckets/{bucket}/info", get(bucket_handlers::get_bucket_info))
        .route("/buckets/{bucket}/sync", post(bucket_handlers::sync_bucket))
        .route("/buckets/{bucket}/share-gdrive", post(gdrive_share_handlers::share_bucket_to_gdrive))
        .route(
            "/buckets/{bucket}/versioning",
            put(bucket_handlers::set_bucket_versioning),
        )
        .route(
            "/buckets/{bucket}/object-lock",
            put(bucket_handlers::set_bucket_object_lock),
        )
        .route(
            "/buckets/{bucket}/quota",
            put(bucket_handlers::set_bucket_quota),
        )
        .route(
            "/buckets/{bucket}/retention/default",
            put(bucket_handlers::set_bucket_default_retention),
        )
        .route(
            "/buckets/{bucket}/soft-delete",
            put(bucket_handlers::set_bucket_soft_delete),
        )
        .route(
            "/buckets/{bucket}/cors",
            get(bucket_handlers::get_bucket_cors)
                .put(bucket_handlers::set_bucket_cors)
                .delete(bucket_handlers::delete_bucket_cors),
        )
        .route(
            "/buckets/{bucket}/website",
            get(bucket_handlers::get_bucket_website)
                .put(bucket_handlers::set_bucket_website)
                .delete(bucket_handlers::delete_bucket_website),
        )
        .route(
            "/buckets/{bucket}/replication",
            get(bucket_handlers::list_replication_rules).post(bucket_handlers::create_replication_rule),
        )
        .route(
            "/buckets/{bucket}/replication/{id}",
            delete(bucket_handlers::delete_replication_rule),
        )
        .route(
            "/buckets/{bucket}/retention",
            put(object_handlers::set_object_retention),
        )
        .route(
            "/buckets/{bucket}/legal-hold",
            put(object_handlers::set_object_legal_hold),
        )
        .route(
            "/buckets/{bucket}/tags/{*key}",
            get(object_handlers::get_object_tagging).put(object_handlers::put_object_tagging),
        )
        .route("/buckets/{bucket}/objects", get(object_handlers::list_objects))
        .route(
            "/buckets/{bucket}/objects/{*key}",
            get(object_handlers::get_object)
                .put(object_handlers::put_object)
                .delete(object_handlers::delete_object),
        )
        .route(
            "/buckets/{bucket}/download/{*key}",
            get(object_handlers::download_object),
        )
        .route("/buckets/{bucket}/objects/share", post(object_handlers::share_object))
        .route(
            "/buckets/{bucket}/objects/delete-bulk",
            post(object_handlers::bulk_delete_objects),
        )
        .route(
            "/buckets/{bucket}/objects/bulk-delete",
            post(object_handlers::bulk_delete_objects),
        )
        .route("/buckets/{bucket}/copy", post(object_handlers::copy_objects))
        .route(
            "/buckets/{bucket}/webhooks",
            get(webhook_handlers::list_webhooks).post(webhook_handlers::create_webhook),
        )
        .route(
            "/buckets/{bucket}/webhooks/{id}",
            delete(webhook_handlers::delete_webhook),
        )
        .route(
            "/buckets/{bucket}/webhooks/dlq",
            get(webhook_handlers::list_webhook_dlq),
        )
        .route(
            "/buckets/{bucket}/webhooks/dlq/{id}",
            delete(webhook_handlers::delete_webhook_dlq),
        )
        .route(
            "/buckets/{bucket}/webhooks/dlq/{id}/retry",
            post(webhook_handlers::retry_webhook_dlq),
        )
        .route(
            "/presigns",
            get(presign_handlers::list_presigned_urls).delete(presign_handlers::revoke_presigned_url),
        )
        .route(
            "/presigns/{id}",
            delete(presign_handlers::revoke_presigned_url_by_path),
        )
        .route("/trash", get(trash_handlers::list_trash).delete(trash_handlers::delete_trash_object))
        .route("/trash/restore", post(trash_handlers::restore_object))
        .route("/trash/restore-bulk", post(trash_handlers::bulk_restore_objects))
        .route(
            "/trash-bulk",
            post(trash_handlers::bulk_delete_trash_objects)
                .delete(trash_handlers::bulk_delete_trash_objects),
        )
        .route("/trash/empty", delete(trash_handlers::empty_trash))
        .route("/search", get(analytics_handlers::global_search))
        .route("/federation/stream-ticket", post(federation_handlers::create_stream_ticket))
        .route("/federation/test-endpoint", post(federation_handlers::test_remote_endpoint))
        .route("/federation/peers", get(federation_handlers::list_peers).post(federation_handlers::create_peer))
        .route("/federation/peers/{id}", put(federation_handlers::update_peer).patch(federation_handlers::update_peer).delete(federation_handlers::delete_peer))
        .route("/federation/peers/{id}/secret", get(federation_handlers::get_peer_secret))
        .route("/federation/peers/{id}/ping", post(federation_handlers::ping_peer))
        .route("/federation/shares", get(federation_handlers::list_shares).post(federation_handlers::create_share))
        .route("/federation/inbound", get(federation_handlers::list_inbound_shares))
        .route("/federation/inbound/{id}", delete(federation_handlers::delete_inbound_share))
        .route("/federation/shares/{id}", put(federation_handlers::update_share).patch(federation_handlers::update_share).delete(federation_handlers::delete_share))
        .route("/federation/shares/{id}/toggle", patch(federation_handlers::toggle_share).post(federation_handlers::toggle_share))
        .route("/federation/shares/{id}/reconcile", post(federation_handlers::reconcile_share))
        .route("/federation/queue", get(federation_handlers::list_queue))
        .route("/federation/queue/retry-failed", post(federation_handlers::retry_failed_queue))
        .route("/federation/queue/completed", delete(federation_handlers::clear_completed_queue));

    let iam_routes = Router::new()
        .route("/system/network", get(network_handlers::get_network_info))
        .route("/system/database-stats", get(settings_handlers::get_database_stats))
        .route("/system/db-checkpoint", post(settings_handlers::trigger_db_checkpoint))
        .route("/s3-explorer/execute", post(s3_explorer_handlers::execute_s3_command))
        .route("/stats", get(analytics_handlers::get_system_stats))
        .route("/audit-logs", get(analytics_handlers::get_audit_logs))
        .route("/analytics/storage", get(analytics_handlers::get_storage_analytics))
        .route("/analytics/requests", get(analytics_handlers::get_action_analytics))
        .route(
            "/analytics/content-types",
            get(analytics_handlers::get_content_type_breakdown),
        )
        .route(
            "/settings",
            get(settings_handlers::get_system_settings).post(settings_handlers::update_system_settings),
        )
        .route(
            "/users",
            get(user_handlers::list_users).post(user_handlers::create_user),
        )
        .route("/users/{username}", delete(user_handlers::delete_user))
        .route(
            "/users/{username}/password",
            post(user_handlers::update_password).put(user_handlers::update_password),
        )
        .route("/users/{username}/keys", post(user_handlers::generate_key))
        .route("/users/{username}/keys/{id}", delete(user_handlers::delete_key))
        .route("/users/{username}/policies", post(user_handlers::add_policy))
        .route(
            "/users/{username}/policies/attach",
            post(user_handlers::attach_policy),
        )
        .route(
            "/users/{username}/policies/{name}",
            delete(user_handlers::remove_policy),
        )
        .route("/presign", get(presign_handlers::generate_presign_url))
        .route(
            "/policies",
            get(policy_handlers::list_policies).post(policy_handlers::create_policy),
        )
        .route("/policies/{name}", delete(policy_handlers::delete_policy))
        .route("/vault/secrets", get(vault_handlers::list_secrets).post(vault_handlers::create_secret))
        .route("/vault/secrets/{id}", put(vault_handlers::update_secret).delete(vault_handlers::delete_secret))
        .route("/vault/secrets/{id}/reveal", get(vault_handlers::reveal_secret))
        .route("/vault/secrets/{id}/download", get(vault_handlers::download_secret))
        .route("/vault/secrets/{id}/versions", get(vault_handlers::list_versions))
        .route("/vault/secrets/{id}/rollback", post(vault_handlers::rollback_version))
        .route("/vault/access-requests", get(vault_handlers::list_access_requests).post(vault_handlers::create_access_request))
        .route("/vault/access-requests/{id}/approve", post(vault_handlers::approve_access_request))
        .route("/vault/access-requests/{id}/reject", post(vault_handlers::reject_access_request))
        .route("/vault/environments", get(vault_env_handlers::list_environments).post(vault_env_handlers::create_environment))
        .route("/vault/environments/{id}", put(vault_env_handlers::update_environment).delete(vault_env_handlers::delete_environment))
        .route("/vault/projects", get(vault_project_handlers::list_projects).post(vault_project_handlers::create_project))
        .route("/vault/projects/{id}", put(vault_project_handlers::update_project).delete(vault_project_handlers::delete_project))
        .route("/vault/import", post(vault_handlers::import_secrets))
        .route("/vault/export", get(vault_export_handlers::export_secrets))
        .route("/gdrive/overview", get(gdrive_handlers::get_overview))
        .route("/gdrive/settings", post(gdrive_handlers::update_pool_settings))
        .route("/gdrive/keys/status", get(gdrive_keys_handlers::get_key_status))
        .route("/gdrive/keys/setup", post(gdrive_keys_handlers::setup_key))
        .route("/gdrive/keys/unlock", post(gdrive_keys_handlers::unlock_key))
        .route("/gdrive/keys/lock", post(gdrive_keys_handlers::lock_key))
        .route("/gdrive/keys/verify", post(gdrive_keys_handlers::verify_key))
        .route("/gdrive/keys/rotate", post(gdrive_keys_handlers::rotate_key))
        .route("/gdrive/keys/reset", post(gdrive_keys_handlers::reset_key))
        .route("/gdrive/keys/mode", post(gdrive_keys_handlers::update_mode))
        .route("/gdrive/oauth/start", get(gdrive_handlers::oauth_start))
        .route("/gdrive/accounts/manual", post(gdrive_handlers::connect_manual_account))
        .route("/gdrive/accounts/{id}/refresh", post(gdrive_handlers::refresh_account))
        .route("/gdrive/accounts/{id}", patch(gdrive_handlers::update_account).delete(gdrive_handlers::remove_account))
        .route("/gdrive/sync", post(gdrive_files_handlers::sync_drive))
        .route("/gdrive/sync/status", get(gdrive_files_handlers::get_sync_status_handler))
        .route("/gdrive/files", get(gdrive_files_handlers::list_drive_files))
        .route("/gdrive/files/upload", post(gdrive_files_handlers::upload_drive_file).layer(axum::extract::DefaultBodyLimit::disable()))
        .route("/gdrive/files/{id}/download", get(gdrive_files_handlers::download_drive_file))
        .route("/gdrive/files/{id}", delete(gdrive_files_handlers::delete_drive_file_handler))
        .route("/gdrive/folders", post(gdrive_files_handlers::create_drive_folder).delete(gdrive_files_handlers::delete_drive_folder_handler))
        .route("/gdrive/restore", post(gdrive_files_handlers::restore_to_bucket))
        .route("/gdrive/restore/folders", get(gdrive_restore_handlers::list_restore_folders))
        .route("/gdrive/restore/estimate", get(gdrive_restore_handlers::estimate_restore))
        .route("/gdrive/restore/logs", get(gdrive_restore_handlers::list_restore_logs_handler))
        .route("/gdrive/restore/jobs", get(gdrive_restore_handlers::list_jobs))
        .route("/gdrive/restore/jobs/{id}/items", get(gdrive_restore_handlers::list_job_items_handler))
        .route("/gdrive/restore/jobs/{id}/pause", post(gdrive_restore_handlers::pause_job))
        .route("/gdrive/restore/jobs/{id}/resume", post(gdrive_restore_handlers::resume_job))
        .route("/gdrive/restore/jobs/{id}/cancel", post(gdrive_restore_handlers::cancel_job))
        .route("/gdrive/restore/jobs/{id}/retry", post(gdrive_restore_handlers::retry_job))
        .route("/gdrive/restore/jobs/{id}", delete(gdrive_restore_handlers::remove_job))
        .route("/gdrive/shares", get(gdrive_share_handlers::list_gdrive_shares).post(gdrive_share_handlers::create_gdrive_share))
        .route("/gdrive/shares/{id}", patch(gdrive_share_handlers::update_gdrive_share).put(gdrive_share_handlers::update_gdrive_share).delete(gdrive_share_handlers::delete_gdrive_share))
        .route("/gdrive/shares/{id}/reconcile", post(gdrive_share_handlers::reconcile_gdrive_share))
        .route("/gdrive/queue", get(gdrive_share_handlers::list_gdrive_queue))
        .route("/gdrive/queue/retry", post(gdrive_share_handlers::retry_gdrive_queue))
        .route("/gdrive/queue/completed", delete(gdrive_share_handlers::clear_gdrive_queue))
        .merge(super::telegram_routes::router())
        .layer(middleware::from_fn_with_state(
            storage.clone(),
            admin_rbac_middleware,
        ));

    let protected = bucket_and_object_routes
        .layer(axum::extract::DefaultBodyLimit::disable())
        .merge(iam_routes)
        .layer(middleware::from_fn_with_state(
            config.clone(),
            admin_jwt_middleware,
        ));

    let admin_prefixed = Router::new()
        .nest("/admin", protected.clone())
        .nest("/api/admin", protected)
        .with_state(storage.clone());

    let audit_stream_state = analytics_handlers::AuditStreamState {
        logger: audit_logger,
        config: config.clone(),
        storage: storage.clone(),
    };

    let federation_stream_state = federation_handlers::FederationStreamState {
        config: config.clone(),
        storage,
    };

    let ws_routes = Router::new()
        .route("/admin/audit/stream", get(analytics_handlers::stream_audit_logs))
        .route("/api/admin/audit/stream", get(analytics_handlers::stream_audit_logs))
        .with_state(audit_stream_state)
        .route("/admin/federation/stream", get(federation_handlers::stream_federation_events))
        .route("/api/admin/federation/stream", get(federation_handlers::stream_federation_events))
        .with_state(federation_stream_state);

    Router::new()
        .merge(auth_routes)
        .merge(admin_prefixed)
        .merge(ws_routes)
}

#[cfg(test)]
mod tests {
    use super::admin_router;
    use crate::audit::AuditLogger;
    use crate::auth::jwt::create_jwt;
    use crate::cache::memory::MemoryCache;
    use crate::config::Config;
    use crate::db::{self, Database};
    use crate::storage::FileStorage;
    use axum::body::{to_bytes, Body};
    use axum::http::{header, Request, StatusCode};
    use std::sync::Arc;
    use tower::ServiceExt;

    #[tokio::test]
    async fn bulk_delete_and_trash_bulk_post_routes_report_partial_errors() {
        let tmp = std::env::temp_dir().join(format!("grav_routes_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let turso = Database::open_turso(tmp.join("turso.db").to_str().unwrap()).await.unwrap();
        let vault = Database::open_vault(tmp.join("vault.db").to_str().unwrap()).await.unwrap();
        let fed = Database::open_federation(tmp.join("fed.db").to_str().unwrap()).await.unwrap();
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
        );

        let conn = turso.conn().unwrap();
        db::buckets::create_bucket(&conn, "edge", "admin").await.unwrap();
        storage.put_object_direct("edge", "ok.txt", b"ok".to_vec(), None).await.unwrap();
        storage.put_object_direct("edge", "locked.txt", b"no".to_vec(), None).await.unwrap();
        db::objects::set_object_legal_hold(&conn, "edge", "locked.txt", "", true, "audit").await.unwrap();

        let token = create_jwt("admin", &cfg.jwt_secret).unwrap();
        let app = admin_router(storage, cfg, audit);

        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/admin/buckets/edge/objects/bulk-delete")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"keys":["ok.txt","locked.txt"]}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body: serde_json::Value =
            serde_json::from_slice(&to_bytes(resp.into_body(), 1024 * 64).await.unwrap()).unwrap();
        assert_eq!(body["success"], false);
        assert_eq!(body["deleted_count"], 1);
        assert_eq!(body["failed_count"], 1);
        assert_eq!(body["errors"][0]["key"], "locked.txt");

        let trash_resp = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/admin/trash-bulk")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"items":[]}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(trash_resp.status(), StatusCode::OK);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
