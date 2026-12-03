import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { useFederationStream } from '../../hooks/useFederationStream'
import type { RestoreJob, RestoreJobItem, RestoreLogEntry } from './gdriveTypes'

interface Params {
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  accountFilter: string
  onQueueUpdated?: () => void
}

export function useGDriveRestoreJobs({
  apiBase,
  authFetch,
  accountFilter,
  onQueueUpdated,
}: Params) {
  const [restoreFolders, setRestoreFolders] = useState<string[]>([])
  const [restoreJobs, setRestoreJobs] = useState<RestoreJob[]>([])
  const [restoreEventTick, setRestoreEventTick] = useState(0)

  const loadRestoreFolders = useCallback(async () => {
    const qs = accountFilter !== 'all' ? `?account_id=${encodeURIComponent(accountFilter)}` : ''
    try {
      const res = await authFetch(`${apiBase}/admin/gdrive/restore/folders${qs}`)
      if (res.ok) {
        const data = await res.json()
        setRestoreFolders(Array.isArray(data?.folders) ? data.folders : [])
      }
    } catch {}
  }, [apiBase, authFetch, accountFilter])

  const loadRestoreJobs = useCallback(async () => {
    try {
      const res = await authFetch(`${apiBase}/admin/gdrive/restore/jobs`)
      if (res.ok) setRestoreJobs((await res.json()) || [])
    } catch {}
  }, [apiBase, authFetch])

  useEffect(() => {
    loadRestoreFolders()
  }, [loadRestoreFolders])

  useEffect(() => {
    loadRestoreJobs()
  }, [loadRestoreJobs])

  useFederationStream({
    onEvent: (msg) => {
      if (msg.event === 'gdrive_restore_updated') {
        void loadRestoreJobs()
        setRestoreEventTick((n) => n + 1)
      } else if (msg.event === 'gdrive_queue_updated') {
        onQueueUpdated?.()
      }
    },
  })

  async function controlRestoreJob(
    jobId: number,
    action: 'pause' | 'resume' | 'cancel' | 'retry',
    itemId?: number,
  ) {
    const suffix = action === 'retry' && itemId !== undefined ? `?item_id=${itemId}` : ''
    const res = await authFetch(`${apiBase}/admin/gdrive/restore/jobs/${jobId}/${action}${suffix}`, {
      method: 'POST',
    })
    if (!res.ok) {
      toast.error(await res.text())
      return false
    }
    const labels = {
      pause: 'paused',
      resume: 'resumed',
      cancel: 'cancelled',
      retry: itemId ? `item #${itemId} queued for retry` : 're-queued for retry',
    }
    toast.success(`Restore job #${jobId}: ${labels[action]}.`)
    await loadRestoreJobs()
    setRestoreEventTick((n) => n + 1)
    return true
  }

  async function deleteRestoreJob(jobId: number) {
    const res = await authFetch(`${apiBase}/admin/gdrive/restore/jobs/${jobId}`, {
      method: 'DELETE',
    })
    if (!res.ok) {
      toast.error(await res.text())
      return
    }
    setRestoreJobs((prev) => prev.filter((j) => j.id !== jobId))
  }

  const fetchRestoreLogs = useCallback(
    async (jobId?: number | null, level?: string): Promise<RestoreLogEntry[]> => {
      const params = new URLSearchParams({ limit: '250' })
      if (jobId !== null && jobId !== undefined) params.set('job_id', String(jobId))
      if (level && level !== 'all') params.set('level', level)
      const res = await authFetch(`${apiBase}/admin/gdrive/restore/logs?${params.toString()}`)
      if (!res.ok) return []
      return (await res.json()) || []
    },
    [apiBase, authFetch],
  )

  const fetchRestoreJobItems = useCallback(
    async (jobId: number, status?: string): Promise<RestoreJobItem[]> => {
      const params = new URLSearchParams({ limit: '250' })
      if (status && status !== 'all') params.set('status', status)
      const res = await authFetch(`${apiBase}/admin/gdrive/restore/jobs/${jobId}/items?${params.toString()}`)
      if (!res.ok) return []
      return (await res.json()) || []
    },
    [apiBase, authFetch],
  )

  return {
    restoreFolders,
    restoreJobs,
    restoreEventTick,
    loadRestoreFolders,
    loadRestoreJobs,
    controlRestoreJob,
    deleteRestoreJob,
    fetchRestoreLogs,
    fetchRestoreJobItems,
  }
}
