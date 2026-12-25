import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import type { CloudKeyDetails, KeyStorageMode } from '../security/CloudKeyManagerPanel'

interface Options {
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  onUpdated?: () => void
}

export function useGDriveKeys({ apiBase, authFetch, onUpdated }: Options) {
  const [details, setDetails] = useState<CloudKeyDetails | null>(null)
  const [busy, setBusy] = useState(false)

  const loadKeyDetails = useCallback(async () => {
    const res = await authFetch(`${apiBase}/admin/gdrive/keys/status`)
    if (res.ok) setDetails(await res.json())
  }, [apiBase, authFetch])

  useEffect(() => {
    void loadKeyDetails()
  }, [loadKeyDetails])

  async function postJson(path: string, body?: object, fallbackErr = 'Request failed') {
    setBusy(true)
    try {
      const res = await authFetch(`${apiBase}/admin/gdrive/keys/${path}`, {
        method: 'POST',
        headers: body ? { 'Content-Type': 'application/json' } : undefined,
        body: body ? JSON.stringify(body) : undefined,
      })
      if (!res.ok) {
        const err = await res.json().catch(() => ({}))
        toast.error(err.error || fallbackErr)
        return null
      }
      const data = await res.json().catch(() => ({}))
      await loadKeyDetails()
      onUpdated?.()
      return data
    } finally {
      setBusy(false)
    }
  }

  async function setupKey(
    passphrase: string,
    storageMode: KeyStorageMode,
    idleLockMinutes: number,
    encryptionEnabled = true,
  ) {
    const data = await postJson(
      'setup',
      {
        passphrase,
        storage_mode: storageMode,
        idle_lock_minutes: idleLockMinutes,
        encryption_enabled: encryptionEnabled,
      },
      'Failed to configure Google Drive encryption key',
    )
    if (!data) return false
    toast.success('Google Drive encryption key configured')
    return true
  }

  async function unlockKey(passphrase: string) {
    const data = await postJson('unlock', { passphrase }, 'Invalid unlock key')
    if (!data) return false
    toast.success(
      data.woke_tasks > 0
        ? `Unlocked (${data.woke_tasks} queued task resumed)`
        : 'Google Drive encryption key unlocked',
    )
    return true
  }

  async function lockKey() {
    const data = await postJson('lock', undefined, 'Failed to lock key')
    if (data) toast.success('Google Drive encryption key locked in memory')
  }

  async function verifyKey(passphrase: string): Promise<boolean | null> {
    const data = await postJson('verify', { passphrase }, 'Failed to verify key')
    if (!data) return null
    if (data.valid) toast.success('Key matches active fingerprint')
    else toast.error('Key does not match')
    return Boolean(data.valid)
  }

  async function rotateKey(oldPassphrase: string, newPassphrase: string) {
    const data = await postJson(
      'rotate',
      { old_passphrase: oldPassphrase, new_passphrase: newPassphrase },
      'Key rotation failed',
    )
    if (!data) return false
    toast.success(`Key rotated (${data.rewrapped_files ?? 0} file DEKs re-wrapped)`)
    return true
  }

  async function resetKey(newPassphrase: string) {
    const data = await postJson('reset', { new_passphrase: newPassphrase }, 'Key reset failed')
    if (!data) return false
    toast.success(`Key reset (${data.rewrapped_files ?? 0} file DEKs re-wrapped)`)
    return true
  }

  async function updateMode(storageMode: KeyStorageMode, idleLockMinutes: number) {
    const data = await postJson(
      'mode',
      { storage_mode: storageMode, idle_lock_minutes: idleLockMinutes },
      'Failed to update key storage mode',
    )
    if (!data) return false
    toast.success(`Key mode updated to ${storageMode === 'memory_only' ? 'Memory-only' : 'Stored encrypted'}`)
    return true
  }

  async function toggleEncryption(encryptionEnabled: boolean) {
    const data = await postJson(
      'mode',
      { encryption_enabled: encryptionEnabled },
      'Failed to update encryption setting',
    )
    if (!data) return false
    toast.success(encryptionEnabled ? 'Encryption enabled for new uploads' : 'Encryption disabled for new uploads')
    return true
  }

  return {
    details,
    busy,
    loadKeyDetails,
    setupKey,
    unlockKey,
    lockKey,
    verifyKey,
    rotateKey,
    resetKey,
    updateMode,
    toggleEncryption,
  }
}
