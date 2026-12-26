export type TelegramRoutingStrategy = 'least_used' | 'round_robin' | 'priority_order'
export type TelegramKeyStorageMode = 'stored' | 'memory_only'

export interface TelegramSummary {
  total_accounts: number
  active_accounts: number
  total_files: number
  encrypted_files: number
  external_files?: number
  multipart_files: number
  total_plaintext_bytes: number
  total_encrypted_bytes: number
}

export interface TelegramSettings {
  routing_strategy: TelegramRoutingStrategy
  api_id: number
  has_api_hash: boolean
  default_part_max_bytes: number
  key_storage_mode: TelegramKeyStorageMode
  idle_lock_minutes: number
  last_routed_account_id: number | null
  credentials_configured: boolean
}

export interface TelegramKeyStatus {
  is_initialized: boolean
  is_unlocked: boolean
  storage_mode: TelegramKeyStorageMode
  active_version: number
  fingerprint: string
  key_versions: number[]
}

export interface TelegramKeyHistoryEntry {
  version: number
  fingerprint: string
  kdf_algo: string
  kdf_iterations: number
  is_active: boolean
  stored_at_rest: boolean
  created_at: string
}

export interface TelegramKeyDetailsResponse {
  status: TelegramKeyStatus
  idle_lock_minutes: number
  encrypted_files: number
  history: TelegramKeyHistoryEntry[]
}

export interface TelegramAccount {
  id: number
  tg_user_id: number
  phone_masked: string
  username: string
  display_name: string
  storage_peer_type: 'channel' | 'saved_messages' | string
  storage_channel_id: number
  storage_access_hash: number
  storage_channel_title: string
  is_premium: boolean
  max_part_bytes: number
  used_bytes: number
  priority_order: number
  enabled: boolean
  status: 'healthy' | 'auth_error' | 'flood_wait' | string
  flood_wait_until: number
  last_error: string | null
  last_synced_at: string | null
  created_at: string
}

export interface TelegramOverview {
  summary: TelegramSummary
  settings: TelegramSettings
  key_status: TelegramKeyStatus
  accounts: TelegramAccount[]
}

export interface TelegramFileItem {
  id: number
  file_uid: string
  account_id: number
  account_label: string
  virtual_path: string
  name: string
  mime_type: string
  is_folder: boolean
  plaintext_size: number
  encrypted_size: number
  plaintext_sha256: string
  total_parts: number
  is_encrypted: boolean
  key_version: number
  source_bucket: string | null
  source_key: string | null
  origin: 'app' | 'external' | string
  tg_msg_date: number
  synced_at: string
}

export interface TelegramFilesPage {
  items: TelegramFileItem[]
  next_cursor: string | null
  total_estimate: number
}

export interface TelegramSyncResult {
  busy: boolean
  indexed: number
  removed: number
}

export interface TelegramBucketShare {
  id: number
  name: string
  source_bucket: string
  source_prefix: string
  target_subdir: string
  routing_override: string | null
  encrypt_enabled: boolean
  propagate_delete: boolean
  enabled: boolean
  status: string
  last_synced_at: string | null
  created_at: string
}

export interface TelegramQueueItem {
  id: number
  share_id: number | null
  source_bucket: string
  source_key: string
  target_subdir: string
  target_name: string
  action: string
  encrypt_enabled: boolean
  size_bytes: number
  completed_parts: number
  total_parts: number
  uploaded_bytes: number
  status: string
  attempts: number
  max_attempts: number
  last_error: string | null
  created_at: string
}

export interface TelegramRestoreJob {
  id: number
  source_prefix: string
  target_bucket: string
  target_prefix: string
  overwrite: boolean
  status: string
  total_files: number
  total_bytes: number
  restored_files: number
  skipped_files: number
  failed_files: number
  restored_bytes: number
  current_file: string | null
  last_error: string | null
  created_at: string
  finished_at: string | null
}

export function formatTgBytes(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  const idx = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1)
  const val = bytes / Math.pow(1024, idx)
  return `${val >= 100 || idx === 0 ? val.toFixed(0) : val.toFixed(2)} ${units[idx]}`
}
