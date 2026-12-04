import { useRef, useState } from 'react'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectItemIndicator,
  SelectTrigger,
  SelectValue,
} from '@ui-sdk/react/select'
import { Input } from '@ui-sdk/react/input'
import {
  Check,
  ChevronDown,
  ChevronRight,
  Database,
  FolderPlus,
  RefreshCw,
  ScrollText,
  Search,
  Upload,
} from 'lucide-react'
import { Button } from '../ui/button'
import type { GDriveAccount } from './gdriveTypes'

interface GDriveExplorerToolbarProps {
  rootFolderName: string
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
  onRestoreFolder?: (folderPrefix: string) => void
  onOpenRestoreLogs?: () => void
}

export function GDriveExplorerToolbar({
  rootFolderName,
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
  onRestoreFolder,
  onOpenRestoreLogs,
}: GDriveExplorerToolbarProps) {
  const fileInputRef = useRef<HTMLInputElement>(null)
  const [newFolderOpen, setNewFolderOpen] = useState(false)
  const [folderName, setFolderName] = useState('')

  const segments = prefix.split('/').filter(Boolean)
  const accountOptions = [
    { value: 'all', label: 'All Accounts' },
    ...accounts.map((a) => ({ value: String(a.id), label: a.email })),
  ]

  async function submitNewFolder(e: React.FormEvent) {
    e.preventDefault()
    if (!folderName.trim()) return
    const ok = await onCreateFolder(folderName.trim())
    if (ok) {
      setFolderName('')
      setNewFolderOpen(false)
    }
  }

  return (
    <>
      <div className="p-3.5 border-b bg-muted/20 flex flex-wrap items-center justify-between gap-2.5">
        <nav className="flex items-center gap-1 text-xs min-w-0 flex-wrap" aria-label="Folder path">
          <button
            type="button"
            onClick={() => onPrefixChange('')}
            className="font-mono font-semibold text-foreground hover:text-primary cursor-pointer px-1.5 py-0.5 rounded hover:bg-muted"
          >
            /{rootFolderName || 'gDrive'}
          </button>
          {segments.map((seg, i) => {
            const pathToHere = segments.slice(0, i + 1).join('/')
            return (
              <span key={pathToHere} className="flex items-center gap-1">
                <ChevronRight className="w-3.5 h-3.5 text-muted-foreground" />
                <button
                  type="button"
                  onClick={() => onPrefixChange(pathToHere)}
                  className="font-mono text-foreground hover:text-primary cursor-pointer px-1.5 py-0.5 rounded hover:bg-muted"
                >
                  {seg}
                </button>
              </span>
            )
          })}
        </nav>

        <div className="flex flex-wrap items-center gap-2">
          <div className="relative">
            <Search className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none" />
            <Input
              value={search}
              onChange={(e) => onSearchChange(e.target.value)}
              placeholder="Search gDrive..."
              aria-label="Search gDrive files"
              className="h-8 pl-8 w-44 text-xs"
            />
          </div>

          <Select
            value={accountFilter}
            items={accountOptions}
            onValueChange={(val) => val && onAccountFilterChange(val)}
          >
            <SelectTrigger
              aria-label="Filter by Google Drive account"
              className="h-8 min-w-36 inline-flex items-center justify-between gap-2 rounded-md border border-input bg-background px-2.5 text-xs cursor-pointer"
            >
              <SelectValue />
              <ChevronDown className="w-3.5 h-3.5 text-muted-foreground shrink-0" />
            </SelectTrigger>
            <SelectContent className="z-50 rounded-md border bg-popover p-1 shadow-md min-w-44">
              {accountOptions.map((opt) => (
                <SelectItem
                  key={opt.value}
                  value={opt.value}
                  className="flex items-center justify-between gap-2 px-2 py-1.5 text-xs rounded-sm cursor-pointer hover:bg-accent outline-none data-highlighted:bg-accent"
                >
                  <span className="truncate">{opt.label}</span>
                  <SelectItemIndicator>
                    <Check className="w-3.5 h-3.5 text-primary" />
                  </SelectItemIndicator>
                </SelectItem>
              ))}
            </SelectContent>
          </Select>

          <Button
            type="button"
            variant="outline"
            size="sm"
            className="h-8 text-xs gap-1.5"
            onClick={() => setNewFolderOpen((v) => !v)}
          >
            <FolderPlus className="w-3.5 h-3.5" />
            Folder
          </Button>

          <Button
            type="button"
            variant="outline"
            size="sm"
            className="h-8 text-xs gap-1.5"
            onClick={onSyncDrive}
            disabled={syncingDrive}
          >
            <RefreshCw className={`w-3.5 h-3.5 ${syncingDrive ? 'animate-spin' : ''}`} />
            Sync Drive
          </Button>

          {onRestoreFolder && (
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-8 text-xs gap-1.5"
              onClick={() => onRestoreFolder(prefix)}
            >
              <Database className="w-3.5 h-3.5" />
              Restore to Bucket
            </Button>
          )}
          {onOpenRestoreLogs && (
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-8 text-xs gap-1.5"
              onClick={onOpenRestoreLogs}
            >
              <ScrollText className="w-3.5 h-3.5" />
              Restore Logs
            </Button>
          )}

          <input
            ref={fileInputRef}
            type="file"
            multiple
            className="hidden"
            onChange={(e) => {
              if (e.target.files?.length) {
                onUploadFiles(e.target.files)
                e.target.value = ''
              }
            }}
          />
          <Button
            type="button"
            size="sm"
            className="h-8 text-xs gap-1.5"
            disabled={uploading}
            onClick={() => fileInputRef.current?.click()}
          >
            <Upload className="w-3.5 h-3.5" />
            {uploading ? 'Uploading...' : 'Upload'}
          </Button>
        </div>
      </div>

      {newFolderOpen && (
        <form onSubmit={submitNewFolder} className="px-3.5 py-2.5 border-b bg-muted/30 flex items-center gap-2">
          <Input
            value={folderName}
            onChange={(e) => setFolderName(e.target.value)}
            placeholder="Subfolder name inside gDrive..."
            aria-label="New gDrive subfolder name"
            className="h-8 max-w-xs text-xs"
            autoFocus
          />
          <Button type="submit" size="sm" className="h-8 text-xs">
            Create Folder
          </Button>
          <Button type="button" variant="ghost" size="sm" className="h-8 text-xs" onClick={() => setNewFolderOpen(false)}>
            Cancel
          </Button>
        </form>
      )}
    </>
  )
}
