use crate::auth::middleware::AuthContext;
use crate::db::gdrive_accounts::{
    delete_account, get_effective_oauth_creds, get_settings, list_accounts, update_account_config,
    update_settings, upsert_account, UpsertGDriveAccount,
};
use crate::error::AppError;
use crate::gdrive::client::{ensure_folder, fetch_about};
use crate::gdrive::oauth::{
    build_auth_url, exchange_code, refresh_access_token, sign_oauth_state, verify_oauth_state,
};
use crate::gdrive::router::{available_bytes, RoutingStrategy};
use crate::gdrive::sync_service::refresh_account_quota_and_root;
use crate::storage::FileStorage;
use crate::vault::crypto::encrypt_secret;
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    Extension, Json,
};
use serde::Deserialize;
use serde_json::json;

fn build_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

fn resolve_oauth_redirect_uri(headers: &HeaderMap, config_host: &str, custom: Option<&str>) -> String {
    if let Some(c) = custom {
        let trimmed = c.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        return format!("{}/api/admin/gdrive/oauth/callback", origin.trim_end_matches('/'));
    }
    if let Some(host) = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get(header::HOST))
        .and_then(|v| v.to_str().ok())
    {
        let proto = headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("http");
        return format!("{proto}://{host}/api/admin/gdrive/oauth/callback");
    }
    let base = if config_host.trim().is_empty() {
        "http://localhost:8080".to_string()
    } else {
        config_host.trim_end_matches('/').to_string()
    };
    format!("{base}/api/admin/gdrive/oauth/callback")
}

pub async fn get_overview(State(storage): State<FileStorage>) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let settings = get_settings(&conn, &storage.config).await?;
    let accounts = list_accounts(&conn).await?;

    let mut total_limit_bytes: i64 = 0;
    let mut total_usage_bytes: i64 = 0;
    let mut total_free_bytes: i64 = 0;
    let mut unlimited_accounts: usize = 0;
    let mut active_accounts: usize = 0;

    let account_views: Vec<serde_json::Value> = accounts
        .iter()
        .map(|acc| {
            if acc.enabled {
                active_accounts += 1;
            }
            if acc.quota_limit_bytes <= 0 {
                if acc.enabled {
                    unlimited_accounts += 1;
                }
                total_usage_bytes += acc.quota_usage_bytes;
            } else {
                total_limit_bytes += acc.quota_limit_bytes;
                total_usage_bytes += acc.quota_usage_bytes;
                total_free_bytes += (acc.quota_limit_bytes - acc.quota_usage_bytes).max(0);
            }
            let free = available_bytes(acc);
            json!({
                "id": acc.id,
                "email": acc.email,
                "display_name": acc.display_name,
                "avatar_url": acc.avatar_url,
                "root_folder_id": acc.root_folder_id,
                "quota_limit_bytes": acc.quota_limit_bytes,
                "quota_usage_bytes": acc.quota_usage_bytes,
                "quota_drive_bytes": acc.quota_drive_bytes,
                "quota_trash_bytes": acc.quota_trash_bytes,
                "quota_free_bytes": free,
                "is_unlimited": acc.quota_limit_bytes <= 0,
                "priority_order": acc.priority_order,
                "enabled": acc.enabled,
                "status": acc.status,
                "last_error": acc.last_error,
                "last_synced_at": acc.last_synced_at,
                "created_at": acc.created_at,
            })
        })
        .collect();

    Ok((
        StatusCode::OK,
        Json(json!({
            "summary": {
                "total_accounts": accounts.len(),
                "active_accounts": active_accounts,
                "unlimited_accounts": unlimited_accounts,
                "total_limit_bytes": total_limit_bytes,
                "total_usage_bytes": total_usage_bytes,
                "total_free_bytes": total_free_bytes,
            },
            "settings": settings,
            "accounts": account_views,
        })),
    )
        .into_response())
}

#[derive(Deserialize)]
pub struct UpdateSettingsPayload {
    pub routing_strategy: Option<String>,
    pub root_folder_name: Option<String>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
}

