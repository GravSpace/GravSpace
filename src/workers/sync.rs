use crate::db::{self, objects::ObjectRow};
use crate::storage::FileStorage;
use chrono::{DateTime, NaiveDateTime, SecondsFormat, Utc};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tracing::{error, info};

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
    let bucket_dir = storage.root.join(bucket);
    if !bucket_dir.is_dir() {
        return Ok(());
    }

    // Ensure bucket exists in DB and read its versioning flag once
    let mut versioning_enabled = false;
    if let Ok(conn) = storage.db.conn() {
        let _ = db::buckets::create_bucket(&conn, bucket, "admin").await;
        versioning_enabled = db::buckets::get_bucket_versioning(&conn, bucket)
            .await
            .unwrap_or(false);
    }

    walk_and_index(storage, bucket, &bucket_dir, "", versioning_enabled).await
}

fn file_modified_rfc3339(meta: &fs::Metadata) -> String {
    let dt: DateTime<Utc> = meta
        .modified()
        .map(DateTime::<Utc>::from)
        .unwrap_or_else(|_| Utc::now());
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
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

pub(crate) fn is_version_dir(dir: &Path, versioning_enabled: bool) -> Option<(PathBuf, String, u64, String)> {
    let latest_path = dir.join("latest");
    if latest_path.is_file() {
        if let Ok(ptr) = fs::read_to_string(&latest_path) {
            let trimmed = ptr.trim();
            let v_path = dir.join(trimmed);
            if v_path.is_file() {
                if let Ok(m) = fs::metadata(&v_path) {
                    return Some((v_path, trimmed.to_string(), m.len(), file_modified_rfc3339(&m)));
                }
            }
        }
        if let Ok(m) = fs::metadata(&latest_path) {
            return Some((latest_path, "legacy".to_string(), m.len(), file_modified_rfc3339(&m)));
        }
    }

    if !versioning_enabled {
        return None;
    }

    if let Ok(entries) = fs::read_dir(dir) {
        let mut newest_file = None;
        let mut newest_time = std::time::SystemTime::UNIX_EPOCH;
        let mut newest_size = 0;
        let mut newest_v_id = String::new();
        let mut newest_mod = String::new();
        let mut has_version_files = false;
        let mut has_non_version_entry = false;

        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                has_non_version_entry = true;
                break;
            }
            if p.is_file() {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name.ends_with(".tags") {
                    continue;
                }
                let is_uuid = name.len() == 36 && name.chars().filter(|&c| c == '-').count() == 4;
                let is_timestamp = name.len() >= 10 && name.chars().all(|c| c.is_ascii_digit());

                if is_uuid || is_timestamp {
                    has_version_files = true;
                    if let Ok(m) = p.metadata() {
                        if let Ok(mod_time) = m.modified() {
                            if mod_time >= newest_time {
                                newest_time = mod_time;
                                newest_size = m.len();
                                newest_v_id = name.to_string();
                                newest_mod = file_modified_rfc3339(&m);
                                newest_file = Some(p);
                            }
                        }
                    }
                } else {
                    has_non_version_entry = true;
                }
            }
        }

        if has_version_files && !has_non_version_entry {
            if let Some(target) = newest_file {
                return Some((target, newest_v_id, newest_size, newest_mod));
            }
        }
    }

    None
}

async fn walk_and_index(
    storage: &FileStorage,
    bucket: &str,
    dir: &Path,
    prefix: &str,
    versioning_enabled: bool,
) -> Result<(), String> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };

    let mut has_visible_entry = false;
    for entry in entries.flatten() {
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().to_string();

        if file_name.starts_with('.') {
            continue;
        }
        has_visible_entry = true;

        if path.is_dir() {
            if let Some((_v_path, v_id, size, disk_mtime)) = is_version_dir(&path, versioning_enabled) {
                let key = if prefix.is_empty() {
                    file_name.clone()
                } else {
                    format!("{prefix}{file_name}")
                };
                let disk_size = size as i64;
                let existing = if let Ok(conn) = storage.db.conn() {
                    db::objects::get_object_any_status(&conn, bucket, &key, &v_id)
                        .await
                        .ok()
                        .flatten()
                } else {
                    None
                };
                if !should_sync_object(existing.as_ref(), disk_size, &disk_mtime) {
                    continue;
                }
                let row = ObjectRow {
                    id: 0,
                    bucket: bucket.to_string(),
                    key: key.clone(),
                    version_id: v_id,
                    size: disk_size,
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
                if let Ok(conn) = storage.db.conn() {
                    let _ = db::objects::upsert_object(&conn, &row).await;
                }
                continue;
            }

            let next_prefix = if prefix.is_empty() {
                format!("{file_name}/")
            } else {
                format!("{prefix}{file_name}/")
            };
            let _ = Box::pin(walk_and_index(storage, bucket, &path, &next_prefix, versioning_enabled)).await;
        } else if path.is_file() {
            let key = if prefix.is_empty() {
                file_name.clone()
            } else {
                format!("{prefix}{file_name}")
            };

            let meta = match fs::metadata(&path) {
                Ok(m) => m,
                Err(_) => continue,
            };
            let disk_size = meta.len() as i64;
            let disk_mtime = file_modified_rfc3339(&meta);

            // Check canonical '' row first, then fallback to standalone 'legacy' row to avoid shadow duplicates
            let existing = if let Ok(conn) = storage.db.conn() {
                match db::objects::get_object_any_status(&conn, bucket, &key, "").await.ok().flatten() {
                    Some(row) => Some(row),
                    None => db::objects::get_object_any_status(&conn, bucket, &key, "legacy").await.ok().flatten(),
                }
            } else {
                None
            };
            if !should_sync_object(existing.as_ref(), disk_size, &disk_mtime) {
                continue;
            }

            let version_id = existing
                .as_ref()
                .map(|r| r.version_id.clone())
                .unwrap_or_default();
            let row = ObjectRow {
                id: 0,
                bucket: bucket.to_string(),
                key: key.clone(),
                version_id,
                size: disk_size,
                etag: Some(format!("\"{disk_size}\"")),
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

            if let Ok(conn) = storage.db.conn() {
                let _ = db::objects::upsert_object(&conn, &row).await;
            }
        }
    }

    // Index empty non-hidden directories as virtual folder markers so they stay visible after sync.
    if !prefix.is_empty() && !has_visible_entry {
        if let Ok(conn) = storage.db.conn() {
            let existing = db::objects::get_object_any_status(&conn, bucket, prefix, "")
                .await
                .ok()
                .flatten();
            if existing.is_none() {
                let disk_mtime = fs::metadata(dir)
                    .map(|m| file_modified_rfc3339(&m))
                    .unwrap_or_else(|_| Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true));
                let marker = ObjectRow {
                    id: 0,
                    bucket: bucket.to_string(),
                    key: prefix.to_string(),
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
