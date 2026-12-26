use crate::db::telegram_accounts::{get_account, upsert_account, UpsertTelegramAccount};
use crate::db::telegram_files::get_file_by_uid;
use crate::db::telegram_files_query::{get_files_summary, list_files_page, FilePageQuery};
use crate::db::telegram_sync_state::{
    batch_insert_external_files, get_account_sync_state, ExternalFileInsert,
};
use crate::db::Database;
use crate::telegram::direct_sync::{
    build_external_virtual_path, external_file_uid, is_gravspace_managed_caption,
    reconcile_deleted_external_batch, sync_account_direct_uploads, RemoteHistorySource,
    RemoteMediaMeta, RemoteMessageItem,
};
use crate::telegram::key_manager::TelegramKeyRing;
use crate::telegram::multipart_download::download_and_reassemble_file;
use crate::telegram::transport::{ChannelInfo, TelegramTransport, TransportError, UploadedPart};
use async_trait::async_trait;
use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex};

struct FakeHistory {
    messages: Arc<Mutex<Vec<RemoteMessageItem>>>,
    flood_wait: Arc<Mutex<Option<u64>>>,
}

impl FakeHistory {
    fn new(messages: Vec<RemoteMessageItem>) -> Self {
        Self {
            messages: Arc::new(Mutex::new(messages)),
            flood_wait: Arc::new(Mutex::new(None)),
        }
    }
}

#[async_trait]
impl RemoteHistorySource for FakeHistory {
    async fn fetch_message_page(
        &self,
        _account: &crate::db::telegram_accounts::TelegramAccountRecord,
        offset_id: i32,
        limit: usize,
    ) -> Result<Vec<RemoteMessageItem>, TransportError> {
        if let Some(secs) = self.flood_wait.lock().unwrap().take() {
            return Err(TransportError::FloodWait(secs));
        }
        let mut all = self.messages.lock().unwrap().clone();
        all.sort_by(|a, b| b.message_id.cmp(&a.message_id));
        let page = all
            .into_iter()
            .filter(|m| offset_id == 0 || m.message_id < i64::from(offset_id))
            .take(limit)
            .collect();
        Ok(page)
    }

    async fn check_existing_message_ids(
        &self,
        _account: &crate::db::telegram_accounts::TelegramAccountRecord,
        message_ids: &[i64],
    ) -> Result<HashSet<i64>, TransportError> {
        let present: HashSet<i64> = self.messages.lock().unwrap().iter().map(|m| m.message_id).collect();
        Ok(message_ids.iter().copied().filter(|id| present.contains(id)).collect())
    }
}

struct DummyDownloadTransport;

#[async_trait]
impl TelegramTransport for DummyDownloadTransport {
    async fn upload_part(&self, _: &crate::db::telegram_accounts::TelegramAccountRecord, _: &Path, _: &str, _: &str) -> Result<UploadedPart, TransportError> {
        Err(TransportError::Other("unused".to_string()))
    }
    async fn download_part(&self, _: &crate::db::telegram_accounts::TelegramAccountRecord, _: i64, dest: &Path) -> Result<u64, TransportError> {
        let bytes = b"hello-direct-upload";
        std::fs::write(dest, bytes).map_err(|e| TransportError::Other(e.to_string()))?;
        Ok(bytes.len() as u64)
    }
    async fn delete_messages(&self, _: &crate::db::telegram_accounts::TelegramAccountRecord, _: &[i64]) -> Result<(), TransportError> {
        Ok(())
    }
    async fn create_backup_channel(&self, _: &crate::db::telegram_accounts::TelegramAccountRecord, t: &str) -> Result<ChannelInfo, TransportError> {
        Ok(ChannelInfo { channel_id: 1, access_hash: 1, title: t.to_string() })
    }
}

fn doc_msg(id: i64, name: &str, caption: &str, size: i64) -> RemoteMessageItem {
    RemoteMessageItem {
        message_id: id,
        date_unix: 1_765_000_000,
        caption: caption.to_string(),
        media: Some(RemoteMediaMeta {
            file_name: name.to_string(),
            mime_type: "application/pdf".to_string(),
            size_bytes: size,
        }),
    }
}

