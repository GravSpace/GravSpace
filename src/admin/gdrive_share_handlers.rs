use crate::admin::federation_handlers::broadcast_federation_event;
use crate::db;
use crate::db::gdrive_share_states::{
    list_queue_paginated, update_share_config, UpdateGDriveShareConfig,
};
use crate::db::gdrive_shares::{
    clear_completed_tasks, create_share, delete_share, enqueue_task, list_queue, list_shares,
    retry_failed_tasks,
};
use crate::error::AppError;
use crate::gdrive::router::RoutingStrategy;
use crate::gdrive::sync_service::{compute_gdrive_destination, reconcile_bucket_share};
use crate::storage::FileStorage;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::json;

pub async fn list_gdrive_shares(State(storage): State<FileStorage>) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let shares = list_shares(&conn).await?;
    Ok((StatusCode::OK, Json(shares)).into_response())
}

#[derive(Deserialize)]
pub struct CreateGDriveSharePayload {
    pub name: String,
    pub source_bucket: String,
    #[serde(default)]
    pub source_prefix: String,
    #[serde(default)]
    pub target_subdir: String,
    pub routing_override: Option<String>,
    #[serde(default)]
    pub propagate_delete: bool,
    #[serde(default = "default_true")]
    pub sync_existing: bool,
}

fn default_true() -> bool {
    true
}

pub async fn create_gdrive_share(
    State(storage): State<FileStorage>,
    Json(payload): Json<CreateGDriveSharePayload>,
) -> Result<Response, AppError> {
    let name = payload.name.trim();
    let bucket = payload.source_bucket.trim();
    if name.is_empty() || bucket.is_empty() {
        return Err(AppError::BadRequest(
            "name and source_bucket are required".to_string(),
        ));
    }

    let target_subdir = if payload.target_subdir.trim().is_empty() {
        bucket.to_string()
    } else {
        payload.target_subdir.trim_matches('/').to_string()
    };
    let routing = payload
        .routing_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| RoutingStrategy::parse(s).as_str().to_string());

    let conn = storage.gdrive_conn()?;
    let id = create_share(
        &conn,
        name,
        bucket,
        &payload.source_prefix,
        &target_subdir,
        routing.as_deref(),
        payload.propagate_delete,
    )
    .await?;

    let queued = if payload.sync_existing {
        reconcile_bucket_share(&storage, id).await.unwrap_or(0)
    } else {
        0
    };
    broadcast_federation_event(
        "gdrive_shares_changed",
        json!({ "action": "created", "id": id, "queued_objects": queued }),
    );

    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id, "queued_objects": queued })),
    )
        .into_response())
}

#[derive(Deserialize)]
pub struct UpdateGDriveSharePayload {
    pub name: Option<String>,
    pub source_prefix: Option<String>,
    pub target_subdir: Option<String>,
    pub enabled: Option<bool>,
    pub propagate_delete: Option<bool>,
    pub routing_override: Option<Option<String>>,
}

pub async fn update_gdrive_share(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateGDriveSharePayload>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let normalized_routing = payload.routing_override.as_ref().map(|opt| {
        opt.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| RoutingStrategy::parse(s).as_str())
    });
    update_share_config(
        &conn,
        id,
        UpdateGDriveShareConfig {
            name: payload.name.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            source_prefix: payload.source_prefix.as_deref(),
            target_subdir: payload.target_subdir.as_deref(),
            routing_override: normalized_routing,
            propagate_delete: payload.propagate_delete,
            enabled: payload.enabled,
        },
    )
    .await?;
    broadcast_federation_event(
        "gdrive_shares_changed",
        json!({ "action": "updated", "id": id }),
    );
    Ok((StatusCode::OK, Json(json!({ "success": true }))).into_response())
}

pub async fn delete_gdrive_share(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    delete_share(&conn, id).await?;
    broadcast_federation_event(
        "gdrive_shares_changed",
        json!({ "action": "deleted", "id": id }),
    );
    Ok((StatusCode::OK, Json(json!({ "success": true }))).into_response())
}

pub async fn reconcile_gdrive_share(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let queued = reconcile_bucket_share(&storage, id).await?;
    broadcast_federation_event(
        "gdrive_shares_changed",
        json!({ "action": "reconciled", "id": id, "queued": queued }),
    );
    Ok((StatusCode::OK, Json(json!({ "queued": queued }))).into_response())
}

#[derive(Deserialize)]
pub struct ShareBucketToGDrivePayload {
    #[serde(default)]
    pub source_prefix: String,
    #[serde(default)]
    pub target_subdir: String,
    pub mode: Option<String>,
    pub name: Option<String>,
    pub routing_override: Option<String>,
    #[serde(default)]
    pub propagate_delete: bool,
}

