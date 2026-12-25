use crate::crypto::aes_gcm::fill_random_bytes;
use crate::error::AppError;
use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};

pub const HEADER_MAGIC: &[u8; 4] = b"GVTG";
pub const HEADER_VERSION: u8 = 1;
pub const HEADER_SIZE: usize = 48;
pub const DEFAULT_FRAME_SIZE: usize = 1024 * 1024; // 1 MiB inner AEAD frames
pub const FRAME_OVERHEAD: usize = 4 + 16; // u32 length + GCM tag
pub const NONCE_SIZE: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartPlan {
    pub part_index: u16,
    pub total_parts: u16,
    pub plaintext_offset: u64,
    pub plaintext_size: u64,
}

#[derive(Debug, Clone)]
pub struct FrameHeader {
    pub part_index: u16,
    pub total_parts: u16,
    pub file_uid: [u8; 16],
    pub base_nonce: [u8; NONCE_SIZE],
    pub frame_size: u32,
}

/// Computes maximum plaintext bytes that fit into one encrypted part <= `max_encrypted_bytes`.
pub fn max_plaintext_for_part(max_encrypted_bytes: u64, frame_size: usize) -> u64 {
    let fs = frame_size.max(1024) as u64;
    if max_encrypted_bytes <= (HEADER_SIZE as u64) + (FRAME_OVERHEAD as u64) + 1 {
        return 1;
    }
    let body_budget = max_encrypted_bytes - HEADER_SIZE as u64;
    let full_frame_cost = fs + FRAME_OVERHEAD as u64;
    let full_frames = body_budget / full_frame_cost;
    let remainder = body_budget % full_frame_cost;
    let tail_plain = remainder.saturating_sub(FRAME_OVERHEAD as u64);
    (full_frames * fs) + tail_plain
}

/// Splits a file of `plaintext_size` into deterministic parts guaranteed not to exceed `max_encrypted_bytes` after AEAD framing.
pub fn plan_file_parts(plaintext_size: u64, max_encrypted_bytes: u64, frame_size: usize) -> Result<Vec<PartPlan>, AppError> {
    let per_part = max_plaintext_for_part(max_encrypted_bytes, frame_size).max(1);
    if plaintext_size == 0 {
        return Ok(vec![PartPlan {
            part_index: 0,
            total_parts: 1,
            plaintext_offset: 0,
            plaintext_size: 0,
        }]);
    }
    let count = plaintext_size.div_ceil(per_part);
    if count > u16::MAX as u64 {
        return Err(AppError::BadRequest("File requires too many Telegram parts".to_string()));
    }
    let total_parts = count as u16;
    let mut plans = Vec::with_capacity(total_parts as usize);
    let mut offset = 0_u64;
    for idx in 0..total_parts {
        let size = (plaintext_size - offset).min(per_part);
        plans.push(PartPlan {
            part_index: idx,
            total_parts,
            plaintext_offset: offset,
            plaintext_size: size,
        });
        offset += size;
    }
    Ok(plans)
}

fn encode_header_with_magic(magic: &[u8; 4], h: &FrameHeader) -> [u8; HEADER_SIZE] {
    let mut buf = [0_u8; HEADER_SIZE];
    buf[0..4].copy_from_slice(magic);
    buf[4] = HEADER_VERSION;
    buf[5] = 0; // flags
    buf[6..8].copy_from_slice(&h.part_index.to_be_bytes());
    buf[8..10].copy_from_slice(&h.total_parts.to_be_bytes());
    buf[16..32].copy_from_slice(&h.file_uid);
    buf[32..44].copy_from_slice(&h.base_nonce);
    buf[44..48].copy_from_slice(&h.frame_size.to_be_bytes());
    buf
}

