pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS telegram_settings (
    id INTEGER PRIMARY KEY,
    routing_strategy TEXT NOT NULL DEFAULT 'least_used',
    api_id INTEGER NOT NULL DEFAULT 0,
    api_hash_enc TEXT NOT NULL DEFAULT '',
    default_part_max_bytes INTEGER NOT NULL DEFAULT 1992294400,
    key_storage_mode TEXT NOT NULL DEFAULT 'stored',
    idle_lock_minutes INTEGER NOT NULL DEFAULT 0,
    last_routed_account_id INTEGER,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
INSERT OR IGNORE INTO telegram_settings (id, routing_strategy, default_part_max_bytes, key_storage_mode)
VALUES (1, 'least_used', 1992294400, 'stored');

CREATE TABLE IF NOT EXISTS telegram_keys (
    version INTEGER PRIMARY KEY,
    fingerprint TEXT NOT NULL,
    salt_hex TEXT NOT NULL,
    kdf_algo TEXT NOT NULL DEFAULT 'pbkdf2_sha256',
    kdf_iterations INTEGER NOT NULL DEFAULT 210000,
    check_blob TEXT NOT NULL,
    kek_enc TEXT NOT NULL DEFAULT '',
    is_active BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS telegram_accounts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tg_user_id INTEGER NOT NULL UNIQUE,
    phone_masked TEXT NOT NULL DEFAULT '',
    username TEXT NOT NULL DEFAULT '',
    display_name TEXT NOT NULL DEFAULT '',
    session_enc TEXT NOT NULL DEFAULT '',
    storage_peer_type TEXT NOT NULL DEFAULT 'channel',
    storage_channel_id INTEGER NOT NULL DEFAULT 0,
    storage_access_hash INTEGER NOT NULL DEFAULT 0,
    storage_channel_title TEXT NOT NULL DEFAULT '',
    is_premium BOOLEAN NOT NULL DEFAULT FALSE,
    max_part_bytes INTEGER NOT NULL DEFAULT 1992294400,
    used_bytes INTEGER NOT NULL DEFAULT 0,
    priority_order INTEGER NOT NULL DEFAULT 100,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    status TEXT NOT NULL DEFAULT 'healthy',
    flood_wait_until INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    last_synced_at TIMESTAMP,
    last_indexed_msg_id INTEGER NOT NULL DEFAULT 0,
    backfill_offset_id INTEGER NOT NULL DEFAULT 0,
    backfill_done BOOLEAN NOT NULL DEFAULT FALSE,
    last_reconciled_msg_id INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS telegram_files (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_uid TEXT NOT NULL UNIQUE,
    account_id INTEGER NOT NULL,
    virtual_path TEXT NOT NULL,
    name TEXT NOT NULL,
    mime_type TEXT NOT NULL DEFAULT 'application/octet-stream',
    is_folder BOOLEAN NOT NULL DEFAULT FALSE,
    plaintext_size INTEGER NOT NULL DEFAULT 0,
    encrypted_size INTEGER NOT NULL DEFAULT 0,
    plaintext_sha256 TEXT NOT NULL DEFAULT '',
    total_parts INTEGER NOT NULL DEFAULT 1,
    is_encrypted BOOLEAN NOT NULL DEFAULT TRUE,
    wrapped_dek TEXT NOT NULL DEFAULT '',
    key_version INTEGER NOT NULL DEFAULT 0,
    manifest_msg_id INTEGER,
    source_bucket TEXT,
    source_key TEXT,
    origin TEXT NOT NULL DEFAULT 'app',
    tg_msg_date INTEGER NOT NULL DEFAULT 0,
    synced_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (account_id) REFERENCES telegram_accounts(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_tg_files_vpath ON telegram_files(virtual_path);
CREATE INDEX IF NOT EXISTS idx_tg_files_acct ON telegram_files(account_id, is_folder);
CREATE INDEX IF NOT EXISTS idx_tg_files_cursor ON telegram_files(is_folder, virtual_path);
CREATE INDEX IF NOT EXISTS idx_tg_files_acct_cursor ON telegram_files(account_id, is_folder, virtual_path);
CREATE INDEX IF NOT EXISTS idx_tg_files_source ON telegram_files(source_bucket, source_key);

CREATE TABLE IF NOT EXISTS telegram_file_parts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_id INTEGER NOT NULL,
    part_index INTEGER NOT NULL,
    total_parts INTEGER NOT NULL,
    account_id INTEGER NOT NULL,
    telegram_message_id INTEGER NOT NULL DEFAULT 0,
    plaintext_offset INTEGER NOT NULL DEFAULT 0,
    plaintext_size INTEGER NOT NULL DEFAULT 0,
    encrypted_size INTEGER NOT NULL DEFAULT 0,
    part_sha256 TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'pending',
    UNIQUE(file_id, part_index),
    FOREIGN KEY (file_id) REFERENCES telegram_files(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_tg_parts_file ON telegram_file_parts(file_id, part_index);

CREATE TABLE IF NOT EXISTS telegram_bucket_shares (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    source_bucket TEXT NOT NULL,
    source_prefix TEXT NOT NULL DEFAULT '',
    target_subdir TEXT NOT NULL DEFAULT '',
    routing_override TEXT,
    encrypt_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    propagate_delete BOOLEAN NOT NULL DEFAULT FALSE,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    status TEXT NOT NULL DEFAULT 'in_sync',
    last_synced_at TIMESTAMP,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS telegram_sync_queue (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    share_id INTEGER,
    source_bucket TEXT NOT NULL,
    source_key TEXT NOT NULL,
    target_subdir TEXT NOT NULL DEFAULT '',
    target_name TEXT NOT NULL,
    action TEXT NOT NULL DEFAULT 'upload',
    encrypt_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    size_bytes INTEGER NOT NULL DEFAULT 0,
    content_hash TEXT NOT NULL DEFAULT '',
    routing_override TEXT,
    file_uid TEXT,
    completed_parts INTEGER NOT NULL DEFAULT 0,
    total_parts INTEGER NOT NULL DEFAULT 1,
    uploaded_bytes INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'pending',
    attempts INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL DEFAULT 6,
    next_retry_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    last_error TEXT,
    target_account_id INTEGER,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (share_id) REFERENCES telegram_bucket_shares(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_tg_queue_status_retry ON telegram_sync_queue(status, next_retry_at);
CREATE INDEX IF NOT EXISTS idx_tg_queue_share_key_status ON telegram_sync_queue(share_id, source_key, status);

CREATE TABLE IF NOT EXISTS telegram_share_states (
    share_id INTEGER NOT NULL,
    source_key TEXT NOT NULL,
    last_op TEXT NOT NULL DEFAULT 'upload',
    size_bytes INTEGER NOT NULL DEFAULT 0,
    content_hash TEXT NOT NULL DEFAULT '',
    target_account_id INTEGER,
    file_uid TEXT,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (share_id, source_key),
    FOREIGN KEY (share_id) REFERENCES telegram_bucket_shares(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS telegram_restore_jobs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_prefix TEXT NOT NULL DEFAULT '',
    target_bucket TEXT NOT NULL,
    target_prefix TEXT NOT NULL DEFAULT '',
    account_id INTEGER,
    overwrite BOOLEAN NOT NULL DEFAULT TRUE,
    status TEXT NOT NULL DEFAULT 'queued',
    total_files INTEGER NOT NULL DEFAULT 0,
    total_bytes INTEGER NOT NULL DEFAULT 0,
    restored_files INTEGER NOT NULL DEFAULT 0,
    skipped_files INTEGER NOT NULL DEFAULT 0,
    failed_files INTEGER NOT NULL DEFAULT 0,
    restored_bytes INTEGER NOT NULL DEFAULT 0,
    current_file TEXT,
    last_error TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    finished_at TIMESTAMP
);

CREATE TABLE IF NOT EXISTS telegram_restore_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    job_id INTEGER NOT NULL,
    telegram_file_id INTEGER NOT NULL,
    file_uid TEXT NOT NULL,
    account_id INTEGER NOT NULL,
    virtual_path TEXT NOT NULL,
    file_name TEXT NOT NULL,
    mime_type TEXT NOT NULL DEFAULT 'application/octet-stream',
    size_bytes INTEGER NOT NULL DEFAULT 0,
    target_key TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    bytes_downloaded INTEGER NOT NULL DEFAULT 0,
    attempts INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL DEFAULT 5,
    next_retry_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    last_error TEXT,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (job_id) REFERENCES telegram_restore_jobs(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_tg_restore_items_queue ON telegram_restore_items(job_id, status, next_retry_at);

CREATE TABLE IF NOT EXISTS telegram_restore_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    job_id INTEGER,
    item_id INTEGER,
    level TEXT NOT NULL DEFAULT 'info',
    event_type TEXT NOT NULL,
    source_path TEXT NOT NULL DEFAULT '',
    target_key TEXT NOT NULL DEFAULT '',
    message TEXT NOT NULL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (job_id) REFERENCES telegram_restore_jobs(id) ON DELETE CASCADE
);
"#;
