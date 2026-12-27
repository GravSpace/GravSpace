#![allow(dead_code)]

extern crate turso as libsql;

mod admin;
mod audit;
mod auth;
mod cache;
mod config;
mod crypto;
mod db;
mod error;
mod gdrive;
mod telegram;
mod health;
mod metrics;
mod robots_middleware;
mod s3;
mod storage;
mod vault;
mod workers;

use crate::audit::AuditLogger;
use crate::cache::{memory::MemoryCache, redis::RedisCache, Cache};
use crate::config::Config;
use crate::db::Database;
use crate::storage::FileStorage;
use crate::workers::notifications::Dispatcher;
use axum::{routing::get, Router};
use std::env;
use std::net::SocketAddr;
use std::sync::Arc;
use axum::http::{header, HeaderName, HeaderValue};
use tower_http::cors::{AllowHeaders, AllowMethods, AllowOrigin, Any, CorsLayer};
use tracing::info;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|arg| arg == "--version" || arg == "-v") {
        println!("GravSpace v{VERSION} (Rust core)");
        return Ok(());
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,tower_http=info".into()),
        )
        .init();

    info!("Starting GravSpace v{VERSION} (Rust core)");

    let config = Arc::new(Config::load());
    let _ = metrics::init_metrics();

    let db = Database::open_turso(&config.database_url).await?;
    let vault_db = Database::open_vault(&config.vault_database_url).await?;
    let federation_db = Database::open_federation(&config.federation_database_url).await?;
    let gdrive_db = Database::open_gdrive(&config.gdrive_database_url).await?;
    let telegram_db = Database::open_telegram(&config.telegram_database_url).await?;
    db::migration::migrate_legacy_domains(&db, &vault_db, &federation_db).await?;

    // Seed initial admin user if not present (never overwrite existing admin password)
    if let Ok(conn) = db.conn() {
        let admin_user = db::users::get_user(&conn, "admin").await.unwrap_or(None);
        if admin_user.is_none() {
            let admin_pass = config
                .initial_admin_password
                .as_deref()
                .unwrap_or("admin");
            let hash = bcrypt::hash(admin_pass, bcrypt::DEFAULT_COST).unwrap_or_default();
            let _ = db::users::upsert_user(&conn, "admin", &hash).await;
            info!("Configured initial admin user credentials");

            if let (Some(k_id), Some(secret)) = (
                &config.initial_admin_access_key,
                &config.initial_admin_secret_key,
            ) {
                let _ = db::users::create_access_key(&conn, "admin", k_id, secret).await;
                info!("Seeded initial admin access key");
            }
        }

        // Ensure anonymous user exists in users table for public policies
        let _ = db::users::upsert_user(&conn, "anonymous", "").await;

        // Seed AdministratorAccess policy (full S3 + admin console access)
        let admin_policy = serde_json::json!({
            "Version": "2012-10-17",
            "Statement": [{
                "Effect": "Allow",
                "Action": ["s3:*", "admin:*"],
                "Resource": ["*"]
            }]
        });
        let _ = db::policies::upsert_global_policy(
            &conn,
            "AdministratorAccess",
            &serde_json::to_string(&admin_policy).unwrap_or_default(),
        )
        .await;

        // Seed read-only telemetry & audit viewer template for non-root console users
        let analytics_policy = serde_json::json!({
            "Version": "2012-10-17",
            "Statement": [{
                "Effect": "Allow",
                "Action": ["admin:stats", "admin:audit"],
                "Resource": ["*"]
            }]
        });
        let _ = db::policies::upsert_global_policy(
            &conn,
            "AdminAnalyticsReadOnly",
            &serde_json::to_string(&analytics_policy).unwrap_or_default(),
        )
        .await;
    }

    // Cache: Redis if REDIS_URL configured, otherwise fast In-Memory Moka cache
    let cache: Arc<dyn Cache> = if let Some(ref redis_url) = config.redis_url {
        info!("Using Redis cache at {redis_url}");
        Arc::new(RedisCache::new(redis_url.clone()))
    } else {
        info!("Using In-Memory TTL cache");
        Arc::new(MemoryCache::default())
    };

    let audit_logger = Arc::new(AuditLogger::new("./logs/audit.log", db.clone()));
    let dispatcher = Arc::new(Dispatcher::new(db.clone()));
    let storage = FileStorage::new(
        "./data",
        db.clone(),
        vault_db.clone(),
        federation_db.clone(),
        cache,
        config.clone(),
        Some(audit_logger.clone()),
    )
    .with_dispatcher(dispatcher.clone())
    .with_gdrive_db(gdrive_db.clone())
    .with_telegram_db(telegram_db.clone());

    // Start background workers
    workers::start_workers(storage.clone(), db.clone(), config.clone(), dispatcher.clone());

    let cors = build_cors_layer(&config.cors_origins);

    // Build filtered trace layer to suppress repetitive health check spam
    let trace_layer = tower_http::trace::TraceLayer::new_for_http().make_span_with(
        |request: &axum::http::Request<_>| {
            let path = request.uri().path();
            if path.starts_with("/health") || path == "/metrics" {
                tracing::trace_span!("health_check")
            } else {
                tracing::debug_span!(
                    "request",
                    method = %request.method(),
                    uri = %request.uri(),
                )
            }
        },
    );

    // Build Admin API router
    let admin_app = Router::new()
        .nest("/health", health::health_router())
        .route("/metrics", get(metrics::metrics_handler))
        .merge(admin::routes::admin_router(
            storage.clone(),
            config.clone(),
            audit_logger.clone(),
        ))
        .layer(axum::middleware::from_fn(
            robots_middleware::admin_noindex_header,
        ))
        .layer(axum::extract::DefaultBodyLimit::disable())
        .layer(trace_layer.clone())
        .layer(cors.clone());

    // Build S3 API router
    let s3_app = s3::routes::s3_router(storage.clone())
        .layer(axum::middleware::from_fn(
            robots_middleware::s3_noindex_header,
        ))
        .layer(axum::extract::DefaultBodyLimit::disable())
        .layer(trace_layer)
        .layer(cors);

    let admin_port: u16 = config.admin_port.parse().unwrap_or(8080);
    let s3_port: u16 = config.s3_port.parse().unwrap_or(9000);

    let admin_addr = SocketAddr::from(([0, 0, 0, 0], admin_port));
    let s3_addr = SocketAddr::from(([0, 0, 0, 0], s3_port));

    info!("Admin API listening on {admin_addr}");
    info!("S3 API listening on {s3_addr}");

    let admin_listener = tokio::net::TcpListener::bind(admin_addr).await?;
    let s3_listener = tokio::net::TcpListener::bind(s3_addr).await?;

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let mut admin_rx = shutdown_rx.clone();
    let mut s3_rx = shutdown_rx;

    let mut admin_server = tokio::spawn(async move {
        let _ = axum::serve(
            admin_listener,
            admin_app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            let _ = admin_rx.wait_for(|&v| v).await;
        })
        .await;
    });

    let mut s3_server = tokio::spawn(async move {
        let _ = axum::serve(
            s3_listener,
            s3_app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            let _ = s3_rx.wait_for(|&v| v).await;
        })
        .await;
    });

    tokio::select! {
        _ = shutdown_signal() => {
            info!("Received shutdown signal, draining servers and flushing database WALs...");
        }
        _ = &mut admin_server => {}
        _ = &mut s3_server => {}
    }

    let _ = shutdown_tx.send(true);
    let _ = tokio::join!(admin_server, s3_server);
    let _ = tokio::join!(db.checkpoint(), vault_db.checkpoint(), federation_db.checkpoint());
    info!("All database WAL checkpoints flushed cleanly. Exiting.");

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        } else {
            std::future::pending::<()>().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

fn build_cors_layer(cors_origins: &[String]) -> CorsLayer {
    let explicit_origins: Vec<HeaderValue> = cors_origins
        .iter()
        .filter(|o| o.as_str() != "*")
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    if cors_origins.iter().any(|o| o == "*") || explicit_origins.is_empty() {
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any)
            .expose_headers(Any)
    } else {
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(explicit_origins))
            .allow_methods(AllowMethods::mirror_request())
            .allow_headers(AllowHeaders::mirror_request())
            .expose_headers([
                header::CONTENT_TYPE,
                header::CONTENT_LENGTH,
                header::CONTENT_DISPOSITION,
                header::CONTENT_RANGE,
                header::ETAG,
                header::LAST_MODIFIED,
                HeaderName::from_static("x-amz-version-id"),
                HeaderName::from_static("x-amz-bucket-region"),
                HeaderName::from_static("x-amz-server-side-encryption"),
            ])
            .allow_credentials(true)
    }
}

#[cfg(test)]
mod tests {
    use super::build_cors_layer;
    use axum::{body::Body, http::Request, routing::get, Router};
    use tower::ServiceExt;

    #[tokio::test]
    async fn cors_layer_supports_wildcard_and_explicit_credentialed_origins_without_panic() {
        for origins in [vec!["*".to_string()], vec!["http://localhost:3000".to_string()]] {
            let app = Router::new()
                .route("/health", get(|| async { "ok" }))
                .layer(build_cors_layer(&origins));
            let resp = app
                .oneshot(
                    Request::builder()
                        .uri("/health")
                        .header("origin", "http://localhost:3000")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), axum::http::StatusCode::OK);
        }
    }
}
