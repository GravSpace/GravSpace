use crate::config::Config;
use crate::db::gdrive_accounts::{
    get_account_tokens, get_effective_oauth_creds, set_account_status, update_tokens,
};
use crate::error::AppError;
use crate::vault::crypto::{decrypt_secret, encrypt_secret};
use hmac::{Hmac, Mac};
use serde::Deserialize;
use sha2::Sha256;
use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex, OnceLock};
use tokio::sync::Mutex as AsyncMutex;
use turso::Connection;

type HmacSha256 = Hmac<Sha256>;

const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_DRIVE_SCOPE: &str = "https://www.googleapis.com/auth/drive";

#[derive(Debug, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub expires_in: Option<i64>,
    pub refresh_token: Option<String>,
}

fn encode_uri_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                out.push('%');
                out.push_str(&format!("{byte:02X}"));
            }
        }
    }
    out
}

pub fn sign_oauth_state(secret: &str, username: &str, redirect_uri: &str) -> Result<String, AppError> {
    let exp = chrono::Utc::now().timestamp() + 600;
    let nonce = uuid::Uuid::new_v4().to_string();
    let redir_hex = hex::encode(redirect_uri.as_bytes());
    let payload = format!("{username}:{exp}:{nonce}:{redir_hex}");
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|e| AppError::Internal(format!("HMAC init failed: {e}")))?;
    mac.update(payload.as_bytes());
    let sig = hex::encode(mac.finalize().into_bytes());
    Ok(format!("{payload}:{sig}"))
}

pub fn verify_oauth_state(secret: &str, state: &str) -> Result<(String, String), AppError> {
    let parts: Vec<&str> = state.split(':').collect();
    if parts.len() != 5 {
        return Err(AppError::BadRequest("Invalid OAuth state".to_string()));
    }
    let (username, exp_str, nonce, redir_hex, sig_hex) =
        (parts[0], parts[1], parts[2], parts[3], parts[4]);
    let exp: i64 = exp_str
        .parse()
        .map_err(|_| AppError::BadRequest("Invalid OAuth state expiry".to_string()))?;
    if chrono::Utc::now().timestamp() > exp {
        return Err(AppError::BadRequest("OAuth state expired; restart connection".to_string()));
    }

    let payload = format!("{username}:{exp_str}:{nonce}:{redir_hex}");
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|e| AppError::Internal(format!("HMAC init failed: {e}")))?;
    mac.update(payload.as_bytes());
    let provided = hex::decode(sig_hex)
        .map_err(|_| AppError::BadRequest("Invalid OAuth signature encoding".to_string()))?;
    mac.verify_slice(&provided)
        .map_err(|_| AppError::Unauthorized("OAuth state signature mismatch".to_string()))?;
    let redir_bytes = hex::decode(redir_hex)
        .map_err(|_| AppError::BadRequest("Invalid OAuth redirect encoding".to_string()))?;
    let redirect_uri = String::from_utf8(redir_bytes)
        .map_err(|_| AppError::BadRequest("Invalid OAuth redirect URI UTF-8".to_string()))?;
    Ok((username.to_string(), redirect_uri))
}

pub fn build_auth_url(
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    login_hint: Option<&str>,
) -> String {
    let mut url = format!(
        "{GOOGLE_AUTH_URL}?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&include_granted_scopes=true&state={}",
        encode_uri_component(client_id),
        encode_uri_component(redirect_uri),
        encode_uri_component(GOOGLE_DRIVE_SCOPE),
        encode_uri_component(state),
    );
    if let Some(hint) = login_hint.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str("&login_hint=");
        url.push_str(&encode_uri_component(hint));
    }
    url
}

pub async fn exchange_code(
    http: &reqwest::Client,
    client_id: &str,
    client_secret: &str,
    code: &str,
    redirect_uri: &str,
) -> Result<TokenResponse, AppError> {
    let resp = http
        .post(GOOGLE_TOKEN_URL)
        .form(&[
            ("code", code),
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("redirect_uri", redirect_uri),
            ("grant_type", "authorization_code"),
        ])
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Google OAuth token exchange failed: {e}")))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::BadRequest(format!(
            "Google OAuth code exchange rejected: {body}"
        )));
    }

    resp.json::<TokenResponse>()
        .await
        .map_err(|e| AppError::Internal(format!("Failed parsing Google OAuth response: {e}")))
}

pub async fn refresh_access_token(
    http: &reqwest::Client,
    client_id: &str,
    client_secret: &str,
    refresh_token: &str,
) -> Result<TokenResponse, AppError> {
    let resp = http
        .post(GOOGLE_TOKEN_URL)
        .form(&[
            ("refresh_token", refresh_token),
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Google OAuth refresh failed: {e}")))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Unauthorized(format!(
            "Google OAuth refresh rejected: {body}"
        )));
    }

    resp.json::<TokenResponse>()
        .await
        .map_err(|e| AppError::Internal(format!("Failed parsing Google refresh response: {e}")))
}

