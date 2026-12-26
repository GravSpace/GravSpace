use crate::db::telegram_files::TelegramFileRecord;
use crate::error::{AppError, DbError};
use libsql::{Connection, Value};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramFilesSummary {
    pub total_files: i64,
    pub encrypted_files: i64,
    pub external_files: i64,
    pub multipart_files: i64,
    pub total_plaintext_bytes: i64,
    pub total_encrypted_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramFilesPage {
    pub items: Vec<TelegramFileRecord>,
    pub next_cursor: Option<String>,
    pub total_estimate: i64,
}

pub struct FilePageQuery<'a> {
    pub prefix: &'a str,
    pub search: Option<&'a str>,
    pub account_id: Option<i64>,
    pub origin: Option<&'a str>,
    pub cursor: Option<&'a str>,
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CursorKey {
    is_folder: i64,
    virtual_path: String,
    id: i64,
}

fn encode_cursor(rec: &TelegramFileRecord) -> String {
    let key = CursorKey {
        is_folder: i64::from(rec.is_folder),
        virtual_path: rec.virtual_path.clone(),
        id: rec.id,
    };
    let raw = serde_json::to_vec(&key).unwrap_or_default();
    hex::encode(raw)
}

fn decode_cursor(cursor: &str) -> Option<CursorKey> {
    let bytes = hex::decode(cursor.trim()).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn prefix_upper_bound(clean_prefix: &str) -> String {
    let mut upper = format!("{clean_prefix}/");
    if let Some(last) = upper.pop() {
        if let Some(next_ch) = char::from_u32(last as u32 + 1) {
            upper.push(next_ch);
        }
    }
    upper
}

fn map_row(row: &libsql::Row) -> Result<TelegramFileRecord, AppError> {
    Ok(TelegramFileRecord {
        id: row.get(0).map_err(|e| DbError::Query(e.to_string()))?,
        file_uid: row.get(1).unwrap_or_default(),
        account_id: row.get(2).unwrap_or(0),
        account_label: row.get(3).unwrap_or_default(),
        virtual_path: row.get(4).unwrap_or_default(),
        name: row.get(5).unwrap_or_default(),
        mime_type: row.get(6).unwrap_or_else(|_| "application/octet-stream".to_string()),
        is_folder: row.get(7).unwrap_or(false),
        plaintext_size: row.get(8).unwrap_or(0),
        encrypted_size: row.get(9).unwrap_or(0),
        plaintext_sha256: row.get(10).unwrap_or_default(),
        total_parts: row.get(11).unwrap_or(1),
        is_encrypted: row.get(12).unwrap_or(true),
        wrapped_dek: row.get(13).unwrap_or_default(),
        key_version: row.get(14).unwrap_or(0),
        manifest_msg_id: row.get(15).ok(),
        source_bucket: row.get(16).ok(),
        source_key: row.get(17).ok(),
        synced_at: row.get(18).unwrap_or_default(),
        origin: row.get(19).unwrap_or_else(|_| "app".to_string()),
        tg_msg_date: row.get(20).unwrap_or(0),
    })
}

fn build_filter_clause(q: &FilePageQuery<'_>) -> (Vec<String>, Vec<Value>) {
    let mut conds = Vec::new();
    let mut args = Vec::new();
    if let Some(aid) = q.account_id {
        args.push(Value::Integer(aid));
        conds.push(format!("f.account_id = ?{}", args.len()));
    }
    if let Some(origin) = q.origin.filter(|s| matches!(*s, "app" | "external")) {
        args.push(Value::Text(origin.to_string()));
        conds.push(format!("f.origin = ?{}", args.len()));
    }
    let clean_pfx = q.prefix.trim_matches('/');
    if let Some(search) = q.search.map(str::trim).filter(|s| !s.is_empty()) {
        args.push(Value::Text(format!("%{search}%")));
        let idx = args.len();
        conds.push(format!("(f.name LIKE ?{idx} OR f.virtual_path LIKE ?{idx})"));
    } else if !clean_pfx.is_empty() {
        args.push(Value::Text(clean_pfx.to_string()));
        let eq_idx = args.len();
        args.push(Value::Text(format!("{clean_pfx}/")));
        let lo_idx = args.len();
        args.push(Value::Text(prefix_upper_bound(clean_pfx)));
        let hi_idx = args.len();
        conds.push(format!(
            "(f.virtual_path = ?{eq_idx} OR (f.virtual_path >= ?{lo_idx} AND f.virtual_path < ?{hi_idx}))"
        ));
    }
    (conds, args)
}

pub async fn get_files_summary(conn: &Connection) -> Result<TelegramFilesSummary, AppError> {
    let mut rows = conn
        .query(
            "SELECT
                COUNT(*),
                COALESCE(SUM(CASE WHEN is_encrypted = 1 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN origin = 'external' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN total_parts > 1 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(plaintext_size), 0),
                COALESCE(SUM(encrypted_size), 0)
             FROM telegram_files WHERE is_folder = 0",
            (),
        )
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let row = rows.next().await.map_err(|e| DbError::Query(e.to_string()))?;
    match row {
        Some(r) => Ok(TelegramFilesSummary {
            total_files: r.get(0).unwrap_or(0),
            encrypted_files: r.get(1).unwrap_or(0),
            external_files: r.get(2).unwrap_or(0),
            multipart_files: r.get(3).unwrap_or(0),
            total_plaintext_bytes: r.get(4).unwrap_or(0),
            total_encrypted_bytes: r.get(5).unwrap_or(0),
        }),
        None => Ok(TelegramFilesSummary {
            total_files: 0,
            encrypted_files: 0,
            external_files: 0,
            multipart_files: 0,
            total_plaintext_bytes: 0,
            total_encrypted_bytes: 0,
        }),
    }
}

pub async fn list_files_page(
    conn: &Connection,
    q: &FilePageQuery<'_>,
) -> Result<TelegramFilesPage, AppError> {
    let limit = q.limit.clamp(1, 200);
    let (mut conds, mut args) = build_filter_clause(q);
    let count_sql = if conds.is_empty() {
        "SELECT COUNT(*) FROM telegram_files f".to_string()
    } else {
        format!("SELECT COUNT(*) FROM telegram_files f WHERE {}", conds.join(" AND "))
    };
    let mut c_rows = conn
        .query(&count_sql, args.clone())
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
    let total_estimate = c_rows
        .next()
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .and_then(|r| r.get::<i64>(0).ok())
        .unwrap_or(0);

    if let Some(cur) = q.cursor.and_then(decode_cursor) {
        args.push(Value::Integer(cur.is_folder));
        let f_idx = args.len();
        args.push(Value::Text(cur.virtual_path));
        let p_idx = args.len();
        args.push(Value::Integer(cur.id));
        let i_idx = args.len();
        conds.push(format!(
            "(f.is_folder < ?{f_idx} OR (f.is_folder = ?{f_idx} AND (f.virtual_path > ?{p_idx} OR (f.virtual_path = ?{p_idx} AND f.id > ?{i_idx}))))"
        ));
    }
    args.push(Value::Integer((limit + 1) as i64));
    let lim_idx = args.len();
    let where_sql = if conds.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", conds.join(" AND "))
    };
    let sql = format!(
        "SELECT f.id, f.file_uid, f.account_id,
                COALESCE(NULLIF(a.username, ''), NULLIF(a.display_name, ''), a.phone_masked) AS label,
                f.virtual_path, f.name, f.mime_type, f.is_folder,
                f.plaintext_size, f.encrypted_size, f.plaintext_sha256, f.total_parts,
                f.is_encrypted, f.wrapped_dek, f.key_version, f.manifest_msg_id,
                f.source_bucket, f.source_key, f.synced_at, f.origin, f.tg_msg_date
         FROM telegram_files f
         LEFT JOIN telegram_accounts a ON a.id = f.account_id
         {where_sql}
         ORDER BY f.is_folder DESC, f.virtual_path ASC, f.id ASC
         LIMIT ?{lim_idx}"
    );
    let mut rows = conn.query(&sql, args).await.map_err(|e| DbError::Query(e.to_string()))?;
    let mut items = Vec::with_capacity(limit + 1);
    while let Some(row) = rows.next().await.map_err(|e| DbError::Query(e.to_string()))? {
        items.push(map_row(&row)?);
    }
    let next_cursor = if items.len() > limit {
        items.truncate(limit);
        items.last().map(encode_cursor)
    } else {
        None
    };
    Ok(TelegramFilesPage { items, next_cursor, total_estimate })
}