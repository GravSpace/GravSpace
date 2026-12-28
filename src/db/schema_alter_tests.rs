use super::*;
use crate::db::Database;

#[test]
fn splice_inserts_before_table_constraints() {
    let sql = "CREATE TABLE gdrive_files (id INTEGER PRIMARY KEY AUTOINCREMENT, drive_file_id TEXT NOT NULL, UNIQUE(account_id, drive_file_id), FOREIGN KEY (account_id) REFERENCES gdrive_accounts(id))";
    let got = splice_column_def(sql, "is_encrypted", "BOOLEAN NOT NULL DEFAULT FALSE").unwrap();
    assert!(got.contains("drive_file_id TEXT NOT NULL, is_encrypted BOOLEAN NOT NULL DEFAULT FALSE, UNIQUE(account_id, drive_file_id)"));
    assert!(needs_safe_rebuild(sql));
}

#[test]
fn check_blob_column_does_not_trigger_constraint_detection() {
    let sql = "CREATE TABLE gdrive_keys (version INTEGER PRIMARY KEY, check_blob TEXT NOT NULL)";
    assert!(!needs_safe_rebuild(sql));
    let got = splice_column_def(sql, "kek_enc", "TEXT NOT NULL DEFAULT ''").unwrap();
    assert!(got.ends_with("check_blob TEXT NOT NULL, kek_enc TEXT NOT NULL DEFAULT '')"));
}

