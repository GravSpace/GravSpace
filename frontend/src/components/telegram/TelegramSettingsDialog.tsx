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
import { Settings2, X } from 'lucide-react'
import type { TelegramRoutingStrategy, TelegramSettings } from './telegramTypes'

interface Props {
  open: boolean
  onClose: () => void
  settings: TelegramSettings | undefined
  onSave: (patch: Partial<TelegramSettings> & { api_hash?: string }) => Promise<boolean>
}

export function TelegramSettingsDialog({ open, onClose, settings, onSave }: Props) {
  const [strategy, setStrategy] = useState<TelegramRoutingStrategy>('least_used')
  const [apiId, setApiId] = useState('')
  const [apiHash, setApiHash] = useState('')
  const [partMb, setPartMb] = useState('1900')
  const [saving, setSaving] = useState(false)

  useEffect(() => {
    if (!open) return
    setStrategy(settings?.routing_strategy ?? 'least_used')
    setApiId(settings?.api_id ? String(settings.api_id) : '')
    setApiHash('')
    setPartMb(String(Math.round((settings?.default_part_max_bytes ?? 1900 * 1024 * 1024) / (1024 * 1024))))
  }, [open, settings])

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    setSaving(true)
    try {
      const ok = await onSave({
        routing_strategy: strategy,
        api_id: apiId.trim() ? Number(apiId.trim()) : undefined,
        api_hash: apiHash.trim() || undefined,
        default_part_max_bytes: Math.max(1, Math.min(3800, Number(partMb) || 1900)) * 1024 * 1024,
      })
      if (ok) onClose()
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
              <Settings2 className="w-4 h-4 text-[#4FB8B2]" />
              Telegram pool settings
            </DialogTitle>
            <DialogDescription className="text-xs text-muted-foreground mt-1">
              Configure account routing, auto-split size, and MTProto credentials.
            </DialogDescription>
          </div>
          <DialogClose className="p-1 text-muted-foreground hover:text-foreground">
            <X className="w-4 h-4" />
          </DialogClose>
        </div>

        <form onSubmit={handleSubmit} className="space-y-3">
          <Field>
            <FieldLabel className="text-xs">Routing strategy</FieldLabel>
            <select
              value={strategy}
              onChange={(e) => setStrategy(e.target.value as TelegramRoutingStrategy)}
              className="w-full h-9 rounded-lg border border-border bg-background px-2.5 text-xs"
            >
              <option value="least_used">Least used bytes</option>
              <option value="round_robin">Round robin</option>
              <option value="priority_order">Priority order</option>
            </select>
          </Field>

          <Field>
            <FieldLabel className="text-xs">Default auto-split size (MiB, max 1900 standard / 3800 Premium)</FieldLabel>
            <Input type="number" min={1} max={3800} value={partMb} onChange={(e) => setPartMb(e.target.value)} className="h-9 text-xs font-mono" />
          </Field>

          <div className="grid grid-cols-2 gap-3">
            <Field>
              <FieldLabel className="text-xs">API ID</FieldLabel>
              <Input value={apiId} onChange={(e) => setApiId(e.target.value)} className="h-9 text-xs font-mono" />
            </Field>
            <Field>
              <FieldLabel className="text-xs">API Hash</FieldLabel>
              <Input type="password" value={apiHash} onChange={(e) => setApiHash(e.target.value)} placeholder={settings?.has_api_hash ? 'Unchanged' : 'Enter hash'} className="h-9 text-xs font-mono" />
            </Field>
          </div>

          <div className="flex justify-end gap-2 pt-2">
            <Button type="button" onClick={onClose} className="h-8 px-3 text-xs rounded-lg border border-border bg-transparent text-foreground">Cancel</Button>
            <Button type="submit" disabled={saving} className="h-8 px-3 text-xs rounded-lg bg-[#4FB8B2] text-slate-950 font-medium">
              {saving ? 'Saving...' : 'Save settings'}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  )
}
