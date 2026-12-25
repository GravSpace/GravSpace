use crate::crypto::aes_gcm::fill_random_bytes;
use crate::db::telegram_accounts::{add_account_used_bytes, TelegramAccountRecord};
use crate::db::telegram_files::{
    get_file_by_uid, list_file_parts, upsert_file, upsert_file_part, UpsertFilePart,
    UpsertTelegramFile,
};
use crate::error::AppError;
use crate::telegram::crypto_frame::{encrypt_part_stream, plan_file_parts, DEFAULT_FRAME_SIZE};
use crate::telegram::key_manager::{wrap_bytes, TelegramKeyRing};
use crate::telegram::transport::{TelegramTransport, TransportError};
use libsql::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramFileManifest {
    pub version: u8,
    pub file_uid: String,
    pub name: String,
    pub virtual_path: String,
    pub mime_type: String,
    pub plaintext_size: u64,
    pub encrypted_size: u64,
    pub plaintext_sha256: String,
    pub is_encrypted: bool,
    pub wrapped_dek: String,
    pub key_version: i64,
    pub total_parts: u16,
    pub parts: Vec<ManifestPartEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestPartEntry {
    pub part_index: u16,
    pub telegram_message_id: i64,
    pub plaintext_offset: u64,
    pub plaintext_size: u64,
    pub encrypted_size: u64,
    pub part_sha256: String,
}

pub struct UploadRequest<'a> {
    pub file_uid: Option<&'a str>,
    pub virtual_path: &'a str,
    pub file_name: &'a str,
    pub mime_type: &'a str,
    pub source_path: &'a Path,
    pub temp_dir: &'a Path,
    pub encrypt: bool,
    pub source_bucket: Option<&'a str>,
    pub source_key: Option<&'a str>,
}

#[derive(Debug, Clone)]
pub struct UploadOutcome {
    pub file_id: i64,
    pub file_uid: String,
    pub total_parts: u16,
    pub encrypted_size: u64,
    pub plaintext_size: u64,
    pub plaintext_sha256: String,
}

pub struct UploadProgress {
    pub file_uid: String,
    pub completed_parts: u16,
    pub total_parts: u16,
    pub uploaded_bytes: u64,
}

fn sha256_file(path: &Path) -> Result<(u64, String), AppError> {
    let f = File::open(path).map_err(|e| AppError::Internal(format!("Open source failed: {e}")))?;
    let mut reader = BufReader::with_capacity(256 * 1024, f);
    let mut hasher = Sha256::new();
    let mut total = 0_u64;
    let mut buf = vec![0_u8; 256 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| AppError::Internal(format!("Read source failed: {e}")))?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    Ok((total, hex::encode(hasher.finalize())))
}

fn copy_plain_slice(src: &Path, dst: &Path, offset: u64, len: u64) -> Result<(u64, String), AppError> {
    let mut f = File::open(src).map_err(|e| AppError::Internal(format!("Open slice src failed: {e}")))?;
    f.seek(SeekFrom::Start(offset)).map_err(|e| AppError::Internal(format!("Seek slice failed: {e}")))?;
    let out = File::create(dst).map_err(|e| AppError::Internal(format!("Create slice dst failed: {e}")))?;
    let mut writer = BufWriter::new(out);
    let mut hasher = Sha256::new();
    let mut remaining = len;
    let mut buf = vec![0_u8; 256 * 1024];
    while remaining > 0 {
        let to_read = (remaining as usize).min(buf.len());
        let n = f.read(&mut buf[..to_read]).map_err(|e| AppError::Internal(format!("Read slice failed: {e}")))?;
        if n == 0 { break; }
        std::io::Write::write_all(&mut writer, &buf[..n]).map_err(|e| AppError::Internal(format!("Write slice failed: {e}")))?;
        hasher.update(&buf[..n]);
        remaining -= n as u64;
    }
    std::io::Write::flush(&mut writer).map_err(|e| AppError::Internal(format!("Flush slice failed: {e}")))?;
    Ok((len - remaining, hex::encode(hasher.finalize())))
}

fn map_transport_err(err: TransportError) -> AppError {
    match err {
        TransportError::FloodWait(secs) => AppError::TooManyRequests(format!("Telegram flood wait ({secs}s)")),
        TransportError::Auth(msg) => AppError::BadRequest(msg),
        TransportError::PasswordRequired => AppError::BadRequest("Telegram 2FA password required".to_string()),
        TransportError::Other(msg) => AppError::Internal(msg),
    }
}

fn parse_uid_bytes(uid: &str) -> Result<[u8; 16], AppError> {
    let parsed = uuid::Uuid::parse_str(uid)
        .map_err(|_| AppError::Internal(format!("Invalid file_uid UUID: {uid}")))?;
    Ok(*parsed.as_bytes())
}

