use super::xml::{
    format_s3_timestamp, s3_xml_response, CommonPrefixItem, ListBucketResult, ObjectItem,
    S3_XML_NS,
};
use crate::auth::signature::percent_decode;
use crate::db::{
    self,
    objects_query::{list_objects_range_paged, list_objects_with_slash_delimiter, DelimiterListItem},
};
use crate::storage::FileStorage;
use crate::workers::sync_discovery::{list_all_objects, scan_disk_prefix, schedule_bucket_sync};
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use std::collections::{BTreeSet, HashSet};

pub(crate) fn has_query_param(query: &str, key: &str) -> bool {
    query.split('&').any(|pair| {
        if pair.is_empty() {
            return false;
        }
        let k = pair.split_once('=').map_or(pair, |(k, _)| k);
        percent_decode(k) == key
    })
}

pub(crate) fn get_query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if percent_decode(k) == key {
                return Some(percent_decode(v));
            }
        }
    }
    None
}

enum ListEntry {
    Object(ObjectItem),
    Prefix(String),
}

impl ListEntry {
    fn sort_key(&self) -> &str {
        match self {
            ListEntry::Object(o) => &o.key,
            ListEntry::Prefix(p) => p.as_str(),
        }
    }
}

pub async fn list_objects_s3(storage: &FileStorage, bucket: String, query_str: &str) -> Response {
    let conn = match storage.db.conn() {
        Ok(c) => c,
        Err(e) => return e.into_response(),
    };

    let is_v2 = get_query_param(query_str, "list-type").as_deref() == Some("2");
    let prefix = get_query_param(query_str, "prefix")
        .unwrap_or_default()
        .trim_start_matches('/')
        .to_string();
    let delimiter = get_query_param(query_str, "delimiter").unwrap_or_default();
    let max_keys = get_query_param(query_str, "max-keys")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(1000)
        .clamp(0, 1000);
    let continuation_token = if is_v2 {
        get_query_param(query_str, "continuation-token")
    } else {
        None
    };
    let start_after = if is_v2 {
        get_query_param(query_str, "start-after")
    } else {
        None
    };
    let marker = if !is_v2 {
        get_query_param(query_str, "marker")
    } else {
        None
    };
    let resume_after = continuation_token
        .as_deref()
        .or(start_after.as_deref())
        .or(marker.as_deref())
        .unwrap_or("")
        .trim_start_matches('/')
        .to_string();

    let resume_opt = (!resume_after.is_empty()).then_some(resume_after.as_str());
    let fetch_limit = (max_keys.max(0) as usize).saturating_add(1);
    let mut entries = Vec::new();
    let mut prefix_set = BTreeSet::new();
    let mut db_prefixes = HashSet::new();
    let mut known_direct_files = HashSet::new();
    let db_may_be_truncated;

    if max_keys == 0 {
        db_may_be_truncated = false;
    } else if delimiter == "/" {
        let items = match list_objects_with_slash_delimiter(&conn, &bucket, &prefix, resume_opt, fetch_limit).await {
            Ok(v) => v,
            Err(e) => return e.into_response(),
        };
        db_may_be_truncated = items.len() > max_keys as usize;
        for item in items {
            match item {
                DelimiterListItem::Prefix(p) => {
                    db_prefixes.insert(p.clone());
                    prefix_set.insert(p);
                }
                DelimiterListItem::Object(obj) => {
                    let clean_key = obj.key.trim_start_matches('/').to_string();
                    known_direct_files.insert(clean_key.clone());
                    entries.push(ListEntry::Object(ObjectItem {
                        key: clean_key,
                        last_modified: format_s3_timestamp(&obj.modified_at),
                        etag: obj.etag.unwrap_or_default(),
                        size: obj.size,
                        storage_class: "STANDARD".to_string(),
                    }));
                }
            }
        }
    } else if delimiter.is_empty() {
        let objs = match list_objects_range_paged(&conn, &bucket, &prefix, resume_opt, fetch_limit).await {
            Ok(v) => v,
            Err(e) => return e.into_response(),
        };
        db_may_be_truncated = objs.len() > max_keys as usize;
        for obj in objs {
            let clean_key = obj.key.trim_start_matches('/').to_string();
            known_direct_files.insert(clean_key.clone());
            entries.push(ListEntry::Object(ObjectItem {
                key: clean_key,
                last_modified: format_s3_timestamp(&obj.modified_at),
                etag: obj.etag.unwrap_or_default(),
                size: obj.size,
                storage_class: "STANDARD".to_string(),
            }));
        }
    } else {
        let objects = match list_all_objects(&conn, &bucket, &prefix).await {
            Ok(objs) => objs,
            Err(e) => return e.into_response(),
        };
        db_may_be_truncated = false;
        for obj in objects {
            let clean_key = obj.key.trim_start_matches('/').to_string();
            let rel = clean_key.strip_prefix(&prefix).unwrap_or(&clean_key);
            if let Some((dir, _)) = rel.split_once(&delimiter) {
                let full_prefix = format!("{prefix}{dir}{delimiter}");
                db_prefixes.insert(full_prefix.clone());
                prefix_set.insert(full_prefix);
                continue;
            }
            known_direct_files.insert(clean_key.clone());
            entries.push(ListEntry::Object(ObjectItem {
                key: clean_key,
                last_modified: format_s3_timestamp(&obj.modified_at),
                etag: obj.etag.unwrap_or_default(),
                size: obj.size,
                storage_class: "STANDARD".to_string(),
            }));
        }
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
            scan_disk_prefix(&root, &bucket_c, &prefix_c, &known_c, versioning_enabled)
        })
        .await
        .unwrap_or_default();

        let has_new_folder = scan.folders.iter().any(|f| !db_prefixes.contains(f));
        for folder in scan.folders {
            prefix_set.insert(folder);
        }
        // Only trigger background sync from a non-truncated page to avoid false positives on large buckets.
        if !db_may_be_truncated && resume_after.is_empty() && (has_new_folder || scan.has_unindexed_files) {
            schedule_bucket_sync(storage.clone(), bucket.clone());
        }
    }

    for p in prefix_set {
        entries.push(ListEntry::Prefix(p));
    }

    entries.sort_by(|a, b| a.sort_key().cmp(b.sort_key()));
    if !resume_after.is_empty() {
        entries.retain(|e| e.sort_key() > resume_after.as_str());
    }

    let limit = max_keys as usize;
    let is_truncated = limit > 0 && entries.len() > limit;
    let page: Vec<ListEntry> = if limit == 0 {
        Vec::new()
    } else {
        entries.into_iter().take(limit).collect()
    };
    let last_key = page.last().map(|e| e.sort_key().to_string());

    let mut contents = Vec::new();
    let mut common_prefixes = Vec::new();
    for entry in page {
        match entry {
            ListEntry::Object(item) => contents.push(item),
            ListEntry::Prefix(p) => common_prefixes.push(CommonPrefixItem { prefix: p }),
        }
    }

    let has_delimiter = !delimiter.is_empty();
    let res = ListBucketResult {
        xmlns: S3_XML_NS.to_string(),
        name: bucket,
        prefix,
        delimiter: has_delimiter.then_some(delimiter),
        marker: (!is_v2).then(|| marker.unwrap_or_default()),
        next_marker: (!is_v2 && is_truncated && has_delimiter)
            .then_some(last_key.clone())
            .flatten(),
        continuation_token: is_v2.then_some(continuation_token).flatten(),
        next_continuation_token: (is_v2 && is_truncated).then_some(last_key).flatten(),
        start_after: is_v2.then_some(start_after).flatten(),
        key_count: is_v2.then_some((contents.len() + common_prefixes.len()) as i64),
        max_keys,
        is_truncated,
        contents,
        common_prefixes,
    };

    s3_xml_response(StatusCode::OK, &res)
}