static REFRESH_LOCKS: OnceLock<StdMutex<HashMap<i64, Arc<AsyncMutex<()>>>>> = OnceLock::new();

fn account_refresh_lock(account_id: i64) -> Arc<AsyncMutex<()>> {
    let map_lock = REFRESH_LOCKS.get_or_init(|| StdMutex::new(HashMap::new()));
    let mut map = map_lock.lock().unwrap_or_else(|e| e.into_inner());
    map.entry(account_id)
        .or_insert_with(|| Arc::new(AsyncMutex::new(())))
        .clone()
}

pub fn is_invalid_grant_error(msg: &str) -> bool {
    msg.contains("invalid_grant")
}

/// Returns a decrypted, non-expired access token for `account_id`, refreshing via Google OAuth when needed.
pub async fn get_valid_access_token(
    conn: &Connection,
    cfg: &Config,
    http: &reqwest::Client,
    account_id: i64,
) -> Result<String, AppError> {
    let tokens = get_account_tokens(conn, account_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Google Drive account {account_id} not found")))?;

    let now = chrono::Utc::now().timestamp();
    if !tokens.access_token_enc.is_empty() && tokens.token_expires_at > now + 60 {
        if let Ok(bytes) = decrypt_secret(&tokens.access_token_enc) {
            return Ok(String::from_utf8_lossy(&bytes).to_string());
        }
    }

    // Serialize refreshes per account so concurrent tasks don't race on token rotation.
    let lock = account_refresh_lock(account_id);
    let _guard = lock.lock().await;

    let latest = get_account_tokens(conn, account_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Google Drive account {account_id} not found")))?;
    let now = chrono::Utc::now().timestamp();
    if !latest.access_token_enc.is_empty() && latest.token_expires_at > now + 60 {
        if let Ok(bytes) = decrypt_secret(&latest.access_token_enc) {
            return Ok(String::from_utf8_lossy(&bytes).to_string());
        }
    }

    let refresh_bytes = decrypt_secret(&latest.refresh_token_enc)?;
    let refresh_token = String::from_utf8_lossy(&refresh_bytes).to_string();
    let (client_id, client_secret) = get_effective_oauth_creds(conn, cfg).await?;

    match refresh_access_token(http, &client_id, &client_secret, &refresh_token).await {
        Ok(refreshed) => {
            let expires_at = now + refreshed.expires_in.unwrap_or(3500);
            let enc_access = encrypt_secret(refreshed.access_token.as_bytes())?;
            let enc_refresh = match refreshed.refresh_token.as_deref() {
                Some(rt) if !rt.is_empty() => Some(encrypt_secret(rt.as_bytes())?),
                _ => None,
            };
            update_tokens(conn, account_id, &enc_access, enc_refresh.as_deref(), expires_at).await?;
            Ok(refreshed.access_token)
        }
        Err(err) => {
            let raw = err.to_string();
            let msg = if is_invalid_grant_error(&raw) {
                "Google OAuth token expired or revoked (invalid_grant). Please re-login this account.".to_string()
            } else {
                raw
            };
            let _ = set_account_status(conn, account_id, "auth_error", Some(&msg)).await;
            Err(if is_invalid_grant_error(&msg) {
                AppError::Unauthorized(msg)
            } else {
                err
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oauth_state_roundtrips_redirect_uri_and_rejects_tampering() {
        let redirect = "http://localhost:3000/api/admin/gdrive/oauth/callback";
        let state = sign_oauth_state("test-secret", "admin", redirect).unwrap();
        let (user, decoded_redirect) = verify_oauth_state("test-secret", &state).unwrap();
        assert_eq!(user, "admin");
        assert_eq!(decoded_redirect, redirect);

        let tampered = format!("{state}00");
        assert!(verify_oauth_state("test-secret", &tampered).is_err());
    }

    #[test]
    fn build_auth_url_includes_optional_login_hint() {
        let plain = build_auth_url("cid", "http://localhost/cb", "st", None);
        assert!(!plain.contains("login_hint="));

        let hinted = build_auth_url("cid", "http://localhost/cb", "st", Some("user@gmail.com"));
        assert!(hinted.contains("&login_hint=user%40gmail.com"));
    }

    #[test]
    fn detects_invalid_grant_error() {
        assert!(is_invalid_grant_error(r#"Unauthorized: {"error":"invalid_grant"}"#));
        assert!(!is_invalid_grant_error("network timeout"));
    }
}
