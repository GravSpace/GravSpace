use chrono::{DateTime, Utc, SecondsFormat};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub enum DiscoveredEntry {
    VersionedFile {
        key: String,
        version_id: String,
        size: i64,
        disk_mtime: String,
    },
    PlainFile {
        key: String,
        size: i64,
        disk_mtime: String,
    },
    EmptyDir {
        prefix: String,
        disk_mtime: String,
    },
}

pub fn file_modified_rfc3339(meta: &fs::Metadata) -> String {
    let dt: DateTime<Utc> = meta
        .modified()
        .map(DateTime::<Utc>::from)
        .unwrap_or_else(|_| Utc::now());
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub fn is_version_dir(dir: &Path, versioning_enabled: bool) -> Option<(PathBuf, String, u64, String)> {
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

    let entries = fs::read_dir(dir).ok()?;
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
        return newest_file.map(|target| (target, newest_v_id, newest_size, newest_mod));
    }
    None
}

/// Synchronously walks a bucket directory on disk so it can run inside `spawn_blocking`
/// without blocking Tokio worker threads or holding DB connections during filesystem I/O.
pub fn collect_bucket_entries(bucket_dir: &Path, versioning_enabled: bool) -> Vec<DiscoveredEntry> {
    let mut out = Vec::new();
    walk_dir(bucket_dir, "", versioning_enabled, &mut out);
    out
}

fn walk_dir(dir: &Path, prefix: &str, versioning_enabled: bool, out: &mut Vec<DiscoveredEntry>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    let mut has_visible_entry = false;
    for entry in entries.flatten() {
        let file_name = entry.file_name().to_string_lossy().to_string();
        if file_name.starts_with('.') {
            continue;
        }
        has_visible_entry = true;
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };

        let is_dir = ft.is_dir() || (ft.is_symlink() && path.is_dir());
        if is_dir {
            if let Some((_v_path, v_id, size, disk_mtime)) = is_version_dir(&path, versioning_enabled) {
                let key = if prefix.is_empty() {
                    file_name
                } else {
                    format!("{prefix}{file_name}")
                };
                out.push(DiscoveredEntry::VersionedFile {
                    key,
                    version_id: v_id,
                    size: size as i64,
                    disk_mtime,
                });
                continue;
            }
            let next_prefix = if prefix.is_empty() {
                format!("{file_name}/")
            } else {
                format!("{prefix}{file_name}/")
            };
            walk_dir(&path, &next_prefix, versioning_enabled, out);
        } else if ft.is_file() || (ft.is_symlink() && path.is_file()) {
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            let key = if prefix.is_empty() {
                file_name
            } else {
                format!("{prefix}{file_name}")
            };
            out.push(DiscoveredEntry::PlainFile {
                key,
                size: meta.len() as i64,
                disk_mtime: file_modified_rfc3339(&meta),
            });
        }
    }

    if !prefix.is_empty() && !has_visible_entry {
        let disk_mtime = fs::metadata(dir)
            .map(|m| file_modified_rfc3339(&m))
            .unwrap_or_else(|_| Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true));
        out.push(DiscoveredEntry::EmptyDir {
            prefix: prefix.to_string(),
            disk_mtime,
        });
    }
}
