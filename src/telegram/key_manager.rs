use crate::crypto::aes_gcm::fill_random_bytes;
pub use crate::crypto::envelope_key::{derive_kek_pbkdf2, key_fingerprint, DEFAULT_KDF_ITERATIONS};
use crate::crypto::envelope_key::{unwrap_bytes_with_prefix, wrap_bytes_with_prefix};
use crate::db::telegram_keys::{
    clear_all_stored_keks, get_active_key, insert_key, list_encrypted_file_deks,
    next_key_version, update_file_wrapped_dek, update_key_kek_enc, NewTelegramKey,
};
use crate::error::AppError;
use crate::vault::crypto::{decrypt_secret, encrypt_secret};
use libsql::Connection;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

const KEY_CHECK_CANARY: &[u8] = b"gravspace-tg-key-check-v1";
const WRAP_PREFIX: &str = "tgk1";

#[derive(Debug, Clone, Serialize)]
pub struct KeyRingStatus {
    pub is_initialized: bool,
    pub is_unlocked: bool,
    pub storage_mode: String,
    pub active_version: i64,
    pub fingerprint: String,
    pub key_versions: Vec<i64>,
}

struct KeyRingInner {
    keys: HashMap<i64, [u8; 32]>,
    active_version: i64,
    fingerprint: String,
    last_used: Instant,
    idle_lock_minutes: i64,
    storage_mode: String,
}

impl KeyRingInner {
    fn clear_keys(&mut self) {
        for key in self.keys.values_mut() {
            key.fill(0);
        }
        self.keys.clear();
    }
}

#[derive(Clone)]
pub struct TelegramKeyRing {
    inner: Arc<RwLock<KeyRingInner>>,
}

impl Default for TelegramKeyRing {
    fn default() -> Self {
        Self::new()
    }
}