#[tokio::test]
async fn direct_sync_filters_managed_captions_backfills_and_reconciles() {
    let tmp = std::env::temp_dir().join(format!("grav_tg_sync_{}", uuid::Uuid::new_v4()));
    let db = Database::open_telegram(tmp.join("tg.db").to_str().unwrap()).await.unwrap();
    let conn = db.conn().unwrap();

    let acc_id = upsert_account(&conn, &UpsertTelegramAccount {
        tg_user_id: 1001, phone_masked: "+***9999", username: "syncer", display_name: "Syncer",
        session_enc: "e", storage_peer_type: "saved_messages", storage_channel_id: 0,
        storage_access_hash: 0, storage_channel_title: "Saved Messages", is_premium: false,
        max_part_bytes: 1024 * 1024,
    }).await.unwrap();
    let acc = get_account(&conn, acc_id).await.unwrap().unwrap();

    assert!(is_gravspace_managed_caption("gravspace:abc:0:1:enc"));
    assert!(is_gravspace_managed_caption("gravspace-manifest:abc"));
    assert!(!is_gravspace_managed_caption("manual report"));
    assert!(build_external_virtual_path("saved_messages", 1_765_000_000, 7, "a.pdf").starts_with("saved/"));

    let msgs = vec![
        doc_msg(1, "old.pdf", "", 19),
        doc_msg(2, "managed.bin", "gravspace:123:0:1:enc", 500),
        doc_msg(3, "manifest.json", "gravspace-manifest:123", 100),
        RemoteMessageItem { message_id: 4, date_unix: 1_765_000_000, caption: "plain text".to_string(), media: None },
        doc_msg(5, "photo_5.jpg", "", 4096),
    ];
    let src = FakeHistory::new(msgs);

    let r1 = sync_account_direct_uploads(&conn, &src, &acc, false).await.unwrap();
    assert_eq!(r1.indexed, 2, "only msg 1 and msg 5 should be indexed");
    assert!(r1.backfill_done);
    assert_eq!(r1.last_indexed_msg_id, 5);

    // Re-running is idempotent
    let r2 = sync_account_direct_uploads(&conn, &src, &acc, false).await.unwrap();
    assert_eq!(r2.indexed, 0);

    // FloodWait sets status & returns cleanly
    *src.flood_wait.lock().unwrap() = Some(30);
    let rf = sync_account_direct_uploads(&conn, &src, &acc, false).await.unwrap();
    assert_eq!(rf.flood_wait_secs, Some(30));

    // Download on-demand works with external file's deterministic UUID and empty sha256
    let ext = get_file_by_uid(&conn, &external_file_uid(acc_id, 1)).await.unwrap().unwrap();
    assert_eq!(ext.origin, "external");
    let dest = tmp.join("out.bin");
    let ring = TelegramKeyRing::new();
    let len = download_and_reassemble_file(&conn, &DummyDownloadTransport, &ring, &ext, &tmp, &dest).await.unwrap();
    assert_eq!(len, 19);
    assert_eq!(std::fs::read(&dest).unwrap(), b"hello-direct-upload");

    // Deleting msg 5 in Telegram causes round-robin reconcile to unindex it
    src.messages.lock().unwrap().retain(|m| m.message_id != 5);
    let removed = reconcile_deleted_external_batch(&conn, &src, &acc).await.unwrap();
    assert_eq!(removed, 1);
    let st = get_account_sync_state(&conn, acc_id).await.unwrap().unwrap();
    assert_eq!(st.last_indexed_msg_id, 5);

    let _ = std::fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn scale_keyset_pagination_and_summary_over_5000_rows() {
    let tmp = std::env::temp_dir().join(format!("grav_tg_scale_{}", uuid::Uuid::new_v4()));
    let db = Database::open_telegram(tmp.join("tg.db").to_str().unwrap()).await.unwrap();
    let conn = db.conn().unwrap();

    let acc_id = upsert_account(&conn, &UpsertTelegramAccount {
        tg_user_id: 2002, phone_masked: "+***1111", username: "scale", display_name: "Scale",
        session_enc: "e", storage_peer_type: "channel", storage_channel_id: 42,
        storage_access_hash: 7, storage_channel_title: "Vault", is_premium: true,
        max_part_bytes: 1024 * 1024,
    }).await.unwrap();

    let total = 5000usize;
    for chunk_start in (1..=total).step_by(250) {
        let end = (chunk_start + 249).min(total);
        let owned: Vec<(String, String, String, i64)> = (chunk_start..=end)
            .map(|i| {
                let uid = external_file_uid(acc_id, i as i64);
                let name = format!("file_{i:05}.bin");
                let vpath = format!("direct/2026-12/{i:05}_{name}");
                (uid, vpath, name, i as i64)
            })
            .collect();
        let inserts: Vec<ExternalFileInsert<'_>> = owned
            .iter()
            .map(|(uid, vpath, name, mid)| ExternalFileInsert {
                file_uid: uid, account_id: acc_id, virtual_path: vpath, name,
                mime_type: "application/octet-stream", size_bytes: 1024,
                telegram_message_id: *mid, tg_msg_date: 1_765_000_000,
            })
            .collect();
        batch_insert_external_files(&conn, &inserts).await.unwrap();
    }

    let summary = get_files_summary(&conn).await.unwrap();
    assert_eq!(summary.total_files, total as i64);
    assert_eq!(summary.external_files, total as i64);
    assert_eq!(summary.encrypted_files, 0);
    assert_eq!(summary.total_plaintext_bytes, (total as i64) * 1024);

    // Walk all pages via keyset cursor (page size 200 -> 25 pages) with zero duplicates
    let mut seen = HashSet::new();
    let mut cursor: Option<String> = None;
    let mut pages = 0usize;
    loop {
        let page = list_files_page(&conn, &FilePageQuery {
            prefix: "direct/2026-12", search: None, account_id: Some(acc_id),
            origin: Some("external"), cursor: cursor.as_deref(), limit: 200,
        }).await.unwrap();
        assert_eq!(page.total_estimate, total as i64);
        pages += 1;
        for it in page.items {
            assert!(seen.insert(it.id), "duplicate item across keyset pages");
        }
        if page.next_cursor.is_none() {
            break;
        }
        cursor = page.next_cursor;
    }
    assert_eq!(seen.len(), total);
    assert_eq!(pages, 25);

    let _ = std::fs::remove_dir_all(&tmp);
}