fn decode_header_with_magic(expected_magic: &[u8; 4], buf: &[u8; HEADER_SIZE]) -> Result<FrameHeader, AppError> {
    if &buf[0..4] != expected_magic || buf[4] != HEADER_VERSION {
        return Err(AppError::BadRequest("Invalid encrypted stream header".to_string()));
    }
    let part_index = u16::from_be_bytes([buf[6], buf[7]]);
    let total_parts = u16::from_be_bytes([buf[8], buf[9]]);
    let mut file_uid = [0_u8; 16];
    file_uid.copy_from_slice(&buf[16..32]);
    let mut base_nonce = [0_u8; NONCE_SIZE];
    base_nonce.copy_from_slice(&buf[32..44]);
    let frame_size = u32::from_be_bytes([buf[44], buf[45], buf[46], buf[47]]);
    if frame_size == 0 || frame_size > 16 * 1024 * 1024 {
        return Err(AppError::BadRequest("Invalid encrypted frame size".to_string()));
    }
    Ok(FrameHeader { part_index, total_parts, file_uid, base_nonce, frame_size })
}

fn frame_nonce(base: &[u8; NONCE_SIZE], part_index: u16, frame_index: u32) -> [u8; NONCE_SIZE] {
    let mut out = *base;
    let part_bytes = part_index.to_be_bytes();
    let frame_bytes = frame_index.to_be_bytes();
    out[0] ^= part_bytes[0];
    out[1] ^= part_bytes[1];
    out[2] ^= frame_bytes[0];
    out[3] ^= frame_bytes[1];
    out[4] ^= frame_bytes[2];
    out[5] ^= frame_bytes[3];
    out
}

fn frame_aad(file_uid: &[u8; 16], part_index: u16, frame_index: u32, is_final: bool) -> [u8; 23] {
    let mut aad = [0_u8; 23];
    aad[0..16].copy_from_slice(file_uid);
    aad[16..18].copy_from_slice(&part_index.to_be_bytes());
    aad[18..22].copy_from_slice(&frame_index.to_be_bytes());
    aad[22] = u8::from(is_final);
    aad
}

/// Encrypts `plain_bytes_limit` from `reader` into one authenticated part, returning `(encrypted_bytes, part_sha256_hex)`.
#[allow(clippy::too_many_arguments)]
pub fn encrypt_part_stream<R: Read, W: Write>(
    dek: &[u8; 32],
    file_uid: &[u8; 16],
    part_index: u16,
    total_parts: u16,
    plain_bytes_limit: u64,
    frame_size: usize,
    reader: R,
    writer: W,
) -> Result<(u64, String), AppError> {
    encrypt_part_stream_with_magic(
        HEADER_MAGIC, dek, file_uid, part_index, total_parts, plain_bytes_limit, frame_size, reader, writer,
    )
}

