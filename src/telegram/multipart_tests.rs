use crate::db::telegram_accounts::{upsert_account, UpsertTelegramAccount};
use crate::db::telegram_files::{delete_file_record, get_file, list_file_parts};
use crate::db::Database;
use crate::telegram::key_manager::TelegramKeyRing;
use crate::telegram::multipart_download::download_and_reassemble_file;
use crate::telegram::multipart_upload::{upload_file_multipart, UploadRequest};
use crate::telegram::transport::{ChannelInfo, TelegramTransport, TransportError, UploadedPart};
use async_trait::async_trait;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

struct MockTransport {
    next_id: AtomicI64,
    fail_on_upload_call: AtomicUsize,
    upload_calls: AtomicUsize,
    store: Arc<Mutex<HashMap<i64, Vec<u8>>>>,
}

impl MockTransport {
    fn new(fail_on_call: usize) -> Self {
        Self {
            next_id: AtomicI64::new(100),
            fail_on_upload_call: AtomicUsize::new(fail_on_call),
            upload_calls: AtomicUsize::new(0),
            store: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

#[async_trait]
impl TelegramTransport for MockTransport {
    async fn upload_part(&self, _acc: &crate::db::telegram_accounts::TelegramAccountRecord, path: &Path, _name: &str, _cap: &str) -> Result<UploadedPart, TransportError> {
        let call_n = self.upload_calls.fetch_add(1, Ordering::SeqCst) + 1;
        let fail_at = self.fail_on_upload_call.load(Ordering::SeqCst);
        if fail_at > 0 && call_n == fail_at {
            self.fail_on_upload_call.store(0, Ordering::SeqCst);
            return Err(TransportError::Other("Simulated network drop on part".to_string()));
        }
        let bytes = std::fs::read(path).map_err(|e| TransportError::Other(e.to_string()))?;
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let len = bytes.len() as u64;
        self.store.lock().unwrap().insert(id, bytes);
        Ok(UploadedPart { message_id: id, size_bytes: len })
    }

    async fn download_part(&self, _acc: &crate::db::telegram_accounts::TelegramAccountRecord, msg_id: i64, dest: &Path) -> Result<u64, TransportError> {
        let bytes = self.store.lock().unwrap().get(&msg_id).cloned()
            .ok_or_else(|| TransportError::Other(format!("Missing mock msg {msg_id}")))?;
        std::fs::write(dest, &bytes).map_err(|e| TransportError::Other(e.to_string()))?;
        Ok(bytes.len() as u64)
    }

    async fn delete_messages(&self, _acc: &crate::db::telegram_accounts::TelegramAccountRecord, ids: &[i64]) -> Result<(), TransportError> {
        let mut s = self.store.lock().unwrap();
        for id in ids { s.remove(id); }
        Ok(())
    }

    async fn create_backup_channel(&self, _acc: &crate::db::telegram_accounts::TelegramAccountRecord, title: &str) -> Result<ChannelInfo, TransportError> {
        Ok(ChannelInfo { channel_id: 1, access_hash: 1, title: title.to_string() })
    }
}

#[tokio::test]
async fn multipart_encrypt_split_resume_and_reassemble_roundtrip() {
    let tmp = std::env::temp_dir().join(format!("grav_tg_mp_{}", uuid::Uuid::new_v4()));
    let temp_dir = tmp.join("parts");
    std::fs::create_dir_all(&temp_dir).unwrap();
    let db = Database::open_telegram(tmp.join("tg.db").to_str().unwrap()).await.unwrap();
    let conn = db.conn().unwrap();

    let acc_id = upsert_account(&conn, &UpsertTelegramAccount {
        tg_user_id: 777, phone_masked: "+***1234", username: "tester", display_name: "Tester",
        session_enc: "enc", storage_peer_type: "channel", storage_channel_id: 55,
        storage_access_hash: 99, storage_channel_title: "Backup", is_premium: false,
        max_part_bytes: 64 * 1024, // force auto-split on ~180 KiB file
    }).await.unwrap();
    let acc = crate::db::telegram_accounts::get_account(&conn, acc_id).await.unwrap().unwrap();

    let ring = TelegramKeyRing::new();
    ring.setup_initial_key(&conn, "super-strong-passphrase", "stored", 0).await.unwrap();

    let src = tmp.join("source.bin");
    let original: Vec<u8> = (0..180_000_usize).map(|i| ((i * 31) % 256) as u8).collect();
    std::fs::write(&src, &original).unwrap();

    let transport = MockTransport::new(2); // fail on part 2 first time
    let fixed_uid = uuid::Uuid::new_v4().to_string();
    let first = upload_file_multipart(&conn, &transport, &ring, &acc, &UploadRequest {
        file_uid: Some(&fixed_uid), virtual_path: "backups/source.bin", file_name: "source.bin",
        mime_type: "application/octet-stream", source_path: &src, temp_dir: &temp_dir,
        encrypt: true, source_bucket: Some("b"), source_key: Some("source.bin"),
    }, |_| {}).await;
    assert!(first.is_err(), "expected simulated failure on part 2");

    // Resume using the same file_uid — part 1 stays uploaded and is NOT re-uploaded
    let out = upload_file_multipart(&conn, &transport, &ring, &acc, &UploadRequest {
        file_uid: Some(&fixed_uid), virtual_path: "backups/source.bin", file_name: "source.bin",
        mime_type: "application/octet-stream", source_path: &src, temp_dir: &temp_dir,
        encrypt: true, source_bucket: Some("b"), source_key: Some("source.bin"),
    }, |_| {}).await.unwrap();
    assert!(out.total_parts >= 3);
    assert_eq!(list_file_parts(&conn, out.file_id).await.unwrap().len(), out.total_parts as usize);

    let file = get_file(&conn, out.file_id).await.unwrap().unwrap();
    assert!(file.manifest_msg_id.is_some());
    let dest = tmp.join("restored.bin");
    let plain_len = download_and_reassemble_file(&conn, &transport, &ring, &file, &temp_dir, &dest).await.unwrap();
    assert_eq!(plain_len, original.len() as u64);
    assert_eq!(std::fs::read(&dest).unwrap(), original);

    delete_file_record(&conn, file.id).await.unwrap();
    let _ = std::fs::remove_dir_all(&tmp);
}