/// Encrypts (optional), splits >2GB files cleanly below Telegram's limit, uploads parts with resume support, and persists manifest.
pub async fn upload_file_multipart<F>(
    conn: &Connection,
    transport: &dyn TelegramTransport,
    key_ring: &TelegramKeyRing,
    account: &TelegramAccountRecord,
    req: &UploadRequest<'_>,
    mut on_progress: F,
) -> Result<UploadOutcome, AppError>
where
    F: FnMut(UploadProgress) + Send,
{
    tokio::fs::create_dir_all(req.temp_dir).await
        .map_err(|e| AppError::Internal(format!("Create temp dir failed: {e}")))?;

    let src_path = req.source_path.to_path_buf();
    let (plain_size, plain_sha256) = tokio::task::spawn_blocking(move || sha256_file(&src_path))
        .await
        .map_err(|e| AppError::Internal(format!("Hash task failed: {e}")))??;

    let max_part = account.max_part_bytes.max(16 * 1024) as u64;
    let frame_size = DEFAULT_FRAME_SIZE.min((max_part / 2).max(1024) as usize);
    let plans = plan_file_parts(plain_size, max_part, frame_size)?;
    let total_parts = plans.len() as u16;

    let file_uid = req.file_uid.filter(|s| !s.is_empty()).map(str::to_string)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let uid_bytes = parse_uid_bytes(&file_uid)?;

    let existing = get_file_by_uid(conn, &file_uid).await?;
    let (dek_opt, wrapped_dek, key_version) = if req.encrypt {
        if let Some(prev) = existing.as_ref().filter(|f| f.is_encrypted && !f.wrapped_dek.is_empty()) {
            let kek = key_ring.kek_for_version(prev.key_version).await?;
            let dek_vec = crate::telegram::key_manager::unwrap_bytes(&kek, &prev.wrapped_dek)?;
            let dek: [u8; 32] = dek_vec.as_slice().try_into()
                .map_err(|_| AppError::Internal("Invalid DEK length".to_string()))?;
            (Some(dek), prev.wrapped_dek.clone(), prev.key_version)
        } else {
            let (ver, kek) = key_ring.active_kek().await?;
            let mut dek = [0_u8; 32];
            fill_random_bytes(&mut dek).map_err(AppError::Internal)?;
            let wrapped = wrap_bytes(&kek, &dek)?;
            (Some(dek), wrapped, ver)
        }
    } else {
        (None, String::new(), 0)
    };

    let file_id = upsert_file(conn, &UpsertTelegramFile {
        file_uid: &file_uid, account_id: account.id, virtual_path: req.virtual_path,
        name: req.file_name, mime_type: req.mime_type, is_folder: false,
        plaintext_size: plain_size as i64, encrypted_size: 0, plaintext_sha256: &plain_sha256,
        total_parts: i64::from(total_parts), is_encrypted: req.encrypt, wrapped_dek: &wrapped_dek,
        key_version, manifest_msg_id: existing.as_ref().and_then(|e| e.manifest_msg_id),
        source_bucket: req.source_bucket, source_key: req.source_key,
    }).await?;

    let uploaded_map: HashMap<i64, _> = list_file_parts(conn, file_id).await?
        .into_iter().filter(|p| p.status == "uploaded" && p.telegram_message_id > 0)
        .map(|p| (p.part_index, p)).collect();

    let mut manifest_parts = Vec::with_capacity(plans.len());
    let mut total_enc_bytes = 0_u64;
    let mut completed_parts = 0_u16;

    for plan in &plans {
        if let Some(prev_part) = uploaded_map.get(&i64::from(plan.part_index)) {
            total_enc_bytes += prev_part.encrypted_size as u64;
            completed_parts += 1;
            manifest_parts.push(ManifestPartEntry {
                part_index: plan.part_index,
                telegram_message_id: prev_part.telegram_message_id,
                plaintext_offset: plan.plaintext_offset,
                plaintext_size: plan.plaintext_size,
                encrypted_size: prev_part.encrypted_size as u64,
                part_sha256: prev_part.part_sha256.clone(),
            });
            continue;
        }

        let part_path: PathBuf = req.temp_dir.join(format!("{file_uid}.part{:03}.{}", plan.part_index, if req.encrypt { "tgenc" } else { "bin" }));
        let src = req.source_path.to_path_buf();
        let dst = part_path.clone();
        let offset = plan.plaintext_offset;
        let len = plan.plaintext_size;
        let p_idx = plan.part_index;
        let t_parts = plan.total_parts;

        let (part_bytes, part_sha) = tokio::task::spawn_blocking(move || -> Result<(u64, String), AppError> {
            if let Some(dek) = dek_opt {
                let mut reader = File::open(&src).map_err(|e| AppError::Internal(format!("Open part src failed: {e}")))?;
                reader.seek(SeekFrom::Start(offset)).map_err(|e| AppError::Internal(format!("Seek part src failed: {e}")))?;
                let writer = BufWriter::new(File::create(&dst).map_err(|e| AppError::Internal(format!("Create part file failed: {e}")))?);
                encrypt_part_stream(&dek, &uid_bytes, p_idx, t_parts, len, frame_size, reader, writer)
            } else {
                copy_plain_slice(&src, &dst, offset, len)
            }
        }).await.map_err(|e| AppError::Internal(format!("Part prep task failed: {e}")))??;

        let tg_name = if total_parts > 1 {
            format!("{}.part{:03}of{:03}.{}", req.file_name, plan.part_index + 1, total_parts, if req.encrypt { "tgenc" } else { "bin" })
        } else {
            format!("{}{}", req.file_name, if req.encrypt { ".tgenc" } else { "" })
        };
        let caption = format!("gravspace:{file_uid}:{}:{total_parts}:{}", plan.part_index, if req.encrypt { "enc" } else { "raw" });
        let up_res = transport.upload_part(account, &part_path, &tg_name, &caption).await;
        let _ = tokio::fs::remove_file(&part_path).await;
        let uploaded = up_res.map_err(map_transport_err)?;

        upsert_file_part(conn, &UpsertFilePart {
            file_id, part_index: i64::from(plan.part_index), total_parts: i64::from(total_parts),
            account_id: account.id, telegram_message_id: uploaded.message_id,
            plaintext_offset: plan.plaintext_offset as i64, plaintext_size: plan.plaintext_size as i64,
            encrypted_size: part_bytes as i64, part_sha256: &part_sha, status: "uploaded",
        }).await?;

        total_enc_bytes += part_bytes;
        completed_parts += 1;
        manifest_parts.push(ManifestPartEntry {
            part_index: plan.part_index,
            telegram_message_id: uploaded.message_id,
            plaintext_offset: plan.plaintext_offset,
            plaintext_size: plan.plaintext_size,
            encrypted_size: part_bytes,
            part_sha256: part_sha,
        });
        on_progress(UploadProgress {
            file_uid: file_uid.clone(), completed_parts, total_parts, uploaded_bytes: total_enc_bytes,
        });
    }

    let manifest_msg_id = if total_parts > 1 {
        let manifest = TelegramFileManifest {
            version: 1, file_uid: file_uid.clone(), name: req.file_name.to_string(),
            virtual_path: req.virtual_path.to_string(), mime_type: req.mime_type.to_string(),
            plaintext_size: plain_size, encrypted_size: total_enc_bytes,
            plaintext_sha256: plain_sha256.clone(), is_encrypted: req.encrypt,
            wrapped_dek: wrapped_dek.clone(), key_version, total_parts, parts: manifest_parts,
        };
        let manifest_path = req.temp_dir.join(format!("{file_uid}.tgmanifest.json"));
        let raw_json = serde_json::to_vec(&manifest).map_err(|e| AppError::Internal(e.to_string()))?;
        let final_path = if let Some(dek) = dek_opt {
            let enc_path = req.temp_dir.join(format!("{file_uid}.tgmanifest.json.enc"));
            let enc_clone = enc_path.clone();
            let raw_len = raw_json.len() as u64;
            tokio::task::spawn_blocking(move || {
                let w = BufWriter::new(File::create(&enc_clone).map_err(|e| AppError::Internal(e.to_string()))?);
                encrypt_part_stream(&dek, &uid_bytes, u16::MAX, 1, raw_len, DEFAULT_FRAME_SIZE, std::io::Cursor::new(raw_json), w)
            }).await.map_err(|e| AppError::Internal(e.to_string()))??;
            enc_path
        } else {
            tokio::fs::write(&manifest_path, &raw_json).await.map_err(|e| AppError::Internal(e.to_string()))?;
            manifest_path
        };
        let m_name = format!("{file_uid}.tgmanifest.json{}", if req.encrypt { ".enc" } else { "" });
        let up = transport.upload_part(account, &final_path, &m_name, &format!("gravspace-manifest:{file_uid}")).await;
        let _ = tokio::fs::remove_file(&final_path).await;
        Some(up.map_err(map_transport_err)?.message_id)
    } else {
        None
    };

    upsert_file(conn, &UpsertTelegramFile {
        file_uid: &file_uid, account_id: account.id, virtual_path: req.virtual_path,
        name: req.file_name, mime_type: req.mime_type, is_folder: false,
        plaintext_size: plain_size as i64, encrypted_size: total_enc_bytes as i64,
        plaintext_sha256: &plain_sha256, total_parts: i64::from(total_parts),
        is_encrypted: req.encrypt, wrapped_dek: &wrapped_dek, key_version,
        manifest_msg_id, source_bucket: req.source_bucket, source_key: req.source_key,
    }).await?;
    let _ = add_account_used_bytes(conn, account.id, total_enc_bytes as i64).await;

    Ok(UploadOutcome {
        file_id, file_uid, total_parts, encrypted_size: total_enc_bytes,
        plaintext_size: plain_size, plaintext_sha256: plain_sha256,
    })
}
