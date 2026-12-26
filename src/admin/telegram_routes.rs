use super::{
    telegram_files_handlers, telegram_handlers, telegram_keys_handlers, telegram_share_handlers,
    telegram_sync_handlers,
};
use crate::storage::FileStorage;
use axum::{
    routing::{delete, get, patch, post},
    Router,
};

pub fn router() -> Router<FileStorage> {
    Router::new()
        .route("/telegram/overview", get(telegram_handlers::get_overview))
        .route("/telegram/settings", post(telegram_handlers::update_pool_settings))
        .route("/telegram/auth/send-code", post(telegram_handlers::send_code))
        .route("/telegram/auth/verify-code", post(telegram_handlers::verify_code))
        .route("/telegram/auth/verify-password", post(telegram_handlers::verify_password))
        .route("/telegram/accounts/{id}", patch(telegram_handlers::update_account).delete(telegram_handlers::remove_account))
        .route("/telegram/accounts/{id}/channels", post(telegram_handlers::create_account_channel))
        .route("/telegram/keys/status", get(telegram_keys_handlers::get_key_status))
        .route("/telegram/keys/setup", post(telegram_keys_handlers::setup_key))
        .route("/telegram/keys/unlock", post(telegram_keys_handlers::unlock_key))
        .route("/telegram/keys/lock", post(telegram_keys_handlers::lock_key))
        .route("/telegram/keys/verify", post(telegram_keys_handlers::verify_key))
        .route("/telegram/keys/rotate", post(telegram_keys_handlers::rotate_key))
        .route("/telegram/keys/reset", post(telegram_keys_handlers::reset_key))
        .route("/telegram/files", get(telegram_files_handlers::list_telegram_files))
        .route("/telegram/sync", post(telegram_sync_handlers::trigger_sync))
        .route("/telegram/sync/status", get(telegram_sync_handlers::get_sync_status))
        .route("/telegram/files/upload", post(telegram_files_handlers::upload_file).layer(axum::extract::DefaultBodyLimit::disable()))
        .route("/telegram/files/{id}/download", get(telegram_files_handlers::download_file))
        .route("/telegram/files/{id}", delete(telegram_files_handlers::delete_file))
        .route("/telegram/folders", post(telegram_files_handlers::create_folder))
        .route("/telegram/restore", post(telegram_files_handlers::start_restore))
        .route("/telegram/restore/jobs", get(telegram_files_handlers::list_jobs))
        .route("/telegram/restore/jobs/{id}/{action}", post(telegram_files_handlers::control_job))
        .route("/telegram/restore/jobs/{id}", delete(telegram_files_handlers::remove_job))
        .route("/telegram/shares", get(telegram_share_handlers::list_telegram_shares).post(telegram_share_handlers::create_telegram_share))
        .route("/telegram/shares/{id}", patch(telegram_share_handlers::update_telegram_share).put(telegram_share_handlers::update_telegram_share).delete(telegram_share_handlers::delete_telegram_share))
        .route("/telegram/shares/{id}/reconcile", post(telegram_share_handlers::reconcile_telegram_share))
        .route("/telegram/queue", get(telegram_share_handlers::list_telegram_queue))
        .route("/telegram/queue/retry", post(telegram_share_handlers::retry_telegram_queue))
        .route("/telegram/queue/completed", delete(telegram_share_handlers::clear_telegram_queue))
}
