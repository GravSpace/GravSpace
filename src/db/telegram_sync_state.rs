use crate::error::{AppError, DbError};
use libsql::{params, Connection, Value};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSyncState {
    pub account_id: i64,
    pub last_indexed_msg_id: i64,
    pub backfill_offset_id: i64,
    pub backfill_done: bool,
    pub last_reconciled_msg_id: i64,
    pub last_synced_at: Option<String>,
}

pub struct ExternalFileInsert<'a> {
    pub file_uid: &'a str,
    pub account_id: i64,
    pub virtual_path: &'a str,
    pub name: &'a str,
    pub mime_type: &'a str,
    pub size_bytes: i64,
    pub telegram_message_id: i64,
    pub tg_msg_date: i64,
}

pub async fn get_account_sync_state(conn: &Connection, account_id: i64) -> Result<Option<AccountSyncState>, AppError> {
    let mut rows = conn
        .query(
            "SELECT id, last_indexed_msg_id, backfill_offset_id, backfill_done, last_reconciled_msg_id, last_synced_at
             FROM telegram_accounts WHERE id = ?1",
            params![account_id],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(rows.next().await.map_err(|e| DbError::Query(e.to_string()))?.map(|r| AccountSyncState {
        account_id: r.get(0).unwrap_or(account_id),
        last_indexed_msg_id: r.get(1).unwrap_or(0),
        backfill_offset_id: r.get(2).unwrap_or(0),
        backfill_done: r.get(3).unwrap_or(false),
        last_reconciled_msg_id: r.get(4).unwrap_or(0),
        last_synced_at: r.get(5).ok(),
    }))
}

pub async fn update_account_sync_state(
    conn: &Connection,
    account_id: i64,
    last_indexed_msg_id: i64,
    backfill_offset_id: i64,
    backfill_done: bool,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE telegram_accounts
         SET last_indexed_msg_id = ?1, backfill_offset_id = ?2, backfill_done = ?3, last_synced_at = datetime('now')
         WHERE id = ?4",
        params![last_indexed_msg_id, backfill_offset_id, backfill_done, account_id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn update_account_reconcile_cursor(conn: &Connection, account_id: i64, cursor_msg_id: i64) -> Result<(), AppError> {
    conn.execute(
        "UPDATE telegram_accounts SET last_reconciled_msg_id = ?1 WHERE id = ?2",
        params![cursor_msg_id, account_id],
    )
    .await
    .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

pub async fn existing_part_msg_ids(conn: &Connection, account_id: i64, msg_ids: &[i64]) -> Result<HashSet<i64>, AppError> {
    if msg_ids.is_empty() {
        return Ok(HashSet::new());
    }
    let placeholders: Vec<String> = (0..msg_ids.len()).map(|i| format!("?{}", i + 2)).collect();
    let sql = format!(
        "SELECT telegram_message_id FROM telegram_file_parts
         WHERE account_id = ?1 AND telegram_message_id IN ({})",
        placeholders.join(",")
    );
    let mut args = Vec::with_capacity(msg_ids.len() + 1);
    args.push(Value::Integer(account_id));
    for id in msg_ids {
        args.push(Value::Integer(*id));
    }
    let mut rows = conn.query(&sql, args).await.map_err(|e| DbError::Query(e.to_string()))?;
    let mut found = HashSet::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        if let Ok(mid) = row.get::<i64>(0) {
            found.insert(mid);
        }
    }
    Ok(found)
}

pub async fn batch_insert_external_files(conn: &Connection, items: &[ExternalFileInsert<'_>]) -> Result<usize, AppError> {
    if items.is_empty() {
        return Ok(0);
    }
    conn.execute("BEGIN", ()).await.map_err(|e| DbError::Query(e.to_string()))?;
    let mut inserted = 0usize;
    let res: Result<(), AppError> = async {
        for it in items {
            let mut rows = conn
                .query(
                    "INSERT INTO telegram_files (
                        file_uid, account_id, virtual_path, name, mime_type, is_folder,
                        plaintext_size, encrypted_size, plaintext_sha256, total_parts,
                        is_encrypted, wrapped_dek, key_version, manifest_msg_id,
                        source_bucket, source_key, origin, tg_msg_date, synced_at
                     ) VALUES (?1,?2,?3,?4,?5,0,?6,?6,'',1,0,'',0,NULL,NULL,NULL,'external',?7,datetime('now'))
                     ON CONFLICT(file_uid) DO UPDATE SET synced_at = datetime('now')
                     RETURNING id",
                    params![it.file_uid, it.account_id, it.virtual_path, it.name, it.mime_type, it.size_bytes, it.tg_msg_date],
                )
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;
            let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? else {
                drop(rows);
                continue;
            };
            let file_id: i64 = row.get(0).map_err(|e| DbError::Query(e.to_string()))?;
            drop(rows);
            let changed = conn
                .execute(
                    "INSERT OR IGNORE INTO telegram_file_parts (
                        file_id, part_index, total_parts, account_id, telegram_message_id,
                        plaintext_offset, plaintext_size, encrypted_size, part_sha256, status
                     ) VALUES (?1,0,1,?2,?3,0,?4,?4,'','uploaded')",
                    params![file_id, it.account_id, it.telegram_message_id, it.size_bytes],
                )
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;
            if changed > 0 {
                inserted += 1;
            }
        }
        Ok(())
    }
    .await;
    match res {
        Ok(()) => {
            conn.execute("COMMIT", ()).await.map_err(|e| DbError::Query(e.to_string()))?;
            Ok(inserted)
        }
        Err(e) => {
            let _ = conn.execute("ROLLBACK", ()).await;
            Err(e)
        }
    }
}

pub async fn list_external_msgs_for_reconcile(
    conn: &Connection,
    account_id: i64,
    after_msg_id: i64,
    limit: usize,
) -> Result<Vec<(i64, i64)>, AppError> {
    let mut rows = conn
        .query(
            "SELECT f.id, p.telegram_message_id
             FROM telegram_files f
             INNER JOIN telegram_file_parts p ON p.file_id = f.id AND p.part_index = 0
             WHERE f.account_id = ?1 AND f.origin = 'external' AND f.is_folder = 0
               AND p.telegram_message_id > ?2
             ORDER BY p.telegram_message_id ASC
             LIMIT ?3",
            params![account_id, after_msg_id, limit as i64],
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        out.push((row.get(0).unwrap_or(0), row.get(1).unwrap_or(0)));
    }
    Ok(out)
}

pub async fn delete_file_records_batch(conn: &Connection, file_ids: &[i64]) -> Result<(), AppError> {
    if file_ids.is_empty() {
        return Ok(());
    }
    let placeholders: Vec<String> = (0..file_ids.len()).map(|i| format!("?{}", i + 1)).collect();
    let sql = format!("DELETE FROM telegram_files WHERE id IN ({})", placeholders.join(","));
    let args: Vec<Value> = file_ids.iter().map(|id| Value::Integer(*id)).collect();
    conn.execute(&sql, args).await.map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}
