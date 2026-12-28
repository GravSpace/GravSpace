use crate::db::objects::{row_to_object, ObjectRow, OBJECT_COLS};
use crate::error::{AppError, DbError};
use libsql::{params, Connection};

const DEFAULT_JUMP_BATCH: usize = 256;
const IMMEDIATE_JUMP_BATCH: usize = 1;

#[derive(Debug, Clone)]
pub enum DelimiterListItem {
    Object(Box<ObjectRow>),
    Prefix(String),
}

impl DelimiterListItem {
    pub fn sort_key(&self) -> &str {
        match self {
            DelimiterListItem::Object(o) => o.key.as_str(),
            DelimiterListItem::Prefix(p) => p.as_str(),
        }
    }
}

/// Computes the smallest valid UTF-8 string strictly greater than every string starting with `prefix`.
/// Returns `None` for empty prefix or when incrementing would overflow `char::MAX`.
pub fn next_prefix_exclusive(prefix: &str) -> Option<String> {
    if prefix.is_empty() {
        return None;
    }
    let mut chars: Vec<char> = prefix.chars().collect();
    while let Some(last) = chars.pop() {
        let next_code = match last as u32 {
            c if c == char::MAX as u32 => continue,
            0xD7FF => 0xE000,
            c => c + 1,
        };
        if let Some(next_ch) = char::from_u32(next_code) {
            chars.push(next_ch);
            return Some(chars.into_iter().collect());
        }
    }
    None
}

/// Queries latest non-deleted objects using pure B-tree range bounds so
/// `idx_objects_{shard}_bucket_key` performs an O(log N) seek instead of scanning the bucket.
pub async fn list_objects_range_paged(
    conn: &Connection,
    bucket: &str,
    prefix: &str,
    start_after: Option<&str>,
    limit: usize,
) -> Result<Vec<ObjectRow>, AppError> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let table = crate::db::shards::object_table_for_bucket(bucket);
    let upper = next_prefix_exclusive(prefix);
    let use_exclusive = start_after.is_some_and(|s| !s.is_empty() && s >= prefix);
    let lower = if use_exclusive {
        start_after.unwrap_or("")
    } else {
        prefix
    };
    let max_rows = limit as i64;

    let mut rows = match (use_exclusive, upper) {
        (true, Some(ref hi)) => {
            let sql = format!(
                "SELECT {OBJECT_COLS} FROM {table} \
                 WHERE bucket = ?1 AND key > ?2 AND key < ?3 \
                   AND is_latest = TRUE AND deleted_at IS NULL \
                 ORDER BY bucket ASC, key ASC LIMIT ?4"
            );
            conn.query(&sql, params![bucket, lower, hi.as_str(), max_rows])
                .await
        }
        (false, Some(ref hi)) => {
            let sql = format!(
                "SELECT {OBJECT_COLS} FROM {table} \
                 WHERE bucket = ?1 AND key >= ?2 AND key < ?3 \
                   AND is_latest = TRUE AND deleted_at IS NULL \
                 ORDER BY bucket ASC, key ASC LIMIT ?4"
            );
            conn.query(&sql, params![bucket, lower, hi.as_str(), max_rows])
                .await
        }
        (true, None) => {
            let sql = format!(
                "SELECT {OBJECT_COLS} FROM {table} \
                 WHERE bucket = ?1 AND key > ?2 \
                   AND is_latest = TRUE AND deleted_at IS NULL \
                 ORDER BY bucket ASC, key ASC LIMIT ?3"
            );
            conn.query(&sql, params![bucket, lower, max_rows]).await
        }
        (false, None) => {
            let sql = format!(
                "SELECT {OBJECT_COLS} FROM {table} \
                 WHERE bucket = ?1 AND key >= ?2 \
                   AND is_latest = TRUE AND deleted_at IS NULL \
                 ORDER BY bucket ASC, key ASC LIMIT ?3"
            );
            conn.query(&sql, params![bucket, lower, max_rows]).await
        }
    }
    .map_err(|e| DbError::Query(e.to_string()))?;

    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        out.push(row_to_object(&row)?);
    }
    Ok(out)
}

