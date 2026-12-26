use crate::db::telegram_accounts::TelegramAccountRecord;
use crate::telegram::transport::{ChannelInfo, TelegramTransport, TransportError, UploadedPart};
use async_trait::async_trait;
use grammers_client::client::{LoginToken, PasswordToken};
use grammers_client::message::InputMessage;
use grammers_client::session::storages::SqliteSession;
use grammers_client::session::types::{PeerAuth, PeerId, PeerRef};
use grammers_client::{tl, Client, InvocationError, SenderPool, SignInError};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

pub struct PendingAuth {
    pub api_id: i32,
    pub api_hash: String,
    pub phone: String,
    pub temp_session_path: PathBuf,
    pub client: Client,
    pub login_token: Option<LoginToken>,
    pub password_token: Option<PasswordToken>,
    pub created_at: Instant,
}

pub struct AuthLoginResult {
    pub tg_user_id: i64,
    pub phone_masked: String,
    pub username: String,
    pub display_name: String,
    pub is_premium: bool,
    pub session_path: PathBuf,
}

static PENDING_AUTHS: OnceLock<Mutex<HashMap<String, PendingAuth>>> = OnceLock::new();

fn pending_auths() -> &'static Mutex<HashMap<String, PendingAuth>> {
    PENDING_AUTHS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn sessions_dir(storage_root: &Path) -> PathBuf {
    storage_root.join(".tg_sessions")
}

pub fn account_session_path(storage_root: &Path, tg_user_id: i64) -> PathBuf {
    sessions_dir(storage_root).join(format!("acct_{tg_user_id}.session"))
}

fn mask_phone(phone: &str) -> String {
    let digits: String = phone.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() <= 4 {
        return "****".to_string();
    }
    format!("+***{}", &digits[digits.len() - 4..])
}

fn map_inv_err(err: InvocationError) -> TransportError {
    let msg = err.to_string();
    if let InvocationError::Rpc(ref rpc) = err {
        if rpc.name == "FLOOD_WAIT" || rpc.name.starts_with("FLOOD_WAIT") {
            let secs = rpc.value.unwrap_or(60) as u64;
            return TransportError::FloodWait(secs.max(1));
        }
        if matches!(rpc.name.as_str(), "AUTH_KEY_UNREGISTERED" | "SESSION_REVOKED" | "USER_DEACTIVATED") {
            return TransportError::Auth(msg);
        }
    }
    if msg.contains("FLOOD_WAIT") {
        return TransportError::FloodWait(60);
    }
    TransportError::Other(msg)
}

#[cfg(unix)]
fn restrict_session_perms(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = std::fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_mode(0o600);
        let _ = std::fs::set_permissions(path, perms);
    }
}

#[cfg(not(unix))]
fn restrict_session_perms(_path: &Path) {}

pub async fn connect_client(session_path: &Path, api_id: i32) -> Result<Client, TransportError> {
    if let Some(parent) = session_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| TransportError::Other(format!("Create session dir failed: {e}")))?;
    }
    let session = Arc::new(
        SqliteSession::open(session_path)
            .await
            .map_err(|e| TransportError::Other(format!("Open Telegram session failed: {e}")))?,
    );
    restrict_session_perms(session_path);
    let pool = SenderPool::new(Arc::clone(&session), api_id);
    let client = Client::new(pool.handle);
    tokio::spawn(async move {
        pool.runner.run().await;
    });
    Ok(client)
}

