import { Database, Download, ExternalLink, File, Folder, Lock, Trash2 } from 'lucide-react'
import { Button } from '../ui/button'
import { GDriveExplorerToolbar } from './GDriveExplorerToolbar'
import { groupDriveExplorerRows } from './groupDriveRows'
import { formatBytes, type GDriveAccount, type GDriveFileItem } from './gdriveTypes'

interface Props {
  rootFolderName: string
  files: GDriveFileItem[]
  accounts: GDriveAccount[]
  prefix: string
  search: string
  accountFilter: string
  uploading: boolean
  syncingDrive: boolean
  onPrefixChange: (next: string) => void
  onSearchChange: (next: string) => void
  onAccountFilterChange: (next: string) => void
  onUploadFiles: (files: FileList) => void
  onCreateFolder: (name: string) => Promise<boolean>
  onSyncDrive: () => void
  onDownload: (item: GDriveFileItem) => void
  onDelete: (item: GDriveFileItem) => void
  onRestoreItem?: (item: GDriveFileItem) => void
  onRestoreFolder?: (folderPrefix: string) => void
  onOpenRestoreLogs?: () => void
}

export function GDriveFileExplorer({
  rootFolderName,
  files,
  accounts,
  prefix,
  search,
  accountFilter,
  uploading,
  syncingDrive,
  onPrefixChange,
  onSearchChange,
  onAccountFilterChange,
  onUploadFiles,
  onCreateFolder,
  onSyncDrive,
  onDownload,
  onDelete,
  onRestoreItem,
  onRestoreFolder,
  onOpenRestoreLogs,
}: Props) {
  const rows = groupDriveExplorerRows(files)

  return (
    <section className="rounded-xl border border-border bg-card overflow-hidden" aria-label="gDrive file browser">
      <GDriveExplorerToolbar
        rootFolderName={rootFolderName}
        accounts={accounts}
        prefix={prefix}
        search={search}
        accountFilter={accountFilter}
        uploading={uploading}
        syncingDrive={syncingDrive}
        onPrefixChange={onPrefixChange}
        onSearchChange={onSearchChange}
        onAccountFilterChange={onAccountFilterChange}
        onUploadFiles={onUploadFiles}
        onCreateFolder={onCreateFolder}
        onSyncDrive={onSyncDrive}
        onRestoreFolder={onRestoreFolder}
        onOpenRestoreLogs={onOpenRestoreLogs}
      />

      <div className="overflow-x-auto">
        <table className="w-full text-xs">
          <thead>
            <tr className="border-b bg-muted/20 text-left text-muted-foreground">
              <th className="py-2.5 px-3.5 font-medium">Name</th>
              <th className="py-2.5 px-3.5 font-medium">Google Account</th>
              <th className="py-2.5 px-3.5 font-medium text-right">Size</th>
              <th className="py-2.5 px-3.5 font-medium hidden sm:table-cell">Modified</th>
              <th className="py-2.5 px-3.5 font-medium text-right">Actions</th>
            </tr>
          </thead>
          <tbody className="divide-y">
            {rows.length === 0 ? (
              <tr>
                <td colSpan={5} className="py-10 text-center text-muted-foreground">
                  No items indexed inside <code className="font-mono">/{rootFolderName}/{prefix}</code>. Upload files or press Sync Drive.
                </td>
              </tr>
            ) : (
              rows.map((row) => {
                const item = row.primary
                const isGroupedFolder = item.is_folder && row.items.length > 1
                const accountLabel =
                  row.accountEmails.length > 1
                    ? `${row.accountEmails.length} accounts`
                    : item.account_email
                return (
                <tr key={row.key} className="hover:bg-muted/25 transition-colors">
                  <td className="py-2.5 px-3.5">
                    {item.is_folder ? (
                      <button
                        type="button"
                        onClick={() => onPrefixChange(item.virtual_path)}
                        className="flex items-center gap-2 font-medium text-foreground hover:text-primary cursor-pointer"
                      >
                        <Folder className="w-4 h-4 text-amber-500 shrink-0" />
                        <span className="truncate">{item.name}/</span>
                      </button>
                    ) : (
                      <div className="flex items-center gap-2 min-w-0">
                        <File className="w-4 h-4 text-muted-foreground shrink-0" />
                        <span className="truncate font-medium" title={item.virtual_path}>
                          {search.trim() ? item.virtual_path : item.name}
                        </span>
                        {item.is_encrypted && (
                          <span className="inline-flex h-5 shrink-0 items-center gap-1 rounded-full bg-[#4FB8B2]/14 px-2 text-[10.5px] font-medium text-[#17595d] dark:bg-[#4FB8B2]/18 dark:text-[#7ee0da]">
                            <Lock className="w-2.5 h-2.5" />
                            Encrypted
                          </span>
                        )}
                      </div>
                    )}
                  </td>
                  <td
                    className="py-2.5 px-3.5 font-mono text-muted-foreground truncate max-w-48"
                    title={row.accountEmails.join(', ')}
                  >
                    {accountLabel}
                  </td>
                  <td className="py-2.5 px-3.5 text-right font-mono tabular-nums text-muted-foreground">
                    {item.is_folder
                      ? '—'
                      : formatBytes(item.is_encrypted && item.plain_size_bytes ? item.plain_size_bytes : item.size_bytes)}
                  </td>
                  <td className="py-2.5 px-3.5 text-muted-foreground hidden sm:table-cell tabular-nums">
                    {item.modified_time ? item.modified_time.slice(0, 16).replace('T', ' ') : '—'}
                  </td>
                  <td className="py-2.5 px-3.5 text-right">
                    <div className="inline-flex items-center gap-1">
                      {item.web_view_link && !isGroupedFolder && (
                        <a
                          href={item.web_view_link}
                          target="_blank"
                          rel="noreferrer"
                          className="inline-flex h-7 w-7 items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground"
                          title="Open in Google Drive"
                        >
                          <ExternalLink className="w-3.5 h-3.5" />
                        </a>
                      )}
                      {(onRestoreItem || (isGroupedFolder && onRestoreFolder)) && (
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon"
                          className="h-7 w-7 text-muted-foreground hover:text-primary"
                          aria-label={`Restore ${item.name} to bucket`}
                          title="Restore / Share to S3 Bucket"
                          onClick={() =>
                            isGroupedFolder && onRestoreFolder
                              ? onRestoreFolder(item.virtual_path)
                              : onRestoreItem?.(item)
                          }
                        >
                          <Database className="w-3.5 h-3.5" />
                        </Button>
                      )}
                      {!item.is_folder && (
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon"
                          className="h-7 w-7"
                          aria-label={`Download ${item.name}`}
                          onClick={() => onDownload(item)}
                        >
                          <Download className="w-3.5 h-3.5" />
                        </Button>
                      )}
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        className="h-7 w-7 text-muted-foreground hover:text-destructive"
                        aria-label={`Delete ${item.name}`}
                        onClick={() => onDelete(item)}
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </Button>
                    </div>
                  </td>
                </tr>
                )
              })
            )}
          </tbody>
        </table>
      </div>
    </section>
  )
}
