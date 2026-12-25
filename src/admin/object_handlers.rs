use std::collections::{HashMap, HashSet};
use crate::db;
use crate::error::AppError;
use crate::storage::{object_stream_ops::open_object_byte_stream, FileStorage};
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub struct ListObjectsQuery {
    pub prefix: Option<String>,
    pub delimiter: Option<String>,
    pub search: Option<String>,
    pub versions: Option<bool>,
}

fn format_utc_timestamp(raw: &str) -> String {
    crate::s3::xml::format_s3_timestamp(raw)
}

pub async fn list_objects(
    State(storage): State<FileStorage>,
    Path(bucket): Path<String>,
    Query(query): Query<ListObjectsQuery>,
) -> Result<Response, AppError> {
    let conn = storage.db.conn()?;
    let prefix = query.prefix.unwrap_or_default().trim_start_matches('/').to_string();
    let delimiter = query.delimiter.unwrap_or_default();
    let raw_objects = crate::workers::sync_discovery::list_all_objects(&conn, &bucket, &prefix).await?;

    let mut objects = Vec::new();
    let mut common_prefixes = Vec::new();
    let mut seen_prefixes = HashSet::new();
    let mut db_prefixes = HashSet::new();
    let mut known_direct_files = HashSet::new();
    let search_lower = query
        .search
        .as_deref()
        .filter(|q| !q.is_empty())
        .map(|q| q.to_lowercase());

    for o in raw_objects {
        let clean_key = o.key.trim_start_matches('/');
        if let Some(ref q) = search_lower {
            if !clean_key.to_lowercase().contains(q) {
                continue;
            }
        }

        // Folder grouping with delimiter
        if !delimiter.is_empty() {
            let rel = clean_key.strip_prefix(&prefix).unwrap_or(clean_key);
            if let Some((dir, _)) = rel.split_once(&delimiter) {
                let full_prefix = format!("{prefix}{dir}{delimiter}");
                db_prefixes.insert(full_prefix.clone());
                if seen_prefixes.insert(full_prefix.clone()) {
                    common_prefixes.push(full_prefix);
                }
                continue;
            }
        }
        known_direct_files.insert(clean_key.to_string());

        let mod_utc = format_utc_timestamp(&o.modified_at);
        objects.push(json!({
            "Key": clean_key,
            "key": clean_key,
            "Size": o.size,
            "size": o.size,
            "ETag": o.etag,
            "etag": o.etag,
            "ContentType": o.content_type,
            "content_type": o.content_type,
            "ModTime": mod_utc,
            "LastModified": mod_utc,
            "modified_at": mod_utc,
            "VersionID": o.version_id,
            "version_id": o.version_id,
            "IsLatest": o.is_latest,
            "is_latest": o.is_latest,
            "LockMode": o.lock_mode,
            "lock_mode": o.lock_mode,
            "LockUntil": o.retain_until_date,
            "lock_until": o.retain_until_date,
            "LegalHold": o.legal_hold,
            "legal_hold": o.legal_hold,
        }));
    }

    if delimiter == "/" {
        let versioning_enabled = db::buckets::get_bucket_versioning(&conn, &bucket)
            .await
            .unwrap_or(false);
        let root = storage.root.clone();
        let bucket_c = bucket.clone();
        let prefix_c = prefix.clone();
        let known_c = known_direct_files;
        let scan = tokio::task::spawn_blocking(move || {
            crate::workers::sync_discovery::scan_disk_prefix(
                &root,
                &bucket_c,
                &prefix_c,
                &known_c,
                versioning_enabled,
            )
        })
        .await
        .unwrap_or_default();

        let has_new_folder = scan.folders.iter().any(|f| !db_prefixes.contains(f));
        for folder in scan.folders {
            if let Some(ref q) = search_lower {
                if !folder.to_lowercase().contains(q) {
                    continue;
                }
            }
            if seen_prefixes.insert(folder.clone()) {
                common_prefixes.push(folder);
            }
        }
        common_prefixes.sort();
        if search_lower.is_none() && (has_new_folder || scan.has_unindexed_files) {
            crate::workers::sync_discovery::schedule_bucket_sync(storage.clone(), bucket.clone());
        }
    }

    let mut versions = Vec::new();
    if query.versions == Some(true) {
        let raw_versions = db::objects::list_object_versions(&conn, &bucket, &prefix).await?;
        for v in raw_versions {
            let clean_key = v.key.trim_start_matches('/');
            if let Some(ref q) = query.search {
                if !q.is_empty() && !clean_key.to_lowercase().contains(&q.to_lowercase()) {
                    continue;
                }
            }
            let mod_utc = format_utc_timestamp(&v.modified_at);
            versions.push(json!({
                "Key": clean_key,
                "key": clean_key,
                "Size": v.size,
                "size": v.size,
                "ETag": v.etag,
                "etag": v.etag,
                "ContentType": v.content_type,
                "content_type": v.content_type,
                "ModTime": mod_utc,
                "LastModified": mod_utc,
                "modified_at": mod_utc,
                "VersionID": v.version_id,
                "version_id": v.version_id,
                "IsLatest": v.is_latest,
                "is_latest": v.is_latest,
                "LockMode": v.lock_mode,
                "lock_mode": v.lock_mode,
                "LockUntil": v.retain_until_date,
                "lock_until": v.retain_until_date,
                "LegalHold": v.legal_hold,
                "legal_hold": v.legal_hold,
            }));
        }
    }

    Ok((
        StatusCode::OK,
        Json(json!({
            "objects": objects,
            "versions": versions,
            "common_prefixes": common_prefixes,
        })),
    )
        .into_response())
}