/// Step 1: Request OTP login code for a phone number using `api_id` and `api_hash`.
pub async fn auth_send_code(
    storage_root: &Path,
    api_id: i32,
    api_hash: &str,
    phone: &str,
) -> Result<String, TransportError> {
    let auth_id = uuid::Uuid::new_v4().to_string();
    let temp_session_path = sessions_dir(storage_root).join(format!("pending_{auth_id}.session"));
    let client = connect_client(&temp_session_path, api_id).await?;
    let token = client
        .request_login_code(phone.trim(), api_hash.trim())
        .await
        .map_err(map_inv_err)?;

    let mut map = pending_auths().lock().await;
    map.retain(|_, v| v.created_at.elapsed() < Duration::from_secs(300));
    map.insert(
        auth_id.clone(),
        PendingAuth {
            api_id,
            api_hash: api_hash.trim().to_string(),
            phone: phone.trim().to_string(),
            temp_session_path,
            client,
            login_token: Some(token),
            password_token: None,
            created_at: Instant::now(),
        },
    );
    Ok(auth_id)
}

async fn finalize_login(storage_root: &Path, pending: PendingAuth) -> Result<AuthLoginResult, TransportError> {
    let me = pending.client.get_me().await.map_err(map_inv_err)?;
    let tg_user_id = me.id().bare_id_unchecked();
    let final_path = account_session_path(storage_root, tg_user_id);
    if pending.temp_session_path != final_path {
        let _ = tokio::fs::copy(&pending.temp_session_path, &final_path).await;
        restrict_session_perms(&final_path);
        let _ = tokio::fs::remove_file(&pending.temp_session_path).await;
    }
    let phone_masked = me
        .phone()
        .map(mask_phone)
        .unwrap_or_else(|| mask_phone(&pending.phone));
    let is_premium = match &me.raw {
        tl::enums::User::User(u) => u.premium,
        tl::enums::User::Empty(_) => false,
    };
    Ok(AuthLoginResult {
        tg_user_id,
        phone_masked,
        username: me.username().unwrap_or_default().to_string(),
        display_name: me.full_name(),
        is_premium,
        session_path: final_path,
    })
}

/// Step 2: Verify OTP code; returns `TransportError::PasswordRequired` if 2FA password is enabled.
pub async fn auth_verify_code(
    storage_root: &Path,
    auth_id: &str,
    code: &str,
) -> Result<AuthLoginResult, TransportError> {
    let mut map = pending_auths().lock().await;
    let pending = map
        .get_mut(auth_id)
        .ok_or_else(|| TransportError::Auth("Login session expired; request a new code".to_string()))?;
    let token = pending
        .login_token
        .take()
        .ok_or_else(|| TransportError::Auth("No pending login code token".to_string()))?;

    match pending.client.sign_in(&token, code.trim()).await {
        Ok(_) => {
            let owned = map.remove(auth_id).ok_or_else(|| TransportError::Auth("Missing session".to_string()))?;
            drop(map);
            finalize_login(storage_root, owned).await
        }
        Err(SignInError::PasswordRequired(pw_token)) => {
            pending.password_token = Some(pw_token);
            Err(TransportError::PasswordRequired)
        }
        Err(SignInError::InvalidCode) => {
            pending.login_token = Some(token);
            Err(TransportError::Auth("Invalid Telegram verification code".to_string()))
        }
        Err(SignInError::SignUpRequired) => {
            map.remove(auth_id);
            Err(TransportError::Auth("Account does not exist on Telegram; register using official app first".to_string()))
        }
        Err(SignInError::InvalidPassword(_)) => {
            Err(TransportError::Auth("Invalid Telegram 2FA password".to_string()))
        }
        Err(SignInError::Other(e)) => Err(map_inv_err(e)),
    }
}

/// Step 3 (optional 2FA): Verify Telegram cloud password.
pub async fn auth_verify_password(
    storage_root: &Path,
    auth_id: &str,
    password: &str,
) -> Result<AuthLoginResult, TransportError> {
    let mut map = pending_auths().lock().await;
    let pending = map
        .get_mut(auth_id)
        .ok_or_else(|| TransportError::Auth("Login session expired; request a new code".to_string()))?;
    let pw_token = pending
        .password_token
        .take()
        .ok_or_else(|| TransportError::Auth("Password step not active for this session".to_string()))?;

    match pending.client.check_password(pw_token, password).await {
        Ok(_) => {
            let owned = map.remove(auth_id).ok_or_else(|| TransportError::Auth("Missing session".to_string()))?;
            drop(map);
            finalize_login(storage_root, owned).await
        }
        Err(SignInError::Other(e)) => Err(map_inv_err(e)),
        Err(e) => Err(TransportError::Auth(format!("2FA verification failed: {e}"))),
    }
}

