import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import type { TelegramKeyDetailsResponse, TelegramKeyStorageMode } from './telegramTypes'

interface Options {
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  onUpdated?: () => void
}

export function useTelegramKeys({ apiBase, authFetch, onUpdated }: Options) {
  const [details, setDetails] = useState<TelegramKeyDetailsResponse | null>(null)
  const [busy, setBusy] = useState(false)

  const loadKeyDetails = useCallback(async () => {
    const res = await authFetch(`${apiBase}/admin/telegram/keys/status`)
    if (res.ok) setDetails(await res.json())
  }, [apiBase, authFetch])

  useEffect(() => {
    void loadKeyDetails()
  }, [loadKeyDetails])

  async function setupKey(passphrase: string, storageMode: TelegramKeyStorageMode, idleLockMinutes: number) {
    setBusy(true)
    try {
      const res = await authFetch(`${apiBase}/admin/telegram/keys/setup`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ passphrase, storage_mode: storageMode, idle_lock_minutes: idleLockMinutes }),
      })
      if (!res.ok) {
        const err = await res.json().catch(() => ({}))
        toast.error(err.error || 'Failed to configure encryption key')
        return false
      }
      toast.success('Encryption key configured')
      await loadKeyDetails()
      onUpdated?.()
      return true
    } finally {
      setBusy(false)
    }
  }

  async function unlockKey(passphrase: string) {
    setBusy(true)
    try {
      const res = await authFetch(`${apiBase}/admin/telegram/keys/unlock`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ passphrase }),
      })
      if (!res.ok) {
        const err = await res.json().catch(() => ({}))
        toast.error(err.error || 'Invalid unlock key')
        return false
      }
      const data = await res.json()
      toast.success(data.woke_tasks > 0 ? `Unlocked (${data.woke_tasks} queued task resumed)` : 'Encryption key unlocked')
      await loadKeyDetails()
      onUpdated?.()
      return true
    } finally {
      setBusy(false)
    }
  }

  async function lockKey() {
    setBusy(true)
    try {
      const res = await authFetch(`${apiBase}/admin/telegram/keys/lock`, { method: 'POST' })
      if (res.ok) {
        toast.success('Encryption key locked in memory')
        await loadKeyDetails()
        onUpdated?.()
      }
    } finally {
      setBusy(false)
    }
  }

  async function verifyKey(passphrase: string): Promise<boolean | null> {
    setBusy(true)
    try {
      const res = await authFetch(`${apiBase}/admin/telegram/keys/verify`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ passphrase }),
      })
      if (!res.ok) {
        toast.error('Failed to verify key')
        return null
      }
      const data = await res.json()
      if (data.valid) toast.success('Key matches active fingerprint')
      else toast.error('Key does not match')
      return Boolean(data.valid)
    } finally {
      setBusy(false)
    }
  }

  async function rotateKey(oldPassphrase: string, newPassphrase: string) {
    setBusy(true)
    try {
      const res = await authFetch(`${apiBase}/admin/telegram/keys/rotate`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ old_passphrase: oldPassphrase, new_passphrase: newPassphrase }),
      })
      if (!res.ok) {
        const err = await res.json().catch(() => ({}))
        toast.error(err.error || 'Key rotation failed')
        return false
      }
      const data = await res.json()
      toast.success(`Key rotated (${data.rewrapped_files ?? 0} file DEKs re-wrapped)`)
      await loadKeyDetails()
      onUpdated?.()
      return true
    } finally {
      setBusy(false)
    }
  }

  async function resetKey(newPassphrase: string) {
    setBusy(true)
    try {
      const res = await authFetch(`${apiBase}/admin/telegram/keys/reset`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ new_passphrase: newPassphrase }),
      })
      if (!res.ok) {
        const err = await res.json().catch(() => ({}))
        toast.error(err.error || 'Key reset failed')
        return false
      }
      const data = await res.json()
      toast.success(`Key reset (${data.rewrapped_files ?? 0} file DEKs re-wrapped)`)
      await loadKeyDetails()
      onUpdated?.()
      return true
    } finally {
      setBusy(false)
    }
  }

  return { details, busy, loadKeyDetails, setupKey, unlockKey, lockKey, verifyKey, rotateKey, resetKey }
}
