use crate::db::telegram_accounts::{set_account_status, TelegramAccountRecord};
use crate::db::telegram_sync_state::{
    delete_file_records_batch, existing_part_msg_ids, get_account_sync_state,
    list_external_msgs_for_reconcile, update_account_reconcile_cursor, update_account_sync_state,
    ExternalFileInsert,
};
use crate::error::AppError;
use crate::telegram::transport::TransportError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use libsql::Connection;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::time::Duration;

pub const SYNC_PAGE_LIMIT: usize = 100;
pub const MAX_BACKFILL_PAGES_PER_TICK: usize = 2;
pub const MAX_INCREMENTAL_PAGES_PER_TICK: usize = 3;
pub const RECONCILE_BATCH_SIZE: usize = 100;
const PAGE_PACING: Duration = Duration::from_millis(800);

#[derive(Debug, Clone)]
pub struct RemoteMessageItem {
    pub message_id: i64,
    pub date_unix: i64,
    pub caption: String,
    pub media: Option<RemoteMediaMeta>,
}

#[derive(Debug, Clone)]
pub struct RemoteMediaMeta {
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
}

#[async_trait]
pub trait RemoteHistorySource: Send + Sync {
    async fn fetch_message_page(
        &self,
        account: &TelegramAccountRecord,
        offset_id: i32,
        limit: usize,
    ) -> Result<Vec<RemoteMessageItem>, TransportError>;

    async fn check_existing_message_ids(
        &self,
        account: &TelegramAccountRecord,
        message_ids: &[i64],
    ) -> Result<HashSet<i64>, TransportError>;
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct AccountSyncReport {
    pub account_id: i64,
    pub indexed: usize,
    pub scanned: usize,
    pub backfill_done: bool,
    pub last_indexed_msg_id: i64,
    pub flood_wait_secs: Option<u64>,
}

pub fn is_gravspace_managed_caption(caption: &str) -> bool {
    let trimmed = caption.trim_start();
    trimmed.starts_with("gravspace:") || trimmed.starts_with("gravspace-manifest:")
}

pub fn external_file_uid(account_id: i64, message_id: i64) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"gravspace-tg-ext-v1:");
    hasher.update(account_id.to_be_bytes());
    hasher.update(message_id.to_be_bytes());
    let digest = hasher.finalize();
    let mut b = [0u8; 16];
    b.copy_from_slice(&digest[..16]);
    b[6] = (b[6] & 0x0f) | 0x50;
    b[8] = (b[8] & 0x3f) | 0x80;
    uuid::Uuid::from_bytes(b).to_string()
}

pub fn sanitize_file_name(raw: &str, msg_id: i64) -> String {
    let base = raw.trim().replace(['/', '\\', '\0'], "_");
    if base.is_empty() {
        format!("file_{msg_id}.bin")
    } else {
        base
    }
}

pub fn build_external_virtual_path(peer_type: &str, date_unix: i64, msg_id: i64, name: &str) -> String {
    let root = if peer_type == "saved_messages" { "saved" } else { "direct" };
    let dt = DateTime::<Utc>::from_timestamp(date_unix, 0).unwrap_or_else(Utc::now);
    let ym = dt.format("%Y-%m");
    format!("{root}/{ym}/{msg_id}_{name}")
}

fn map_err(err: TransportError) -> AppError {
    match err {
        TransportError::FloodWait(s) => AppError::TooManyRequests(format!("Telegram flood wait ({s}s)")),
        TransportError::Auth(m) => AppError::BadRequest(m),
        TransportError::PasswordRequired => AppError::BadRequest("Telegram 2FA password required".to_string()),
        TransportError::Other(m) => AppError::Internal(m),
    }
}