impl TelegramKeyRing {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(KeyRingInner {
                keys: HashMap::new(),
                active_version: 0,
                fingerprint: String::new(),
                last_used: Instant::now(),
                idle_lock_minutes: 0,
                storage_mode: "stored".to_string(),
            })),
        }
    }

    pub async fn load_from_db(&self, conn: &Connection, storage_mode: &str, idle_lock_minutes: i64) -> Result<(), AppError> {
        let mut inner = self.inner.write().await;
        inner.storage_mode = storage_mode.to_string();
        inner.idle_lock_minutes = idle_lock_minutes.max(0);
        inner.clear_keys();
        inner.active_version = 0;
        inner.fingerprint.clear();

        if let Some(active) = get_active_key(conn).await? {
            inner.active_version = active.version;
            inner.fingerprint = active.fingerprint;
            if storage_mode == "stored" && !active.kek_enc.is_empty() {
                if let Ok(bytes) = decrypt_secret(&active.kek_enc) {
                    if let Ok(arr) = <[u8; 32]>::try_from(bytes.as_slice()) {
                        inner.keys.insert(active.version, arr);
                        inner.last_used = Instant::now();
                    }
                }
            }
        }
        Ok(())
    }

    pub async fn status(&self, conn: &Connection) -> Result<KeyRingStatus, AppError> {
        self.enforce_idle_lock().await;
        let active = get_active_key(conn).await?;
        let inner = self.inner.read().await;
        let mut versions: Vec<i64> = inner.keys.keys().copied().collect();
        versions.sort_unstable();
        Ok(KeyRingStatus {
            is_initialized: active.is_some(),
            is_unlocked: active.as_ref().is_some_and(|k| inner.keys.contains_key(&k.version)),
            storage_mode: inner.storage_mode.clone(),
            active_version: active.as_ref().map_or(0, |k| k.version),
            fingerprint: active.map(|k| k.fingerprint).unwrap_or_default(),
            key_versions: versions,
        })
    }

    pub async fn enforce_idle_lock(&self) {
        let mut inner = self.inner.write().await;
        if inner.storage_mode == "memory_only"
            && inner.idle_lock_minutes > 0
            && !inner.keys.is_empty()
            && inner.last_used.elapsed() >= Duration::from_secs((inner.idle_lock_minutes as u64) * 60)
        {
            inner.clear_keys();
        }
    }

    pub async fn lock(&self) {
        let mut inner = self.inner.write().await;
        inner.clear_keys();
    }

    pub async fn is_unlocked(&self) -> bool {
        self.enforce_idle_lock().await;
        let inner = self.inner.read().await;
        inner.active_version > 0 && inner.keys.contains_key(&inner.active_version)
    }

    pub async fn active_kek(&self) -> Result<(i64, [u8; 32]), AppError> {
        self.enforce_idle_lock().await;
        let mut inner = self.inner.write().await;
        let ver = inner.active_version;
        let kek = inner.keys.get(&ver).copied().ok_or_else(|| {
            AppError::BadRequest("Telegram encryption key is locked; unlock it first".to_string())
        })?;
        inner.last_used = Instant::now();
        Ok((ver, kek))
    }

    pub async fn kek_for_version(&self, version: i64) -> Result<[u8; 32], AppError> {
        self.enforce_idle_lock().await;
        let mut inner = self.inner.write().await;
        let kek = inner.keys.get(&version).copied().ok_or_else(|| {
            AppError::BadRequest(format!("Telegram encryption key v{version} is locked"))
        })?;
        inner.last_used = Instant::now();
        Ok(kek)
    }

    pub async fn setup_initial_key(
        &self, conn: &Connection, passphrase: &str, storage_mode: &str, idle_lock_minutes: i64,
    ) -> Result<KeyRingStatus, AppError> {
        if passphrase.trim().len() < 8 {
            return Err(AppError::BadRequest("Unlock key must be at least 8 characters".to_string()));
        }
        if get_active_key(conn).await?.is_some() {
            return Err(AppError::BadRequest("Encryption key is already configured; use rotate instead".to_string()));
        }
        let mut salt = [0u8; 16];
        fill_random_bytes(&mut salt).map_err(AppError::Internal)?;
        let kek = derive_kek_pbkdf2(passphrase, &salt, DEFAULT_KDF_ITERATIONS)?;
        let fp = key_fingerprint(&kek);
        let check = wrap_bytes(&kek, KEY_CHECK_CANARY)?;
        let mode = if storage_mode == "memory_only" { "memory_only" } else { "stored" };
        let kek_enc = if mode == "stored" { encrypt_secret(&kek)? } else { String::new() };
        let ver = next_key_version(conn).await?;

        insert_key(conn, &NewTelegramKey {
            version: ver, fingerprint: &fp, salt_hex: &hex::encode(salt),
            kdf_algo: "pbkdf2_sha256", kdf_iterations: i64::from(DEFAULT_KDF_ITERATIONS),
            check_blob: &check, kek_enc: &kek_enc, is_active: true,
        }).await?;

        let mut inner = self.inner.write().await;
        inner.clear_keys();
        inner.keys.insert(ver, kek);
        inner.active_version = ver;
        inner.fingerprint = fp;
        inner.storage_mode = mode.to_string();
        inner.idle_lock_minutes = idle_lock_minutes.max(0);
        inner.last_used = Instant::now();
        drop(inner);

        self.status(conn).await
    }

    pub async fn verify_passphrase(&self, conn: &Connection, passphrase: &str) -> Result<bool, AppError> {
        let Some(active) = get_active_key(conn).await? else {
            return Err(AppError::BadRequest("Encryption key is not configured yet".to_string()));
        };
        let salt = hex::decode(&active.salt_hex)
            .map_err(|_| AppError::Internal("Corrupt key salt in database".to_string()))?;
        let kek = derive_kek_pbkdf2(passphrase, &salt, active.kdf_iterations as u32)?;
        Ok(unwrap_bytes(&kek, &active.check_blob).is_ok_and(|p| p == KEY_CHECK_CANARY))
    }

    pub async fn unlock(&self, conn: &Connection, passphrase: &str) -> Result<KeyRingStatus, AppError> {
        let Some(active) = get_active_key(conn).await? else {
            return Err(AppError::BadRequest("Encryption key is not configured yet".to_string()));
        };
        let salt = hex::decode(&active.salt_hex)
            .map_err(|_| AppError::Internal("Corrupt key salt in database".to_string()))?;
        let kek = derive_kek_pbkdf2(passphrase, &salt, active.kdf_iterations as u32)?;
        if unwrap_bytes(&kek, &active.check_blob).is_ok_and(|p| p == KEY_CHECK_CANARY) {
            let mut inner = self.inner.write().await;
            inner.keys.insert(active.version, kek);
            inner.active_version = active.version;
            inner.fingerprint = active.fingerprint;
            inner.last_used = Instant::now();
            drop(inner);
            self.status(conn).await
        } else {
            Err(AppError::BadRequest("Invalid Telegram unlock key".to_string()))
        }
    }

    pub async fn set_storage_mode(&self, conn: &Connection, mode: &str, idle_lock_minutes: i64) -> Result<KeyRingStatus, AppError> {
        let norm = if mode == "memory_only" { "memory_only" } else { "stored" };
        if norm == "memory_only" {
            clear_all_stored_keks(conn).await?;
        } else if let Some(active) = get_active_key(conn).await? {
            let kek = self.kek_for_version(active.version).await?;
            let kek_enc = encrypt_secret(&kek)?;
            update_key_kek_enc(conn, active.version, &kek_enc).await?;
        }
        let mut inner = self.inner.write().await;
        inner.storage_mode = norm.to_string();
        inner.idle_lock_minutes = idle_lock_minutes.max(0);
        drop(inner);
        self.status(conn).await
    }

    /// Rotates active unlock key and re-wraps all file DEKs without re-uploading Telegram objects.
    pub async fn rotate_key(&self, conn: &Connection, old_passphrase: &str, new_passphrase: &str) -> Result<(KeyRingStatus, usize), AppError> {
        if new_passphrase.trim().len() < 8 {
            return Err(AppError::BadRequest("New unlock key must be at least 8 characters".to_string()));
        }
        let active = get_active_key(conn).await?
            .ok_or_else(|| AppError::BadRequest("Encryption key is not configured yet".to_string()))?;
        let old_salt = hex::decode(&active.salt_hex)
            .map_err(|_| AppError::Internal("Corrupt key salt in database".to_string()))?;
        let old_kek = derive_kek_pbkdf2(old_passphrase, &old_salt, active.kdf_iterations as u32)?;
        if !unwrap_bytes(&old_kek, &active.check_blob).is_ok_and(|p| p == KEY_CHECK_CANARY) {
            return Err(AppError::BadRequest("Current unlock key is incorrect".to_string()));
        }
        self.rotate_with_kek(conn, &old_kek, new_passphrase).await
    }

    /// Resets the unlock passphrase using the currently unlocked active KEK in RAM.
    pub async fn reset_key_with_active_kek(&self, conn: &Connection, new_passphrase: &str) -> Result<(KeyRingStatus, usize), AppError> {
        if new_passphrase.trim().len() < 8 {
            return Err(AppError::BadRequest("New unlock key must be at least 8 characters".to_string()));
        }
        let active = get_active_key(conn).await?
            .ok_or_else(|| AppError::BadRequest("Encryption key is not configured yet".to_string()))?;
        let active_kek = self.kek_for_version(active.version).await?;
        if !unwrap_bytes(&active_kek, &active.check_blob).is_ok_and(|p| p == KEY_CHECK_CANARY) {
            return Err(AppError::BadRequest("Active unlock key does not match current key metadata".to_string()));
        }
        self.rotate_with_kek(conn, &active_kek, new_passphrase).await
    }

    async fn rotate_with_kek(&self, conn: &Connection, old_kek: &[u8; 32], new_passphrase: &str) -> Result<(KeyRingStatus, usize), AppError> {
        let mut new_salt = [0u8; 16];
        fill_random_bytes(&mut new_salt).map_err(AppError::Internal)?;
        let new_kek = derive_kek_pbkdf2(new_passphrase, &new_salt, DEFAULT_KDF_ITERATIONS)?;
        let new_fp = key_fingerprint(&new_kek);
        let new_check = wrap_bytes(&new_kek, KEY_CHECK_CANARY)?;
        let mode = self.inner.read().await.storage_mode.clone();
        let new_kek_enc = if mode == "stored" { encrypt_secret(&new_kek)? } else { String::new() };
        let new_ver = next_key_version(conn).await?;

        let files = list_encrypted_file_deks(conn).await?;
        let mut rewrapped = Vec::with_capacity(files.len());
        for (file_id, _uid, wrapped_dek, _ver) in files {
            let dek = unwrap_bytes(old_kek, &wrapped_dek)?;
            let next_wrapped = wrap_bytes(&new_kek, &dek)?;
            rewrapped.push((file_id, next_wrapped));
        }

        insert_key(conn, &NewTelegramKey {
            version: new_ver, fingerprint: &new_fp, salt_hex: &hex::encode(new_salt),
            kdf_algo: "pbkdf2_sha256", kdf_iterations: i64::from(DEFAULT_KDF_ITERATIONS),
            check_blob: &new_check, kek_enc: &new_kek_enc, is_active: true,
        }).await?;
        let count = rewrapped.len();
        for (file_id, next_wrapped) in rewrapped {
            update_file_wrapped_dek(conn, file_id, &next_wrapped, new_ver).await?;
        }

        let mut inner = self.inner.write().await;
        inner.clear_keys();
        inner.keys.insert(new_ver, new_kek);
        inner.active_version = new_ver;
        inner.fingerprint = new_fp;
        inner.last_used = Instant::now();
        drop(inner);

        Ok((self.status(conn).await?, count))
    }
}

