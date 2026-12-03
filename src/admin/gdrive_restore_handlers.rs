use crate::admin::federation_handlers::broadcast_federation_event;
use crate::db::gdrive_restore_jobs::{
    estimate_restore_scope, get_restore_job, list_indexed_folders, list_restore_jobs,
};
use crate::db::gdrive_restore_logs::{
    insert_restore_log, list_restore_job_items, list_restore_logs, retry_single_restore_item,
    NewRestoreLog,
};
use crate::db::gdrive_restore_state::{control_restore_job, delete_restore_job};
use crate::error::AppError;
use crate::gdrive::restore_worker::{notify_restore_worker, remove_part_files};
use crate::storage::FileStorage;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub struct FolderListQuery {
    pub account_id: Option<i64>,
}

#[derive(Deserialize)]
pub struct EstimateQuery {
    #[serde(default)]
    pub prefix: String,
    pub account_id: Option<i64>,
}

#[derive(Deserialize)]
pub struct RestoreLogsQuery {
    pub job_id: Option<i64>,
    pub level: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Deserialize)]
pub struct RestoreItemsQuery {
    pub status: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Deserialize)]
pub struct RetryJobQuery {
    pub item_id: Option<i64>,
}

/// Lists unique `/gDrive` folder prefixes indexed in `db/gdrive.db`.
pub async fn list_restore_folders(
    State(storage): State<FileStorage>,
    Query(q): Query<FolderListQuery>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let folders = list_indexed_folders(&conn, q.account_id).await?;
    Ok((StatusCode::OK, Json(json!({ "folders": folders }))).into_response())
}

/// Estimates total files, native Google Docs skipped count, and bytes under a restore prefix.
pub async fn estimate_restore(
    State(storage): State<FileStorage>,
    Query(q): Query<EstimateQuery>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let est = estimate_restore_scope(&conn, &q.prefix, q.account_id).await?;
    Ok((StatusCode::OK, Json(est)).into_response())
}

/// Returns recent background restore jobs ordered newest-first.
pub async fn list_jobs(State(storage): State<FileStorage>) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let jobs = list_restore_jobs(&conn, 50).await?;
    Ok((StatusCode::OK, Json(jobs)).into_response())
}

async fn run_job_action(
    storage: FileStorage,
    id: i64,
    action: &str,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let job = control_restore_job(&conn, id, action)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Restore job #{id} not found")))?;

    if action == "cancel" {
        cleanup_job_staged_parts(&storage, &conn, id).await;
    } else if matches!(action, "resume" | "retry") {
        notify_restore_worker();
    }
    let event_type = match action {
        "pause" => "job_paused",
        "resume" => "job_resumed",
        "cancel" => "job_cancelled",
        _ => "job_retried",
    };
    let msg = format!("Operator triggered '{action}' on restore job #{}", job.id);
    let _ = insert_restore_log(
        &conn,
        &NewRestoreLog {
            job_id: Some(job.id),
            item_id: None,
            level: if action == "cancel" { "warn" } else { "info" },
            event_type,
            source_path: &job.source_prefix,
            target_key: &job.target_bucket,
            message: &msg,
        },
    )
    .await;
    if let Some(ref audit) = storage.audit {
        audit
            .log(
                Some("admin"),
                "gdrive:RestoreJobControl",
                &format!("restore-job/{id}"),
                action,
                None,
                None,
                Some(&msg),
            )
            .await;
    }
    broadcast_federation_event(
        "gdrive_restore_updated",
        json!({ "job_id": job.id, "status": job.status }),
    );
    Ok((StatusCode::OK, Json(job)).into_response())
}

/// Returns chronological process logs for restore jobs or unscoped fast-path sync restores.
pub async fn list_restore_logs_handler(
    State(storage): State<FileStorage>,
    Query(q): Query<RestoreLogsQuery>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    let logs = list_restore_logs(&conn, q.job_id, q.level.as_deref(), q.limit.unwrap_or(200)).await?;
    Ok((StatusCode::OK, Json(logs)).into_response())
}

/// Lists per-file queue items and statuses for a given restore job.
pub async fn list_job_items_handler(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
    Query(q): Query<RestoreItemsQuery>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    if get_restore_job(&conn, id).await?.is_none() {
        return Err(AppError::NotFound(format!("Restore job #{id} not found")));
    }
    let items = list_restore_job_items(&conn, id, q.status.as_deref(), q.limit.unwrap_or(250)).await?;
    Ok((StatusCode::OK, Json(items)).into_response())
}

async fn cleanup_job_staged_parts(storage: &FileStorage, conn: &turso::Connection, job_id: i64) {
    if let Ok(mut rows) = conn
        .query(
            "SELECT id FROM gdrive_restore_items WHERE job_id = ?1",
            libsql::params![job_id],
        )
        .await
    {
        let mut ids = Vec::new();
        while let Ok(Some(row)) = rows.next().await {
            if let Ok(item_id) = row.get::<i64>(0) {
                ids.push(item_id);
            }
        }
        remove_part_files(storage, &ids).await;
    }
}

pub async fn pause_job(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    run_job_action(storage, id, "pause").await
}

pub async fn resume_job(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    run_job_action(storage, id, "resume").await
}

pub async fn cancel_job(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    run_job_action(storage, id, "cancel").await
}

pub async fn retry_job(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
    Query(q): Query<RetryJobQuery>,
) -> Result<Response, AppError> {
    if let Some(item_id) = q.item_id {
        let conn = storage.gdrive_conn()?;
        let job = retry_single_restore_item(&conn, id, item_id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("Restore job #{id} not found")))?;
        let msg = format!("Operator retried failed item #{item_id} on job #{id}");
        let _ = insert_restore_log(
            &conn,
            &NewRestoreLog {
                job_id: Some(id), item_id: Some(item_id), level: "info", event_type: "item_retry",
                source_path: &job.source_prefix, target_key: &job.target_bucket, message: &msg,
            },
        ).await;
        if let Some(ref audit) = storage.audit {
            audit.log(Some("admin"), "gdrive:RestoreJobControl", &format!("restore-job/{id}/item/{item_id}"), "retry", None, None, Some(&msg)).await;
        }
        notify_restore_worker();
        broadcast_federation_event("gdrive_restore_updated", json!({ "job_id": job.id, "status": job.status }));
        return Ok((StatusCode::OK, Json(job)).into_response());
    }
    run_job_action(storage, id, "retry").await
}

pub async fn remove_job(
    State(storage): State<FileStorage>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let conn = storage.gdrive_conn()?;
    if get_restore_job(&conn, id).await?.is_none() {
        return Err(AppError::NotFound(format!("Restore job #{id} not found")));
    }
    cleanup_job_staged_parts(&storage, &conn, id).await;
    delete_restore_job(&conn, id).await?;
    broadcast_federation_event(
        "gdrive_restore_updated",
        json!({ "job_id": id, "status": "deleted" }),
    );
    Ok((StatusCode::OK, Json(json!({ "deleted": true }))).into_response())
}

#[cfg(test)]
#[path = "gdrive_restore_handlers_tests.rs"]
mod tests;
