import { useEffect, useState } from 'react'
import { Button } from '@ui-sdk/react/button'
import {
  Dialog,
  DialogBackdrop,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from '@ui-sdk/react/dialog'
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
import { Switch, SwitchThumb } from '@ui-sdk/react/switch'
import { AlertCircle, ArrowRight, Check, ChevronDown, Database, HardDrive, Loader2, X } from 'lucide-react'
import { toast } from 'sonner'
import { formatBytes, type GDriveFileItem, type RestoreJob } from './gdriveTypes'
import { RestorePrefixSelector } from './RestorePrefixSelector'

export interface RestoreTargetSpec {
  mode: 'item' | 'prefix'
  file?: GDriveFileItem
  sourcePrefix?: string
  label: string
}

interface RestoreSummary {
  mode?: 'sync' | 'async_job'
  job?: RestoreJob
  target_bucket?: string
  restored?: number
  skipped?: number
  failed?: number
  restored_bytes?: number
  errors?: string[]
}

interface Props {
  open: boolean
  target: RestoreTargetSpec | null
  onClose: () => void
  onRestored?: () => void
  buckets: string[]
  folders?: string[]
  rootFolderName?: string
  accountIdFilter?: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  apiBase: string
}

export function RestoreToBucketDialog({
  open,
  target,
  onClose,
  onRestored,
  buckets,
  folders = [],
  rootFolderName = 'gDrive',
  accountIdFilter = 'all',
  authFetch,
  apiBase,
}: Props) {
  const [targetBucket, setTargetBucket] = useState('')
  const [sourcePrefix, setSourcePrefix] = useState('')
  const [targetPrefix, setTargetPrefix] = useState('')
  const [overwrite, setOverwrite] = useState(true)
  const [restoring, setRestoring] = useState(false)
  const [summary, setSummary] = useState<RestoreSummary | null>(null)

  const isPrefixEditable = target?.mode === 'prefix'
  const isFolderItem = Boolean(target?.mode === 'item' && target.file?.is_folder)

  useEffect(() => {
    if (!open) return
    setTargetBucket(buckets[0] ?? '')
    setSourcePrefix(
      target?.mode === 'prefix'
        ? (target.sourcePrefix ?? '').replace(/^\/+|\/+$/g, '')
        : (target?.file?.virtual_path ?? '').replace(/^\/+|\/+$/g, ''),
    )
    setTargetPrefix('')
    setOverwrite(true)
    setSummary(null)
  }, [open, buckets, target])

  const cleanSourcePrefix = sourcePrefix.trim().replace(/^\/+|\/+$/g, '')
  const cleanTargetPrefix = targetPrefix.trim().replace(/^\/+|\/+$/g, '')
  const sourceDisplay =
    target?.mode === 'item' && !target.file?.is_folder
      ? `/${rootFolderName}/${target.file?.virtual_path ?? ''}`
      : `/${rootFolderName}/${cleanSourcePrefix || '*'}`
  const destPreview = targetBucket
    ? `s3://${targetBucket}/${cleanTargetPrefix ? `${cleanTargetPrefix}/` : ''}${target?.mode === 'item' && !target.file?.is_folder ? target.file?.name ?? '' : '*'
    }`
    : 'Select bucket'

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    if (!target || !targetBucket) {
      toast.error('Select a destination S3 bucket.')
      return
    }
    setRestoring(true)
    setSummary(null)
    try {
      const payload: Record<string, unknown> = {
        target_bucket: targetBucket,
        target_prefix: cleanTargetPrefix,
        overwrite,
      }
      if (target.mode === 'item' && target.file) {
        payload.file_id = target.file.id
      } else {
        payload.source_prefix = cleanSourcePrefix
      }
      if (accountIdFilter && accountIdFilter !== 'all') {
        payload.account_id = Number(accountIdFilter)
      }

      const res = await authFetch(`${apiBase}/admin/gdrive/restore`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      })
      if (!res.ok) {
        toast.error(await res.text())
        return
      }
      const data: RestoreSummary = await res.json()
      if (data.mode === 'async_job' && data.job) {
        toast.success(
          `Queued background restore job #${data.job.id} (${data.job.total_files} files, ${formatBytes(data.job.total_bytes)})`,
        )
        onRestored?.()
        onClose()
        return
      }

      setSummary(data)
      const restored = data.restored ?? 0
      const skipped = data.skipped ?? 0
      const failed = data.failed ?? 0
      const details = `${restored} restored (${formatBytes(data.restored_bytes)}), ${skipped} skipped, ${failed} failed.`
      if (failed > 0) toast.warning(`Restore finished with errors: ${details}`)
      else if (restored === 0 && skipped > 0) toast.info(`No new objects written: ${details}`)
      else toast.success(`Restored to "${data.target_bucket ?? targetBucket}": ${details}`)
      onRestored?.()
      if ((data.errors?.length ?? 0) === 0) onClose()
    } finally {
      setRestoring(false)
    }
  }

  return (
    <Dialog open={open} onOpenChange={(next) => { if (!next && !restoring) onClose() }}>
      <DialogBackdrop className="fixed inset-0 z-50 bg-black/55 backdrop-blur-[2px]" />
      <DialogContent className="fixed left-1/2 top-1/2 z-50 w-[min(33rem,calc(100%-2rem))] -translate-x-1/2 -translate-y-1/2 rounded-xl border bg-popover p-5 text-popover-foreground shadow-2xl space-y-4 outline-none">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-2.5 min-w-0">
            <div className="h-9 w-9 rounded-lg bg-muted border flex items-center justify-center shrink-0">
              <Database className="w-4 h-4 text-foreground" />
            </div>
            <div className="min-w-0">
              <DialogTitle className="text-sm font-semibold">Restore gDrive Data to Bucket</DialogTitle>
              <DialogDescription className="text-xs text-muted-foreground mt-0.5">
                {isPrefixEditable || isFolderItem
                  ? 'Select a source folder prefix and stream files into an S3 bucket.'
                  : 'Restore this file directly from Google Drive into an S3 bucket.'}
              </DialogDescription>
            </div>
          </div>
          <DialogClose
            aria-label="Close restore to bucket dialog"
            disabled={restoring}
            className="h-7 w-7 inline-flex items-center justify-center rounded-md text-muted-foreground hover:bg-muted cursor-pointer"
          >
            <X className="w-4 h-4" />
          </DialogClose>
        </div>

        <form onSubmit={handleSubmit} className="space-y-3 text-xs">
          <div className="p-2.5 rounded-lg bg-muted/35 border border-border/60 flex items-center justify-between gap-2 font-mono text-[11px]">
            <span className="inline-flex items-center gap-1.5 min-w-0 truncate text-foreground">
              <HardDrive className="w-3.5 h-3.5 text-emerald-500 shrink-0" />
              <span className="truncate">{sourceDisplay}</span>
            </span>
            <ArrowRight className="w-3.5 h-3.5 text-muted-foreground shrink-0" />
            <span className="inline-flex items-center gap-1.5 min-w-0 truncate text-foreground font-semibold">
              <Database className="w-3.5 h-3.5 text-primary shrink-0" />
              <span className="truncate">{destPreview}</span>
            </span>
          </div>

          {isPrefixEditable && (
            <RestorePrefixSelector
              open={open}
              rootFolderName={rootFolderName}
              sourcePrefix={sourcePrefix}
              onSourcePrefixChange={setSourcePrefix}
              folders={folders}
              accountIdFilter={accountIdFilter}
              authFetch={authFetch}
              apiBase={apiBase}
            />
          )}

          <Field name="target_bucket">
            <FieldLabel>Target S3 Bucket</FieldLabel>
            <Select
              value={targetBucket || null}
              items={buckets}
              onValueChange={(v) => setTargetBucket(v ?? '')}
              placeholder={buckets.length === 0 ? 'No buckets available' : 'Select bucket...'}
              required
            >
              <SelectTrigger className="h-8.5 w-full rounded-md border border-input bg-background px-2.5 text-xs">
                <SelectValue />
                <ChevronDown className="w-3.5 h-3.5 text-muted-foreground shrink-0" />
              </SelectTrigger>
              <SelectContent className="z-50 rounded-md border bg-popover p-1 shadow-lg min-w-(--anchor-width) max-h-48">
                {buckets.map((b) => (
                  <SelectItem
                    key={b}
                    value={b}
                    className="flex items-center justify-between gap-2 px-2 py-1.5 text-xs font-mono rounded-sm cursor-pointer hover:bg-accent data-highlighted:bg-accent outline-none"
                  >
                    <span>{b}</span>
                    <SelectItemIndicator><Check className="w-3.5 h-3.5 text-primary" /></SelectItemIndicator>
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </Field>

          <Field name="target_prefix">
            <FieldLabel>Target Prefix (optional)</FieldLabel>
            <Input
              value={targetPrefix}
              onValueChange={setTargetPrefix}
              placeholder="e.g. restored/2026 (empty = bucket root)"
              className="h-8.5 w-full rounded-md border border-input bg-background px-2.5 text-xs font-mono"
            />
          </Field>

          <div className="flex items-center justify-between rounded-lg border px-3 py-2 bg-muted/20">
            <Field name="overwrite_existing">
              <FieldLabel className="text-xs font-medium text-foreground">
                Overwrite existing bucket objects
              </FieldLabel>
              <Switch checked={overwrite} onCheckedChange={setOverwrite} className="cursor-pointer">
                <SwitchThumb />
              </Switch>
            </Field>
          </div>

          {summary?.errors && summary.errors.length > 0 && (
            <div className="rounded-lg border border-amber-500/30 bg-amber-500/10 p-2.5 space-y-1 text-[11px]">
              <div className="flex items-center gap-1.5 font-semibold text-amber-500">
                <AlertCircle className="w-3.5 h-3.5 shrink-0" />
                <span>Restored {summary.restored} · Skipped {summary.skipped} · Failed {summary.failed}</span>
              </div>
              <ul className="max-h-24 overflow-auto space-y-0.5 text-muted-foreground font-mono">
                {summary.errors.map((err, idx) => (
                  <li key={`${idx}-${err}`} className="truncate" title={err}>{err}</li>
                ))}
              </ul>
            </div>
          )}

          <div className="pt-2 border-t flex items-center justify-end gap-2">
            <DialogClose
              disabled={restoring}
              className="h-8 px-3 rounded-lg text-xs font-medium text-muted-foreground hover:text-foreground hover:bg-muted cursor-pointer"
            >
              Cancel
            </DialogClose>
            <Button
              type="submit"
              disabled={restoring || !targetBucket}
              pendingAnnouncement="Restoring Google Drive files into bucket"
              className="h-8 px-4 rounded-lg bg-primary text-primary-foreground hover:bg-primary/90 text-xs font-semibold inline-flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
            >
              {restoring && <Loader2 className="w-3.5 h-3.5 animate-spin" aria-hidden="true" />}
              <span>{restoring ? 'Scheduling...' : 'Restore to Bucket'}</span>
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  )
}
