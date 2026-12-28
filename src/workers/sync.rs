use crate::db::{self, objects::ObjectRow, objects_query::ExistingObjectState};
use crate::storage::FileStorage;
use crate::workers::sync_walk::{collect_bucket_entries, DiscoveredEntry};
use chrono::{DateTime, NaiveDateTime};
use std::fs;
use std::time::Duration;
use tracing::{error, info};

pub(crate) use crate::workers::sync_walk::is_version_dir;

pub async fn start_sync_worker(storage: FileStorage, interval_secs: u64) {
    info!("Filesystem sync worker started with interval: {interval_secs}s");
    let mut interval = tokio::time::interval(Duration::from_secs(interval_secs));

    loop {
        interval.tick().await;
        if let Err(e) = sync_all(&storage).await {
            error!("Filesystem sync error: {e}");
        } else {
            let _ = storage.reconcile_all_enabled_shares(None).await;
        }
    }
}

pub async fn sync_all(storage: &FileStorage) -> Result<(), String> {
    if !storage.root.is_dir() {
        return Ok(());
    }

    let entries = fs::read_dir(&storage.root).map_err(|e| e.to_string())?;
    for entry in entries.flatten() {
        if entry.path().is_dir() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with('.') {
                let _ = sync_bucket(storage, &name).await;
            }
        }
    }
    Ok(())
}

pub async fn sync_bucket(storage: &FileStorage, bucket: &str) -> Result<(), String> {
    let Some(_guard) = crate::workers::sync_discovery::try_acquire_sync_guard(bucket) else {
        return Ok(());
    };
    let bucket_dir = storage.root.join(bucket);
    if !bucket_dir.is_dir() {
        return Ok(());
    }

    // Ensure bucket exists in DB and read its versioning flag once
    let conn = storage.db.conn().map_err(|e| e.to_string())?;
    let _ = db::buckets::create_bucket(&conn, bucket, "admin").await;
    let versioning_enabled = db::buckets::get_bucket_versioning(&conn, bucket)
        .await
        .unwrap_or(false);

    let dir_c = bucket_dir.clone();
    let entries = tokio::task::spawn_blocking(move || collect_bucket_entries(&dir_c, versioning_enabled))
        .await
        .map_err(|e| e.to_string())?;

    let existing_index = db::objects_query::load_bucket_sync_index(&conn, bucket)
        .await
        .unwrap_or_default();

    for entry in entries {
        match entry {
            DiscoveredEntry::VersionedFile { key, version_id, size, disk_mtime } => {
                let state = existing_index.get(&(key.clone(), version_id.clone()));
                if !should_sync_state(state, size, &disk_mtime) {
                    continue;
                }
                let existing = db::objects::get_object_any_status(&conn, bucket, &key, &version_id)
                    .await
                    .ok()
                    .flatten();
                if !should_sync_object(existing.as_ref(), size, &disk_mtime) {
                    continue;
                }
                let row = ObjectRow {
                    id: 0,
                    bucket: bucket.to_string(),
                    key: key.clone(),
                    version_id,
                    size,
                    etag: existing.as_ref().and_then(|r| r.etag.clone()).or_else(|| Some(format!("\"{size}\""))),
                    content_type: Some(
                        mime_guess::from_path(&key)
                            .first_raw()
                            .unwrap_or("application/octet-stream")
                            .to_string(),
                    ),
                    modified_at: disk_mtime,
                    is_latest: true,
                    encryption_type: existing.as_ref().and_then(|r| r.encryption_type.clone()),
                    retain_until_date: existing.as_ref().and_then(|r| r.retain_until_date.clone()),
                    legal_hold: existing.as_ref().is_some_and(|r| r.legal_hold),
                    lock_mode: existing.as_ref().and_then(|r| r.lock_mode.clone()),
                    deleted_at: None,
                    legal_hold_reason: existing.as_ref().and_then(|r| r.legal_hold_reason.clone()),
                    content_hash: existing.as_ref().and_then(|r| r.content_hash.clone()),
                    compression_type: existing.as_ref().and_then(|r| r.compression_type.clone()),
                    original_size: existing.as_ref().and_then(|r| r.original_size),
                    is_deduplicated: existing.as_ref().is_some_and(|r| r.is_deduplicated),
                };
                let _ = db::objects::upsert_object(&conn, &row).await;
            }
            DiscoveredEntry::PlainFile { key, size, disk_mtime } => {
                let state = existing_index
                    .get(&(key.clone(), String::new()))
                    .or_else(|| existing_index.get(&(key.clone(), "legacy".to_string())));
                if !should_sync_state(state, size, &disk_mtime) {
                    continue;
                }
                let existing = match db::objects::get_object_any_status(&conn, bucket, &key, "").await.ok().flatten() {
                    Some(row) => Some(row),
                    None => db::objects::get_object_any_status(&conn, bucket, &key, "legacy").await.ok().flatten(),
                };
                if !should_sync_object(existing.as_ref(), size, &disk_mtime) {
                    continue;
                }
                let version_id = existing.as_ref().map(|r| r.version_id.clone()).unwrap_or_default();
                let row = ObjectRow {
                    id: 0,
                    bucket: bucket.to_string(),
                    key: key.clone(),
                    version_id,
                    size,
                    etag: Some(format!("\"{size}\"")),
                    content_type: Some(
                        mime_guess::from_path(&key)
                            .first_raw()
                            .unwrap_or("application/octet-stream")
                            .to_string(),
                    ),
                    modified_at: disk_mtime,
                    is_latest: true,
                    encryption_type: existing.as_ref().and_then(|r| r.encryption_type.clone()),
                    retain_until_date: existing.as_ref().and_then(|r| r.retain_until_date.clone()),
                    legal_hold: existing.as_ref().is_some_and(|r| r.legal_hold),
                    lock_mode: existing.as_ref().and_then(|r| r.lock_mode.clone()),
                    deleted_at: None,
                    legal_hold_reason: existing.as_ref().and_then(|r| r.legal_hold_reason.clone()),
                    content_hash: None,
                    compression_type: None,
                    original_size: None,
                    is_deduplicated: false,
                };
                let _ = db::objects::upsert_object(&conn, &row).await;
            }
            DiscoveredEntry::EmptyDir { prefix, disk_mtime } => {
                if existing_index.contains_key(&(prefix.clone(), String::new())) {
                    continue;
                }
                let marker = ObjectRow {
                    id: 0,
                    bucket: bucket.to_string(),
                    key: prefix,
                    version_id: String::new(),
                    size: 0,
                    etag: Some("\"0\"".to_string()),
                    content_type: Some("application/x-directory".to_string()),
                    modified_at: disk_mtime,
                    is_latest: true,
                    encryption_type: None,
                    retain_until_date: None,
                    legal_hold: false,
                    lock_mode: None,
                    deleted_at: None,
                    legal_hold_reason: None,
                    content_hash: None,
                    compression_type: None,
                    original_size: None,
                    is_deduplicated: false,
                };
                let _ = db::objects::upsert_object(&conn, &marker).await;
            }
        }
    }
    Ok(())
}