async fn ingest_page(
    conn: &Connection,
    account: &TelegramAccountRecord,
    page: &[RemoteMessageItem],
    stop_at_id: i64,
) -> Result<(usize, bool, i64, i64), AppError> {
    let mut candidates = Vec::new();
    let mut hit_watermark = false;
    let mut max_seen = 0i64;
    let mut min_seen = i64::MAX;

    for msg in page {
        if msg.message_id > max_seen {
            max_seen = msg.message_id;
        }
        if msg.message_id < min_seen {
            min_seen = msg.message_id;
        }
        if stop_at_id > 0 && msg.message_id <= stop_at_id {
            hit_watermark = true;
            continue;
        }
        if is_gravspace_managed_caption(&msg.caption) {
            continue;
        }
        if msg.media.is_some() {
            candidates.push(msg);
        }
    }

    if !candidates.is_empty() {
        let ids: Vec<i64> = candidates.iter().map(|m| m.message_id).collect();
        let existing = existing_part_msg_ids(conn, account.id, &ids).await?;
        let owned: Vec<(String, String, String, String, i64, i64, i64)> = candidates
            .into_iter()
            .filter(|m| !existing.contains(&m.message_id))
            .filter_map(|m| {
                let media = m.media.as_ref()?;
                let name = sanitize_file_name(&media.file_name, m.message_id);
                let vpath = build_external_virtual_path(&account.storage_peer_type, m.date_unix, m.message_id, &name);
                let uid = external_file_uid(account.id, m.message_id);
                Some((uid, vpath, name, media.mime_type.clone(), media.size_bytes.max(0), m.message_id, m.date_unix))
            })
            .collect();
        let inserts: Vec<ExternalFileInsert<'_>> = owned
            .iter()
            .map(|(uid, vpath, name, mime, sz, mid, dt)| ExternalFileInsert {
                file_uid: uid,
                account_id: account.id,
                virtual_path: vpath,
                name,
                mime_type: mime,
                size_bytes: *sz,
                telegram_message_id: *mid,
                tg_msg_date: *dt,
            })
            .collect();
        let inserted = crate::db::telegram_sync_state::batch_insert_external_files(conn, &inserts).await?;
        return Ok((inserted, hit_watermark, max_seen, min_seen));
    }
    Ok((0, hit_watermark, max_seen, min_seen))
}

