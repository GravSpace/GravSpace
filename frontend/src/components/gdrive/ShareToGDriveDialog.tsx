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
import { Check, ChevronDown, UploadCloud, X } from 'lucide-react'
import { toast } from 'sonner'

interface Props {
  open: boolean
  onClose: () => void
  onSuccess?: () => void
  buckets: string[]
  initialBucket?: string
  initialPrefix?: string
  rootFolderName?: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  apiBase: string
}

const MODE_ITEMS = [
  { value: 'live', label: 'Live Auto-Sync Rule (sync existing + new uploads)' },
  { value: 'once', label: 'One-Time Copy Now' },
]

const ROUTING_ITEMS = [
  { value: 'default', label: 'Use gDrive Pool Default' },
  { value: 'most_available', label: 'Most Available Space' },
  { value: 'round_robin', label: 'Round-Robin' },
  { value: 'priority_order', label: 'Priority Order' },
]

export function ShareToGDriveDialog({
  open,
  onClose,
  onSuccess,
  buckets,
  initialBucket,
  initialPrefix = '',
  rootFolderName = 'gDrive',
  authFetch,
  apiBase,
}: Props) {
  const [sourceBucket, setSourceBucket] = useState('')
  const [sourcePrefix, setSourcePrefix] = useState('')
  const [targetSubdir, setTargetSubdir] = useState('')
  const [mode, setMode] = useState<'live' | 'once'>('live')
  const [routingOverride, setRoutingOverride] = useState('default')
  const [propagateDelete, setPropagateDelete] = useState(false)
  const [submitting, setSubmitting] = useState(false)

  useEffect(() => {
    if (!open) return
    const b = initialBucket || buckets[0] || ''
    setSourceBucket(b)
    setSourcePrefix(initialPrefix)
    setTargetSubdir(b)
    setMode('live')
    setRoutingOverride('default')
    setPropagateDelete(false)
  }, [open, initialBucket, initialPrefix, buckets])

  const bucketItems = buckets.map((b) => ({ value: b, label: b }))

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    if (!sourceBucket) {
      toast.error('Select a source bucket.')
      return
    }
    setSubmitting(true)
    try {
      const res = await authFetch(`${apiBase}/admin/buckets/${sourceBucket}/share-gdrive`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          source_prefix: sourcePrefix.trim(),
          target_subdir: targetSubdir.trim() || sourceBucket,
          mode,
          routing_override: routingOverride === 'default' ? null : routingOverride,
          propagate_delete: mode === 'live' ? propagateDelete : false,
        }),
      })
      if (!res.ok) {
        toast.error(await res.text())
        return
      }
      const result = await res.json()
      toast.success(
        mode === 'live'
          ? `gDrive sync rule created (${result.queued} object(s) queued).`
          : `Queued ${result.queued} object(s) for upload to /${rootFolderName}/${result.target_subdir}.`,
      )
      onSuccess?.()
      onClose()
    } finally {
      setSubmitting(false)
    }
  }

  return (
    <Dialog open={open} onOpenChange={(next) => { if (!next) onClose() }}>
      <DialogBackdrop className="fixed inset-0 z-50 bg-black/55 backdrop-blur-[2px]" />
      <DialogContent className="fixed left-1/2 top-1/2 z-50 w-[min(32rem,calc(100%-2rem))] -translate-x-1/2 -translate-y-1/2 rounded-xl border bg-popover p-5 text-popover-foreground shadow-2xl space-y-4 outline-none">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-2.5 min-w-0">
            <div className="h-9 w-9 rounded-lg bg-muted border flex items-center justify-center shrink-0">
              <UploadCloud className="w-4 h-4 text-muted-foreground" />
            </div>
            <div className="min-w-0">
              <DialogTitle className="text-sm font-semibold">Share Bucket to gDrive</DialogTitle>
              <DialogDescription className="text-xs text-muted-foreground mt-0.5">
                Route bucket data automatically across your pooled Google Drive accounts.
              </DialogDescription>
            </div>
          </div>
          <DialogClose
            aria-label="Close share to gDrive dialog"
            className="h-7 w-7 inline-flex items-center justify-center rounded-md text-muted-foreground hover:bg-muted cursor-pointer"
          >
            <X className="w-4 h-4" />
          </DialogClose>
        </div>

        <form onSubmit={handleSubmit} className="space-y-3 text-xs">
          <Field name="gdrive_source_bucket" className="space-y-1">
            <FieldLabel className="text-xs font-medium">Source Bucket</FieldLabel>
            <Select value={sourceBucket} items={bucketItems} onValueChange={(v) => v && setSourceBucket(v)}>
              <SelectTrigger
                aria-label="Source bucket"
                className="h-8.5 w-full inline-flex items-center justify-between rounded-md border border-input bg-background px-2.5 font-mono text-xs cursor-pointer"
              >
                <SelectValue placeholder="Choose bucket" />
                <ChevronDown className="w-3.5 h-3.5 text-muted-foreground" />
              </SelectTrigger>
              <SelectContent className="z-50 rounded-md border bg-popover p-1 shadow-md min-w-52">
                {bucketItems.map((item) => (
                  <SelectItem
                    key={item.value}
                    value={item.value}
                    className="flex items-center justify-between px-2 py-1.5 font-mono text-xs rounded-sm cursor-pointer hover:bg-accent outline-none data-highlighted:bg-accent"
                  >
                    <span>{item.label}</span>
                    <SelectItemIndicator><Check className="w-3.5 h-3.5 text-primary" /></SelectItemIndicator>
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </Field>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
            <Field name="gdrive_source_prefix" className="space-y-1">
              <FieldLabel className="text-xs font-medium">Folder / Key Prefix (optional)</FieldLabel>
              <Input
                value={sourcePrefix}
                onValueChange={setSourcePrefix}
                placeholder="All objects or e.g. backups/"
                className="h-8.5 w-full rounded-md border border-input bg-background px-2.5 font-mono text-xs"
              />
            </Field>
            <Field name="gdrive_target_subdir" className="space-y-1">
              <FieldLabel className="text-xs font-medium">Subfolder inside /{rootFolderName}</FieldLabel>
              <Input
                value={targetSubdir}
                onValueChange={setTargetSubdir}
                placeholder={sourceBucket || 'bucket-archive'}
                className="h-8.5 w-full rounded-md border border-input bg-background px-2.5 font-mono text-xs"
              />
            </Field>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
            <Field name="gdrive_share_mode" className="space-y-1">
              <FieldLabel className="text-xs font-medium">Transfer Mode</FieldLabel>
              <Select value={mode} items={MODE_ITEMS} onValueChange={(v) => v && setMode(v as 'live' | 'once')}>
                <SelectTrigger
                  aria-label="Transfer mode"
                  className="h-8.5 w-full inline-flex items-center justify-between rounded-md border border-input bg-background px-2.5 text-xs cursor-pointer"
                >
                  <SelectValue />
                  <ChevronDown className="w-3.5 h-3.5 text-muted-foreground" />
                </SelectTrigger>
                <SelectContent className="z-50 rounded-md border bg-popover p-1 shadow-md min-w-56">
                  {MODE_ITEMS.map((item) => (
                    <SelectItem
                      key={item.value}
                      value={item.value}
                      className="flex items-center justify-between px-2 py-1.5 text-xs rounded-sm cursor-pointer hover:bg-accent outline-none data-highlighted:bg-accent"
                    >
                      <span>{item.label}</span>
                      <SelectItemIndicator><Check className="w-3.5 h-3.5 text-primary" /></SelectItemIndicator>
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </Field>

            <Field name="gdrive_routing_override" className="space-y-1">
              <FieldLabel className="text-xs font-medium">Routing Rule</FieldLabel>
              <Select value={routingOverride} items={ROUTING_ITEMS} onValueChange={(v) => v && setRoutingOverride(v)}>
                <SelectTrigger
                  aria-label="Routing rule override"
                  className="h-8.5 w-full inline-flex items-center justify-between rounded-md border border-input bg-background px-2.5 text-xs cursor-pointer"
                >
                  <SelectValue />
                  <ChevronDown className="w-3.5 h-3.5 text-muted-foreground" />
                </SelectTrigger>
                <SelectContent className="z-50 rounded-md border bg-popover p-1 shadow-md min-w-48">
                  {ROUTING_ITEMS.map((item) => (
                    <SelectItem
                      key={item.value}
                      value={item.value}
                      className="flex items-center justify-between px-2 py-1.5 text-xs rounded-sm cursor-pointer hover:bg-accent outline-none data-highlighted:bg-accent"
                    >
                      <span>{item.label}</span>
                      <SelectItemIndicator><Check className="w-3.5 h-3.5 text-primary" /></SelectItemIndicator>
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </Field>
          </div>

          {mode === 'live' && (
            <div className="flex items-center justify-between rounded-lg border bg-muted/25 px-3 py-2">
              <div>
                <div className="font-medium text-foreground">Mirror deletes to Google Drive</div>
                <div className="text-[11px] text-muted-foreground">
                  Off by default so deleted bucket files remain safely archived in Drive.
                </div>
              </div>
              <Switch
                checked={propagateDelete}
                aria-label="Mirror deletes to Google Drive"
                onCheckedChange={setPropagateDelete}
                className="[--ui-primary:#10b981] [--ui-primary-foreground:#ffffff] [--ui-muted:var(--muted)]"
              >
                <SwitchThumb />
              </Switch>
            </div>
          )}

          <div className="flex justify-end gap-2 pt-2 border-t">
            <Button type="button" onClick={onClose} className="h-8 px-3 rounded-md border text-xs cursor-pointer">
              Cancel
            </Button>
            <Button
              type="submit"
              disabled={submitting || !sourceBucket}
              className="h-8 px-3.5 rounded-md bg-primary text-primary-foreground text-xs font-medium cursor-pointer"
            >
              {submitting ? 'Sharing...' : mode === 'live' ? 'Create Share & Sync' : 'Send to gDrive'}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  )
}