/// Encrypts `plain_bytes_limit` from `reader` into one authenticated part with a custom 4-byte magic.
#[allow(clippy::too_many_arguments)]
pub fn encrypt_part_stream_with_magic<R: Read, W: Write>(
    magic: &[u8; 4],
    dek: &[u8; 32],
    file_uid: &[u8; 16],
    part_index: u16,
    total_parts: u16,
    plain_bytes_limit: u64,
    frame_size: usize,
    mut reader: R,
    mut writer: W,
) -> Result<(u64, String), AppError> {
    let cipher = Aes256Gcm::new_from_slice(dek)
        .map_err(|e| AppError::Internal(format!("Cipher init failed: {e}")))?;
    let mut base_nonce = [0_u8; NONCE_SIZE];
    fill_random_bytes(&mut base_nonce).map_err(AppError::Internal)?;

    let header = encode_header_with_magic(magic, &FrameHeader {
        part_index, total_parts, file_uid: *file_uid, base_nonce, frame_size: frame_size as u32,
    });
    let mut hasher = Sha256::new();
    writer.write_all(&header).map_err(|e| AppError::Internal(format!("Header write failed: {e}")))?;
    hasher.update(header);
    let mut encrypted_written = HEADER_SIZE as u64;

    let mut remaining = plain_bytes_limit;
    let mut frame_index = 0_u32;
    let mut buf = vec![0_u8; frame_size.max(1024)];

    loop {
        let to_read = (remaining as usize).min(buf.len());
        let read_n = if to_read == 0 {
            0
        } else {
            let mut filled = 0;
            while filled < to_read {
                let n = reader.read(&mut buf[filled..to_read])
                    .map_err(|e| AppError::Internal(format!("Plaintext read failed: {e}")))?;
                if n == 0 { break; }
                filled += n;
            }
            filled
        };
        remaining = remaining.saturating_sub(read_n as u64);
        let is_final = remaining == 0;
        let nonce = frame_nonce(&base_nonce, part_index, frame_index);
        let aad = frame_aad(file_uid, part_index, frame_index, is_final);
        let ct = cipher
            .encrypt(Nonce::from_slice(&nonce), Payload { msg: &buf[..read_n], aad: &aad })
            .map_err(|e| AppError::Internal(format!("Frame encrypt failed: {e}")))?;

        let len_bytes = (read_n as u32).to_be_bytes();
        writer.write_all(&len_bytes).map_err(|e| AppError::Internal(format!("Frame len write failed: {e}")))?;
        writer.write_all(&ct).map_err(|e| AppError::Internal(format!("Frame write failed: {e}")))?;
        hasher.update(len_bytes);
        hasher.update(&ct);
        encrypted_written += (4 + ct.len()) as u64;
        frame_index = frame_index.checked_add(1).ok_or_else(|| AppError::Internal("Frame counter overflow".to_string()))?;
        if is_final { break; }
    }
    Ok((encrypted_written, hex::encode(hasher.finalize())))
}

/// Decrypts one authenticated part stream verifying header, `expected_file_uid`, `expected_part_index`, and final frame marker.
pub fn decrypt_part_stream<R: Read, W: Write>(
    dek: &[u8; 32],
    expected_file_uid: &[u8; 16],
    expected_part_index: u16,
    reader: R,
    writer: W,
) -> Result<u64, AppError> {
    decrypt_part_stream_with_magic(HEADER_MAGIC, dek, expected_file_uid, expected_part_index, reader, writer)
}

