pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS gdrive_settings (
    id INTEGER PRIMARY KEY,
    routing_strategy TEXT NOT NULL DEFAULT 'most_available',
    root_folder_name TEXT NOT NULL DEFAULT 'gDrive',
    client_id TEXT NOT NULL DEFAULT '',
    client_secret_enc TEXT NOT NULL DEFAULT '',
    last_routed_account_id INTEGER,
    encryption_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    key_storage_mode TEXT NOT NULL DEFAULT 'stored',
    idle_lock_minutes INTEGER NOT NULL DEFAULT 0,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
INSERT OR IGNORE INTO gdrive_settings (id, routing_strategy, root_folder_name) VALUES (1, 'most_available', 'gDrive');

CREATE TABLE IF NOT EXISTS gdrive_keys (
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

CREATE TABLE IF NOT EXISTS gdrive_accounts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    email TEXT NOT NULL UNIQUE,
    display_name TEXT NOT NULL DEFAULT '',
    avatar_url TEXT NOT NULL DEFAULT '',
    access_token_enc TEXT NOT NULL DEFAULT '',
    refresh_token_enc TEXT NOT NULL,
    token_expires_at INTEGER NOT NULL DEFAULT 0,
    root_folder_id TEXT NOT NULL DEFAULT '',
    quota_limit_bytes INTEGER NOT NULL DEFAULT 0,
    quota_usage_bytes INTEGER NOT NULL DEFAULT 0,
    quota_drive_bytes INTEGER NOT NULL DEFAULT 0,
    quota_trash_bytes INTEGER NOT NULL DEFAULT 0,
    priority_order INTEGER NOT NULL DEFAULT 100,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    status TEXT NOT NULL DEFAULT 'healthy',
    last_error TEXT,
    last_synced_at TIMESTAMP,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS gdrive_files (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER NOT NULL,
    drive_file_id TEXT NOT NULL,
    parent_drive_id TEXT NOT NULL DEFAULT '',
    virtual_path TEXT NOT NULL,
    name TEXT NOT NULL,
    mime_type TEXT NOT NULL DEFAULT 'application/octet-stream',
    is_folder BOOLEAN NOT NULL DEFAULT FALSE,
    size_bytes INTEGER NOT NULL DEFAULT 0,
    md5_checksum TEXT NOT NULL DEFAULT '',
    web_view_link TEXT NOT NULL DEFAULT '',
    modified_time TEXT NOT NULL DEFAULT '',
    is_encrypted BOOLEAN NOT NULL DEFAULT FALSE,
    file_uid TEXT NOT NULL DEFAULT '',
    wrapped_dek TEXT NOT NULL DEFAULT '',
    key_version INTEGER NOT NULL DEFAULT 0,
    plain_size_bytes INTEGER NOT NULL DEFAULT 0,
    synced_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(account_id, drive_file_id),
    FOREIGN KEY (account_id) REFERENCES gdrive_accounts(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_gdrive_files_vpath ON gdrive_files(virtual_path);
CREATE INDEX IF NOT EXISTS idx_gdrive_files_acct ON gdrive_files(account_id, is_folder);

CREATE TABLE IF NOT EXISTS gdrive_bucket_shares (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    source_bucket TEXT NOT NULL,
    source_prefix TEXT NOT NULL DEFAULT '',
    target_subdir TEXT NOT NULL DEFAULT '',
    routing_override TEXT,
    propagate_delete BOOLEAN NOT NULL DEFAULT FALSE,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    status TEXT NOT NULL DEFAULT 'in_sync',
    last_synced_at TIMESTAMP,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS gdrive_sync_queue (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    share_id INTEGER,
    source_bucket TEXT NOT NULL,
    source_key TEXT NOT NULL,
    target_subdir TEXT NOT NULL DEFAULT '',
    target_name TEXT NOT NULL,
    action TEXT NOT NULL DEFAULT 'upload',
    size_bytes INTEGER NOT NULL DEFAULT 0,
    content_hash TEXT NOT NULL DEFAULT '',
    routing_override TEXT,
    status TEXT NOT NULL DEFAULT 'pending',
    attempts INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL DEFAULT 6,
    next_retry_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    last_error TEXT,
    target_account_id INTEGER,
    target_drive_file_id TEXT,
    resumable_session_uri TEXT,
    uploaded_bytes INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (share_id) REFERENCES gdrive_bucket_shares(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_gdrive_queue_status_retry ON gdrive_sync_queue(status, next_retry_at);
CREATE INDEX IF NOT EXISTS idx_gdrive_queue_share_key_status ON gdrive_sync_queue(share_id, source_key, status);

CREATE TABLE IF NOT EXISTS gdrive_share_states (
    share_id INTEGER NOT NULL,
    source_key TEXT NOT NULL,
    last_op TEXT NOT NULL DEFAULT 'upload',
    size_bytes INTEGER NOT NULL DEFAULT 0,
    content_hash TEXT NOT NULL DEFAULT '',
    target_account_id INTEGER,
    target_drive_file_id TEXT,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (share_id, source_key),
    FOREIGN KEY (share_id) REFERENCES gdrive_bucket_shares(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS gdrive_restore_jobs (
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
CREATE INDEX IF NOT EXISTS idx_gdrive_restore_jobs_status ON gdrive_restore_jobs(status);

CREATE TABLE IF NOT EXISTS gdrive_restore_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    job_id INTEGER NOT NULL,
    gdrive_file_id INTEGER NOT NULL,
    account_id INTEGER NOT NULL,
    drive_file_id TEXT NOT NULL,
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
    FOREIGN KEY (job_id) REFERENCES gdrive_restore_jobs(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_gdrive_restore_items_queue ON gdrive_restore_items(job_id, status, next_retry_at);

CREATE TABLE IF NOT EXISTS gdrive_restore_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    job_id INTEGER,
    item_id INTEGER,
    level TEXT NOT NULL DEFAULT 'info',
    event_type TEXT NOT NULL,
    source_path TEXT NOT NULL DEFAULT '',
    target_key TEXT NOT NULL DEFAULT '',
    message TEXT NOT NULL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (job_id) REFERENCES gdrive_restore_jobs(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_gdrive_restore_logs_job ON gdrive_restore_logs(job_id, id);
"#;