#[derive(Deserialize, Default)]
pub struct ObjectVersionQuery {
    pub version_id: Option<String>,
    #[serde(rename = "versionId")]
    pub version_id_camel: Option<String>,
}

pub async fn get_object(
    State(storage): State<FileStorage>,
    Path((bucket, key)): Path<(String, String)>,
    Query(query): Query<ObjectVersionQuery>,
) -> Result<Response, AppError> {
    let vid = query.version_id.as_deref().or(query.version_id_camel.as_deref());
    let (mut res, meta) = if let Some((path, total_len, meta)) =
        storage.resolve_raw_object_path(&bucket, &key, vid).await?
    {
        let mut r = Response::builder()
            .status(StatusCode::OK)
            .body(Body::from_stream(open_object_byte_stream(path)))
            .map_err(|e| AppError::Internal(e.to_string()))?;
        r.headers_mut()
            .insert(header::CONTENT_LENGTH, (total_len.max(0) as u64).into());
        (r, meta)
    } else {
        let (data, meta, _) = storage.get_object(&bucket, &key, vid, None).await?;
        ((StatusCode::OK, data).into_response(), meta)
    };
    let content_type = if meta.content_type.is_empty() || meta.content_type == "application/octet-stream" {
        mime_guess::from_path(&key)
            .first_or_octet_stream()
            .to_string()
    } else {
        meta.content_type
    };

    if let Ok(val) = content_type.parse() {
        res.headers_mut().insert(header::CONTENT_TYPE, val);
    }
    if !meta.etag.is_empty() {
        if let Ok(val) = format!("\"{}\"", meta.etag).parse() {
            res.headers_mut().insert(header::ETAG, val);
        }
    }
    if let Ok(val) = "public, max-age=3600".parse() {
        res.headers_mut().insert(header::CACHE_CONTROL, val);
    }
    Ok(res)
}

