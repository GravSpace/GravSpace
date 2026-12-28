use crate::db::{self, objects::ObjectRow};
use crate::error::AppError;
use crate::storage::FileStorage;
use crate::workers::sync::is_version_dir;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const SYNC_TRIGGER_COOLDOWN: Duration = Duration::from_secs(30);
const OBJECT_SCAN_PAGE_SIZE: usize = 5_000;
const OBJECT_SCAN_MAX_PAGES: usize = 100;

static BUCKET_SYNC_COOLDOWNS: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
static SYNC_IN_FLIGHT: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

pub struct InFlightSyncGuard {
    bucket: String,
}

impl Drop for InFlightSyncGuard {
    fn drop(&mut self) {
        let set = SYNC_IN_FLIGHT.get_or_init(|| Mutex::new(HashSet::new()));
        let mut guard = set.lock().unwrap_or_else(|e| e.into_inner());
        guard.remove(&self.bucket);
    }
}

/// Ensures at most one `sync_bucket` execution runs per bucket at a time, releasing automatically on drop/panic.
pub fn try_acquire_sync_guard(bucket: &str) -> Option<InFlightSyncGuard> {
    let set = SYNC_IN_FLIGHT.get_or_init(|| Mutex::new(HashSet::new()));
    let mut guard = set.lock().unwrap_or_else(|e| e.into_inner());
    if guard.insert(bucket.to_string()) {
        Some(InFlightSyncGuard {
            bucket: bucket.to_string(),
        })
    } else {
        None
    }
}

pub(crate) fn is_sync_in_flight(bucket: &str) -> bool {
    let set = SYNC_IN_FLIGHT.get_or_init(|| Mutex::new(HashSet::new()));
    set.lock().unwrap_or_else(|e| e.into_inner()).contains(bucket)
}

/// Reads all latest objects for a prefix using keyset pagination so buckets
/// with more than 10,000 objects do not silently drop folders or keys.
pub async fn list_all_objects(
    conn: &turso::Connection,
    bucket: &str,
    prefix: &str,
) -> Result<Vec<ObjectRow>, AppError> {
    let mut all = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..OBJECT_SCAN_MAX_PAGES {
        let page = db::objects::list_objects_paged(
            conn,
            bucket,
            prefix,
            cursor.as_deref(),
            Some(OBJECT_SCAN_PAGE_SIZE),
        )
        .await?;
        let done = page.len() < OBJECT_SCAN_PAGE_SIZE;
        cursor = page.last().map(|o| o.key.clone());
        all.extend(page);
        if done {
            break;
        }
    }
    Ok(all)
}

#[derive(Debug, Default)]
pub struct DiskPrefixScan {
    pub folders: Vec<String>,
    pub has_unindexed_files: bool,
}

fn validate_bucket_segment(bucket: &str) -> bool {
    !bucket.is_empty()
        && !bucket.starts_with('.')
        && !bucket.contains('/')
        && !bucket.contains('\\')
        && !bucket.contains('\0')
        && bucket != ".."
}

fn resolve_safe_prefix_dir(root: &Path, bucket: &str, prefix: &str) -> Option<(PathBuf, String)> {
    if !validate_bucket_segment(bucket) {
        return None;
    }
    let clean_prefix = prefix.trim_start_matches('/');
    let mut normalized_parts = Vec::new();
    for seg in clean_prefix.split('/') {
        if seg.is_empty() {
            continue;
        }
        if seg == "." || seg == ".." || seg.contains('\\') || seg.contains('\0') {
            return None;
        }
        normalized_parts.push(seg);
    }

    let bucket_dir = root.join(bucket);
    let canon_bucket = fs::canonicalize(&bucket_dir).ok()?;
    let mut target_dir = bucket_dir;
    for seg in &normalized_parts {
        target_dir.push(seg);
    }
    let canon_target = fs::canonicalize(&target_dir).ok()?;
    if !canon_target.starts_with(&canon_bucket) || !canon_target.is_dir() {
        return None;
    }

    let normalized_prefix = if normalized_parts.is_empty() {
        String::new()
    } else {
        format!("{}/", normalized_parts.join("/"))
    };
    Some((canon_target, normalized_prefix))
}

/// Non-recursive scan of a single bucket prefix directory on disk to surface
/// unindexed folders immediately and detect unindexed files/version dirs.
pub fn scan_disk_prefix(
    root: &Path,
    bucket: &str,
    prefix: &str,
    known_direct_files: &HashSet<String>,
    versioning_enabled: bool,
) -> DiskPrefixScan {
    let mut result = DiskPrefixScan::default();
    let Some((target_dir, clean_prefix)) = resolve_safe_prefix_dir(root, bucket, prefix) else {
        return result;
    };

    let Ok(entries) = fs::read_dir(&target_dir) else {
        return result;
    };

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };

        let is_dir = ft.is_dir() || (ft.is_symlink() && path.is_dir());
        if is_dir {
            if is_version_dir(&path, versioning_enabled).is_some() {
                let key = format!("{clean_prefix}{name}");
                if !known_direct_files.contains(&key) {
                    result.has_unindexed_files = true;
                }
                continue;
            }
            result.folders.push(format!("{clean_prefix}{name}/"));
        } else if ft.is_file() || (ft.is_symlink() && path.is_file()) {
            let key = format!("{clean_prefix}{name}");
            if !known_direct_files.contains(&key) {
                result.has_unindexed_files = true;
            }
        }
    }

    result.folders.sort();
    result.folders.dedup();
    result
}

/// Lists non-hidden top-level bucket directories present on disk.
pub fn discover_disk_buckets(root: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut buckets = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !validate_bucket_segment(&name) {
            continue;
        }
        let path = entry.path();
        if let Ok(ft) = entry.file_type() {
            if ft.is_dir() || (ft.is_symlink() && path.is_dir()) {
                buckets.push(name);
            }
        }
    }
    buckets.sort();
    buckets.dedup();
    buckets
}

/// Triggers a debounced background `sync_bucket` so unindexed disk content
/// becomes indexed in DB without hammering the filesystem on every list request.
pub fn schedule_bucket_sync(storage: FileStorage, bucket: String) {
    if is_sync_in_flight(&bucket) {
        return;
    }
    let map = BUCKET_SYNC_COOLDOWNS.get_or_init(|| Mutex::new(HashMap::new()));
    let now = Instant::now();
    let should_spawn = {
        let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
        match guard.get(&bucket) {
            Some(last) if now.duration_since(*last) < SYNC_TRIGGER_COOLDOWN => false,
            _ => {
                guard.insert(bucket.clone(), now);
                true
            }
        }
    };
    if !should_spawn {
        return;
    }

    tokio::spawn(async move {
        if let Err(e) = crate::workers::sync::sync_bucket(&storage, &bucket).await {
            tracing::warn!("Background sync for bucket '{bucket}' failed: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{is_sync_in_flight, try_acquire_sync_guard};

    #[test]
    fn in_flight_sync_guard_blocks_overlap_and_releases_on_drop() {
        let bucket = format!("guard-test-{}", uuid::Uuid::new_v4());
        assert!(!is_sync_in_flight(&bucket));
        let g1 = try_acquire_sync_guard(&bucket);
        assert!(g1.is_some());
        assert!(is_sync_in_flight(&bucket));
        assert!(try_acquire_sync_guard(&bucket).is_none());
        drop(g1);
        assert!(!is_sync_in_flight(&bucket));
        assert!(try_acquire_sync_guard(&bucket).is_some());
    }
}
