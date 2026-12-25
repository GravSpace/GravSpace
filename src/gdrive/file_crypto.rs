use crate::crypto::aes_gcm::fill_random_bytes;
use crate::error::AppError;
use crate::gdrive::key_manager::{unwrap_bytes, wrap_bytes, GDriveKeyRing, GDRIVE_FRAME_MAGIC};
use crate::telegram::crypto_frame::{
    decrypt_part_stream_with_magic, encrypt_part_stream_with_magic, DEFAULT_FRAME_SIZE,
};
use std::io::Cursor;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct GDriveEncryptionMeta {
    pub file_uid: String,
    pub wrapped_dek: String,
    pub key_version: i64,
    pub plain_size_bytes: i64,
}

fn new_file_credentials() -> Result<([u8; 32], [u8; 16], String), AppError> {
    let mut dek = [0_u8; 32];
    fill_random_bytes(&mut dek).map_err(AppError::Internal)?;
    let uuid = uuid::Uuid::new_v4();
    let uid_bytes = *uuid.as_bytes();
    Ok((dek, uid_bytes, uuid.to_string()))
}

fn parse_file_uid(uid_str: &str) -> Result<[u8; 16], AppError> {
    let parsed = uuid::Uuid::parse_str(uid_str)
        .map_err(|_| AppError::BadRequest("Invalid encrypted gDrive file_uid".to_string()))?;
    Ok(*parsed.as_bytes())
}

pub async fn encrypt_bytes_for_gdrive(
    ring: &GDriveKeyRing,
    plaintext: &[u8],
) -> Result<(Vec<u8>, GDriveEncryptionMeta), AppError> {
    let (key_version, kek) = ring.active_kek().await?;
    let (dek, uid_bytes, file_uid) = new_file_credentials()?;
    let wrapped_dek = wrap_bytes(&kek, &dek)?;
    let mut out = Vec::with_capacity(plaintext.len() + 128);
    encrypt_part_stream_with_magic(
        GDRIVE_FRAME_MAGIC,
        &dek,
        &uid_bytes,
        0,
        1,
        plaintext.len() as u64,
        DEFAULT_FRAME_SIZE,
        Cursor::new(plaintext),
        &mut out,
    )?;
    Ok((
        out,
        GDriveEncryptionMeta {
            file_uid,
            wrapped_dek,
            key_version,
            plain_size_bytes: plaintext.len() as i64,
        },
    ))
}

pub async fn encrypt_file_for_gdrive(
    ring: &GDriveKeyRing,
    src_path: &Path,
    dst_path: &Path,
    plain_size: u64,
) -> Result<(u64, GDriveEncryptionMeta), AppError> {
    let (key_version, kek) = ring.active_kek().await?;
    let (dek, uid_bytes, file_uid) = new_file_credentials()?;
    let wrapped_dek = wrap_bytes(&kek, &dek)?;
    let src = src_path.to_path_buf();
    let dst = dst_path.to_path_buf();

    let (enc_len, _) = tokio::task::spawn_blocking(move || -> Result<(u64, String), AppError> {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| AppError::Internal(format!("Encrypt staging dir failed: {e}")))?;
        }
        let reader = std::fs::File::open(&src)
            .map_err(|e| AppError::Internal(format!("Failed opening source file for encryption: {e}")))?;
        let writer = std::fs::File::create(&dst)
            .map_err(|e| AppError::Internal(format!("Failed creating encrypted staging file: {e}")))?;
        encrypt_part_stream_with_magic(
            GDRIVE_FRAME_MAGIC,
            &dek,
            &uid_bytes,
            0,
            1,
            plain_size,
            DEFAULT_FRAME_SIZE,
            reader,
            writer,
        )
    })
    .await
    .map_err(|e| AppError::Internal(format!("Encrypt task panicked: {e}")))??;

    Ok((
        enc_len,
        GDriveEncryptionMeta {
            file_uid,
            wrapped_dek,
            key_version,
            plain_size_bytes: plain_size as i64,
        },
    ))
}

pub async fn decrypt_bytes_for_gdrive(
    ring: &GDriveKeyRing,
    file_uid: &str,
    wrapped_dek: &str,
    key_version: i64,
    ciphertext: &[u8],
) -> Result<Vec<u8>, AppError> {
    let kek = ring.kek_for_version(key_version).await?;
    let dek_vec = unwrap_bytes(&kek, wrapped_dek)?;
    let dek: [u8; 32] = dek_vec
        .try_into()
        .map_err(|_| AppError::BadRequest("Invalid decrypted DEK length".to_string()))?;
    let uid_bytes = parse_file_uid(file_uid)?;
    let mut out = Vec::new();
    decrypt_part_stream_with_magic(
        GDRIVE_FRAME_MAGIC,
        &dek,
        &uid_bytes,
        0,
        Cursor::new(ciphertext),
        &mut out,
    )?;
    Ok(out)
}

pub async fn decrypt_file_for_gdrive(
    ring: &GDriveKeyRing,
    file_uid: &str,
    wrapped_dek: &str,
    key_version: i64,
    enc_path: &Path,
    plain_path: &Path,
) -> Result<u64, AppError> {
    let kek = ring.kek_for_version(key_version).await?;
    let dek_vec = unwrap_bytes(&kek, wrapped_dek)?;
    let dek: [u8; 32] = dek_vec
        .try_into()
        .map_err(|_| AppError::BadRequest("Invalid decrypted DEK length".to_string()))?;
    let uid_bytes = parse_file_uid(file_uid)?;
    let src = enc_path.to_path_buf();
    let dst = plain_path.to_path_buf();

    tokio::task::spawn_blocking(move || -> Result<u64, AppError> {
        let reader = std::fs::File::open(&src)
            .map_err(|e| AppError::Internal(format!("Failed opening encrypted staging file: {e}")))?;
        let writer = std::fs::File::create(&dst)
            .map_err(|e| AppError::Internal(format!("Failed creating decrypted staging file: {e}")))?;
        decrypt_part_stream_with_magic(GDRIVE_FRAME_MAGIC, &dek, &uid_bytes, 0, reader, writer)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Decrypt task panicked: {e}")))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;

    #[tokio::test]
    async fn gdrive_file_crypto_bytes_roundtrip_and_locked_error() {
        let tmp = std::env::temp_dir().join(format!("grav_gd_fc_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let db = Database::open_gdrive(tmp.join("gd.db").to_str().unwrap()).await.unwrap();
        let conn = db.conn().unwrap();
        let ring = GDriveKeyRing::new();
        ring.setup_initial_key(&conn, "test-gdrive-secret-key", "memory_only", 0).await.unwrap();

        let original = b"Hello Google Drive encrypted payload! 0123456789".to_vec();
        let (ct, meta) = encrypt_bytes_for_gdrive(&ring, &original).await.unwrap();
        assert_eq!(&ct[0..4], GDRIVE_FRAME_MAGIC);
        assert_ne!(ct, original);

        let pt = decrypt_bytes_for_gdrive(&ring, &meta.file_uid, &meta.wrapped_dek, meta.key_version, &ct).await.unwrap();
        assert_eq!(pt, original);

        ring.lock().await;
        assert!(encrypt_bytes_for_gdrive(&ring, &original).await.is_err());
        assert!(decrypt_bytes_for_gdrive(&ring, &meta.file_uid, &meta.wrapped_dek, meta.key_version, &ct).await.is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
