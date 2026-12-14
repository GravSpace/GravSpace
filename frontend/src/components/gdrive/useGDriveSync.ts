import { useCallback, useEffect, useRef, useState } from 'react'
import { toast } from 'sonner'
import { useFederationStream } from '../../hooks/useFederationStream'

export interface SyncDriveSummary {
  accounts_synced: number
  files_upserted: number
  files_pruned: number
  folders_deduplicated: number
  errors: string[]
}

export interface GDriveSyncState {
  status: 'idle' | 'running' | 'completed' | 'failed' | string
  started_at: string | null
  finished_at: string | null
  summary: SyncDriveSummary | null
  error: string | null
}

interface UseGDriveSyncParams {
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  onSyncCompleted?: () => Promise<void> | void
}

let lastNotifiedKey: string | null = null

export function resetGDriveSyncNotificationState() {
  lastNotifiedKey = null
}

export function notifyGDriveSyncOutcome(state: GDriveSyncState): boolean {
  if (state.status !== 'completed' && state.status !== 'failed') {
    return false
  }
  const key = state.finished_at ?? state.started_at ?? state.status
  if (lastNotifiedKey === key) {
    return false
  }
  lastNotifiedKey = key

  if (state.status === 'completed' && state.summary) {
    const sum = state.summary
    const dedupNote =
      sum.folders_deduplicated > 0 ? `, ${sum.folders_deduplicated} duplicate folders merged` : ''
    const errNote = sum.errors?.length ? ` (${sum.errors.length} errors)` : ''
    const msg = `Sync Drive complete: ${sum.accounts_synced} accounts, ${sum.files_upserted} indexed, ${sum.files_pruned} pruned${dedupNote}${errNote}.`
    if (sum.errors?.length) {
      toast.warning(msg)
    } else {
      toast.success(msg)
    }
    return true
  }

  if (state.status === 'failed') {
    toast.error(`Sync Drive failed: ${state.error || 'Unknown error'}`)
    return true
  }
  return false
}

export function useGDriveSyncNotifications() {
  useFederationStream({
    onEvent: (msg) => {
      if (msg.event === 'gdrive_sync_updated' && msg.data) {
        notifyGDriveSyncOutcome(msg.data as GDriveSyncState)
      }
    },
  })
}

export function useGDriveSync({ apiBase, authFetch, onSyncCompleted }: UseGDriveSyncParams) {
  const [syncingDrive, setSyncingDrive] = useState(false)
  const onSyncCompletedRef = useRef(onSyncCompleted)
  onSyncCompletedRef.current = onSyncCompleted

  const handleSyncState = useCallback((data: GDriveSyncState) => {
    if (data.status === 'running') {
      setSyncingDrive(true)
      return
    }
    if (data.status === 'completed' || data.status === 'failed') {
      setSyncingDrive(false)
      notifyGDriveSyncOutcome(data)
      if (data.status === 'completed') {
        void onSyncCompletedRef.current?.()
      }
    }
  }, [])

  useEffect(() => {
    let active = true
    async function checkInitialStatus() {
      try {
        const res = await authFetch(`${apiBase}/admin/gdrive/sync/status`)
        if (!res.ok || !active) return
        const data = (await res.json()) as GDriveSyncState
        if (active && data?.status === 'running') {
          setSyncingDrive(true)
        }
      } catch {}
    }
    void checkInitialStatus()
    return () => {
      active = false
    }
  }, [apiBase, authFetch])

  useFederationStream({
    onEvent: (msg) => {
      if (msg.event === 'gdrive_sync_updated' && msg.data) {
        handleSyncState(msg.data as GDriveSyncState)
      }
    },
  })

  useEffect(() => {
    if (!syncingDrive) return
    const timer = setInterval(async () => {
      try {
        const res = await authFetch(`${apiBase}/admin/gdrive/sync/status`)
        if (!res.ok) return
        const data = (await res.json()) as GDriveSyncState
        if (data?.status === 'completed' || data?.status === 'failed') {
          handleSyncState(data)
        }
      } catch {}
    }, 4000)
    return () => clearInterval(timer)
  }, [syncingDrive, apiBase, authFetch, handleSyncState])

  const syncDrive = useCallback(async () => {
    setSyncingDrive(true)
    try {
      const res = await authFetch(`${apiBase}/admin/gdrive/sync`, { method: 'POST' })
      if (!res.ok) {
        toast.error(await res.text())
        setSyncingDrive(false)
        return
      }
      const data = await res.json()
      if (data?.mode === 'async_job' || res.status === 202) {
        toast.info(
          data?.already_running
            ? 'Sync Drive is already running in the background.'
            : 'Sync Drive started in the background. You will be notified when it finishes.',
        )
        return
      }
      setSyncingDrive(false)
      notifyGDriveSyncOutcome({
        status: 'completed',
        started_at: null,
        finished_at: new Date().toISOString(),
        summary: data as SyncDriveSummary,
        error: null,
      })
      await onSyncCompletedRef.current?.()
    } catch {
      setSyncingDrive(false)
      toast.error('Failed to start Sync Drive.')
    }
  }, [apiBase, authFetch])

  return { syncingDrive, syncDrive }
}