fn should_sync_state(existing: Option<&ExistingObjectState>, disk_size: i64, disk_mtime: &str) -> bool {
    let Some(state) = existing else {
        return true;
    };
    if state.deleted_at.is_some() {
        return false;
    }
    if state.size != disk_size {
        return true;
    }
    match (parse_utc_epoch_secs(disk_mtime), parse_utc_epoch_secs(&state.modified_at)) {
        (Some(disk_ts), Some(db_ts)) => disk_ts > db_ts,
        _ => false,
    }
}

fn parse_utc_epoch_secs(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(dt.timestamp());
    }
    NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S")
        .ok()
        .map(|ndt| ndt.and_utc().timestamp())
}

pub(crate) fn should_sync_object(
    existing: Option<&ObjectRow>,
    disk_size: i64,
    disk_mtime: &str,
) -> bool {
    let Some(row) = existing else {
        return true;
    };
    if row.deleted_at.is_some() {
        return false;
    }
    if row.size != disk_size {
        return true;
    }
    match (parse_utc_epoch_secs(disk_mtime), parse_utc_epoch_secs(&row.modified_at)) {
        (Some(disk_ts), Some(db_ts)) => disk_ts > db_ts,
        _ => false,
    }
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::memory::MemoryCache;
    use crate::config::Config;
    use crate::db::Database;
    use std::sync::Arc;

    #[tokio::test]
    async fn sync_preserves_unchanged_metadata_and_indexes_timestamp_folders() {
        let tmp = std::env::temp_dir().join(format!("grav_sync_test_{}", uuid::Uuid::new_v4()));
        let data_dir = tmp.join("data");
        std::fs::create_dir_all(data_dir.join("edge/202612011234")).unwrap();
        std::fs::write(data_dir.join("edge/hello.txt"), b"hello").unwrap();
        std::fs::write(data_dir.join("edge/202612011234/1769145185"), b"ts-file").unwrap();
        std::fs::write(data_dir.join("edge/202612011234/other.txt"), b"other").unwrap();

        let turso = Database::open_turso(tmp.join("turso.db").to_str().unwrap()).await.unwrap();
        let vault = Database::open_vault(tmp.join("vault.db").to_str().unwrap()).await.unwrap();
        let fed = Database::open_federation(tmp.join("fed.db").to_str().unwrap()).await.unwrap();
        let mut cfg = Config::load();
        cfg.redis_url = None;
        let storage = FileStorage::new(
            &data_dir,
            turso.clone(),
            vault,
            fed,
            Arc::new(MemoryCache::default()),
            Arc::new(cfg),
            None,
        );

        let conn = turso.conn().unwrap();
        db::buckets::create_bucket(&conn, "edge", "admin").await.unwrap();

        // Seed canonical '' row with future modified_at and real hash
        let seeded = ObjectRow {
            id: 0,
            bucket: "edge".to_string(),
            key: "hello.txt".to_string(),
            version_id: String::new(),
            size: 5,
            etag: Some("\"real-sha\"".to_string()),
            content_type: Some("text/plain".to_string()),
            modified_at: "2099-01-01T00:00:00Z".to_string(),
            is_latest: true,
            encryption_type: None,
            retain_until_date: None,
            legal_hold: false,
            lock_mode: None,
            deleted_at: None,
            legal_hold_reason: None,
            content_hash: Some("real-sha".to_string()),
            compression_type: None,
            original_size: None,
            is_deduplicated: false,
        };
        db::objects::upsert_object(&conn, &seeded).await.unwrap();

        sync_bucket(&storage, "edge").await.unwrap();

        // Must preserve seeded row without creating shadow 'legacy' row or resetting modified_at
        let versions = db::objects::list_object_versions(&conn, "edge", "hello.txt").await.unwrap();
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].version_id, "");
        assert_eq!(versions[0].modified_at, "2099-01-01T00:00:00Z");
        assert_eq!(versions[0].content_hash.as_deref(), Some("real-sha"));

        // Non-versioned folder containing a 10-digit file must recurse and index BOTH files
        let nested = db::objects::list_objects(&conn, "edge", "202612011234/").await.unwrap();
        let nested_keys: Vec<&str> = nested.iter().map(|o| o.key.as_str()).collect();
        assert_eq!(nested_keys, vec!["202612011234/1769145185", "202612011234/other.txt"]);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn sync_indexes_empty_folders_and_discovers_unindexed_disk_folders() {
        let tmp = std::env::temp_dir().join(format!("grav_sync_empty_{}", uuid::Uuid::new_v4()));
        let data_dir = tmp.join("data");
        std::fs::create_dir_all(data_dir.join("edge/empty_dir")).unwrap();
        std::fs::create_dir_all(data_dir.join("edge/non_empty")).unwrap();
        std::fs::create_dir_all(data_dir.join("edge/.hidden_dir")).unwrap();
        std::fs::write(data_dir.join("edge/non_empty/file.txt"), b"ok").unwrap();

        // Discover folders BEFORE sync_bucket runs
        let known = std::collections::HashSet::new();
        let scan = crate::workers::sync_discovery::scan_disk_prefix(&data_dir, "edge", "", &known, false);
        assert_eq!(scan.folders, vec!["empty_dir/", "non_empty/"]);
        assert!(!scan.has_unindexed_files);

        // Path traversal must be rejected
        let bad = crate::workers::sync_discovery::scan_disk_prefix(&data_dir, "edge", "../", &known, false);
        assert!(bad.folders.is_empty());

        let turso = Database::open_turso(tmp.join("turso.db").to_str().unwrap()).await.unwrap();
        let vault = Database::open_vault(tmp.join("vault.db").to_str().unwrap()).await.unwrap();
        let fed = Database::open_federation(tmp.join("fed.db").to_str().unwrap()).await.unwrap();
        let mut cfg = Config::load();
        cfg.redis_url = None;
        let storage = FileStorage::new(
            &data_dir,
            turso.clone(),
            vault,
            fed,
            Arc::new(MemoryCache::default()),
            Arc::new(cfg),
            None,
        );

        sync_bucket(&storage, "edge").await.unwrap();
        let conn = turso.conn().unwrap();
        let all = db::objects::list_objects(&conn, "edge", "").await.unwrap();
        let keys: Vec<&str> = all.iter().map(|o| o.key.as_str()).collect();
        // Empty dir gets marker; non-empty dir does NOT get duplicate marker
        assert_eq!(keys, vec!["empty_dir/", "non_empty/file.txt"]);
        assert_eq!(all[0].content_type.as_deref(), Some("application/x-directory"));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
