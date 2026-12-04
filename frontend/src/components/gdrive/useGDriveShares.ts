import { useCallback, useState } from 'react'
import { toast } from 'sonner'
import type { GDriveBucketShare, GDriveQueueItem } from './gdriveTypes'

interface UseGDriveSharesParams {
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
}

export function useGDriveShares({ apiBase, authFetch }: UseGDriveSharesParams) {
  const [shares, setShares] = useState<GDriveBucketShare[]>([])
  const [queue, setQueue] = useState<GDriveQueueItem[]>([])
  const [buckets, setBuckets] = useState<string[]>([])

  const loadSharesAndQueue = useCallback(async () => {
    try {
      const [sRes, qRes, bRes] = await Promise.all([
        authFetch(`${apiBase}/admin/gdrive/shares`),
        authFetch(`${apiBase}/admin/gdrive/queue`),
        authFetch(`${apiBase}/admin/buckets`),
      ])
      if (sRes.ok) setShares((await sRes.json()) || [])
      if (qRes.ok) setQueue((await qRes.json()) || [])
      if (bRes.ok) {
        const bData: any[] = (await bRes.json()) || []
        setBuckets(bData.map((b) => (typeof b === 'string' ? b : b.name || b.Name || '')).filter(Boolean))
      }
    } catch {}
  }, [apiBase, authFetch])

  async function toggleShare(id: number, enabled: boolean) {
    const res = await authFetch(`${apiBase}/admin/gdrive/shares/${id}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ enabled }),
    })
    if (res.ok) await loadSharesAndQueue()
  }

  async function reconcileShare(id: number) {
    const res = await authFetch(`${apiBase}/admin/gdrive/shares/${id}/reconcile`, { method: 'POST' })
    if (!res.ok) {
      toast.error(await res.text())
      return
    }
    const { queued } = await res.json()
    toast.success(`Queued ${queued} bucket object(s) to gDrive`)
    await loadSharesAndQueue()
  }

  async function deleteShare(id: number) {
    const res = await authFetch(`${apiBase}/admin/gdrive/shares/${id}`, { method: 'DELETE' })
    if (res.ok) {
      toast.success('Bucket-to-gDrive share deleted.')
      await loadSharesAndQueue()
    }
  }

  async function retryQueue() {
    await authFetch(`${apiBase}/admin/gdrive/queue/retry`, { method: 'POST' })
    await loadSharesAndQueue()
  }

  async function clearCompletedQueue() {
    await authFetch(`${apiBase}/admin/gdrive/queue/completed`, { method: 'DELETE' })
    await loadSharesAndQueue()
  }

  return {
    shares,
    queue,
    buckets,
    loadSharesAndQueue,
    toggleShare,
    reconcileShare,
    deleteShare,
    retryQueue,
    clearCompletedQueue,
  }
}
