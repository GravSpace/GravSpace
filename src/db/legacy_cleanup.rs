use crate::db::settings;
use crate::db::shards::{shard_table_name, tag_table_name, NUM_SHARDS};
use crate::error::{AppError, DbError};
use libsql::{params, Connection};

const CLEANUP_SETTING_KEY: &str = "legacy_dup_cleanup_v1";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CleanupStats {
    pub removed_legacy_rows: usize,
    pub restored_latest_keys: usize,
}

/// Idempotently removes synthetic `version_id = 'legacy'` duplicate rows when an active
/// `version_id = ''` row exists, and restores `is_latest = TRUE` on orphaned active keys.
/// Never touches physical files on disk.
pub async fn cleanup_legacy_duplicates(conn: &Connection) -> Result<CleanupStats, AppError> {
    if settings::get_setting(conn, CLEANUP_SETTING_KEY).await?.as_deref() == Some("done") {
        return Ok(CleanupStats::default());
    }

    let stats = run_legacy_cleanup(conn).await?;
    settings::set_setting(conn, CLEANUP_SETTING_KEY, "done").await?;
    if stats.removed_legacy_rows > 0 || stats.restored_latest_keys > 0 {
        tracing::info!(
            "Legacy metadata cleanup v1: removed {} duplicate 'legacy' row(s), restored {} orphaned is_latest flag(s)",
            stats.removed_legacy_rows,
            stats.restored_latest_keys
        );
    }
    Ok(stats)
}

pub async fn run_legacy_cleanup(conn: &Connection) -> Result<CleanupStats, AppError> {
    let mut stats = CleanupStats::default();
    for idx in 0..NUM_SHARDS {
        let obj_table = shard_table_name(idx);
        let tag_table = tag_table_name(idx);
        stats.removed_legacy_rows += remove_shadow_legacy_in_shard(conn, &obj_table, &tag_table).await?;
        stats.restored_latest_keys += restore_orphaned_latest_in_shard(conn, &obj_table).await?;
    }
    Ok(stats)
}

async fn remove_shadow_legacy_in_shard(
    conn: &Connection,
    obj_table: &str,
    tag_table: &str,
) -> Result<usize, AppError> {
    let find_sql = format!(
        "SELECT l.id FROM {obj_table} l \
         WHERE l.version_id = 'legacy' \
           AND EXISTS ( \
               SELECT 1 FROM {obj_table} o \
               WHERE o.bucket = l.bucket \
                 AND o.key = l.key \
                 AND o.version_id = '' \
                 AND o.deleted_at IS NULL \
           )"
    );
    let mut rows = conn
        .query(&find_sql, ())
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut legacy_ids = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        if let Ok(id) = row.get::<i64>(0) {
            legacy_ids.push(id);
        }
    }
    drop(rows);

    for id in &legacy_ids {
        let del_tag = format!("DELETE FROM {tag_table} WHERE object_id = ?1");
        conn.execute(&del_tag, params![*id])
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        let del_obj = format!("DELETE FROM {obj_table} WHERE id = ?1");
        conn.execute(&del_obj, params![*id])
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
    }
    Ok(legacy_ids.len())
}

async fn restore_orphaned_latest_in_shard(
    conn: &Connection,
    obj_table: &str,
) -> Result<usize, AppError> {
    let find_sql = format!(
        "SELECT bucket, key FROM {obj_table} \
         WHERE deleted_at IS NULL \
         GROUP BY bucket, key \
         HAVING SUM(CASE WHEN is_latest = 1 THEN 1 ELSE 0 END) = 0"
    );
    let mut rows = conn
        .query(&find_sql, ())
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut orphaned = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        if let (Ok(bucket), Ok(key)) = (row.get::<String>(0), row.get::<String>(1)) {
            orphaned.push((bucket, key));
        }
    }
    drop(rows);

    let mut restored = 0usize;
    for (bucket, key) in orphaned {
        let pick_sql = format!(
            "SELECT id FROM {obj_table} \
             WHERE bucket = ?1 AND key = ?2 AND deleted_at IS NULL \
             ORDER BY CASE WHEN version_id = '' THEN 0 ELSE 1 END ASC, \
                      modified_at DESC, id DESC \
             LIMIT 1"
        );
        let mut pick_rows = conn
            .query(&pick_sql, params![bucket.as_str(), key.as_str()])
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        let winner_id = pick_rows
            .next()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?
            .and_then(|r| r.get::<i64>(0).ok());
        drop(pick_rows);

        if let Some(id) = winner_id {
            let upd_sql = format!("UPDATE {obj_table} SET is_latest = 1 WHERE id = ?1");
            conn.execute(&upd_sql, params![id])
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;
            restored += 1;
        }
    }
    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{shards, Database};

    #[tokio::test]
    async fn cleanup_removes_shadow_legacy_and_restores_orphaned_latest() {
        let tmp = std::env::temp_dir().join(format!("grav_legacy_clean_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let db = Database::open_turso(tmp.join("turso.db").to_str().unwrap())
            .await
            .unwrap();
        let conn = db.conn().unwrap();
        let table = shards::object_table_for_bucket("edge");

        // Case 1: duplicate legacy row stole is_latest from real '' row
        conn.execute(
            &format!(
                "INSERT INTO {table} (bucket, key, version_id, size, etag, modified_at, is_latest, content_hash) \
                 VALUES ('edge', 'a.png', '', 100, '\"real\"', '2026-11-21 10:00:00', 0, 'real')"
            ),
            (),
        )
        .await
        .unwrap();
        conn.execute(
            &format!(
                "INSERT INTO {table} (bucket, key, version_id, size, etag, modified_at, is_latest) \
                 VALUES ('edge', 'a.png', 'legacy', 100, '\"100\"', '2026-12-04 14:42:45', 1)"
            ),
            (),
        )
        .await
        .unwrap();

        // Case 2: active key where all non-deleted rows have is_latest = 0
        conn.execute(
            &format!(
                "INSERT INTO {table} (bucket, key, version_id, size, etag, modified_at, is_latest) \
                 VALUES ('edge', 'orphan.pdf', '', 500, '\"abc\"', '2026-11-22 08:00:00', 0)"
            ),
            (),
        )
        .await
        .unwrap();

        // Case 3: standalone legacy row without '' sibling must be preserved
        conn.execute(
            &format!(
                "INSERT INTO {table} (bucket, key, version_id, size, etag, modified_at, is_latest) \
                 VALUES ('edge', 'only-legacy.jpg', 'legacy', 200, '\"200\"', '2026-11-20 00:00:00', 1)"
            ),
            (),
        )
        .await
        .unwrap();

        let stats = run_legacy_cleanup(&conn).await.unwrap();
        assert_eq!(stats.removed_legacy_rows, 1);
        assert_eq!(stats.restored_latest_keys, 2);

        let listed = crate::db::objects::list_objects(&conn, "edge", "").await.unwrap();
        let keys: Vec<(&str, &str)> = listed
            .iter()
            .map(|o| (o.key.as_str(), o.version_id.as_str()))
            .collect();
        assert_eq!(
            keys,
            vec![
                ("a.png", ""),
                ("only-legacy.jpg", "legacy"),
                ("orphan.pdf", ""),
            ]
        );
        assert_eq!(listed[0].content_hash.as_deref(), Some("real"));
        assert_eq!(listed[0].modified_at, "2026-11-21 10:00:00");

        // Re-running is idempotent
        let stats2 = run_legacy_cleanup(&conn).await.unwrap();
        assert_eq!(stats2, CleanupStats::default());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