/// Lists direct objects and common prefixes for `delimiter == "/"` by jumping the SQL cursor
/// past each discovered subfolder instead of scanning all child keys inside it.
pub async fn list_objects_with_slash_delimiter(
    conn: &Connection,
    bucket: &str,
    prefix: &str,
    start_after: Option<&str>,
    limit: usize,
) -> Result<Vec<DelimiterListItem>, AppError> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let mut items = Vec::with_capacity(limit.min(DEFAULT_JUMP_BATCH));
    let mut cursor: Option<String> = match start_after.filter(|s| !s.is_empty()) {
        Some(sa) if sa.len() > prefix.len() && sa.starts_with(prefix) && sa.ends_with('/') => {
            // Skip all keys nested inside a common prefix token returned on the previous page.
            match next_prefix_exclusive(sa) {
                Some(after_dir) => return list_after_exact_lower(conn, bucket, prefix, after_dir, limit).await,
                None => return Ok(Vec::new()),
            }
        }
        Some(sa) => Some(sa.to_string()),
        None => None,
    };
    let mut inclusive_jump = false;
    let mut next_batch = DEFAULT_JUMP_BATCH;

    collect_delimiter_items(
        conn,
        bucket,
        prefix,
        limit,
        &mut items,
        &mut cursor,
        &mut inclusive_jump,
        &mut next_batch,
    )
    .await?;
    Ok(items)
}

async fn list_after_exact_lower(
    conn: &Connection,
    bucket: &str,
    prefix: &str,
    lower_inclusive: String,
    limit: usize,
) -> Result<Vec<DelimiterListItem>, AppError> {
    let mut items = Vec::with_capacity(limit.min(DEFAULT_JUMP_BATCH));
    let mut cursor = Some(lower_inclusive);
    let mut inclusive_jump = true;
    let mut next_batch = DEFAULT_JUMP_BATCH;
    collect_delimiter_items(
        conn,
        bucket,
        prefix,
        limit,
        &mut items,
        &mut cursor,
        &mut inclusive_jump,
        &mut next_batch,
    )
    .await?;
    Ok(items)
}

