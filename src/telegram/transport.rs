use crate::db::telegram_accounts::TelegramAccountRecord;
use async_trait::async_trait;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TransportError {
    #[error("Telegram flood wait: retry after {0}s")]
    FloodWait(u64),
    #[error("Telegram auth required: {0}")]
    Auth(String),
    #[error("Telegram password required")]
    PasswordRequired,
    #[error("Telegram error: {0}")]
    Other(String),
}

#[derive(Debug, Clone)]
pub struct ChannelInfo {
    pub channel_id: i64,
    pub access_hash: i64,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct UploadedPart {
    pub message_id: i64,
    pub size_bytes: u64,
}

#[async_trait]
pub trait TelegramTransport: Send + Sync {
    async fn upload_part(
        &self,
        account: &TelegramAccountRecord,
        local_path: &Path,
        file_name: &str,
        caption: &str,
    ) -> Result<UploadedPart, TransportError>;

    async fn download_part(
        &self,
        account: &TelegramAccountRecord,
        message_id: i64,
        dest_path: &Path,
    ) -> Result<u64, TransportError>;

    async fn delete_messages(
        &self,
        account: &TelegramAccountRecord,
        message_ids: &[i64],
    ) -> Result<(), TransportError>;

    async fn create_backup_channel(
        &self,
        account: &TelegramAccountRecord,
        title: &str,
    ) -> Result<ChannelInfo, TransportError>;
}