pub async fn update_pool_settings(
    State(storage): State<FileStorage>,
    Json(payload): Json<UpdateSettingsPayload>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let current = get_settings(&conn, &storage.config).await?;
    let strategy = payload
        .routing_strategy
        .as_deref()
        .map(|s| RoutingStrategy::parse(s).as_str().to_string())
        .unwrap_or(current.routing_strategy);
    let root_name = payload
        .root_folder_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&current.root_folder_name)
        .to_string();

    update_settings(
        &conn,
        &strategy,
        &root_name,
        payload.client_id.as_deref(),
        payload.client_secret.as_deref(),
    )
    .await?;

    let updated = get_settings(&conn, &storage.config).await?;
    Ok((StatusCode::OK, Json(updated)).into_response())
}

#[derive(Deserialize)]
pub struct OAuthStartQuery {
    pub redirect_uri: Option<String>,
    pub login_hint: Option<String>,
}

pub async fn oauth_start(
    State(storage): State<FileStorage>,
    Extension(ctx): Extension<AuthContext>,
    headers: HeaderMap,
    Query(query): Query<OAuthStartQuery>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let (client_id, _) = get_effective_oauth_creds(&conn, &storage.config).await?;
    let redirect_uri = resolve_oauth_redirect_uri(
        &headers,
        &storage.config.server_host,
        query.redirect_uri.as_deref(),
    );
    let state = sign_oauth_state(&storage.config.jwt_secret, &ctx.username, &redirect_uri)?;
    let auth_url = build_auth_url(
        &client_id,
        &redirect_uri,
        &state,
        query.login_hint.as_deref(),
    );
    Ok((StatusCode::OK, Json(json!({ "auth_url": auth_url, "redirect_uri": redirect_uri }))).into_response())
}

#[derive(Deserialize)]
pub struct OAuthCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

pub async fn oauth_callback(
    State(storage): State<FileStorage>,
    headers: HeaderMap,
    Query(params): Query<OAuthCallbackQuery>,
) -> Result<Response, AppError> {
    if let Some(err) = params.error {
        return Ok(Html(format!(
            "<html><body><script>window.opener?.postMessage({{type:'gdrive_oauth_error',error:{:?}}},'*');window.close();</script><p>Google OAuth error: {err}</p></body></html>",
            err
        ))
        .into_response());
    }

    let state = params
        .state
        .as_deref()
        .ok_or_else(|| AppError::BadRequest("Missing OAuth state".to_string()))?;
    let (_username, signed_redirect_uri) = verify_oauth_state(&storage.config.jwt_secret, state)?;
    let code = params
        .code
        .as_deref()
        .ok_or_else(|| AppError::BadRequest("Missing authorization code".to_string()))?;

    let conn = storage.gdrive_conn()?;
    let settings = get_settings(&conn, &storage.config).await?;
    let (client_id, client_secret) = get_effective_oauth_creds(&conn, &storage.config).await?;
    let redirect_uri = if !signed_redirect_uri.is_empty() {
        signed_redirect_uri
    } else {
        resolve_oauth_redirect_uri(&headers, &storage.config.server_host, None)
    };
    let http = build_http_client();

    let token_res = exchange_code(&http, &client_id, &client_secret, code, &redirect_uri).await?;
    let about = fetch_about(&http, &token_res.access_token).await?;
    let root_id = ensure_folder(&http, &token_res.access_token, "root", &settings.root_folder_name).await?;

    let enc_access = encrypt_secret(token_res.access_token.as_bytes())?;
    let enc_refresh = match token_res.refresh_token.as_deref() {
        Some(rt) if !rt.is_empty() => encrypt_secret(rt.as_bytes())?,
        _ => String::new(),
    };
    let expires_at = chrono::Utc::now().timestamp() + token_res.expires_in.unwrap_or(3500);

    upsert_account(
        &conn,
        &UpsertGDriveAccount {
            email: &about.email,
            display_name: &about.display_name,
            avatar_url: &about.avatar_url,
            access_token_enc: &enc_access,
            refresh_token_enc: &enc_refresh,
            token_expires_at: expires_at,
            root_folder_id: &root_id,
            quota_limit_bytes: about.quota_limit_bytes,
            quota_usage_bytes: about.quota_usage_bytes,
            quota_drive_bytes: about.quota_drive_bytes,
            quota_trash_bytes: about.quota_trash_bytes,
        },
    )
    .await?;

    Ok(Html(format!(
        "<html><body style='font-family:sans-serif;padding:24px'><h3>Connected Google Drive: {}</h3><p>You can close this window.</p><script>if(window.opener){{window.opener.postMessage({{type:'gdrive_oauth_success',email:{:?}}},'*');setTimeout(()=>window.close(),400);}}else{{window.location.replace('/admin/gdrive?connected=1');}}</script></body></html>",
        about.email, about.email
    ))
    .into_response())
}

