use super::engine::FileStorage;
use super::object_ops::ObjectMeta;
use super::object_stream_ops::{
    open_object_byte_stream, open_object_range_stream, parse_byte_range, resolve_disk_file_path,
    STREAM_CHUNK_BYTES,
};
use crate::error::AppError;
use axum::body::Body;
use axum::http::StatusCode;
use bytes::Bytes;
use flate2::read::GzDecoder;
use futures_util::Stream;
use std::io::Read;
use std::path::PathBuf;
use tokio::sync::mpsc;

const GZIP_CHANNEL_DEPTH: usize = 4;

pub enum StreamableObject {
    Raw {
        path: PathBuf,
        total_len: i64,
        meta: ObjectMeta,
    },
    Gzip {
        path: PathBuf,
        original_len: Option<i64>,
        meta: ObjectMeta,
    },
}

impl StreamableObject {
    pub fn meta(&self) -> &ObjectMeta {
        match self {
            StreamableObject::Raw { meta, .. } | StreamableObject::Gzip { meta, .. } => meta,
        }
    }

    pub fn into_meta(self) -> ObjectMeta {
        match self {
            StreamableObject::Raw { meta, .. } | StreamableObject::Gzip { meta, .. } => meta,
        }
    }
}

impl FileStorage {
    /// Resolves either a raw local file or a non-encrypted gzip file for constant-memory streaming.
    pub async fn resolve_streamable_object(
        &self,
        bucket: &str,
        key: &str,
        version_id: Option<&str>,
    ) -> Result<Option<StreamableObject>, AppError> {
        super::object_ops::validate_storage_path(bucket, key)?;
        let meta = self.stat_object(bucket, key, version_id).await?;
        if key.ends_with('/')
            || meta.content_type == "application/x-directory"
            || meta.encryption_type.is_some()
        {
            return Ok(None);
        }

        let is_gzip = meta.compression_type.as_deref() == Some("gzip");
        if meta.compression_type.is_some() && !is_gzip {
            return Ok(None);
        }

        let v_id_raw = if version_id.unwrap_or("").is_empty() {
            &meta.version_id
        } else {
            version_id.unwrap_or("")
        };
        let v_id = v_id_raw.trim_matches('\'');
        let (file_path, fs_len) = resolve_disk_file_path(self, bucket, key, v_id).await?;

        if is_gzip {
            let original_len = (meta.size > 0).then_some(meta.size);
            Ok(Some(StreamableObject::Gzip {
                path: file_path,
                original_len,
                meta,
            }))
        } else {
            Ok(Some(StreamableObject::Raw {
                path: file_path,
                total_len: fs_len,
                meta,
            }))
        }
    }
}

/// Builds `(status, content_range, optional_content_length, streaming_body)` for a resolved object.
pub fn build_stream_response_parts(
    obj: &StreamableObject,
    range_header: Option<&str>,
) -> Result<(StatusCode, Option<String>, Option<u64>, Body), AppError> {
    match obj {
        StreamableObject::Raw { path, total_len, .. } => {
            if let Some(rh) = range_header {
                let (start, end) = parse_byte_range(rh, *total_len)?;
                let len = end - start + 1;
                Ok((
                    StatusCode::PARTIAL_CONTENT,
                    Some(format!("bytes {start}-{end}/{total_len}")),
                    Some(len),
                    Body::from_stream(open_object_range_stream(path.clone(), start, len)),
                ))
            } else {
                Ok((
                    StatusCode::OK,
                    None,
                    Some((*total_len).max(0) as u64),
                    Body::from_stream(open_object_byte_stream(path.clone())),
                ))
            }
        }
        StreamableObject::Gzip {
            path,
            original_len,
            ..
        } => {
            if let (Some(rh), Some(total)) = (range_header, *original_len) {
                let (start, end) = parse_byte_range(rh, total)?;
                let len = end - start + 1;
                Ok((
                    StatusCode::PARTIAL_CONTENT,
                    Some(format!("bytes {start}-{end}/{total}")),
                    Some(len),
                    Body::from_stream(open_gzip_range_stream(path.clone(), start, Some(len))),
                ))
            } else {
                Ok((
                    StatusCode::OK,
                    None,
                    original_len.map(|n| n.max(0) as u64),
                    Body::from_stream(open_gzip_range_stream(path.clone(), 0, None)),
                ))
            }
        }
    }
}