pub struct MtprotoTransport {
    storage_root: PathBuf,
    api_id: i32,
}

impl MtprotoTransport {
    pub fn new(storage_root: PathBuf, api_id: i32) -> Self {
        Self { storage_root, api_id }
    }

    async fn client_for(&self, account: &TelegramAccountRecord) -> Result<Client, TransportError> {
        let path = account_session_path(&self.storage_root, account.tg_user_id);
        if !path.exists() {
            return Err(TransportError::Auth(format!(
                "Session file missing for Telegram account #{}; reconnect account",
                account.id
            )));
        }
        crate::telegram::client_pool::get_or_connect_client(&path, self.api_id).await
    }

    fn peer_for(account: &TelegramAccountRecord) -> PeerRef {
        if account.storage_peer_type == "saved_messages" || account.storage_channel_id <= 0 {
            PeerId::self_user().to_ambient_ref()
        } else {
            PeerRef {
                id: PeerId::channel_unchecked(account.storage_channel_id),
                auth: PeerAuth::from_hash(account.storage_access_hash),
            }
        }
    }
}

#[async_trait]
impl TelegramTransport for MtprotoTransport {
    async fn upload_part(
        &self,
        account: &TelegramAccountRecord,
        local_path: &Path,
        file_name: &str,
        caption: &str,
    ) -> Result<UploadedPart, TransportError> {
        let client = self.client_for(account).await?;
        let uploaded = client
            .upload_file(local_path)
            .await
            .map_err(|e| TransportError::Other(format!("Telegram upload_file failed: {e}")))?;
        let size_bytes = tokio::fs::metadata(local_path).await.map(|m| m.len()).unwrap_or(0);
        let msg = InputMessage::new().text(caption).document(uploaded);
        let _ = file_name; // uploaded filename comes from `local_path`
        let sent = client
            .send_message(Self::peer_for(account), msg)
            .await
            .map_err(map_inv_err)?;
        Ok(UploadedPart {
            message_id: i64::from(sent.id()),
            size_bytes,
        })
    }

    async fn download_part(
        &self,
        account: &TelegramAccountRecord,
        message_id: i64,
        dest_path: &Path,
    ) -> Result<u64, TransportError> {
        let client = self.client_for(account).await?;
        let msgs = client
            .get_messages_by_id(Self::peer_for(account), &[message_id as i32])
            .await
            .map_err(map_inv_err)?;
        let msg = msgs
            .into_iter()
            .flatten()
            .next()
            .ok_or_else(|| TransportError::Other(format!("Telegram message {message_id} not found")))?;
        let media = msg
            .media()
            .ok_or_else(|| TransportError::Other(format!("Telegram message {message_id} has no downloadable media")))?;
        client
            .download_media(&media, dest_path)
            .await
            .map_err(|e| TransportError::Other(format!("Telegram download_media failed: {e}")))?;
        Ok(tokio::fs::metadata(dest_path).await.map(|m| m.len()).unwrap_or(0))
    }

    async fn delete_messages(&self, account: &TelegramAccountRecord, message_ids: &[i64]) -> Result<(), TransportError> {
        if message_ids.is_empty() {
            return Ok(());
        }
        let client = self.client_for(account).await?;
        let ids: Vec<i32> = message_ids.iter().filter(|id| **id > 0).map(|id| *id as i32).collect();
        if !ids.is_empty() {
            let _ = client.delete_messages(Self::peer_for(account), &ids).await.map_err(map_inv_err)?;
        }
        Ok(())
    }