#[cfg(test)]
mod tests {
    use super::{get_query_param, has_query_param, list_objects_s3};
    use crate::cache::memory::MemoryCache;
    use crate::config::Config;
    use crate::db::{self, objects::ObjectRow, Database};
    use crate::storage::FileStorage;
    use http_body_util::BodyExt;
    use std::sync::Arc;

    #[test]
    fn decodes_s3_query_params_and_matches_exact_keys() {
        let q = "list-type=2&delimiter=%2F&prefix=location%2Fsub%20dir%2F&max-keys=50";
        assert_eq!(get_query_param(q, "delimiter").as_deref(), Some("/"));
        assert_eq!(get_query_param(q, "prefix").as_deref(), Some("location/sub dir/"));
        assert_eq!(get_query_param(q, "max-keys").as_deref(), Some("50"));
        assert!(has_query_param(q, "list-type"));
        assert!(!has_query_param(q, "location"));
        assert!(!has_query_param(q, "cors"));
        assert!(has_query_param("location", "location"));
    }

    #[tokio::test]
    async fn lists_folders_decodes_delimiter_fixes_timestamp_and_surfaces_disk_dirs() {
        let tmp = std::env::temp_dir().join(format!("grav_s3_list_{}", uuid::Uuid::new_v4()));
        let data_dir = tmp.join("data");
        std::fs::create_dir_all(data_dir.join("media/unindexed")).unwrap();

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
        db::buckets::create_bucket(&conn, "media", "admin").await.unwrap();

        for (key, modified_at) in [
            ("root.txt", "2026-12-23T17:01:01.494519466+00:00"),
            ("photos/", "2026-12-23T17:01:01+00:00"),
            ("photos/a.jpg", "2026-12-23 17:02:03"),
            ("photos/2026/b.jpg", "2026-12-23T17:03:04.123+00:00"),
        ] {
            let row = ObjectRow {
                id: 0,
                bucket: "media".to_string(),
                key: key.to_string(),
                version_id: String::new(),
                size: 10,
                etag: Some("\"etag\"".to_string()),
                content_type: Some("application/octet-stream".to_string()),
                modified_at: modified_at.to_string(),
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
            db::objects::upsert_object(&conn, &row).await.unwrap();
        }

        // Root listing with encoded delimiter %2F
        let res = list_objects_s3(&storage, "media".to_string(), "list-type=2&delimiter=%2F").await;
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let xml = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(!xml.contains("+00:00Z"), "unexpected double suffix: {xml}");
        assert!(xml.contains("<LastModified>2026-12-23T17:01:01Z</LastModified>"));
        assert!(xml.contains("<CommonPrefixes><Prefix>photos/</Prefix></CommonPrefixes>"));
        assert!(xml.contains("<CommonPrefixes><Prefix>unindexed/</Prefix></CommonPrefixes>"));
        assert!(xml.contains("<Key>root.txt</Key>"));
        assert!(!xml.contains("<Key>photos/a.jpg</Key>"));
        assert!(xml.contains("<KeyCount>3</KeyCount>"));

        // Nested listing hides self-marker "photos/"
        let nested_res = list_objects_s3(
            &storage,
            "media".to_string(),
            "list-type=2&delimiter=%2F&prefix=photos%2F",
        )
        .await;
        let nested_bytes = nested_res.into_body().collect().await.unwrap().to_bytes();
        let nested_xml = String::from_utf8(nested_bytes.to_vec()).unwrap();
        assert!(!nested_xml.contains("<Key>photos/</Key>"));
        assert!(nested_xml.contains("<Key>photos/a.jpg</Key>"));
        assert!(nested_xml.contains("<CommonPrefixes><Prefix>photos/2026/</Prefix></CommonPrefixes>"));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
