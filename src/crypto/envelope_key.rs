use crate::crypto::aes_gcm::fill_random_bytes;
use crate::error::AppError;
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

pub const DEFAULT_KDF_ITERATIONS: u32 = 210_000;
const NONCE_LEN: usize = 12;

type HmacSha256 = Hmac<Sha256>;

pub fn derive_kek_pbkdf2(passphrase: &str, salt: &[u8], iterations: u32) -> Result<[u8; 32], AppError> {
    let iters = iterations.max(1);
    let mut block_input = Vec::with_capacity(salt.len() + 4);
    block_input.extend_from_slice(salt);
    block_input.extend_from_slice(&1_u32.to_be_bytes());

    let mut mac = <HmacSha256 as Mac>::new_from_slice(passphrase.as_bytes())
        .map_err(|e| AppError::Internal(format!("HMAC init failed: {e}")))?;
    mac.update(&block_input);
    let mut u = mac.finalize().into_bytes();
    let mut out = u;

    for _ in 1..iters {
        let mut step = <HmacSha256 as Mac>::new_from_slice(passphrase.as_bytes())
            .map_err(|e| AppError::Internal(format!("HMAC step failed: {e}")))?;
        step.update(&u);
        u = step.finalize().into_bytes();
        for (o, b) in out.iter_mut().zip(u.iter()) {
            *o ^= *b;
        }
    }
    Ok(out.into())
}

pub fn key_fingerprint(kek: &[u8; 32]) -> String {
    let digest = Sha256::digest(kek);
    hex::encode(&digest[..8])
}

pub fn wrap_bytes_with_prefix(prefix: &str, kek: &[u8; 32], plaintext: &[u8]) -> Result<String, AppError> {
    let cipher = Aes256Gcm::new_from_slice(kek)
        .map_err(|e| AppError::Internal(format!("Cipher init failed: {e}")))?;
    let mut nonce = [0u8; NONCE_LEN];
    fill_random_bytes(&mut nonce).map_err(AppError::Internal)?;
    let ct = cipher
        .encrypt(Nonce::from_slice(&nonce), plaintext)
        .map_err(|e| AppError::Internal(format!("Key wrap failed: {e}")))?;
    Ok(format!("{prefix}:{}:{}", hex::encode(nonce), hex::encode(ct)))
}

pub fn unwrap_bytes_with_prefix(expected_prefix: &str, kek: &[u8; 32], payload: &str) -> Result<Vec<u8>, AppError> {
    let mut parts = payload.split(':');
    let (Some(prefix), Some(n_hex), Some(c_hex), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err(AppError::BadRequest("Invalid wrapped key format".to_string()));
    };
    if prefix != expected_prefix {
        return Err(AppError::BadRequest("Invalid wrapped key format".to_string()));
    }
    let nonce = hex::decode(n_hex).map_err(|_| AppError::BadRequest("Invalid nonce hex".to_string()))?;
    let ct = hex::decode(c_hex).map_err(|_| AppError::BadRequest("Invalid ciphertext hex".to_string()))?;
    if nonce.len() != NONCE_LEN {
        return Err(AppError::BadRequest("Invalid wrapped key nonce length".to_string()));
    }
    let cipher = Aes256Gcm::new_from_slice(kek)
        .map_err(|e| AppError::Internal(format!("Cipher init failed: {e}")))?;
    cipher
        .decrypt(Nonce::from_slice(&nonce), ct.as_slice())
        .map_err(|_| AppError::BadRequest("Invalid unlock key or tampered wrapped DEK".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{http::StatusCode, response::IntoResponse};

    #[test]
    fn envelope_wrap_unwrap_checks_prefix_and_key() {
        let k1 = derive_kek_pbkdf2("alpha-bravo-charlie", b"salt-16-bytes-01", 1000).unwrap();
        let k2 = derive_kek_pbkdf2("delta-echo-foxtrot!", b"salt-16-bytes-01", 1000).unwrap();
        let wrapped = wrap_bytes_with_prefix("gdk1", &k1, b"secret-dek-material-32-bytes-000").unwrap();
        assert_eq!(unwrap_bytes_with_prefix("gdk1", &k1, &wrapped).unwrap(), b"secret-dek-material-32-bytes-000");
        assert_eq!(
            unwrap_bytes_with_prefix("tgk1", &k1, &wrapped).unwrap_err().into_response().status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            unwrap_bytes_with_prefix("gdk1", &k2, &wrapped).unwrap_err().into_response().status(),
            StatusCode::BAD_REQUEST
        );
    }
}