    async fn create_backup_channel(&self, account: &TelegramAccountRecord, title: &str) -> Result<ChannelInfo, TransportError> {
        let client = self.client_for(account).await?;
        let req = tl::functions::channels::CreateChannel {
            broadcast: true,
            megagroup: false,
            for_import: false,
            forum: false,
            title: title.to_string(),
            about: "GravSpace encrypted cloud backup channel".to_string(),
            geo_point: None,
            address: None,
            ttl_period: None,
        };
        let updates = client.invoke(&req).await.map_err(map_inv_err)?;
        let chats = match updates {
            tl::enums::Updates::Updates(u) => u.chats,
            tl::enums::Updates::Combined(u) => u.chats,
            _ => Vec::new(),
        };
        for chat in chats {
            if let tl::enums::Chat::Channel(ch) = chat {
                return Ok(ChannelInfo {
                    channel_id: ch.id,
                    access_hash: ch.access_hash.unwrap_or(0),
                    title: ch.title,
                });
            }
        }
        Err(TransportError::Other("Telegram did not return created channel metadata".to_string()))
    }
}

fn extract_remote_media(media: grammers_client::media::Media, msg_id: i64) -> Option<crate::telegram::direct_sync::RemoteMediaMeta> {
    use grammers_client::media::Media;
    match media {
        Media::Document(doc) => Some(crate::telegram::direct_sync::RemoteMediaMeta {
            file_name: doc.name().map(str::to_string).unwrap_or_else(|| format!("document_{msg_id}")),
            mime_type: doc.mime_type().unwrap_or("application/octet-stream").to_string(),
            size_bytes: doc.size().unwrap_or(0) as i64,
        }),
        Media::Photo(photo) => Some(crate::telegram::direct_sync::RemoteMediaMeta {
            file_name: format!("photo_{msg_id}.jpg"),
            mime_type: "image/jpeg".to_string(),
            size_bytes: photo.size().unwrap_or(0) as i64,
        }),
        _ => None,
    }
}

#[async_trait]
impl crate::telegram::direct_sync::RemoteHistorySource for MtprotoTransport {
    async fn fetch_message_page(
        &self,
        account: &TelegramAccountRecord,
        offset_id: i32,
        limit: usize,
    ) -> Result<Vec<crate::telegram::direct_sync::RemoteMessageItem>, TransportError> {
        let client = self.client_for(account).await?;
        let mut iter = client.iter_messages(Self::peer_for(account)).limit(limit);
        if offset_id > 0 {
            iter = iter.offset_id(offset_id);
        }
        let mut out = Vec::with_capacity(limit.min(100));
        while let Some(msg) = iter.next().await.map_err(map_inv_err)? {
            let msg_id = i64::from(msg.id());
            let date_unix = match &msg.raw {
                tl::enums::Message::Message(m) => i64::from(m.date),
                tl::enums::Message::Service(s) => i64::from(s.date),
                tl::enums::Message::Empty(_) => 0,
            };
            let caption = msg.text().to_string();
            let media = msg.media().and_then(|m| extract_remote_media(m, msg_id));
            out.push(crate::telegram::direct_sync::RemoteMessageItem {
                message_id: msg_id,
                date_unix,
                caption,
                media,
            });
        }
        Ok(out)
    }

    async fn check_existing_message_ids(
        &self,
        account: &TelegramAccountRecord,
        message_ids: &[i64],
    ) -> Result<std::collections::HashSet<i64>, TransportError> {
        if message_ids.is_empty() {
            return Ok(std::collections::HashSet::new());
        }
        let client = self.client_for(account).await?;
        let ids: Vec<i32> = message_ids.iter().filter(|id| **id > 0).map(|id| *id as i32).collect();
        let msgs = client.get_messages_by_id(Self::peer_for(account), &ids).await.map_err(map_inv_err)?;
        let mut found = std::collections::HashSet::new();
        for msg in msgs.into_iter().flatten() {
            found.insert(i64::from(msg.id()));
        }
        Ok(found)
    }
}
