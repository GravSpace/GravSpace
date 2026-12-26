use crate::admin::federation_handlers::broadcast_federation_event;
use crate::db::telegram_accounts::{get_account, get_effective_api_creds, list_accounts};
use crate::db::telegram_sync_state::get_account_sync_state;
use crate::error::AppError;
use crate::storage::FileStorage;
use crate::telegram::direct_sync::{
    reconcile_deleted_external_batch, sync_account_direct_uploads, AccountSyncReport,
};
use crate::telegram::mtproto_client::MtprotoTransport;
use axum::{
    extract::State,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

static SYNC_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static LAST_UI_ACTIVITY_SECS: OnceLock<std::sync::atomic::AtomicU64> = OnceLock::new();

fn activity_slot() -> &'static std::sync::atomic::AtomicU64 {
    LAST_UI_ACTIVITY_SECS.get_or_init(|| std::sync::atomic::AtomicU64::new(0))
}

pub fn mark_telegram_ui_activity() {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    activity_slot().store(now, Ordering::Relaxed);
}

pub fn is_telegram_ui_recently_active(window_secs: u64) -> bool {
    let last = activity_slot().load(Ordering::Relaxed);
    if last == 0 {
        return false;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    now.saturating_sub(last) <= window_secs
}

pub async fn run_direct_sync_pass(
    storage: &FileStorage,
    account_id: Option<i64>,
    reconcile: bool,
    use_pacing: bool,
) -> Result<(Vec<AccountSyncReport>, usize, bool), AppError> {
    if SYNC_IN_FLIGHT
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok((Vec::new(), 0, true));
    }
    struct ResetGuard;
    impl Drop for ResetGuard {
        fn drop(&mut self) {
            SYNC_IN_FLIGHT.store(false, Ordering::SeqCst);
        }
    }
    let _guard = ResetGuard;

    let conn = storage.telegram_conn()?;
    let (api_id, _) = get_effective_api_creds(&conn, &storage.config).await?;
    let accounts = if let Some(aid) = account_id {
        get_account(&conn, aid).await?.into_iter().collect()
    } else {
        list_accounts(&conn).await?
    };

    let now = chrono::Utc::now().timestamp();
    let transport = MtprotoTransport::new(storage.root.clone(), api_id);
    let mut reports = Vec::new();
    let mut removed_total = 0usize;

    for acc in accounts {
        if !acc.enabled || acc.status == "auth_error" || acc.flood_wait_until > now {
            continue;
        }
        let report = sync_account_direct_uploads(&conn, &transport, &acc, use_pacing).await?;
        let removed = if reconcile {
            reconcile_deleted_external_batch(&conn, &transport, &acc).await.unwrap_or(0)
        } else {
            0
        };
        removed_total += removed;
        reports.push(report);
    }

    let total_indexed: usize = reports.iter().map(|r| r.indexed).sum();
    if total_indexed > 0 || removed_total > 0 {
        broadcast_federation_event(
            "telegram_files_synced",
            json!({ "indexed": total_indexed, "removed": removed_total }),
        );
    }
    Ok((reports, removed_total, false))
}

#[derive(Deserialize, Default)]
pub struct TriggerSyncPayload {
    pub account_id: Option<i64>,
    #[serde(default)]
    pub reconcile: bool,
}

pub async fn trigger_sync(
    State(storage): State<FileStorage>,
    body: Option<Json<TriggerSyncPayload>>,
) -> Result<Response, AppError> {
    mark_telegram_ui_activity();
    let payload = body.map(|Json(p)| p).unwrap_or_default();
    let (reports, removed, busy) =
        run_direct_sync_pass(&storage, payload.account_id, payload.reconcile, true).await?;
    if busy {
        return Ok(Json(json!({ "busy": true, "reports": [], "indexed": 0, "removed": 0 })).into_response());
    }
    let indexed: usize = reports.iter().map(|r| r.indexed).sum();
    Ok(Json(json!({
        "busy": false,
        "indexed": indexed,
        "removed": removed,
        "reports": reports,
    }))
    .into_response())
}

pub async fn get_sync_status(State(storage): State<FileStorage>) -> Result<Response, AppError> {
    mark_telegram_ui_activity();
    let conn = storage.telegram_conn()?;
    let accounts = list_accounts(&conn).await?;
    let mut states = Vec::with_capacity(accounts.len());
    for acc in accounts {
        if let Some(st) = get_account_sync_state(&conn, acc.id).await? {
            states.push(st);
        }
    }
    Ok(Json(json!({
        "in_flight": SYNC_IN_FLIGHT.load(Ordering::Relaxed),
        "accounts": states,
    }))
    .into_response())
}
