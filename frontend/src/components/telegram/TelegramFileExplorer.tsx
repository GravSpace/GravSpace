import { useRef, useState } from 'react'
import { Download, Folder, FolderPlus, Lock, RotateCcw, Search, Trash2, Upload } from 'lucide-react'
import { Button } from '../ui/button'
import { Input } from '@ui-sdk/react/input'
import { Badge } from '../ui/badge'
import { formatTgBytes, type TelegramFileItem } from './telegramTypes'

interface Props {
  files: TelegramFileItem[]
  buckets: string[]
  prefix: string
  search: string
  uploading: boolean
  keyUnlocked: boolean
  onPrefixChange: (p: string) => void
  onSearchChange: (s: string) => void
  onUploadFiles: (files: FileList, encrypt: boolean) => Promise<void>
  onCreateFolder: (name: string) => Promise<void>
  onDownload: (item: TelegramFileItem) => void
  onDelete: (item: TelegramFileItem) => void
  onRestore: (payload: { file_id: number; target_bucket: string; target_prefix: string; overwrite: boolean }) => Promise<boolean>
}

export function TelegramFileExplorer(props: Props) {
  const { files, buckets, prefix, search, uploading, keyUnlocked } = props
  const fileInputRef = useRef<HTMLInputElement>(null)
  const [encryptUpload, setEncryptUpload] = useState(true)
  const [newFolderName, setNewFolderName] = useState('')
  const [showFolderInput, setShowFolderInput] = useState(false)
  const [restoreItem, setRestoreItem] = useState<TelegramFileItem | null>(null)
  const [targetBucket, setTargetBucket] = useState(buckets[0] ?? '')

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-border bg-card p-3">
        <div className="flex items-center gap-2 flex-1 min-w-[200px]">
          <div className="relative flex-1 max-w-xs">
            <Search className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-muted-foreground" />
            <Input value={search} onChange={(e) => props.onSearchChange(e.target.value)} placeholder="Filter files" className="h-8 text-xs pl-8" />
          </div>
          {prefix && (
            <Button type="button" variant="ghost" size="sm" onClick={() => props.onPrefixChange('')} className="h-8 text-xs font-mono">
              / {prefix} (Reset)
            </Button>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-2">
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
                      <Button type="button" variant="ghost" size="icon" className="h-7 w-7 hover:text-rose-500" title="Delete" onClick={() => props.onDelete(item)}>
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
    </div>
  )
}