/// Shares a whole bucket, folder prefix, or single key to gDrive either as a one-time push or a live auto-sync rule.
pub async fn share_bucket_to_gdrive(
    State(storage): State<FileStorage>,
    Path(bucket): Path<String>,
    Json(payload): Json<ShareBucketToGDrivePayload>,
) -> Result<Response, AppError> {
    let target_subdir = if payload.target_subdir.trim().is_empty() {
        bucket.clone()
    } else {
        payload.target_subdir.trim_matches('/').to_string()
    };
    let routing = payload
        .routing_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| RoutingStrategy::parse(s).as_str().to_string());

    let mode = payload.mode.as_deref().unwrap_or("once");
    if mode.eq_ignore_ascii_case("live") {
        let g_conn = storage.gdrive_conn()?;
        let rule_name = payload
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                if payload.source_prefix.trim().is_empty() {
                    format!("{bucket} -> gDrive/{target_subdir}")
                } else {
                    format!("{bucket}/{} -> gDrive/{target_subdir}", payload.source_prefix.trim_matches('/'))
                }
            });
        let id = create_share(
            &g_conn,
            &rule_name,
            &bucket,
            &payload.source_prefix,
            &target_subdir,
            routing.as_deref(),
            payload.propagate_delete,
        )
        .await?;
        let queued = reconcile_bucket_share(&storage, id).await.unwrap_or(0);
        broadcast_federation_event(
            "gdrive_shares_changed",
            json!({ "action": "created", "id": id, "queued": queued }),
        );
        return Ok((
            StatusCode::CREATED,
            Json(json!({ "mode": "live", "share_id": id, "queued": queued })),
        )
            .into_response());
    }

    let meta_conn = storage.conn()?;
    let g_conn = storage.gdrive_conn()?;
    let clean_pfx = payload.source_prefix.trim_start_matches('/');
    let objects = db::objects::list_objects(&meta_conn, &bucket, clean_pfx).await?;
    let mut queued = 0;

    for obj in objects {
        if obj.key.ends_with('/') || obj.content_type.as_deref() == Some("application/x-directory") {
            continue;
        }
        let clean_key = obj.key.trim_start_matches('/');
        let (subdir, fname) = compute_gdrive_destination(
            clean_pfx.trim_end_matches('/'),
            &target_subdir,
            clean_key,
        );
        if fname.is_empty() {
            continue;
        }
        enqueue_task(
            &g_conn,
            None,
            &bucket,
            clean_key,
            &subdir,
            &fname,
            "upload",
            obj.size,
            obj.content_hash.as_deref().unwrap_or(""),
            routing.as_deref(),
        )
        .await?;
        queued += 1;
    }

    if queued > 0 {
        broadcast_federation_event(
            "gdrive_queue_updated",
            json!({ "bucket": bucket, "queued": queued, "mode": "once" }),
        );
    }

    Ok((
        StatusCode::ACCEPTED,
        Json(json!({ "mode": "once", "queued": queued, "target_subdir": target_subdir })),
    )
        .into_response())
}

#[derive(Deserialize, Default)]
pub struct GDriveQueueQuery {
    pub status: Option<String>,
    pub q: Option<String>,
    pub share_id: Option<i64>,
    pub page: Option<i64>,
    pub limit: Option<i64>,
    pub paginated: Option<bool>,
}

pub async fn list_gdrive_queue(
    State(storage): State<FileStorage>,
    Query(query): Query<GDriveQueueQuery>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    if query.page.is_some() || query.paginated == Some(true) {
        let res = list_queue_paginated(
            &conn,
            query.status.as_deref(),
            query.q.as_deref(),
            query.share_id,
            query.page.unwrap_or(1),
            query.limit.unwrap_or(25),
        )
        .await?;
        Ok((StatusCode::OK, Json(res)).into_response())
    } else {
        let items = list_queue(&conn, query.limit.unwrap_or(100)).await?;
        Ok((StatusCode::OK, Json(items)).into_response())
    }
}

pub async fn retry_gdrive_queue(State(storage): State<FileStorage>) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let count = retry_failed_tasks(&conn).await?;
    broadcast_federation_event("gdrive_queue_updated", json!({ "action": "retry", "retried": count }));
    Ok((StatusCode::OK, Json(json!({ "retried": count }))).into_response())
}

pub async fn clear_gdrive_queue(State(storage): State<FileStorage>) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let count = clear_completed_tasks(&conn).await?;
    broadcast_federation_event("gdrive_queue_updated", json!({ "action": "clear", "cleared": count }));
    Ok((StatusCode::OK, Json(json!({ "cleared": count }))).into_response())
}
