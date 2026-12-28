use crate::error::{AppError, DbError};
use libsql::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub(crate) const OBJECT_COLS: &str = "id, bucket, key, version_id, size, etag, content_type, modified_at, \
is_latest, encryption_type, retain_until_date, legal_hold, lock_mode, deleted_at, \
legal_hold_reason, content_hash, compression_type, original_size, is_deduplicated";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectRow {
    pub id: i64,
    pub bucket: String,
    pub key: String,
    pub version_id: String,
    pub size: i64,
    pub etag: Option<String>,
    pub content_type: Option<String>,
    pub modified_at: String,
    pub is_latest: bool,
    pub encryption_type: Option<String>,
    pub retain_until_date: Option<String>,
    pub legal_hold: bool,
    pub lock_mode: Option<String>,
    pub deleted_at: Option<String>,
    pub legal_hold_reason: Option<String>,
    pub content_hash: Option<String>,
    pub compression_type: Option<String>,
    pub original_size: Option<i64>,
    pub is_deduplicated: bool,
}

fn escape_like_prefix(prefix: &str) -> String {
    let mut out = String::with_capacity(prefix.len() + 1);
    for ch in prefix.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('%');
    out
}

pub async fn upsert_object(conn: &Connection, obj: &ObjectRow) -> Result<(), AppError> {
    let table = crate::db::shards::object_table_for_bucket(&obj.bucket);
    if obj.is_latest {
        let update_sql = format!("UPDATE {table} SET is_latest = FALSE WHERE bucket = ?1 AND key = ?2");
        conn.execute(&update_sql, params![obj.bucket.as_str(), obj.key.as_str()])
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
    }

    let modified_at = if obj.modified_at.trim().is_empty() {
        chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    } else {
        obj.modified_at.clone()
    };

    let insert_sql = format!(
        r#"INSERT INTO {table} (
            bucket, key, version_id, size, etag, content_type, modified_at, is_latest,
            encryption_type, retain_until_date, legal_hold, lock_mode,
            content_hash, compression_type, original_size, is_deduplicated
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
        ON CONFLICT(bucket, key, version_id) DO UPDATE SET
            size = excluded.size, etag = excluded.etag, content_type = excluded.content_type,
            modified_at = excluded.modified_at, is_latest = excluded.is_latest,
            encryption_type = excluded.encryption_type, retain_until_date = excluded.retain_until_date,
            legal_hold = excluded.legal_hold, lock_mode = excluded.lock_mode,
            content_hash = excluded.content_hash, deleted_at = NULL"#
    );

    conn.execute(
        &insert_sql,
        params![
            obj.bucket.as_str(), obj.key.as_str(), obj.version_id.as_str(), obj.size,
            obj.etag.clone(), obj.content_type.clone(), modified_at, obj.is_latest as i64,
            obj.encryption_type.clone(), obj.retain_until_date.clone(), obj.legal_hold as i64,
            obj.lock_mode.clone(), obj.content_hash.clone(), obj.compression_type.clone(),
            obj.original_size, obj.is_deduplicated as i64
        ],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;

    Ok(())
}

pub async fn get_object_any_status(
    conn: &Connection,
    bucket: &str,
    key: &str,
    version_id: &str,
) -> Result<Option<ObjectRow>, AppError> {
    let table = crate::db::shards::object_table_for_bucket(bucket);
    let sql = format!("SELECT {OBJECT_COLS} FROM {table} WHERE bucket = ?1 AND key = ?2 AND version_id = ?3 LIMIT 1");
    let mut rows = conn
        .query(&sql, params![bucket, key, version_id])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    if let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Ok(Some(row_to_object(&row)?))
    } else {
        Ok(None)
    }
}

pub async fn get_object(
    conn: &Connection,
    bucket: &str,
    key: &str,
    version_id: &str,
) -> Result<Option<ObjectRow>, AppError> {
    let table = crate::db::shards::object_table_for_bucket(bucket);
    let mut rows = if version_id.is_empty() {
        let sql = format!("SELECT {OBJECT_COLS} FROM {table} WHERE bucket = ?1 AND key = ?2 AND is_latest = TRUE AND deleted_at IS NULL");
        conn.query(&sql, params![bucket, key]).await.map_err(|e| DbError::Query(e.to_string()))?
    } else {
        let sql = format!("SELECT {OBJECT_COLS} FROM {table} WHERE bucket = ?1 AND key = ?2 AND version_id = ?3 AND deleted_at IS NULL");
        conn.query(&sql, params![bucket, key, version_id]).await.map_err(|e| DbError::Query(e.to_string()))?
    };

    if let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        Ok(Some(row_to_object(&row)?))
    } else {
        Ok(None)
    }
}

