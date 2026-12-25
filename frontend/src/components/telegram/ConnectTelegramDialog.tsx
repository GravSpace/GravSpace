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
import { Loader2, Send, X } from 'lucide-react'
import { toast } from 'sonner'
import type { TelegramSettings } from './telegramTypes'

interface Props {
  open: boolean
  onClose: () => void
  onConnected: () => void
  settings: TelegramSettings | undefined
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
}

export function ConnectTelegramDialog({ open, onClose, onConnected, settings, apiBase, authFetch }: Props) {
  const [step, setStep] = useState<'phone' | 'code' | 'password'>('phone')
  const [apiId, setApiId] = useState(settings?.api_id ? String(settings.api_id) : '')
  const [apiHash, setApiHash] = useState('')
  const [phone, setPhone] = useState('')
  const [code, setCode] = useState('')
  const [password, setPassword] = useState('')
  const [authId, setAuthId] = useState('')
  const [peerType, setPeerType] = useState<'channel' | 'saved_messages'>('channel')
  const [channelTitle, setChannelTitle] = useState('GravSpace Backup')
  const [busy, setBusy] = useState(false)

  function resetAndClose() {
    setStep('phone')
    setCode('')
    setPassword('')
    setAuthId('')
    onClose()
  }

  async function handleSendCode(e: React.FormEvent) {
    e.preventDefault()
    setBusy(true)
    try {
      const body: Record<string, unknown> = { phone: phone.trim() }
      if (apiId.trim()) body.api_id = Number(apiId.trim())
      if (apiHash.trim()) body.api_hash = apiHash.trim()
      const res = await authFetch(`${apiBase}/admin/telegram/auth/send-code`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
      })
      const data = await res.json().catch(() => ({}))
      if (!res.ok) {
        toast.error(data.error || 'Failed to send login code')
        return
      }
      setAuthId(data.auth_id)
      setStep('code')
      toast.success('Verification code sent via Telegram')
    } finally {
      setBusy(false)
    }
  }

  async function handleVerifyCode(e: React.FormEvent) {
    e.preventDefault()
    setBusy(true)
    try {
      const res = await authFetch(`${apiBase}/admin/telegram/auth/verify-code`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          auth_id: authId,
          code: code.trim(),
          storage_peer_type: peerType,
          channel_title: channelTitle.trim() || 'GravSpace Backup',
        }),
      })
      const data = await res.json().catch(() => ({}))
      if (!res.ok) {
        toast.error(data.error || 'Verification failed')
        return
      }
      if (data.status === 'password_required') {
        setStep('password')
        toast.info('Two-step verification password required')
        return
      }
      toast.success('Telegram account connected')
      onConnected()
      resetAndClose()
    } finally {
      setBusy(false)
    }
  }

  async function handleVerifyPassword(e: React.FormEvent) {
    e.preventDefault()
    setBusy(true)
    try {
      const res = await authFetch(`${apiBase}/admin/telegram/auth/verify-password`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          auth_id: authId,
          password,
          storage_peer_type: peerType,
          channel_title: channelTitle.trim() || 'GravSpace Backup',
        }),
      })
      const data = await res.json().catch(() => ({}))
      if (!res.ok) {
        toast.error(data.error || 'Invalid 2FA password')
        return
      }
      toast.success('Telegram account connected')
      onConnected()
      resetAndClose()
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog open={open} onOpenChange={(next) => { if (!next) resetAndClose() }}>
      <DialogBackdrop className="fixed inset-0 bg-black/50 z-50" />
      <DialogContent className="fixed left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 z-50 w-full max-w-md rounded-xl border border-border bg-card p-5 shadow-lg space-y-4">
        <div className="flex items-start justify-between gap-2">
          <div>
            <DialogTitle className="text-sm font-semibold text-foreground flex items-center gap-2">
              <Send className="w-4 h-4 text-[#4FB8B2]" />
              Connect Telegram account
            </DialogTitle>
            <DialogDescription className="text-xs text-muted-foreground mt-1">
              Sign in with MTProto credentials from my.telegram.org for up to 2 GB per part (4 GB Premium).
            </DialogDescription>
          </div>
          <DialogClose className="p-1 rounded-md text-muted-foreground hover:text-foreground">
            <X className="w-4 h-4" />
          </DialogClose>
        </div>

        {step === 'phone' && (
          <form onSubmit={handleSendCode} className="space-y-3">
            <div className="grid grid-cols-2 gap-3">
              <Field>
                <FieldLabel className="text-xs">API ID</FieldLabel>
                <Input
                  value={apiId}
                  onChange={(e) => setApiId(e.target.value)}
                  placeholder={settings?.api_id ? String(settings.api_id) : '12345678'}
                  required={!settings?.credentials_configured}
                  className="h-9 text-xs font-mono"
                />
              </Field>
              <Field>
                <FieldLabel className="text-xs">API Hash</FieldLabel>
                <Input
                  type="password"
                  value={apiHash}
                  onChange={(e) => setApiHash(e.target.value)}
                  placeholder={settings?.has_api_hash ? 'Saved (optional)' : '32-char hash'}
                  required={!settings?.has_api_hash}
                  className="h-9 text-xs font-mono"
                />
              </Field>
            </div>
            <Field>
              <FieldLabel className="text-xs">Phone number (international format)</FieldLabel>
              <Input
                value={phone}
                onChange={(e) => setPhone(e.target.value)}
                placeholder="+628123456789"
                required
                className="h-9 text-xs font-mono"
              />
            </Field>
            <div className="grid grid-cols-2 gap-2 text-xs">
              <button
                type="button"
                onClick={() => setPeerType('channel')}
                className={`h-9 rounded-lg border px-2 text-left transition-colors ${
                  peerType === 'channel' ? 'border-[#4FB8B2] bg-[#4FB8B2]/10 text-foreground font-medium' : 'border-border text-muted-foreground'
                }`}
              >
                Private channel
              </button>
              <button
                type="button"
                onClick={() => setPeerType('saved_messages')}
                className={`h-9 rounded-lg border px-2 text-left transition-colors ${
                  peerType === 'saved_messages' ? 'border-[#4FB8B2] bg-[#4FB8B2]/10 text-foreground font-medium' : 'border-border text-muted-foreground'
                }`}
              >
                Saved Messages
              </button>
            </div>
            {peerType === 'channel' && (
              <Field>
                <FieldLabel className="text-xs">Backup channel name</FieldLabel>
                <Input value={channelTitle} onChange={(e) => setChannelTitle(e.target.value)} className="h-9 text-xs" />
              </Field>
            )}
            <div className="flex justify-end gap-2 pt-2">
              <Button type="button" onClick={resetAndClose} className="h-8 px-3 text-xs rounded-lg border border-border bg-transparent text-foreground">
                Cancel
              </Button>
              <Button type="submit" disabled={busy} className="h-8 px-3 text-xs rounded-lg bg-[#4FB8B2] text-slate-950 font-medium inline-flex items-center gap-1.5">
                {busy && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
                Send code
              </Button>
            </div>
          </form>
        )}

        {step === 'code' && (
          <form onSubmit={handleVerifyCode} className="space-y-3">
            <Field>
              <FieldLabel className="text-xs">Login code from Telegram</FieldLabel>
              <Input value={code} onChange={(e) => setCode(e.target.value)} placeholder="12345" required className="h-9 text-xs font-mono tracking-widest" />
            </Field>
            <div className="flex justify-end gap-2 pt-2">
              <Button type="button" onClick={() => setStep('phone')} className="h-8 px-3 text-xs rounded-lg border border-border bg-transparent text-foreground">
                Back
              </Button>
              <Button type="submit" disabled={busy} className="h-8 px-3 text-xs rounded-lg bg-[#4FB8B2] text-slate-950 font-medium inline-flex items-center gap-1.5">
                {busy && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
                Verify code
              </Button>
            </div>
          </form>
        )}

        {step === 'password' && (
          <form onSubmit={handleVerifyPassword} className="space-y-3">
            <Field>
              <FieldLabel className="text-xs">Two-step verification password</FieldLabel>
              <Input type="password" value={password} onChange={(e) => setPassword(e.target.value)} required className="h-9 text-xs" />
            </Field>
            <div className="flex justify-end gap-2 pt-2">
              <Button type="submit" disabled={busy} className="h-8 px-3 text-xs rounded-lg bg-[#4FB8B2] text-slate-950 font-medium inline-flex items-center gap-1.5">
                {busy && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
                Unlock & connect
              </Button>
            </div>
          </form>
        )}
      </DialogContent>
    </Dialog>
  )
}
