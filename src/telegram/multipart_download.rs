use crate::db::telegram_accounts::get_account;
use crate::db::telegram_files::{list_file_parts, TelegramFileRecord};
use crate::error::AppError;
use crate::telegram::crypto_frame::decrypt_part_stream;
use crate::telegram::key_manager::{unwrap_bytes, TelegramKeyRing};
use crate::telegram::transport::{TelegramTransport, TransportError};
use libsql::Connection;
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

fn map_err(err: TransportError) -> AppError {
    match err {
        TransportError::FloodWait(secs) => AppError::TooManyRequests(format!("Telegram flood wait ({secs}s)")),
        TransportError::Auth(msg) => AppError::BadRequest(msg),
        TransportError::PasswordRequired => AppError::BadRequest("Telegram 2FA password required".to_string()),
        TransportError::Other(msg) => AppError::Internal(msg),
    }
}

fn verify_sha256(path: &Path, expected_hex: &str) -> Result<(), AppError> {
    if expected_hex.is_empty() {
        return Ok(());
    }
    let mut reader = BufReader::with_capacity(256 * 1024, File::open(path).map_err(|e| AppError::Internal(e.to_string()))?);
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; 256 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| AppError::Internal(e.to_string()))?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    let actual = hex::encode(hasher.finalize());
    if actual != expected_hex {
        return Err(AppError::Internal(format!("Checksum mismatch: expected {expected_hex}, got {actual}")));
    }
    Ok(())
}

/// Downloads all parts in order, verifies per-part SHA-256, decrypts frames, and writes verified plaintext to `dest_path`.
pub async fn download_and_reassemble_file(
    conn: &Connection,
    transport: &dyn TelegramTransport,
    key_ring: &TelegramKeyRing,
    file: &TelegramFileRecord,
    temp_dir: &Path,
    dest_path: &Path,
) -> Result<u64, AppError> {
    tokio::fs::create_dir_all(temp_dir).await
        .map_err(|e| AppError::Internal(format!("Create temp dir failed: {e}")))?;
    if let Some(parent) = dest_path.parent() {
        tokio::fs::create_dir_all(parent).await
            .map_err(|e| AppError::Internal(format!("Create dest parent failed: {e}")))?;
    }

    let account = get_account(conn, file.account_id).await?
        .ok_or_else(|| AppError::NotFound(format!("Telegram account #{} not found", file.account_id)))?;
    let parts = list_file_parts(conn, file.id).await?;
    if parts.is_empty() {
        return Err(AppError::NotFound("No uploaded parts found for Telegram file".to_string()));
    }

    let dek_opt = if file.is_encrypted {
        let kek = key_ring.kek_for_version(file.key_version).await?;
        let raw = unwrap_bytes(&kek, &file.wrapped_dek)?;
        let arr: [u8; 32] = raw.as_slice().try_into()
            .map_err(|_| AppError::Internal("Invalid DEK length".to_string()))?;
        Some(arr)
    } else {
        None
    };

    let uid_bytes = *uuid::Uuid::parse_str(&file.file_uid)
        .map_err(|_| AppError::Internal(format!("Invalid file_uid: {}", file.file_uid)))?
        .as_bytes();

    // Truncate/create destination file fresh
    let _ = File::create(dest_path).map_err(|e| AppError::Internal(format!("Create dest failed: {e}")))?;
    let mut total_plain = 0_u64;

    for part in parts {
        if part.status != "uploaded" || part.telegram_message_id <= 0 {
            return Err(AppError::Internal(format!("Part {} is not fully uploaded", part.part_index)));
        }
        let part_tmp = temp_dir.join(format!("{}.dl_part{:03}", file.file_uid, part.part_index));
        let part_acc = if part.account_id == account.id {
            account.clone()
        } else {
            get_account(conn, part.account_id).await?.unwrap_or_else(|| account.clone())
        };
        let dl_res = transport.download_part(&part_acc, part.telegram_message_id, &part_tmp).await;
        if let Err(e) = dl_res {
            let _ = tokio::fs::remove_file(&part_tmp).await;
            return Err(map_err(e));
        }

        let src = part_tmp.clone();
        let dst = dest_path.to_path_buf();
        let expected_sha = part.part_sha256.clone();
        let part_idx = part.part_index as u16;
        let wrote = tokio::task::spawn_blocking(move || -> Result<u64, AppError> {
            verify_sha256(&src, &expected_sha)?;
            let out_file = OpenOptions::new().create(true).append(true).open(&dst)
                .map_err(|e| AppError::Internal(format!("Open dest append failed: {e}")))?;
            let mut writer = BufWriter::new(out_file);
            let mut reader = BufReader::new(File::open(&src).map_err(|e| AppError::Internal(e.to_string()))?);
            let n = if let Some(dek) = dek_opt {
                decrypt_part_stream(&dek, &uid_bytes, part_idx, reader, &mut writer)?
            } else {
                std::io::copy(&mut reader, &mut writer).map_err(|e| AppError::Internal(e.to_string()))?
            };
            writer.flush().map_err(|e| AppError::Internal(e.to_string()))?;
            Ok(n)
        }).await.map_err(|e| AppError::Internal(e.to_string()))?;

        let _ = tokio::fs::remove_file(&part_tmp).await;
        total_plain += wrote?;
    }

    let check_path = dest_path.to_path_buf();
    let expected_total = file.plaintext_sha256.clone();
    tokio::task::spawn_blocking(move || verify_sha256(&check_path, &expected_total))
        .await.map_err(|e| AppError::Internal(e.to_string()))??;

    Ok(total_plain)
}