pub async fn download_object(
    State(storage): State<FileStorage>,
    Path((bucket, key)): Path<(String, String)>,
    Query(query): Query<ObjectVersionQuery>,
) -> Result<Response, AppError> {
    let vid = query.version_id.as_deref().or(query.version_id_camel.as_deref());
    let (mut res, meta) = if let Some((path, total_len, meta)) =
        storage.resolve_raw_object_path(&bucket, &key, vid).await?
    {
        let mut r = Response::builder()
            .status(StatusCode::OK)
            .body(Body::from_stream(open_object_byte_stream(path)))
            .map_err(|e| AppError::Internal(e.to_string()))?;
        r.headers_mut()
            .insert(header::CONTENT_LENGTH, (total_len.max(0) as u64).into());
        (r, meta)
    } else {
        let (data, meta, _) = storage.get_object(&bucket, &key, vid, None).await?;
        ((StatusCode::OK, data).into_response(), meta)
    };
    let filename = key.split('/').next_back().unwrap_or(&key);
    let content_type = if meta.content_type.is_empty() || meta.content_type == "application/octet-stream" {
        mime_guess::from_path(&key)
            .first_or_octet_stream()
            .to_string()
    } else {
        meta.content_type
    };

    if let Ok(val) = content_type.parse() {
        res.headers_mut().insert(header::CONTENT_TYPE, val);
    }
    if let Ok(val) = format!("attachment; filename=\"{filename}\"").parse() {
        res.headers_mut().insert(header::CONTENT_DISPOSITION, val);
    }
    if !meta.etag.is_empty() {
        if let Ok(val) = format!("\"{}\"", meta.etag).parse() {
            res.headers_mut().insert(header::ETAG, val);
        }
    }
    Ok(res)
}

fn is_replicated_request(headers: &HeaderMap) -> bool {
    headers
        .get("x-gravspace-replicated")
        .and_then(|v| v.to_str().ok())
        == Some("1")
}

