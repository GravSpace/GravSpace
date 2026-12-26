use crate::admin::federation_handlers::broadcast_federation_event;
use crate::db::telegram_shares::{
    clear_completed_tasks, create_share, delete_share, list_queue, list_shares,
    retry_failed_tasks, update_share,
};
use crate::error::AppError;
use crate::storage::FileStorage;
use crate::telegram::bucket_sync::reconcile_bucket_share;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::json;

pub async fn list_telegram_shares(State(storage): State<FileStorage>) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    Ok(Json(list_shares(&conn).await?).into_response())
}

#[derive(Deserialize)]
pub struct CreateTelegramSharePayload {
    pub name: String,
    pub source_bucket: String,
    #[serde(default)]
    pub source_prefix: String,
    #[serde(default)]
    pub target_subdir: String,
    pub routing_override: Option<String>,
    #[serde(default = "default_true")]
    pub encrypt_enabled: bool,
    #[serde(default)]
    pub propagate_delete: bool,
    #[serde(default = "default_true")]
    pub sync_existing: bool,
}
fn default_true() -> bool { true }

pub async fn create_telegram_share(
    State(storage): State<FileStorage>,
    Json(payload): Json<CreateTelegramSharePayload>,
) -> Result<Response, AppError> {
    if payload.name.trim().is_empty() || payload.source_bucket.trim().is_empty() {
        return Err(AppError::BadRequest("Share name and source bucket are required".to_string()));
    }
    let conn = storage.telegram_conn()?;
    let id = create_share(
        &conn, payload.name.trim(), payload.source_bucket.trim(), &payload.source_prefix,
        &payload.target_subdir, payload.routing_override.as_deref(),
        payload.encrypt_enabled, payload.propagate_delete,
    ).await?;
    let queued = if payload.sync_existing {
        match reconcile_bucket_share(&storage, id).await {
            Ok(n) => n,
            Err(e) => {
                tracing::warn!("Initial reconcile failed for Telegram share #{id}: {e}");
                0
            }
        }
    } else {
        0
    };
    broadcast_federation_event("telegram_shares_updated", json!({ "share_id": id, "queued_objects": queued }));
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "queued_objects": queued }))).into_response())
}

#[derive(Deserialize)]
pub struct UpdateTelegramSharePayload {
    pub enabled: Option<bool>,
    pub encrypt_enabled: Option<bool>,
    pub propagate_delete: Option<bool>,
    pub routing_override: Option<Option<String>>,
}

pub async fn update_telegram_share(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateTelegramSharePayload>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let ro = payload.routing_override.as_ref().map(|opt| opt.as_deref());
    update_share(&conn, id, payload.enabled, payload.encrypt_enabled, payload.propagate_delete, ro).await?;
    broadcast_federation_event("telegram_shares_updated", json!({ "share_id": id }));
    Ok(Json(json!({ "ok": true })).into_response())
}

pub async fn delete_telegram_share(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    delete_share(&conn, id).await?;
    broadcast_federation_event("telegram_shares_updated", json!({ "share_id": id }));
    Ok(Json(json!({ "deleted": true })).into_response())
}

pub async fn reconcile_telegram_share(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let queued = reconcile_bucket_share(&storage, id).await?;
    Ok(Json(json!({ "queued": queued })).into_response())
}

#[derive(Deserialize)]
pub struct QueueQuery {
    pub status: Option<String>,
    pub search: Option<String>,
    pub page: Option<usize>,
    pub limit: Option<usize>,
}

pub async fn list_telegram_queue(
    State(storage): State<FileStorage>,
    Query(query): Query<QueueQuery>,
) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let all = list_queue(&conn, 500).await?;
    let mut pending = 0_usize;
    let mut syncing = 0_usize;
    let mut completed = 0_usize;
    let mut failed = 0_usize;
    let mut pending_bytes = 0_i64;
    for item in &all {
        match item.status.as_str() {
            "pending" | "waiting_unlock" => { pending += 1; pending_bytes += item.size_bytes; }
            "syncing" => { syncing += 1; pending_bytes += item.size_bytes; }
            "completed" => completed += 1,
            "failed" => failed += 1,
            _ => {}
        }
    }
    let status_filter = query.status.as_deref().unwrap_or("all");
    let q = query.search.as_deref().unwrap_or("").trim().to_ascii_lowercase();
    let filtered: Vec<_> = all.into_iter().filter(|i| {
        let ok_status = match status_filter {
            "all" => true,
            "pending" => i.status == "pending" || i.status == "waiting_unlock",
            other => i.status == other,
        };
        let ok_search = q.is_empty()
            || i.source_key.to_ascii_lowercase().contains(&q)
            || i.source_bucket.to_ascii_lowercase().contains(&q)
            || i.last_error.as_deref().unwrap_or("").to_ascii_lowercase().contains(&q);
        ok_status && ok_search
    }).collect();
    let total = filtered.len();
    let limit = query.limit.unwrap_or(20).clamp(1, 200);
    let page = query.page.unwrap_or(1).max(1);
    let start = (page - 1) * limit;
    let items: Vec<_> = filtered.into_iter().skip(start).take(limit).collect();

    Ok(Json(json!({
        "items": items,
        "total": total,
        "page": page,
        "limit": limit,
        "total_pages": total.div_ceil(limit).max(1),
        "pending_bytes": pending_bytes,
        "counts": {
            "all": pending + syncing + completed + failed,
            "pending": pending,
            "syncing": syncing,
            "completed": completed,
            "failed": failed,
        }
    })).into_response())
}

pub async fn retry_telegram_queue(State(storage): State<FileStorage>) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let retried = retry_failed_tasks(&conn).await?;
    broadcast_federation_event("telegram_queue_updated", json!({ "retried": retried }));
    Ok(Json(json!({ "retried": retried })).into_response())
}

pub async fn clear_telegram_queue(State(storage): State<FileStorage>) -> Result<Response, AppError> {
    let conn = storage.telegram_conn()?;
    let cleared = clear_completed_tasks(&conn).await?;
    Ok(Json(json!({ "cleared": cleared })).into_response())
}