/// Streams a gzip-compressed file (or raw file if magic bytes do not match gzip) in bounded memory
/// by running `GzDecoder` on a blocking thread connected to a bounded `mpsc` channel.
pub fn open_gzip_range_stream(
    path: PathBuf,
    start: u64,
    length: Option<u64>,
) -> impl Stream<Item = Result<Bytes, std::io::Error>> + Send + 'static {
    let (tx, mut rx) = mpsc::channel::<Result<Bytes, std::io::Error>>(GZIP_CHANNEL_DEPTH);
    tokio::task::spawn_blocking(move || {
        let mut file = match std::fs::File::open(&path) {
            Ok(f) => f,
            Err(e) => {
                let _ = tx.blocking_send(Err(e));
                return;
            }
        };
        let mut magic = [0u8; 2];
        let magic_len = file.read(&mut magic).unwrap_or(0);
        let is_real_gzip = magic_len == 2 && magic == [0x1f, 0x8b];
        let prefix = std::io::Cursor::new(magic[..magic_len].to_vec());
        let chained = prefix.chain(file);
        if is_real_gzip {
            let mut decoder = GzDecoder::new(chained);
            pump_reader(&mut decoder, start, length, &tx);
        } else {
            let mut raw = chained;
            pump_reader(&mut raw, start, length, &tx);
        }
    });

    async_stream::stream! {
        while let Some(item) = rx.recv().await {
            yield item;
        }
    }
}

fn pump_reader<R: Read>(
    reader: &mut R,
    start: u64,
    length: Option<u64>,
    tx: &mpsc::Sender<Result<Bytes, std::io::Error>>,
) {
    let mut skip_remaining = start;
    if skip_remaining > 0 {
        let mut scratch = vec![0u8; 64 * 1024];
        while skip_remaining > 0 {
            let want = (skip_remaining as usize).min(scratch.len());
            match reader.read(&mut scratch[..want]) {
                Ok(0) => return,
                Ok(n) => skip_remaining -= n as u64,
                Err(e) => {
                    let _ = tx.blocking_send(Err(e));
                    return;
                }
            }
        }
    }

    let mut remaining = length;
    let mut buf = vec![0u8; STREAM_CHUNK_BYTES];
    loop {
        if remaining == Some(0) {
            break;
        }
        let max_read = remaining
            .map(|r| (r as usize).min(buf.len()))
            .unwrap_or(buf.len());
        match reader.read(&mut buf[..max_read]) {
            Ok(0) => break,
            Ok(n) => {
                if let Some(ref mut rem) = remaining {
                    *rem = rem.saturating_sub(n as u64);
                }
                if tx.blocking_send(Ok(Bytes::copy_from_slice(&buf[..n]))).is_err() {
                    break;
                }
            }
            Err(e) => {
                let _ = tx.blocking_send(Err(e));
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::open_gzip_range_stream;
    use crate::storage::object_stream_ops::{open_object_byte_stream, open_object_range_stream};
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use futures_util::StreamExt;
    use std::io::Write;

    #[tokio::test]
    async fn streams_large_gzip_and_raw_ranges_across_chunks() {
        let tmp = std::env::temp_dir().join(format!("grav_stream_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();

        let original: Vec<u8> = (0..1_200_000).map(|i| (i % 251) as u8).collect();
        let gz_path = tmp.join("big.gz");
        let mut enc = GzEncoder::new(std::fs::File::create(&gz_path).unwrap(), Compression::fast());
        enc.write_all(&original).unwrap();
        enc.finish().unwrap();

        // Full gzip stream
        let mut stream = Box::pin(open_gzip_range_stream(gz_path.clone(), 0, None));
        let mut got = Vec::new();
        while let Some(chunk) = stream.next().await {
            got.extend_from_slice(&chunk.unwrap());
        }
        assert_eq!(got, original);

        // Partial gzip range crossing 512 KiB boundary
        let mut rstream = Box::pin(open_gzip_range_stream(gz_path, 520_000, Some(20_000)));
        let mut rgot = Vec::new();
        while let Some(chunk) = rstream.next().await {
            rgot.extend_from_slice(&chunk.unwrap());
        }
        assert_eq!(rgot, original[520_000..540_000]);

        // Raw stream & range stream (512 KiB chunks)
        let raw_path = tmp.join("big.bin");
        std::fs::write(&raw_path, &original).unwrap();
        let mut bstream = Box::pin(open_object_byte_stream(raw_path.clone()));
        let mut bgot = Vec::new();
        while let Some(chunk) = bstream.next().await {
            bgot.extend_from_slice(&chunk.unwrap());
        }
        assert_eq!(bgot, original);

        let mut rrstream = Box::pin(open_object_range_stream(raw_path, 500_000, 100_000));
        let mut rrgot = Vec::new();
        while let Some(chunk) = rrstream.next().await {
            rrgot.extend_from_slice(&chunk.unwrap());
        }
        assert_eq!(rrgot, original[500_000..600_000]);

        // Plain file mislabeled as gzip falls back to raw bytes
        let fake_gz = tmp.join("plain.txt");
        std::fs::write(&fake_gz, b"plain-fallback").unwrap();
        let mut fstream = Box::pin(open_gzip_range_stream(fake_gz, 0, None));
        let mut fgot = Vec::new();
        while let Some(chunk) = fstream.next().await {
            fgot.extend_from_slice(&chunk.unwrap());
        }
        assert_eq!(fgot, b"plain-fallback");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
