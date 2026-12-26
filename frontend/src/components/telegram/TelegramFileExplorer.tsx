import { useRef, useState } from 'react'
import { Download, Folder, FolderPlus, Lock, RefreshCw, RotateCcw, Search, Trash2, Upload } from 'lucide-react'
import { Button } from '../ui/button'
import { Input } from '@ui-sdk/react/input'
import { Badge } from '../ui/badge'
import { formatTgBytes, type TelegramAccount, type TelegramFileItem } from './telegramTypes'

interface Props {
  files: TelegramFileItem[]
  accounts: TelegramAccount[]
  buckets: string[]
  totalEstimate: number
  hasMore: boolean
  loadingMore: boolean
  syncing: boolean
  prefix: string
  search: string
  accountFilter: number | null
  originFilter: 'all' | 'app' | 'external'
  uploading: boolean
  keyUnlocked: boolean
  onPrefixChange: (p: string) => void
  onSearchChange: (s: string) => void
  onAccountFilterChange: (id: number | null) => void
  onOriginFilterChange: (o: 'all' | 'app' | 'external') => void
  onLoadMore: () => Promise<void>
  onSyncNow: (reconcile?: boolean) => Promise<void>
  onUploadFiles: (files: FileList, encrypt: boolean) => Promise<void>
  onCreateFolder: (name: string) => Promise<void>
  onDownload: (item: TelegramFileItem) => void
  onDelete: (item: TelegramFileItem, deleteRemote?: boolean) => Promise<void>
  onRestore: (payload: { file_id: number; target_bucket: string; target_prefix: string; overwrite: boolean }) => Promise<boolean>
}