#[derive(Deserialize)]
pub struct ManualConnectPayload {
    pub refresh_token: String,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
}

pub async fn connect_manual_account(
    State(storage): State<FileStorage>,
    Json(payload): Json<ManualConnectPayload>,
) -> Result<Response, AppError> {
    let rt = payload.refresh_token.trim();
    if rt.is_empty() {
        return Err(AppError::BadRequest("refresh_token is required".to_string()));
    }

    let conn = storage.gdrive_conn()?;
    let settings = get_settings(&conn, &storage.config).await?;
    let (default_cid, default_csec) = get_effective_oauth_creds(&conn, &storage.config)
        .await
        .unwrap_or_default();
    let cid = payload.client_id.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&default_cid);
    let csec = payload.client_secret.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&default_csec);
    if cid.is_empty() || csec.is_empty() {
        return Err(AppError::BadRequest(
            "Provide Google client_id and client_secret in Pool Settings or this form".to_string(),
        ));
    }

    if payload.client_id.is_some() || payload.client_secret.is_some() {
        let _ = update_settings(
            &conn,
            &settings.routing_strategy,
            &settings.root_folder_name,
            Some(cid),
            Some(csec),
        )
        .await;
    }

    let http = build_http_client();
    let token_res = refresh_access_token(&http, cid, csec, rt).await?;
    let about = fetch_about(&http, &token_res.access_token).await?;
    let root_id = ensure_folder(&http, &token_res.access_token, "root", &settings.root_folder_name).await?;

    let enc_access = encrypt_secret(token_res.access_token.as_bytes())?;
    let enc_refresh = encrypt_secret(rt.as_bytes())?;
    let expires_at = chrono::Utc::now().timestamp() + token_res.expires_in.unwrap_or(3500);

    let id = upsert_account(
        &conn,
        &UpsertGDriveAccount {
            email: &about.email,
            display_name: &about.display_name,
            avatar_url: &about.avatar_url,
            access_token_enc: &enc_access,
            refresh_token_enc: &enc_refresh,
            token_expires_at: expires_at,
            root_folder_id: &root_id,
            quota_limit_bytes: about.quota_limit_bytes,
            quota_usage_bytes: about.quota_usage_bytes,
            quota_drive_bytes: about.quota_drive_bytes,
            quota_trash_bytes: about.quota_trash_bytes,
        },
    )
    .await?;

    Ok((StatusCode::CREATED, Json(json!({ "id": id, "email": about.email }))).into_response())
}

pub async fn refresh_account(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let settings = get_settings(&conn, &storage.config).await?;
    let http = build_http_client();
    refresh_account_quota_and_root(&conn, &storage.config, &http, id, &settings.root_folder_name)
        .await?;
    Ok((StatusCode::OK, Json(json!({ "success": true }))).into_response())
}

#[derive(Deserialize)]
pub struct UpdateAccountPayload {
    pub enabled: Option<bool>,
    pub priority_order: Option<i64>,
}

pub async fn update_account(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateAccountPayload>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    update_account_config(&conn, id, payload.enabled, payload.priority_order).await?;
    Ok((StatusCode::OK, Json(json!({ "success": true }))).into_response())
}

pub async fn remove_account(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    delete_account(&conn, id).await?;
    Ok((StatusCode::OK, Json(json!({ "success": true }))).into_response())
}