pub async fn list_objects(
    conn: &Connection,
    bucket: &str,
    prefix: &str,
) -> Result<Vec<ObjectRow>, AppError> {
    list_objects_paged(conn, bucket, prefix, None, None).await
}

/// Keyset / Seek cursor-based pagination for listing millions of objects with O(1) seek complexity
pub async fn list_objects_paged(
    conn: &Connection,
    bucket: &str,
    prefix: &str,
    start_after: Option<&str>,
    limit: Option<usize>,
) -> Result<Vec<ObjectRow>, AppError> {
    let table = crate::db::shards::object_table_for_bucket(bucket);
    let start_key = start_after.unwrap_or("");
    let max_rows = limit.unwrap_or(10_000) as i64;

    let pattern = escape_like_prefix(prefix);
    let sql = format!(
        "SELECT {OBJECT_COLS} FROM {table} \
         WHERE bucket = ?1 AND is_latest = TRUE AND deleted_at IS NULL AND key LIKE ?2 ESCAPE '\\' \
           AND (?3 = '' OR key > ?3) \
         ORDER BY bucket ASC, key ASC LIMIT ?4"
    );

    let mut rows = conn
        .query(&sql, params![bucket, pattern.as_str(), start_key, max_rows])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut results = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        results.push(row_to_object(&row)?);
    }
    Ok(results)
}

pub async fn list_object_versions(
    conn: &Connection,
    bucket: &str,
    prefix: &str,
) -> Result<Vec<ObjectRow>, AppError> {
    let table = crate::db::shards::object_table_for_bucket(bucket);
    let sql = format!(
        "SELECT {OBJECT_COLS} FROM {table} \
         WHERE bucket = ?1 AND deleted_at IS NULL AND key LIKE ?2 \
         ORDER BY key ASC, modified_at DESC"
    );
    let mut rows = conn.query(&sql, params![bucket, format!("{prefix}%")])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut results = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        results.push(row_to_object(&row)?);
    }
    Ok(results)
}

pub async fn soft_delete_object(
    conn: &Connection,
    bucket: &str,
    key: &str,
    version_id: &str,
) -> Result<(), AppError> {
    let table = crate::db::shards::object_table_for_bucket(bucket);
    if version_id.is_empty() {
        let sql = format!("UPDATE {table} SET deleted_at = CURRENT_TIMESTAMP WHERE bucket = ?1 AND key = ?2");
        conn.execute(&sql, params![bucket, key]).await.map_err(|e| DbError::Query(e.to_string()))?;
    } else {
        let sql = format!("UPDATE {table} SET deleted_at = CURRENT_TIMESTAMP WHERE bucket = ?1 AND key = ?2 AND version_id = ?3");
        conn.execute(&sql, params![bucket, key, version_id]).await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(())
}

pub async fn hard_delete_object(
    conn: &Connection,
    bucket: &str,
    key: &str,
    version_id: &str,
) -> Result<(), AppError> {
    let table = crate::db::shards::object_table_for_bucket(bucket);
    let tag_table = crate::db::shards::object_tags_table_for_bucket(bucket);

    // Collect matching object IDs first so no execute runs while the cursor is open
    let mut id_rows = if version_id.is_empty() {
        let sql = format!("SELECT id FROM {table} WHERE bucket = ?1 AND key = ?2");
        conn.query(&sql, params![bucket, key]).await.map_err(|e| DbError::Query(e.to_string()))?
    } else {
        let sql = format!("SELECT id FROM {table} WHERE bucket = ?1 AND key = ?2 AND version_id = ?3");
        conn.query(&sql, params![bucket, key, version_id]).await.map_err(|e| DbError::Query(e.to_string()))?
    };
    let mut obj_ids = Vec::new();
    while let Some(row) = id_rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        if let Ok(obj_id) = row.get::<i64>(0) {
            obj_ids.push(obj_id);
        }
    }
    drop(id_rows);

    for obj_id in obj_ids {
        let del_tag = format!("DELETE FROM {tag_table} WHERE object_id = ?1");
        conn.execute(&del_tag, params![obj_id]).await.map_err(|e| DbError::Query(e.to_string()))?;
    }

    if version_id.is_empty() {
        let sql = format!("DELETE FROM {table} WHERE bucket = ?1 AND key = ?2");
        conn.execute(&sql, params![bucket, key]).await.map_err(|e| DbError::Query(e.to_string()))?;
    } else {
        let sql = format!("DELETE FROM {table} WHERE bucket = ?1 AND key = ?2 AND version_id = ?3");
        conn.execute(&sql, params![bucket, key, version_id]).await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(())
}

pub async fn restore_object(
    conn: &Connection,
    bucket: &str,
    key: &str,
    version_id: &str,
) -> Result<(), AppError> {
    let table = crate::db::shards::object_table_for_bucket(bucket);
    if version_id.is_empty() {
        let sql = format!("UPDATE {table} SET deleted_at = NULL WHERE bucket = ?1 AND key = ?2");
        conn.execute(&sql, params![bucket, key]).await.map_err(|e| DbError::Query(e.to_string()))?;
    } else {
        let sql = format!("UPDATE {table} SET deleted_at = NULL WHERE bucket = ?1 AND key = ?2 AND version_id = ?3");
        conn.execute(&sql, params![bucket, key, version_id]).await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(())
}

pub async fn list_trash(
    conn: &Connection,
    bucket: &str,
    search: &str,
) -> Result<Vec<ObjectRow>, AppError> {
    if !bucket.is_empty() {
        let table = crate::db::shards::object_table_for_bucket(bucket);
        let sql = format!("SELECT {OBJECT_COLS} FROM {table} WHERE bucket = ?1 AND deleted_at IS NOT NULL AND key LIKE ?2 ORDER BY deleted_at DESC");
        let mut rows = conn
            .query(&sql, params![bucket, format!("%{search}%")]).await
            .map_err(|e| DbError::Query(e.to_string()))?;
        let mut results = Vec::new();
        while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
            results.push(row_to_object(&row)?);
        }
        return Ok(results);
    }

    let mut results = Vec::new();
    for idx in 0..crate::db::shards::NUM_SHARDS {
        let table = crate::db::shards::shard_table_name(idx);
        let mut rows = if search.is_empty() {
            let sql = format!("SELECT {OBJECT_COLS} FROM {table} WHERE deleted_at IS NOT NULL");
            conn.query(&sql, params![]).await.map_err(|e| DbError::Query(e.to_string()))?
        } else {
            let sql = format!("SELECT {OBJECT_COLS} FROM {table} WHERE deleted_at IS NOT NULL AND (key LIKE ?1 OR bucket LIKE ?1)");
            conn.query(&sql, params![format!("%{search}%")]).await.map_err(|e| DbError::Query(e.to_string()))?
        };
        while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
            results.push(row_to_object(&row)?);
        }
    }

    results.sort_by(|a, b| b.deleted_at.cmp(&a.deleted_at));
    Ok(results)
}