pub fn wrap_bytes(kek: &[u8; 32], plaintext: &[u8]) -> Result<String, AppError> {
    wrap_bytes_with_prefix(WRAP_PREFIX, kek, plaintext)
}

pub fn unwrap_bytes(kek: &[u8; 32], payload: &str) -> Result<Vec<u8>, AppError> {
    unwrap_bytes_with_prefix(WRAP_PREFIX, kek, payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::telegram_files::{upsert_file, UpsertTelegramFile};
    use crate::db::Database;
    use axum::{http::StatusCode, response::IntoResponse};

    #[test]
    fn pbkdf2_and_wrap_roundtrip() {
        let k1 = derive_kek_pbkdf2("correct-horse-battery", b"salt-16-bytes-01", 1000).unwrap();
        let k2 = derive_kek_pbkdf2("correct-horse-battery", b"salt-16-bytes-01", 1000).unwrap();
        let k3 = derive_kek_pbkdf2("wrong-passphrase-1234", b"salt-16-bytes-01", 1000).unwrap();
        assert_eq!(k1, k2);
        assert_ne!(k1, k3);

        let wrapped = wrap_bytes(&k1, b"0123456789abcdef0123456789abcdef").unwrap();
        assert_eq!(unwrap_bytes(&k1, &wrapped).unwrap(), b"0123456789abcdef0123456789abcdef");
        let unwrap_err = unwrap_bytes(&k3, &wrapped).unwrap_err();
        assert_eq!(unwrap_err.into_response().status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn key_setup_unlock_lock_and_rotation_rewraps_deks() {
        let tmp = std::env::temp_dir().join(format!("grav_tg_keys_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let db = Database::open_telegram(tmp.join("tg.db").to_str().unwrap()).await.unwrap();
        let conn = db.conn().unwrap();
        let ring = TelegramKeyRing::new();

        let status = ring.setup_initial_key(&conn, "initial-secret-pass", "memory_only", 15).await.unwrap();
        assert!(status.is_initialized && status.is_unlocked);
        assert!(ring.verify_passphrase(&conn, "initial-secret-pass").await.unwrap());
        assert!(!ring.verify_passphrase(&conn, "wrong-secret-pass").await.unwrap());

        let (_, kek_v1) = ring.active_kek().await.unwrap();
        let dek = [7_u8; 32];
        let wrapped_v1 = wrap_bytes(&kek_v1, &dek).unwrap();
        conn.execute("INSERT INTO telegram_accounts (tg_user_id, display_name) VALUES (100, 'test')", ()).await.unwrap();
        let fid = upsert_file(&conn, &UpsertTelegramFile {
            file_uid: "uid-1", account_id: 1, virtual_path: "a.bin", name: "a.bin",
            mime_type: "application/octet-stream", is_folder: false, plaintext_size: 10,
            encrypted_size: 74, plaintext_sha256: "abc", total_parts: 1, is_encrypted: true,
            wrapped_dek: &wrapped_v1, key_version: 1, manifest_msg_id: None, source_bucket: None, source_key: None,
        }).await.unwrap();

        ring.lock().await;
        assert!(!ring.is_unlocked().await);
        assert_eq!(ring.active_kek().await.unwrap_err().into_response().status(), StatusCode::BAD_REQUEST);
        assert_eq!(ring.unlock(&conn, "wrong-pass").await.unwrap_err().into_response().status(), StatusCode::BAD_REQUEST);
        assert!(ring.unlock(&conn, "initial-secret-pass").await.unwrap().is_unlocked);

        let rot_err = ring.rotate_key(&conn, "wrong-old-pass", "rotated-secret-pass-2").await.unwrap_err();
        assert_eq!(rot_err.into_response().status(), StatusCode::BAD_REQUEST);
        let (rot_status, count) = ring.rotate_key(&conn, "initial-secret-pass", "rotated-secret-pass-2").await.unwrap();
        assert_eq!(count, 1);
        assert_eq!(rot_status.active_version, 2);
        let (_, kek_v2) = ring.active_kek().await.unwrap();
        let file_row = crate::db::telegram_files::get_file(&conn, fid).await.unwrap().unwrap();
        assert_eq!(file_row.key_version, 2);
        assert_eq!(unwrap_bytes(&kek_v2, &file_row.wrapped_dek).unwrap(), dek);

        let short_err = ring.reset_key_with_active_kek(&conn, "short").await.unwrap_err();
        assert_eq!(short_err.into_response().status(), StatusCode::BAD_REQUEST);
        let (reset_status, reset_count) = ring.reset_key_with_active_kek(&conn, "reset-secret-pass-3").await.unwrap();
        assert_eq!(reset_count, 1);
        assert_eq!(reset_status.active_version, 3);
        assert!(!ring.verify_passphrase(&conn, "rotated-secret-pass-2").await.unwrap());
        assert!(ring.verify_passphrase(&conn, "reset-secret-pass-3").await.unwrap());
        let (_, kek_v3) = ring.active_kek().await.unwrap();
        let file_row = crate::db::telegram_files::get_file(&conn, fid).await.unwrap().unwrap();
        assert_eq!(file_row.key_version, 3);
        assert_eq!(unwrap_bytes(&kek_v3, &file_row.wrapped_dek).unwrap(), dek);

        ring.lock().await;
        let locked_err = ring.reset_key_with_active_kek(&conn, "reset-while-locked-4").await.unwrap_err();
        assert_eq!(locked_err.into_response().status(), StatusCode::BAD_REQUEST);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