export function TelegramFileExplorer(props: Props) {
  const { files, accounts, buckets, totalEstimate, hasMore, loadingMore, syncing, prefix, search, accountFilter, originFilter, uploading, keyUnlocked } = props
  const fileInputRef = useRef<HTMLInputElement>(null)
  const [encryptUpload, setEncryptUpload] = useState(true)
  const [newFolderName, setNewFolderName] = useState('')
  const [showFolderInput, setShowFolderInput] = useState(false)
  const [restoreItem, setRestoreItem] = useState<TelegramFileItem | null>(null)
  const [deleteTarget, setDeleteTarget] = useState<TelegramFileItem | null>(null)
  const [targetBucket, setTargetBucket] = useState(buckets[0] ?? '')

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-border bg-card p-3">
        <div className="flex flex-wrap items-center gap-2 flex-1 min-w-[220px]">
          <div className="relative flex-1 min-w-[160px] max-w-xs">
            <Search className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-muted-foreground" />
            <Input value={search} onChange={(e) => props.onSearchChange(e.target.value)} placeholder="Filter files" className="h-8 text-xs pl-8" />
          </div>
          <select
            aria-label="Filter by origin"
            value={originFilter}
            onChange={(e) => props.onOriginFilterChange(e.target.value as 'all' | 'app' | 'external')}
            className="h-8 rounded-md border border-border bg-background px-2 text-xs text-foreground"
          >
            <option value="all">All sources</option>
            <option value="app">App uploads</option>
            <option value="external">Direct Telegram</option>
          </select>
          {accounts.length > 1 && (
            <select
              aria-label="Filter by account"
              value={accountFilter ?? ''}
              onChange={(e) => props.onAccountFilterChange(e.target.value ? Number(e.target.value) : null)}
              className="h-8 rounded-md border border-border bg-background px-2 text-xs text-foreground"
            >
              <option value="">All accounts</option>
              {accounts.map((a) => (
                <option key={a.id} value={a.id}>{a.username || a.display_name || a.phone_masked}</option>
              ))}
            </select>
          )}
          {prefix && (
            <Button type="button" variant="ghost" size="sm" onClick={() => props.onPrefixChange('')} className="h-8 text-xs font-mono">
              / {prefix} (Reset)
            </Button>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button type="button" variant="outline" size="sm" disabled={syncing} onClick={() => void props.onSyncNow(false)} className="h-8 text-xs gap-1.5">
            <RefreshCw className={`w-3.5 h-3.5 ${syncing ? 'animate-spin' : ''}`} /> {syncing ? 'Syncing...' : 'Sync'}
          </Button>
          <label className="inline-flex items-center gap-1.5 text-xs text-muted-foreground cursor-pointer px-2">
            <input type="checkbox" checked={encryptUpload} onChange={(e) => setEncryptUpload(e.target.checked)} className="rounded" />
            <span>Encrypt</span>
          </label>
          <Button type="button" variant="outline" size="sm" onClick={() => setShowFolderInput((v) => !v)} className="h-8 text-xs gap-1.5">
            <FolderPlus className="w-3.5 h-3.5" /> New folder
          </Button>
          <input
            ref={fileInputRef}
            type="file"
            multiple
            className="hidden"
            onChange={(e) => {
              if (e.target.files?.length) void props.onUploadFiles(e.target.files, encryptUpload)
              e.target.value = ''
            }}
          />
          <Button
            type="button"
            size="sm"
            disabled={uploading || (encryptUpload && !keyUnlocked)}
            onClick={() => fileInputRef.current?.click()}
            className="h-8 text-xs gap-1.5"
          >
            <Upload className="w-3.5 h-3.5" /> {uploading ? 'Uploading...' : 'Upload'}
          </Button>
        </div>
      </div>

      {showFolderInput && (
        <form
          onSubmit={async (e) => {
            e.preventDefault()
            if (!newFolderName.trim()) return
            await props.onCreateFolder(newFolderName.trim())
            setNewFolderName('')
            setShowFolderInput(false)
          }}
          className="flex items-center gap-2 rounded-lg border border-border bg-card p-2.5 max-w-sm"
        >
          <Input value={newFolderName} onChange={(e) => setNewFolderName(e.target.value)} placeholder="Folder name" className="h-8 text-xs flex-1" />
          <Button type="submit" size="sm" className="h-8 text-xs">Create</Button>
        </form>
      )}

      {restoreItem && (
        <div className="flex flex-wrap items-center gap-2 rounded-lg border border-border bg-card p-3 text-xs">
          <span className="text-muted-foreground">Restore <strong className="text-foreground">{restoreItem.name}</strong> to bucket:</span>
          <select
            value={targetBucket || buckets[0] || ''}
            onChange={(e) => setTargetBucket(e.target.value)}
            className="h-8 rounded-md border border-border bg-background px-2 text-xs"
          >
            {buckets.map((b) => <option key={b} value={b}>{b}</option>)}
          </select>
          <Button
            type="button"
            size="sm"
            className="h-8 text-xs"
            onClick={async () => {
              const bucket = targetBucket || buckets[0]
              if (!bucket) return
              if (await props.onRestore({ file_id: restoreItem.id, target_bucket: bucket, target_prefix: '', overwrite: true })) {
                setRestoreItem(null)
              }
            }}
          >
            Start restore
          </Button>
          <Button type="button" variant="ghost" size="sm" className="h-8 text-xs" onClick={() => setRestoreItem(null)}>Cancel</Button>
        </div>
      )}

      {deleteTarget && (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border bg-card p-3 text-xs">
          <span className="text-muted-foreground">
            Delete <strong className="text-foreground">{deleteTarget.name}</strong> (direct Telegram upload). Choose action:
          </span>
          <div className="flex flex-wrap items-center gap-2">
            <Button type="button" variant="outline" size="sm" className="h-8 text-xs" onClick={async () => { await props.onDelete(deleteTarget, false); setDeleteTarget(null) }}>
              Unindex only
            </Button>
            <Button type="button" variant="outline" size="sm" className="h-8 text-xs border-rose-500/40 text-rose-500 hover:bg-rose-500/10" onClick={async () => { await props.onDelete(deleteTarget, true); setDeleteTarget(null) }}>
              Delete from Telegram too
            </Button>
            <Button type="button" variant="ghost" size="sm" className="h-8 text-xs" onClick={() => setDeleteTarget(null)}>Cancel</Button>
          </div>
        </div>
      )}

      <div className="rounded-xl border border-border bg-card overflow-x-auto">
        <table className="w-full text-xs">
          <thead className="border-b border-border bg-muted/40 text-muted-foreground">
            <tr>
              <th className="text-left font-medium px-4 py-2.5">Name</th>
              <th className="text-left font-medium px-3 py-2.5">Protection</th>
              <th className="text-left font-medium px-3 py-2.5">Account</th>
              <th className="text-right font-medium px-3 py-2.5">Size</th>
              <th className="text-right font-medium px-4 py-2.5">Actions</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-border/60">
            {files.length === 0 ? (
              <tr>
                <td colSpan={5} className="px-4 py-8 text-center text-muted-foreground">
                  No files stored in Telegram Drive yet
                </td>
              </tr>
            ) : (
              files.map((item) => (
                <tr key={item.id} className="hover:bg-muted/30 transition-colors">
                  <td className="px-4 py-2.5">
                    {item.is_folder ? (
                      <button type="button" onClick={() => props.onPrefixChange(item.virtual_path)} className="inline-flex items-center gap-2 text-foreground font-medium hover:underline">
                        <Folder className="w-3.5 h-3.5 text-muted-foreground" />
                        {item.name}
                      </button>
                    ) : (
                      <div className="flex flex-col">
                        <span className="text-foreground font-medium">{item.name}</span>
                        <span className="text-[11px] text-muted-foreground font-mono">{item.virtual_path}</span>
                      </div>
                    )}
                  </td>
                  <td className="px-3 py-2.5">
                    {!item.is_folder && (
                      <div className="flex items-center gap-1.5">
                        {item.origin === 'external' && (
                          <Badge variant="outline" className="text-[10px] font-normal">
                            {item.virtual_path.startsWith('saved/') ? 'Saved' : 'Direct'}
                          </Badge>
                        )}
                        {item.is_encrypted && (
                          <Badge variant="outline" className="text-[10px] gap-1 font-normal">
                            <Lock className="w-2.5 h-2.5" /> v{item.key_version}
                          </Badge>
                        )}
                        {item.total_parts > 1 && (
                          <Badge variant="outline" className="text-[10px] font-mono font-normal">
                            {item.total_parts} parts
                          </Badge>
                        )}
                      </div>
                    )}
                  </td>
                  <td className="px-3 py-2.5 text-muted-foreground font-mono">{item.account_label || `#${item.account_id}`}</td>
                  <td className="px-3 py-2.5 text-right font-mono tabular-nums text-foreground">
                    {item.is_folder ? '—' : formatTgBytes(item.plaintext_size)}
                  </td>
                  <td className="px-4 py-2.5 text-right">
                    <div className="inline-flex items-center gap-1">
                      {!item.is_folder && (
                        <>
                          <Button type="button" variant="ghost" size="icon" className="h-7 w-7" title="Download" onClick={() => props.onDownload(item)}>
                            <Download className="w-3.5 h-3.5" />
                          </Button>
                          <Button type="button" variant="ghost" size="icon" className="h-7 w-7" title="Restore to bucket" onClick={() => setRestoreItem(item)}>
                            <RotateCcw className="w-3.5 h-3.5" />
                          </Button>
                        </>
                      )}
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        className="h-7 w-7 hover:text-rose-500"
                        title="Delete"
                        onClick={() => {
                          if (!item.is_folder && item.origin === 'external') {
                            setDeleteTarget(item)
                          } else {
                            void props.onDelete(item)
                          }
                        }}
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </Button>
                    </div>
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>

      {totalEstimate > 0 && (
        <div className="flex items-center justify-between text-xs text-muted-foreground px-1">
          <span className="tabular-nums">Showing {files.length} of {totalEstimate}</span>
          {hasMore && (
            <Button type="button" variant="outline" size="sm" disabled={loadingMore} onClick={() => void props.onLoadMore()} className="h-8 text-xs">
              {loadingMore ? 'Loading...' : 'Load more'}
            </Button>
          )}
        </div>
      )}
    </div>
  )
}