/// Decrypts one authenticated part stream with a custom 4-byte magic.
pub fn decrypt_part_stream_with_magic<R: Read, W: Write>(
    expected_magic: &[u8; 4],
    dek: &[u8; 32],
    expected_file_uid: &[u8; 16],
    expected_part_index: u16,
    mut reader: R,
    mut writer: W,
) -> Result<u64, AppError> {
    let mut header_buf = [0_u8; HEADER_SIZE];
    reader.read_exact(&mut header_buf)
        .map_err(|e| AppError::BadRequest(format!("Truncated part header: {e}")))?;
    let header = decode_header_with_magic(expected_magic, &header_buf)?;
    if &header.file_uid != expected_file_uid || header.part_index != expected_part_index {
        return Err(AppError::BadRequest("Encrypted part identity or order mismatch".to_string()));
    }
    let cipher = Aes256Gcm::new_from_slice(dek)
        .map_err(|e| AppError::Internal(format!("Cipher init failed: {e}")))?;

    let mut frame_index = 0_u32;
    let mut plaintext_written = 0_u64;
    let mut saw_final = false;
    let mut len_buf = [0_u8; 4];

    loop {
        match reader.read_exact(&mut len_buf) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(AppError::Internal(format!("Frame header read failed: {e}"))),
        }
        let plain_len = u32::from_be_bytes(len_buf) as usize;
        if plain_len > header.frame_size as usize {
            return Err(AppError::BadRequest("Frame exceeds declared frame size".to_string()));
        }
        let mut ct = vec![0_u8; plain_len + 16];
        reader.read_exact(&mut ct)
            .map_err(|e| AppError::BadRequest(format!("Truncated encrypted frame: {e}")))?;

        let nonce = frame_nonce(&header.base_nonce, header.part_index, frame_index);
        let aad_final = frame_aad(&header.file_uid, header.part_index, frame_index, true);
        let aad_mid = frame_aad(&header.file_uid, header.part_index, frame_index, false);

        let (plain, is_final) = if let Ok(p) = cipher.decrypt(Nonce::from_slice(&nonce), Payload { msg: &ct, aad: &aad_mid }) {
            (p, false)
        } else if let Ok(p) = cipher.decrypt(Nonce::from_slice(&nonce), Payload { msg: &ct, aad: &aad_final }) {
            (p, true)
        } else {
            return Err(AppError::BadRequest("Decryption failed: wrong key or corrupted frame".to_string()));
        };

        writer.write_all(&plain).map_err(|e| AppError::Internal(format!("Plaintext write failed: {e}")))?;
        plaintext_written += plain.len() as u64;
        frame_index += 1;
        if is_final {
            saw_final = true;
            let mut extra = [0_u8; 1];
            if reader.read(&mut extra).unwrap_or(0) > 0 {
                return Err(AppError::BadRequest("Unexpected trailing bytes after final frame".to_string()));
            }
            break;
        }
    }
    if !saw_final {
        return Err(AppError::BadRequest("Truncated ciphertext: missing final frame".to_string()));
    }
    Ok(plaintext_written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn multipart_roundtrip_and_size_guarantee() {
        let dek = [9_u8; 32];
        let uid = *uuid::Uuid::new_v4().as_bytes();
        let data: Vec<u8> = (0..180_000_usize).map(|i| (i % 251) as u8).collect();
        let max_part = 64 * 1024;
        let plans = plan_file_parts(data.len() as u64, max_part, 16 * 1024).unwrap();
        assert!(plans.len() >= 3);

        let mut recovered = Vec::new();
        for p in &plans {
            let slice = &data[p.plaintext_offset as usize..(p.plaintext_offset + p.plaintext_size) as usize];
            let mut enc = Vec::new();
            let (enc_len, _) = encrypt_part_stream(&dek, &uid, p.part_index, p.total_parts, p.plaintext_size, 16 * 1024, Cursor::new(slice), &mut enc).unwrap();
            assert_eq!(enc_len, enc.len() as u64);
            assert!(enc_len <= max_part, "part {} exceeded limit: {}", p.part_index, enc_len);
            decrypt_part_stream(&dek, &uid, p.part_index, Cursor::new(&enc), &mut recovered).unwrap();
        }
        assert_eq!(recovered, data);
    }

    #[test]
    fn rejects_wrong_key_tamper_truncation_and_part_swap() {
        let dek = [3_u8; 32];
        let wrong_dek = [4_u8; 32];
        let uid = *uuid::Uuid::new_v4().as_bytes();
        let payload = vec![42_u8; 40_000];
        let mut enc = Vec::new();
        encrypt_part_stream(&dek, &uid, 0, 2, payload.len() as u64, 16 * 1024, Cursor::new(&payload), &mut enc).unwrap();

        assert!(decrypt_part_stream(&wrong_dek, &uid, 0, Cursor::new(&enc), &mut Vec::new()).is_err());
        assert!(decrypt_part_stream(&dek, &uid, 1, Cursor::new(&enc), &mut Vec::new()).is_err());
        assert!(decrypt_part_stream(&dek, &[0_u8; 16], 0, Cursor::new(&enc), &mut Vec::new()).is_err());

        let mut tampered = enc.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert!(decrypt_part_stream(&dek, &uid, 0, Cursor::new(&tampered), &mut Vec::new()).is_err());

        let truncated = &enc[..enc.len() - 10];
        assert!(decrypt_part_stream(&dek, &uid, 0, Cursor::new(truncated), &mut Vec::new()).is_err());
    }
}
