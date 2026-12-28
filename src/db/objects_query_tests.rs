use super::{
    list_objects_range_paged, list_objects_with_slash_delimiter, load_bucket_sync_index,
    next_prefix_exclusive, DelimiterListItem,
};
use crate::db::{buckets, shards, Database};
use libsql::params;
use std::time::Instant;

#[test]
fn next_prefix_exclusive_handles_ascii_unicode_and_boundaries() {
    assert_eq!(next_prefix_exclusive(""), None);
    assert_eq!(next_prefix_exclusive("images/"), Some("images0".to_string()));
    assert_eq!(next_prefix_exclusive("a%b_c\\"), Some("a%b_c]".to_string()));
    assert_eq!(next_prefix_exclusive("x\u{D7FF}"), Some("x\u{E000}".to_string()));
    assert_eq!(next_prefix_exclusive(&char::MAX.to_string()), None);
}

#[tokio::test]
async fn delimiter_jump_and_range_seek_match_s3_semantics_on_turso() {
    let tmp = std::env::temp_dir().join(format!("grav_obj_query_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).unwrap();
    let db = Database::open_turso(tmp.join("turso.db").to_str().unwrap())
        .await
        .unwrap();
    let conn = db.conn().unwrap();
    buckets::create_bucket(&conn, "photos", "admin").await.unwrap();
    let table = shards::object_table_for_bucket("photos");

    let keys = [
        "00-root.jpg",
        "dir1/",
        "dir1/a.jpg",
        "dir1/b.jpg",
        "dir1/sub/c.jpg",
        "dir1-extra/x.jpg",
        "dir2/d.jpg",
        "pct%50_file.jpg",
        "pctX50Yfile.jpg",
        "z-last.jpg",
    ];
    for key in keys {
        conn.execute(
            &format!(
                "INSERT INTO {table} (bucket, key, version_id, size, is_latest) \
                 VALUES (?1, ?2, '', 1024, TRUE)"
            ),
            params!["photos", key],
        )
        .await
        .unwrap();
    }

    // Verify range query treats % and _ literally (no LIKE wildcard match on pctX50Yfile.jpg)
    let literal = list_objects_range_paged(&conn, "photos", "pct%50_", None, 10)
        .await
        .unwrap();
    let literal_keys: Vec<&str> = literal.iter().map(|o| o.key.as_str()).collect();
    assert_eq!(literal_keys, vec!["pct%50_file.jpg"]);

    // Page 1 with delimiter=/ and limit=3
    let page1 = list_objects_with_slash_delimiter(&conn, "photos", "", None, 3)
        .await
        .unwrap();
    let p1_keys: Vec<&str> = page1.iter().map(DelimiterListItem::sort_key).collect();
    assert_eq!(p1_keys, vec!["00-root.jpg", "dir1-extra/", "dir1/"]);

    // Page 2 resumes strictly past "dir1/" without re-emitting "dir1/" or entering "dir1/*"
    let page2 = list_objects_with_slash_delimiter(&conn, "photos", "", Some("dir1/"), 10)
        .await
        .unwrap();
    let p2_keys: Vec<&str> = page2.iter().map(DelimiterListItem::sort_key).collect();
    assert_eq!(p2_keys, vec!["dir2/", "pct%50_file.jpg", "pctX50Yfile.jpg", "z-last.jpg"]);

    // Listing inside "dir1/" hides self-marker "dir1/" and groups "dir1/sub/"
    let inside = list_objects_with_slash_delimiter(&conn, "photos", "dir1/", None, 10)
        .await
        .unwrap();
    let inside_keys: Vec<&str> = inside.iter().map(DelimiterListItem::sort_key).collect();
    assert_eq!(inside_keys, vec!["dir1/a.jpg", "dir1/b.jpg", "dir1/sub/"]);

    // Continuation token equal to prefix itself must not skip children inside prefix
    let inside_same_cursor = list_objects_with_slash_delimiter(&conn, "photos", "dir1/", Some("dir1/"), 10)
        .await
        .unwrap();
    let same_keys: Vec<&str> = inside_same_cursor.iter().map(DelimiterListItem::sort_key).collect();
    assert_eq!(same_keys, vec!["dir1/a.jpg", "dir1/b.jpg", "dir1/sub/"]);

    // Sync index loads compact map cleanly
    let sync_idx = load_bucket_sync_index(&conn, "photos").await.unwrap();
    assert_eq!(sync_idx.len(), keys.len());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn delimiter_jump_handles_ten_thousand_nested_images_quickly() {
    let tmp = std::env::temp_dir().join(format!("grav_obj_bench_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).unwrap();
    let db = Database::open_turso(tmp.join("turso.db").to_str().unwrap())
        .await
        .unwrap();
    let conn = db.conn().unwrap();
    buckets::create_bucket(&conn, "gallery", "admin").await.unwrap();
    let table = shards::object_table_for_bucket("gallery");

    conn.execute("BEGIN", ()).await.unwrap();
    for folder in 0..10 {
        for i in 0..1_000 {
            let key = format!("album-{folder:02}/img-{i:04}.jpg");
            conn.execute(
                &format!(
                    "INSERT INTO {table} (bucket, key, version_id, size, is_latest) \
                     VALUES ('gallery', ?1, '', 102400, TRUE)"
                ),
                params![key.as_str()],
            )
            .await
            .unwrap();
        }
    }
    conn.execute("COMMIT", ()).await.unwrap();

    // Confirm turso 0.4.3 avoids USE TEMP B-TREE FOR ORDER BY when leading bucket column is included.
    let mut plan_rows = conn
        .query(
            &format!(
                "EXPLAIN QUERY PLAN SELECT id, key FROM {table} \
                 WHERE bucket = 'gallery' AND key >= 'album-05/' AND key < 'album-050' \
                 AND is_latest = TRUE AND deleted_at IS NULL ORDER BY bucket ASC, key ASC LIMIT 1"
            ),
            (),
        )
        .await
        .unwrap();
    let mut plan_text = String::new();
    while let Some(r) = plan_rows.next().await.unwrap() {
        if let Ok(detail) = r.get::<String>(3) {
            plan_text.push_str(&detail);
            plan_text.push(' ');
        }
    }
    assert!(
        !plan_text.contains("TEMP B-TREE"),
        "expected index-ordered plan without temp B-tree sort, got: {plan_text}"
    );

    let t0 = Instant::now();
    let items = list_objects_with_slash_delimiter(&conn, "gallery", "", None, 1000)
        .await
        .unwrap();
    let elapsed_ms = t0.elapsed().as_millis();
    assert_eq!(items.len(), 10);
    assert!(elapsed_ms < 200, "delimiter listing took too long: {elapsed_ms}ms (plan: {plan_text})");

    let _ = std::fs::remove_dir_all(&tmp);
}