#[allow(clippy::too_many_arguments)]
async fn collect_delimiter_items(
    conn: &Connection,
    bucket: &str,
    prefix: &str,
    limit: usize,
    items: &mut Vec<DelimiterListItem>,
    cursor: &mut Option<String>,
    inclusive_jump: &mut bool,
    next_batch: &mut usize,
) -> Result<(), AppError> {
    let upper = next_prefix_exclusive(prefix);
    let table = crate::db::shards::object_table_for_bucket(bucket);

    while items.len() < limit {
        let batch_limit = (*next_batch).min(DEFAULT_JUMP_BATCH);
        let page = fetch_cursor_batch(
            conn,
            &table,
            bucket,
            prefix,
            cursor.as_deref(),
            *inclusive_jump,
            upper.as_deref(),
            batch_limit,
        )
        .await?;
        if page.is_empty() {
            break;
        }
        let fetched_len = page.len();
        let mut last_seen_key = String::new();
        let mut jumped_to: Option<String> = None;
        let mut jumped_first = false;

        for (idx, obj) in page.into_iter().enumerate() {
            let clean_key = obj.key.trim_start_matches('/');
            last_seen_key = obj.key.clone();
            if !prefix.is_empty() && clean_key == prefix {
                continue;
            }
            let rel = clean_key.strip_prefix(prefix).unwrap_or(clean_key);
            if let Some((dir, _)) = rel.split_once('/') {
                let full_prefix = format!("{prefix}{dir}/");
                items.push(DelimiterListItem::Prefix(full_prefix.clone()));
                if let Some(after_dir) = next_prefix_exclusive(&full_prefix) {
                    jumped_to = Some(after_dir);
                    jumped_first = idx == 0;
                    break;
                }
                continue;
            }
            items.push(DelimiterListItem::Object(Box::new(obj)));
            if items.len() >= limit {
                break;
            }
        }

        if let Some(jump) = jumped_to {
            *cursor = Some(jump);
            *inclusive_jump = true;
            *next_batch = if jumped_first {
                IMMEDIATE_JUMP_BATCH
            } else {
                DEFAULT_JUMP_BATCH
            };
        } else if fetched_len < batch_limit {
            break;
        } else {
            *cursor = Some(last_seen_key);
            *inclusive_jump = false;
            *next_batch = DEFAULT_JUMP_BATCH;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn fetch_cursor_batch(
    conn: &Connection,
    table: &str,
    bucket: &str,
    prefix: &str,
    cursor: Option<&str>,
    inclusive: bool,
    upper: Option<&str>,
    limit: usize,
) -> Result<Vec<ObjectRow>, AppError> {
    let lower = cursor.unwrap_or(prefix);
    let op = if cursor.is_some() && !inclusive { ">" } else { ">=" };
    let max_rows = limit as i64;
    let mut rows = if let Some(hi) = upper {
        let sql = format!(
            "SELECT {OBJECT_COLS} FROM {table} \
             WHERE bucket = ?1 AND key {op} ?2 AND key < ?3 \
               AND is_latest = TRUE AND deleted_at IS NULL \
             ORDER BY bucket ASC, key ASC LIMIT ?4"
        );
        conn.query(&sql, params![bucket, lower, hi, max_rows]).await
    } else {
        let sql = format!(
            "SELECT {OBJECT_COLS} FROM {table} \
             WHERE bucket = ?1 AND key {op} ?2 \
               AND is_latest = TRUE AND deleted_at IS NULL \
             ORDER BY bucket ASC, key ASC LIMIT ?3"
        );
        conn.query(&sql, params![bucket, lower, max_rows]).await
    }
    .map_err(|e| DbError::Query(e.to_string()))?;

    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        out.push(row_to_object(&row)?);
    }
    Ok(out)
}

/// Minimal metadata projection used by `sync_bucket` to skip unchanged files without N+1 lookups.
#[derive(Debug, Clone)]
pub struct ExistingObjectState {
    pub size: i64,
    pub modified_at: String,
    pub deleted_at: Option<String>,
}

pub async fn load_bucket_sync_index(
    conn: &Connection,
    bucket: &str,
) -> Result<std::collections::HashMap<(String, String), ExistingObjectState>, AppError> {
    const PAGE: i64 = 5_000;
    let table = crate::db::shards::object_table_for_bucket(bucket);
    let mut map = std::collections::HashMap::new();
    let mut last_id: i64 = 0;
    loop {
        let sql = format!(
            "SELECT id, key, version_id, size, modified_at, deleted_at FROM {table} \
             WHERE bucket = ?1 AND id > ?2 ORDER BY id ASC LIMIT ?3"
        );
        let mut rows = conn
            .query(&sql, params![bucket, last_id, PAGE])
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        let mut count: i64 = 0;
        while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
            count += 1;
            if let Ok(id) = row.get::<i64>(0) {
                last_id = id;
            }
            let key: String = row.get(1).unwrap_or_default();
            let version_id: String = row.get(2).unwrap_or_default();
            let size: i64 = row.get(3).unwrap_or(0);
            let modified_at: String = row.get(4).unwrap_or_default();
            let deleted_at: Option<String> = row.get(5).ok();
            map.insert(
                (key, version_id),
                ExistingObjectState {
                    size,
                    modified_at,
                    deleted_at,
                },
            );
        }
        if count < PAGE {
            break;
        }
    }
    Ok(map)
}

#[cfg(test)]
#[path = "objects_query_tests.rs"]
mod tests;