#[tokio::test]
async fn rebuild_preserves_autoincrement_unique_and_reopens_cleanly() {
    let dir = std::env::temp_dir().join(format!("grav_alter_test_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let db_path = dir.join("test.db");
    let path_str = db_path.to_str().unwrap();

    let db = Database::open_local(path_str).await.unwrap();
    let conn = db.conn().unwrap();
    conn.execute(
        "CREATE TABLE items (id INTEGER PRIMARY KEY AUTOINCREMENT, acct INTEGER NOT NULL, ext_id TEXT NOT NULL, UNIQUE(acct, ext_id));",
        (),
    )
    .await
    .unwrap();
    conn.execute("CREATE INDEX idx_items_ext ON items(ext_id);", ())
        .await
        .unwrap();
    conn.execute("INSERT INTO items (acct, ext_id) VALUES (1, 'a1');", ())
        .await
        .unwrap();
    conn.execute("INSERT INTO items (acct, ext_id) VALUES (1, 'a2');", ())
        .await
        .unwrap();
    conn.execute("DELETE FROM items WHERE ext_id = 'a2';", ())
        .await
        .unwrap();

    ensure_column_exists(&conn, "items", "is_enc", "BOOLEAN NOT NULL DEFAULT FALSE")
        .await
        .unwrap();
    ensure_column_exists(&conn, "items", "file_uid", "TEXT NOT NULL DEFAULT ''")
        .await
        .unwrap();
    drop(conn);
    drop(db);

    // Reopen must NOT panic on orphaned sqlite_autoindex_*
    let db2 = Database::open_local(path_str).await.unwrap();
    let conn2 = db2.conn().unwrap();
    let dup = conn2
        .execute("INSERT INTO items (acct, ext_id) VALUES (1, 'a1');", ())
        .await;
    assert!(dup.is_err(), "UNIQUE(acct, ext_id) must remain enforced");

    conn2
        .execute("INSERT INTO items (acct, ext_id) VALUES (1, 'a3');", ())
        .await
        .unwrap();
    let mut rows = conn2
        .query("SELECT id, is_enc, file_uid FROM items WHERE ext_id = 'a3';", ())
        .await
        .unwrap();
    let row = rows.next().await.unwrap().unwrap();
    assert_eq!(row.get::<i64>(0).unwrap(), 3);
    assert!(!table_index_sqls(&conn2, "items").await.unwrap().is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn legacy_gdrive_upgrades_and_reopens_without_panic() {
    let dir = std::env::temp_dir().join(format!("grav_legacy_gd_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let gd_path = dir.join("gdrive.db");
    let gd_str = gd_path.to_str().unwrap();

    let db = Database::open_local(gd_str).await.unwrap();
    let conn = db.conn().unwrap();
    conn.execute(
        "CREATE TABLE gdrive_files (id INTEGER PRIMARY KEY AUTOINCREMENT, account_id INTEGER NOT NULL, drive_file_id TEXT NOT NULL, parent_drive_id TEXT NOT NULL DEFAULT '', virtual_path TEXT NOT NULL, name TEXT NOT NULL, mime_type TEXT NOT NULL DEFAULT 'application/octet-stream', is_folder BOOLEAN NOT NULL DEFAULT FALSE, size_bytes INTEGER NOT NULL DEFAULT 0, md5_checksum TEXT NOT NULL DEFAULT '', web_view_link TEXT NOT NULL DEFAULT '', modified_time TEXT NOT NULL DEFAULT '', synced_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP, UNIQUE(account_id, drive_file_id));",
        (),
    )
    .await
    .unwrap();
    conn.execute("CREATE INDEX idx_gdrive_files_vpath ON gdrive_files(virtual_path);", ())
        .await
        .unwrap();
    conn.execute(
        "INSERT INTO gdrive_files (account_id, drive_file_id, virtual_path, name) VALUES (1, 'drv1', '/a.txt', 'a.txt');",
        (),
    )
    .await
    .unwrap();
    drop(conn);
    drop(db);

    let gd = Database::open_gdrive(gd_str).await.unwrap();
    drop(gd);
    let gd2 = Database::open_gdrive(gd_str).await.unwrap();
    let conn2 = gd2.conn().unwrap();
    let mut rows = conn2
        .query("SELECT file_uid, key_version FROM gdrive_files WHERE drive_file_id = 'drv1';", ())
        .await
        .unwrap();
    let row = rows.next().await.unwrap().unwrap();
    assert_eq!(row.get::<String>(0).unwrap(), "");
    assert_eq!(row.get::<i64>(1).unwrap(), 0);

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn legacy_telegram_upgrades_and_reopens_without_panic() {
    let dir = std::env::temp_dir().join(format!("grav_legacy_tg_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let tg_path = dir.join("telegram.db");
    let tg_str = tg_path.to_str().unwrap();

    let db = Database::open_local(tg_str).await.unwrap();
    let conn = db.conn().unwrap();
    conn.execute(
        "CREATE TABLE telegram_accounts (id INTEGER PRIMARY KEY AUTOINCREMENT, tg_user_id INTEGER NOT NULL UNIQUE, phone_masked TEXT NOT NULL DEFAULT '', username TEXT NOT NULL DEFAULT '', display_name TEXT NOT NULL DEFAULT '', session_enc TEXT NOT NULL DEFAULT '', storage_peer_type TEXT NOT NULL DEFAULT 'channel', storage_channel_id INTEGER NOT NULL DEFAULT 0, storage_access_hash INTEGER NOT NULL DEFAULT 0, storage_channel_title TEXT NOT NULL DEFAULT '', is_premium BOOLEAN NOT NULL DEFAULT 0, max_part_bytes INTEGER NOT NULL DEFAULT 1992294400, used_bytes INTEGER NOT NULL DEFAULT 0, priority_order INTEGER NOT NULL DEFAULT 100, enabled BOOLEAN NOT NULL DEFAULT 1, status TEXT NOT NULL DEFAULT 'healthy', flood_wait_until INTEGER NOT NULL DEFAULT 0, last_error TEXT, last_synced_at TIMESTAMP, created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP);",
        (),
    )
    .await
    .unwrap();
    conn.execute(
        "CREATE TABLE telegram_files (id INTEGER PRIMARY KEY AUTOINCREMENT, file_uid TEXT NOT NULL UNIQUE, account_id INTEGER NOT NULL, virtual_path TEXT NOT NULL, name TEXT NOT NULL, mime_type TEXT NOT NULL DEFAULT 'application/octet-stream', is_folder BOOLEAN NOT NULL DEFAULT 0, plaintext_size INTEGER NOT NULL DEFAULT 0, encrypted_size INTEGER NOT NULL DEFAULT 0, plaintext_sha256 TEXT NOT NULL DEFAULT '', total_parts INTEGER NOT NULL DEFAULT 1, is_encrypted BOOLEAN NOT NULL DEFAULT 1, wrapped_dek TEXT NOT NULL DEFAULT '', key_version INTEGER NOT NULL DEFAULT 0, manifest_msg_id INTEGER, source_bucket TEXT, source_key TEXT, synced_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP, FOREIGN KEY (account_id) REFERENCES telegram_accounts(id) ON DELETE CASCADE);",
        (),
    )
    .await
    .unwrap();
    conn.execute(
        "INSERT INTO telegram_accounts (tg_user_id, username) VALUES (42, 'u');",
        (),
    )
    .await
    .unwrap();
    conn.execute(
        "INSERT INTO telegram_files (file_uid, account_id, virtual_path, name) VALUES ('uid1', 1, '/x.bin', 'x.bin');",
        (),
    )
    .await
    .unwrap();
    drop(conn);
    drop(db);

    let tg = Database::open_telegram(tg_str).await.unwrap();
    drop(tg);
    let tg2 = Database::open_telegram(tg_str).await.unwrap();
    let conn2 = tg2.conn().unwrap();
    let mut rows = conn2
        .query("SELECT origin, tg_msg_date FROM telegram_files WHERE file_uid = 'uid1';", ())
        .await
        .unwrap();
    let row = rows.next().await.unwrap().unwrap();
    assert_eq!(row.get::<String>(0).unwrap(), "app");
    assert_eq!(row.get::<i64>(1).unwrap(), 0);
    let sql = table_create_sql(&conn2, "telegram_files").await.unwrap().unwrap();
    assert!(sql.to_ascii_uppercase().contains("AUTOINCREMENT"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn open_repaired_local_gdrive_copy_without_panic() {
    if !std::path::Path::new("db/gdrive.db").exists() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("grav_real_gd_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    for ext in ["", "-wal", "-shm"] {
        let src = format!("db/gdrive.db{ext}");
        if std::path::Path::new(&src).exists() {
            std::fs::copy(&src, dir.join(format!("gdrive.db{ext}"))).unwrap();
        }
    }
    let p = dir.join("gdrive.db");
    let gd = Database::open_gdrive(p.to_str().unwrap()).await.unwrap();
    let conn = gd.conn().unwrap();
    let mut rows = conn.query("SELECT COUNT(*) FROM gdrive_files;", ()).await.unwrap();
    assert!(rows.next().await.unwrap().unwrap().get::<i64>(0).unwrap() >= 0);
    drop(conn);
    drop(gd);
    // Reopen second time to verify stability
    let _gd2 = Database::open_gdrive(p.to_str().unwrap()).await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