pub async fn set_object_retention(
    conn: &Connection,
    bucket: &str,
    key: &str,
    version_id: &str,
    retain_until: Option<&str>,
    mode: Option<&str>,
) -> Result<(), AppError> {
    let table = crate::db::shards::object_table_for_bucket(bucket);
    if version_id.is_empty() {
        let sql = format!("UPDATE {table} SET retain_until_date = ?1, lock_mode = ?2 WHERE bucket = ?3 AND key = ?4 AND (is_latest = 1 OR version_id = '' OR version_id IS NULL)");
        conn.execute(&sql, params![retain_until, mode, bucket, key]).await.map_err(|e| DbError::Query(e.to_string()))?;
    } else {
        let sql = format!("UPDATE {table} SET retain_until_date = ?1, lock_mode = ?2 WHERE bucket = ?3 AND key = ?4 AND version_id = ?5");
        conn.execute(&sql, params![retain_until, mode, bucket, key, version_id]).await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(())
}

pub async fn set_object_legal_hold(
    conn: &Connection,
    bucket: &str,
    key: &str,
    version_id: &str,
    hold: bool,
    reason: &str,
) -> Result<(), AppError> {
    let table = crate::db::shards::object_table_for_bucket(bucket);
    if version_id.is_empty() {
        let sql = format!("UPDATE {table} SET legal_hold = ?1, legal_hold_reason = ?2 WHERE bucket = ?3 AND key = ?4 AND (is_latest = 1 OR version_id = '' OR version_id IS NULL)");
        conn.execute(&sql, params![hold as i64, reason, bucket, key]).await.map_err(|e| DbError::Query(e.to_string()))?;
    } else {
        let sql = format!("UPDATE {table} SET legal_hold = ?1, legal_hold_reason = ?2 WHERE bucket = ?3 AND key = ?4 AND version_id = ?5");
        conn.execute(&sql, params![hold as i64, reason, bucket, key, version_id]).await.map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(())
}

pub async fn put_object_tagging(
    conn: &Connection,
    bucket: &str,
    object_id: i64,
    tags: &HashMap<String, String>,
) -> Result<(), AppError> {
    let tag_table = crate::db::shards::object_tags_table_for_bucket(bucket);
    let del_sql = format!("DELETE FROM {tag_table} WHERE object_id = ?1");
    conn.execute(&del_sql, params![object_id])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let ins_sql = format!(
        "INSERT INTO {tag_table} (object_id, tag_key, tag_value) VALUES (?1, ?2, ?3)"
    );
    for (k, v) in tags {
        conn.execute(&ins_sql, params![object_id, k.as_str(), v.as_str()])
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(())
}

pub async fn get_object_tagging(
    conn: &Connection,
    bucket: &str,
    object_id: i64,
) -> Result<HashMap<String, String>, AppError> {
    let tag_table = crate::db::shards::object_tags_table_for_bucket(bucket);
    let sql = format!("SELECT tag_key, tag_value FROM {tag_table} WHERE object_id = ?1");
    let mut rows = conn
        .query(&sql, params![object_id])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut map = HashMap::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        if let (Ok(k), Ok(v)) = (row.get::<String>(0), row.get::<String>(1)) {
            map.insert(k, v);
        }
    }
    Ok(map)
}

pub async fn get_keys_by_prefix(
    conn: &Connection,
    bucket: &str,
    prefix: &str,
) -> Result<Vec<String>, AppError> {
    let table = crate::db::shards::object_table_for_bucket(bucket);
    let pattern = escape_like_prefix(prefix);
    let sql = format!("SELECT DISTINCT key FROM {table} WHERE bucket = ?1 AND key LIKE ?2 ESCAPE '\\' AND deleted_at IS NULL");
    let mut rows = conn
        .query(&sql, params![bucket, pattern.as_str()])
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

    let mut keys = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        if let Ok(k) = row.get::<String>(0) {
            keys.push(k);
        }
    }
    Ok(keys)
}

pub(crate) fn row_to_object(row: &libsql::Row) -> Result<ObjectRow, AppError> {
    let is_latest: i64 = row.get(8).unwrap_or(0);
    let legal_hold: i64 = row.get(11).unwrap_or(0);
    let is_deduplicated: i64 = row.get(18).unwrap_or(0);

    Ok(ObjectRow {
        id: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
        bucket: row.get(1).map_err(|e| DbError::Query(e.to_string()))?,
        key: row.get(2).map_err(|e| DbError::Query(e.to_string()))?,
        version_id: row.get(3).unwrap_or_default(),
        size: row.get(4).unwrap_or(0),
        etag: row.get(5).ok(),
        content_type: row.get(6).ok(),
        modified_at: row.get(7).unwrap_or_default(),
        is_latest: is_latest != 0,
        encryption_type: row.get(9).ok(),
        retain_until_date: row.get(10).ok(),
        legal_hold: legal_hold != 0,
        lock_mode: row.get(12).ok(),
        deleted_at: row.get(13).ok(),
        legal_hold_reason: row.get(14).ok(),
        content_hash: row.get(15).ok(),
        compression_type: row.get(16).ok(),
        original_size: row.get(17).ok(),
        is_deduplicated: is_deduplicated != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{shards, Database};

    #[tokio::test]
    async fn object_tags_should_not_collide_across_shards_with_same_object_id() {
        let tmp_dir =
            std::env::temp_dir().join(format!("grav_tags_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let db = Database::open_turso(tmp_dir.join("turso.db").to_str().unwrap())
            .await
            .unwrap();
        let conn = db.conn().unwrap();

        // Pick two bucket names guaranteed to land on distinct FNV-1a shards
        let b1 = "alpha";
        let b2 = (0..100)
            .map(|i| format!("bkt-{i}"))
            .find(|name| shards::get_shard_index(name) != shards::get_shard_index(b1))
            .unwrap();

        let t1 = shards::object_table_for_bucket(b1);
        let t2 = shards::object_table_for_bucket(&b2);
        conn.execute(
            &format!("INSERT INTO {t1} (id, bucket, key, version_id, size) VALUES (1, ?1, 'k1', 'v1', 10)"),
            params![b1],
        )
        .await
        .unwrap();
        conn.execute(
            &format!("INSERT INTO {t2} (id, bucket, key, version_id, size) VALUES (1, ?1, 'k2', 'v1', 20)"),
            params![b2.as_str()],
        )
        .await
        .unwrap();

        let mut tags1 = HashMap::new();
        tags1.insert("team".to_string(), "alpha-team".to_string());
        put_object_tagging(&conn, b1, 1, &tags1).await.unwrap();

        let mut tags2 = HashMap::new();
        tags2.insert("team".to_string(), "beta-team".to_string());
        put_object_tagging(&conn, &b2, 1, &tags2).await.unwrap();

        let got1 = get_object_tagging(&conn, b1, 1).await.unwrap();
        let got2 = get_object_tagging(&conn, &b2, 1).await.unwrap();
        assert_eq!(got1.get("team").map(String::as_str), Some("alpha-team"));
        assert_eq!(got2.get("team").map(String::as_str), Some("beta-team"));

        // Hard delete removes tags cleanly too
        hard_delete_object(&conn, b1, "k1", "v1").await.unwrap();
        assert!(get_object_tagging(&conn, b1, 1).await.unwrap().is_empty());
        assert_eq!(
            get_object_tagging(&conn, &b2, 1).await.unwrap().get("team").map(String::as_str),
            Some("beta-team")
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
