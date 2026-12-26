import { useState } from 'react'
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
import { Lock, Send, X } from 'lucide-react'
import { toast } from 'sonner'

interface Props {
  open: boolean
  onClose: () => void
  onCreated: () => void
  buckets: string[]
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
}

export function CreateTelegramShareDialog({ open, onClose, onCreated, buckets, apiBase, authFetch }: Props) {
  const [name, setName] = useState('')
  const [sourceBucket, setSourceBucket] = useState(buckets[0] ?? '')
  const [sourcePrefix, setSourcePrefix] = useState('')
  const [targetSubdir, setTargetSubdir] = useState('')
  const [encryptEnabled, setEncryptEnabled] = useState(true)
  const [propagateDelete, setPropagateDelete] = useState(false)
  const [saving, setSaving] = useState(false)

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    const bucket = sourceBucket || buckets[0]
    if (!name.trim() || !bucket) {
      toast.error('Rule name and source bucket are required')
      return
    }
    setSaving(true)
    try {
      const res = await authFetch(`${apiBase}/admin/telegram/shares`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          name: name.trim(),
          source_bucket: bucket,
          source_prefix: sourcePrefix.trim(),
          target_subdir: targetSubdir.trim(),
          encrypt_enabled: encryptEnabled,
          propagate_delete: propagateDelete,
          sync_existing: true,
        }),
      })
      if (!res.ok) {
        const err = await res.json().catch(() => ({}))
        toast.error(err.error || 'Failed to create Telegram backup rule')
        return
      }
      const created = await res.json().catch(() => ({}))
      const queued = Number(created?.queued_objects ?? 0)
      toast.success(
        queued > 0
          ? `Telegram backup rule created (${queued} file(s) queued)`
          : 'Telegram backup rule created',
      )
      setName('')
      setSourcePrefix('')
      setTargetSubdir('')
      onCreated()
      onClose()
    } finally {
      setSaving(false)
    }
  }

  return (
    <Dialog open={open} onOpenChange={(next) => { if (!next) onClose() }}>
      <DialogBackdrop className="fixed inset-0 bg-black/50 z-50" />
      <DialogContent className="fixed left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 z-50 w-full max-w-md rounded-xl border border-border bg-card p-5 shadow-lg space-y-4">
        <div className="flex items-start justify-between">
          <div>
            <DialogTitle className="text-sm font-semibold text-foreground flex items-center gap-2">
              <Send className="w-4 h-4 text-[#4FB8B2]" />
              New Telegram backup rule
            </DialogTitle>
            <DialogDescription className="text-xs text-muted-foreground mt-1">
              Mirror bucket objects to your Telegram Drive pool with per-file encryption and automatic &gt;2 GB splitting.
            </DialogDescription>
          </div>
          <DialogClose className="p-1 text-muted-foreground hover:text-foreground">
            <X className="w-4 h-4" />
          </DialogClose>
        </div>

        <form onSubmit={handleSubmit} className="space-y-3">
          <Field>
            <FieldLabel className="text-xs">Rule name</FieldLabel>
            <Input value={name} onChange={(e) => setName(e.target.value)} placeholder="Daily DB backups" required className="h-9 text-xs" />
          </Field>
          <Field>
            <FieldLabel className="text-xs">Source bucket</FieldLabel>
            <select
              value={sourceBucket || buckets[0] || ''}
              onChange={(e) => setSourceBucket(e.target.value)}
              className="w-full h-9 rounded-lg border border-border bg-background px-2.5 text-xs"
            >
              {buckets.map((b) => <option key={b} value={b}>{b}</option>)}
            </select>
          </Field>
          <div className="grid grid-cols-2 gap-3">
            <Field>
              <FieldLabel className="text-xs">Source prefix (optional)</FieldLabel>
              <Input value={sourcePrefix} onChange={(e) => setSourcePrefix(e.target.value)} placeholder="backups/" className="h-9 text-xs font-mono" />
            </Field>
            <Field>
              <FieldLabel className="text-xs">Target subdir (optional)</FieldLabel>
              <Input value={targetSubdir} onChange={(e) => setTargetSubdir(e.target.value)} placeholder="prod-backups" className="h-9 text-xs font-mono" />
            </Field>
          </div>
          <div className="space-y-2 pt-1 text-xs">
            <label className="flex items-center gap-2 cursor-pointer">
              <input type="checkbox" checked={encryptEnabled} onChange={(e) => setEncryptEnabled(e.target.checked)} className="rounded" />
              <Lock className="w-3.5 h-3.5 text-muted-foreground" />
              <span>Encrypt every file before upload (AES-256-GCM)</span>
            </label>
            <label className="flex items-center gap-2 cursor-pointer">
              <input type="checkbox" checked={propagateDelete} onChange={(e) => setPropagateDelete(e.target.checked)} className="rounded" />
              <span>Propagate object deletions to Telegram</span>
            </label>
          </div>

          <div className="flex justify-end gap-2 pt-2">
            <Button type="button" onClick={onClose} className="h-8 px-3 text-xs rounded-lg border border-border bg-transparent text-foreground">Cancel</Button>
            <Button type="submit" disabled={saving} className="h-8 px-3 text-xs rounded-lg bg-[#4FB8B2] text-slate-950 font-medium">
              {saving ? 'Creating...' : 'Create rule'}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  )
}
