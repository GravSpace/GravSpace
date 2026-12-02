export type RoutingStrategy = 'most_available' | 'round_robin' | 'priority_order'

export interface GDriveSummary {
  total_accounts: number
  active_accounts: number
  unlimited_accounts: number
  total_limit_bytes: number
  total_usage_bytes: number
  total_free_bytes: number
}

export interface GDriveSettings {
  routing_strategy: RoutingStrategy
  root_folder_name: string
  client_id: string
  has_client_secret: boolean
  last_routed_account_id: number | null
  oauth_configured: boolean
}

export interface GDriveAccount {
  id: number
  email: string
  display_name: string
  avatar_url: string
  root_folder_id: string
  quota_limit_bytes: number
  quota_usage_bytes: number
  quota_drive_bytes: number
  quota_trash_bytes: number
  quota_free_bytes: number | null
  is_unlimited: boolean
  priority_order: number
  enabled: boolean
  status: string
  last_error: string | null
  last_synced_at: string | null
  created_at: string
}

export interface GDriveOverview {
  summary: GDriveSummary
  settings: GDriveSettings
  accounts: GDriveAccount[]
}

export interface GDriveFileItem {
  id: number
  account_id: number
  account_email: string
  drive_file_id: string
  parent_drive_id: string
  virtual_path: string
  name: string
  mime_type: string
  is_folder: boolean
  size_bytes: number
  md5_checksum: string
  web_view_link: string
  modified_time: string
  synced_at: string
}

export interface GDriveBucketShare {
  id: number
  name: string
  source_bucket: string
  source_prefix: string
  target_subdir: string
  routing_override: string | null
  propagate_delete: boolean
  enabled: boolean
  status: string
  last_synced_at: string | null
  created_at: string
}

export interface GDriveQueueItem {
  id: number
  share_id: number | null
  source_bucket: string
  source_key: string
  target_subdir: string
  target_name: string
  action: string
  size_bytes: number
  status: string
  attempts: number
  max_attempts: number
  last_error: string | null
  created_at: string
}

export function formatBytes(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB', 'PB']
  const idx = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1)
  const val = bytes / Math.pow(1024, idx)
  return `${val >= 100 || idx === 0 ? val.toFixed(0) : val.toFixed(2)} ${units[idx]}`
}