pub async fn put_object(
    State(storage): State<FileStorage>,
    Path((bucket, key)): Path<(String, String)>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Response, AppError> {
    let clean_key = key.trim_start_matches('/');
    if clean_key.ends_with("/lock") || clean_key.ends_with("/legal-hold") {
        return Err(AppError::BadRequest(
            "Invalid object key: suffix reserved for object controls".to_string(),
        ));
    }
    let replicated = is_replicated_request(&headers);
    let version_id = storage
        .put_object_with_options(&bucket, &key, body.to_vec(), None, replicated)
        .await?;
    if replicated {
        storage.record_inbound_from_headers(&headers, &bucket, "admin").await;
    }
    if let Some(ref audit) = storage.audit {
        audit.log(Some("admin"), "s3:PutObject", &format!("{bucket}/{key}"), "success", None, None, None).await;
    }
    Ok((StatusCode::OK, Json(json!({ "version_id": version_id }))).into_response())
}

pub async fn delete_object(
    State(storage): State<FileStorage>,
    Path((bucket, key)): Path<(String, String)>,
    headers: HeaderMap,
    Query(query): Query<ObjectVersionQuery>,
) -> Result<Response, AppError> {
    let vid = query.version_id.or(query.version_id_camel);
    let replicated = is_replicated_request(&headers);
    storage
        .delete_object_with_options(&bucket, &key, vid.as_deref(), false, replicated)
        .await?;
    if replicated {
        storage.record_inbound_from_headers(&headers, &bucket, "admin").await;
    }
    if let Some(ref audit) = storage.audit {
        audit.log(Some("admin"), "s3:DeleteObject", &format!("{bucket}/{key}"), "success", None, None, None).await;
    }
    Ok((StatusCode::OK, Json(json!({ "success": true }))).into_response())
}

#[derive(Deserialize)]
pub struct BulkDeletePayload {
    pub keys: Vec<String>,
}

pub async fn bulk_delete_objects(
    State(storage): State<FileStorage>,
    Path(bucket): Path<String>,
    headers: HeaderMap,
    Json(payload): Json<BulkDeletePayload>,
) -> Result<Response, AppError> {
    let replicated = is_replicated_request(&headers);
    let mut deleted_count = 0usize;
    let mut errors = Vec::new();

    for k in &payload.keys {
        match storage
            .delete_object_with_options(&bucket, k, None, false, replicated)
            .await
        {
            Ok(()) => deleted_count += 1,
            Err(err) => {
                tracing::warn!("Bulk delete failed for {bucket}/{k}: {err}");
                errors.push(json!({ "key": k, "error": err.to_string() }));
            }
        }
    }

    if replicated && deleted_count > 0 {
        storage.record_inbound_from_headers(&headers, &bucket, "admin").await;
    }

    let status_label = if errors.is_empty() {
        "success"
    } else if deleted_count > 0 {
        "partial"
    } else {
        "error"
    };
    if let Some(ref audit) = storage.audit {
        audit
            .log(
                Some("admin"),
                "s3:BulkDeleteObjects",
                &format!(
                    "{bucket}: {deleted_count}/{} deleted, {} failed",
                    payload.keys.len(),
                    errors.len()
                ),
                status_label,
                None,
                None,
                None,
            )
            .await;
    }

    Ok((
        StatusCode::OK,
        Json(json!({
            "success": errors.is_empty(),
            "deleted_count": deleted_count,
            "failed_count": errors.len(),
            "errors": errors,
        })),
    )
        .into_response())
}

#[derive(Deserialize)]
pub struct CopyPayload {
    pub source_bucket: String,
    pub source_key: String,
    pub destination_key: String,
}

pub async fn copy_objects(
    State(storage): State<FileStorage>,
    Path(bucket): Path<String>,
    Json(payload): Json<CopyPayload>,
) -> Result<Response, AppError> {
    let version_id = storage
        .copy_object(
            &payload.source_bucket,
            &payload.source_key,
            &bucket,
            &payload.destination_key,
        )
        .await?;
    Ok((StatusCode::OK, Json(json!({ "version_id": version_id }))).into_response())
}

#[derive(Deserialize)]
pub struct SharePayload {
    pub key: String,
    pub expires_in: Option<i64>,
    pub allowed_ip: Option<String>,
    pub one_time_use: Option<bool>,
}

pub async fn share_object(
    State(storage): State<FileStorage>,
    Path(bucket): Path<String>,
    headers: HeaderMap,
    Json(payload): Json<SharePayload>,
) -> Result<Response, AppError> {
    let presigned_url = super::presign_handlers::build_and_store_presigned_url(
        &storage,
        &headers,
        super::presign_handlers::PresignRequestSpec {
            bucket: &bucket,
            key: &payload.key,
            method: "GET",
            expires_secs: payload.expires_in.unwrap_or(3600),
            allowed_ip: payload.allowed_ip.as_deref(),
            one_time_use: payload.one_time_use.unwrap_or(false),
        },
    )
    .await?;

    Ok((StatusCode::OK, Json(json!({ "url": presigned_url }))).into_response())
}

#[derive(Deserialize)]
pub struct VersionQuery {
    #[serde(rename = "versionId")]
    pub version_id: Option<String>,
}

pub async fn get_object_tagging(
    State(storage): State<FileStorage>,
    Path((bucket, key)): Path<(String, String)>,
    Query(query): Query<VersionQuery>,
) -> Result<Response, AppError> {
    let conn = storage.db.conn()?;
    let key = key.trim_start_matches('/');
    let version_id = query.version_id.as_deref().unwrap_or("");
    let obj = db::objects::get_object(&conn, &bucket, key, version_id).await?;
    if let Some(obj) = obj {
        let tags = db::objects::get_object_tagging(&conn, &bucket, obj.id).await?;
        Ok((StatusCode::OK, Json(tags)).into_response())
    } else {
        Ok((StatusCode::OK, Json(HashMap::<String, String>::new())).into_response())
    }
}

pub async fn put_object_tagging(
    State(storage): State<FileStorage>,
    Path((bucket, key)): Path<(String, String)>,
    Query(query): Query<VersionQuery>,
    Json(tags): Json<HashMap<String, String>>,
) -> Result<Response, AppError> {
    let conn = storage.db.conn()?;
    let key = key.trim_start_matches('/');
    let version_id = query.version_id.as_deref().unwrap_or("");
    let obj = db::objects::get_object(&conn, &bucket, key, version_id).await?;
    if let Some(obj) = obj {
        db::objects::put_object_tagging(&conn, &bucket, obj.id, &tags).await?;
        Ok((StatusCode::OK, Json(json!({ "success": true }))).into_response())
    } else {
        Err(AppError::NotFound("Object not found".to_string()))
    }
}

pub use super::object_lock_handlers::{set_object_legal_hold, set_object_retention};
