import { useEffect, useState } from 'react'
import { Field, FieldLabel } from '@ui-sdk/react/field'
import { Input } from '@ui-sdk/react/input'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectItemIndicator,
  SelectTrigger,
  SelectValue,
} from '@ui-sdk/react/select'
import { Check, ChevronDown, Folder } from 'lucide-react'
import { formatBytes, type RestoreScopeEstimate } from './gdriveTypes'

const ALL_PREFIX_SENTINEL = '__all_gdrive__'

interface Props {
  open: boolean
  rootFolderName: string
  sourcePrefix: string
  onSourcePrefixChange: (value: string) => void
  folders: string[]
  accountIdFilter: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  apiBase: string
}

export function RestorePrefixSelector({
  open,
  rootFolderName,
  sourcePrefix,
  onSourcePrefixChange,
  folders,
  accountIdFilter,
  authFetch,
  apiBase,
}: Props) {
  const [estimate, setEstimate] = useState<RestoreScopeEstimate | null>(null)
  const [loadingEstimate, setLoadingEstimate] = useState(false)

  const cleanPfx = sourcePrefix.trim().replace(/^\/+|\/+$/g, '')

  useEffect(() => {
    if (!open) return
    let cancelled = false
    const timer = setTimeout(async () => {
      setLoadingEstimate(true)
      try {
        const params = new URLSearchParams({ prefix: cleanPfx })
        if (accountIdFilter && accountIdFilter !== 'all') {
          params.set('account_id', accountIdFilter)
        }
        const res = await authFetch(`${apiBase}/admin/gdrive/restore/estimate?${params.toString()}`)
        if (res.ok && !cancelled) setEstimate(await res.json())
      } catch {
      } finally {
        if (!cancelled) setLoadingEstimate(false)
      }
    }, 150)
    return () => {
      cancelled = true
      clearTimeout(timer)
    }
  }, [open, cleanPfx, accountIdFilter, apiBase, authFetch])

  const selectVal = folders.includes(cleanPfx)
    ? cleanPfx
    : cleanPfx === ''
      ? ALL_PREFIX_SENTINEL
      : null
  const selectItems = [ALL_PREFIX_SENTINEL, ...folders]

  return (
    <div className="space-y-2.5 rounded-lg border border-border/70 bg-muted/20 p-3">
      {folders.length > 0 && (
        <Field name="indexed_source_folder">
          <FieldLabel>Indexed Source Folder (/{rootFolderName})</FieldLabel>
          <Select
            value={selectVal}
            items={selectItems}
            onValueChange={(v) => onSourcePrefixChange(v === ALL_PREFIX_SENTINEL || !v ? '' : v)}
            placeholder="Choose indexed folder or enter prefix below..."
          >
            <SelectTrigger className="h-8.5 w-full rounded-md border border-input bg-background px-2.5 text-xs">
              <SelectValue />
              <ChevronDown className="w-3.5 h-3.5 text-muted-foreground shrink-0" />
            </SelectTrigger>
            <SelectContent className="z-50 rounded-md border bg-popover p-1 shadow-lg min-w-(--anchor-width) max-h-48">
              <SelectItem
                value={ALL_PREFIX_SENTINEL}
                className="flex items-center justify-between gap-2 px-2 py-1.5 text-xs font-mono rounded-sm cursor-pointer hover:bg-accent data-highlighted:bg-accent outline-none"
              >
                <span>/{rootFolderName} (All folders)</span>
                <SelectItemIndicator><Check className="w-3.5 h-3.5 text-primary" /></SelectItemIndicator>
              </SelectItem>
              {folders.map((folder) => (
                <SelectItem
                  key={folder}
                  value={folder}
                  className="flex items-center justify-between gap-2 px-2 py-1.5 text-xs font-mono rounded-sm cursor-pointer hover:bg-accent data-highlighted:bg-accent outline-none"
                >
                  <span>/{rootFolderName}/{folder}</span>
                  <SelectItemIndicator><Check className="w-3.5 h-3.5 text-primary" /></SelectItemIndicator>
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
      )}

      <Field name="source_prefix">
        <FieldLabel>Source Folder Prefix (/{rootFolderName})</FieldLabel>
        <Input
          value={sourcePrefix}
          onValueChange={onSourcePrefixChange}
          placeholder={`e.g. backups/2026 (empty = entire /${rootFolderName})`}
          className="h-8.5 w-full rounded-md border border-input bg-background px-2.5 text-xs font-mono"
        />
      </Field>

      <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-muted-foreground pt-0.5">
        <span className="inline-flex items-center gap-1.5 font-medium text-foreground">
          <Folder className="w-3.5 h-3.5 text-emerald-500 shrink-0" />
          {loadingEstimate ? (
            <span>Estimating scope...</span>
          ) : estimate ? (
            <span className="tabular-nums">
              {estimate.file_count} files · {formatBytes(estimate.total_bytes)}
              {estimate.native_docs_count > 0
                ? ` (${estimate.native_docs_count} native Docs skipped)`
                : ''}
            </span>
          ) : (
            <span>Ready to queue background restore</span>
          )}
        </span>
        <span className="text-[10px] px-1.5 py-0.5 rounded bg-muted text-muted-foreground">
          Async resumable job
        </span>
      </div>
    </div>
  )
}
