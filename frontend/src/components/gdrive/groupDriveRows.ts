import type { GDriveFileItem } from './gdriveTypes'

export interface GroupedDriveRow {
  key: string
  primary: GDriveFileItem
  items: GDriveFileItem[]
  accountEmails: string[]
}

/**
 * Collapses repeated folder entries sharing the same `virtual_path` (across accounts
 * in `All Accounts` view, or pre-sync duplicates) into a single virtual folder row.
 */
export function groupDriveExplorerRows(files: GDriveFileItem[]): GroupedDriveRow[] {
  const rows: GroupedDriveRow[] = []
  const folderByPath = new Map<string, GroupedDriveRow>()

  for (const item of files) {
    if (!item.is_folder) {
      rows.push({
        key: `file:${item.id}`,
        primary: item,
        items: [item],
        accountEmails: item.account_email ? [item.account_email] : [],
      })
      continue
    }

    const normPath = item.virtual_path.replace(/^\/+|\/+$/g, '')
    const existing = folderByPath.get(normPath)
    if (!existing) {
      const grouped: GroupedDriveRow = {
        key: `folder:${normPath || item.id}`,
        primary: item,
        items: [item],
        accountEmails: item.account_email ? [item.account_email] : [],
      }
      folderByPath.set(normPath, grouped)
      rows.push(grouped)
      continue
    }

    existing.items.push(item)
    if (item.account_email && !existing.accountEmails.includes(item.account_email)) {
      existing.accountEmails.push(item.account_email)
    }
    if (item.modified_time && item.modified_time > existing.primary.modified_time) {
      existing.primary = { ...existing.primary, modified_time: item.modified_time }
    }
  }

  return rows
}