/// Runs incremental sync for new messages and bounded historical backfill per tick.
pub async fn sync_account_direct_uploads(
    conn: &Connection,
    source: &dyn RemoteHistorySource,
    account: &TelegramAccountRecord,
    use_pacing: bool,
) -> Result<AccountSyncReport, AppError> {
    let state = get_account_sync_state(conn, account.id).await?.unwrap_or(crate::db::telegram_sync_state::AccountSyncState {
        account_id: account.id,
        last_indexed_msg_id: 0,
        backfill_offset_id: 0,
        backfill_done: false,
        last_reconciled_msg_id: 0,
        last_synced_at: None,
    });

    let mut report = AccountSyncReport {
        account_id: account.id,
        last_indexed_msg_id: state.last_indexed_msg_id,
        backfill_done: state.backfill_done,
        ..Default::default()
    };
    let mut backfill_offset = state.backfill_offset_id;
    let mut new_high = state.last_indexed_msg_id;

    // Phase 1: Incremental scan from newest down to last_indexed_msg_id (or bounded initial chunk).
    let is_initial = state.last_indexed_msg_id == 0;
    let max_pages = if is_initial { MAX_BACKFILL_PAGES_PER_TICK } else { MAX_INCREMENTAL_PAGES_PER_TICK };
    let mut offset_id = 0i32;
    for page_idx in 0..max_pages {
        if use_pacing && page_idx > 0 {
            tokio::time::sleep(PAGE_PACING).await;
        }
        let page = match source.fetch_message_page(account, offset_id, SYNC_PAGE_LIMIT).await {
            Ok(p) => p,
            Err(TransportError::FloodWait(secs)) => {
                let until = Utc::now().timestamp() + secs as i64;
                let _ = set_account_status(conn, account.id, "flood_wait", until, Some(&format!("flood wait {secs}s"))).await;
                report.flood_wait_secs = Some(secs);
                return Ok(report);
            }
            Err(e) => return Err(map_err(e)),
        };
        if page.is_empty() {
            if is_initial {
                report.backfill_done = true;
                backfill_offset = 0;
            }
            break;
        }
        let page_len = page.len();
        report.scanned += page_len;
        let (inserted, hit_wm, max_seen, min_seen) = ingest_page(conn, account, &page, state.last_indexed_msg_id).await?;
        report.indexed += inserted;
        if max_seen > new_high {
            new_high = max_seen;
        }
        if is_initial {
            backfill_offset = min_seen;
        }
        if hit_wm || page_len < SYNC_PAGE_LIMIT {
            if is_initial {
                report.backfill_done = true;
                backfill_offset = 0;
            }
            break;
        }
        offset_id = min_seen as i32;
    }

    // Phase 2: Continue bounded historical backfill if initial scan did not reach oldest message yet.
    if !is_initial && !report.backfill_done && backfill_offset > 0 {
        for page_idx in 0..MAX_BACKFILL_PAGES_PER_TICK {
            if use_pacing && page_idx > 0 {
                tokio::time::sleep(PAGE_PACING).await;
            }
            let page = match source.fetch_message_page(account, backfill_offset as i32, SYNC_PAGE_LIMIT).await {
                Ok(p) => p,
                Err(TransportError::FloodWait(secs)) => {
                    report.flood_wait_secs = Some(secs);
                    break;
                }
                Err(e) => return Err(map_err(e)),
            };
            if page.is_empty() {
                report.backfill_done = true;
                backfill_offset = 0;
                break;
            }
            let page_len = page.len();
            report.scanned += page_len;
            let (inserted, _, _, min_seen) = ingest_page(conn, account, &page, 0).await?;
            report.indexed += inserted;
            backfill_offset = min_seen;
            if page_len < SYNC_PAGE_LIMIT {
                report.backfill_done = true;
                backfill_offset = 0;
                break;
            }
        }
    }

    report.last_indexed_msg_id = new_high;
    update_account_sync_state(conn, account.id, new_high, backfill_offset, report.backfill_done).await?;
    Ok(report)
}

/// Checks a round-robin batch of 100 indexed external messages and unindexes rows deleted in Telegram.
pub async fn reconcile_deleted_external_batch(
    conn: &Connection,
    source: &dyn RemoteHistorySource,
    account: &TelegramAccountRecord,
) -> Result<usize, AppError> {
    let Some(state) = get_account_sync_state(conn, account.id).await? else {
        return Ok(0);
    };
    let mut rows = list_external_msgs_for_reconcile(conn, account.id, state.last_reconciled_msg_id, RECONCILE_BATCH_SIZE).await?;
    if rows.is_empty() && state.last_reconciled_msg_id > 0 {
        rows = list_external_msgs_for_reconcile(conn, account.id, 0, RECONCILE_BATCH_SIZE).await?;
    }
    if rows.is_empty() {
        return Ok(0);
    }
    let msg_ids: Vec<i64> = rows.iter().map(|(_, mid)| *mid).collect();
    let existing = source.check_existing_message_ids(account, &msg_ids).await.map_err(map_err)?;
    let stale_file_ids: Vec<i64> = rows
        .iter()
        .filter(|(_, mid)| !existing.contains(mid))
        .map(|(fid, _)| *fid)
        .collect();
    if !stale_file_ids.is_empty() {
        delete_file_records_batch(conn, &stale_file_ids).await?;
    }
    let next_cursor = rows.last().map(|(_, mid)| *mid).unwrap_or(0);
    let cursor_to_save = if rows.len() < RECONCILE_BATCH_SIZE { 0 } else { next_cursor };
    update_account_reconcile_cursor(conn, account.id, cursor_to_save).await?;
    Ok(stale_file_ids.len())
}
