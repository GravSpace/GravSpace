import { useCallback, useState } from 'react'
import { toast } from 'sonner'
import type { GDriveQueueItem } from '../gdrive/gdriveTypes'
import type {
  PaginatedGDriveQueueResponse,
  PaginatedSyncQueueResponse,
  QueueStatusFilter,
  SyncQueueItem,
} from './federationTypes'

const EMPTY_COUNTS = { all: 0, pending: 0, syncing: 0, completed: 0, failed: 0 }

interface UseFederationQueueOptions {
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  activeTab: 'shares' | 'peers' | 'queue'
  searchQuery: string
}

export function useFederationQueue({
  apiBase,
  authFetch,
  activeTab,
  searchQuery,
}: UseFederationQueueOptions) {
  const [queue, setQueue] = useState<SyncQueueItem[]>([])
  const [queuePage, setQueuePage] = useState(1)
  const [queueLimit, setQueueLimit] = useState(25)
  const [queueStatus, setQueueStatus] = useState<QueueStatusFilter>('all')
  const [queueMeta, setQueueMeta] = useState<Omit<PaginatedSyncQueueResponse, 'items'>>({
    total: 0,
    page: 1,
    limit: 25,
    total_pages: 1,
    counts: EMPTY_COUNTS,
    pending_bytes: 0,
  })
  const [gdriveQueue, setGDriveQueue] = useState<GDriveQueueItem[]>([])
  const [gdriveQueuePage, setGDriveQueuePage] = useState(1)
  const [gdriveQueueLimit, setGDriveQueueLimit] = useState(25)
  const [gdriveQueueStatus, setGDriveQueueStatus] = useState<QueueStatusFilter>('all')
  const [gdriveQueueMeta, setGDriveQueueMeta] = useState<Omit<PaginatedGDriveQueueResponse, 'items'>>({
    total: 0,
    page: 1,
    limit: 25,
    total_pages: 1,
    counts: EMPTY_COUNTS,
    pending_bytes: 0,
  })

  const fetchQueue = useCallback(async () => {
    const queueParams = new URLSearchParams({
      paginated: 'true',
      page: String(queuePage),
      limit: String(queueLimit),
    })
    if (queueStatus !== 'all') queueParams.set('status', queueStatus)
    if (activeTab === 'queue' && searchQuery.trim()) queueParams.set('q', searchQuery.trim())

    const res = await authFetch(`${apiBase}/admin/federation/queue?${queueParams.toString()}`)
    if (res.ok) {
      const qData: PaginatedSyncQueueResponse = await res.json()
      setQueue(qData.items || [])
      setQueueMeta({
        total: qData.total ?? 0,
        page: qData.page ?? 1,
        limit: qData.limit ?? queueLimit,
        total_pages: qData.total_pages ?? 1,
        counts: qData.counts ?? EMPTY_COUNTS,
        pending_bytes: qData.pending_bytes ?? 0,
      })
    }
  }, [apiBase, authFetch, queuePage, queueLimit, queueStatus, activeTab, searchQuery])

  const fetchGDriveQueue = useCallback(async () => {
    const params = new URLSearchParams({
      paginated: 'true',
      page: String(gdriveQueuePage),
      limit: String(gdriveQueueLimit),
    })
    if (gdriveQueueStatus !== 'all') params.set('status', gdriveQueueStatus)
    if (activeTab === 'queue' && searchQuery.trim()) params.set('q', searchQuery.trim())

    try {
      const res = await authFetch(`${apiBase}/admin/gdrive/queue?${params.toString()}`)
      if (res.ok) {
        const qData: PaginatedGDriveQueueResponse = await res.json()
        setGDriveQueue(qData.items || [])
        setGDriveQueueMeta({
          total: qData.total ?? 0,
          page: qData.page ?? 1,
          limit: qData.limit ?? gdriveQueueLimit,
          total_pages: qData.total_pages ?? 1,
          counts: qData.counts ?? EMPTY_COUNTS,
          pending_bytes: qData.pending_bytes ?? 0,
        })
      }
    } catch {}
  }, [apiBase, authFetch, gdriveQueuePage, gdriveQueueLimit, gdriveQueueStatus, activeTab, searchQuery])

  async function handleRetryQueue(target: 'peer' | 'gdrive' = 'peer') {
    const endpoint =
      target === 'gdrive' ? `${apiBase}/admin/gdrive/queue/retry` : `${apiBase}/admin/federation/queue/retry-failed`
    try {
      const res = await authFetch(endpoint, { method: 'POST' })
      if (res.ok) {
        toast.success(`Retrying failed ${target === 'gdrive' ? 'gDrive' : 'replication'} tasks.`)
        await (target === 'gdrive' ? fetchGDriveQueue() : fetchQueue())
      }
    } catch (err: any) {
      toast.error('Retry failed: ' + err.message)
    }
  }

  async function handleClearCompleted(target: 'peer' | 'gdrive' = 'peer') {
    const endpoint =
      target === 'gdrive' ? `${apiBase}/admin/gdrive/queue/completed` : `${apiBase}/admin/federation/queue/completed`
    try {
      const res = await authFetch(endpoint, { method: 'DELETE' })
      if (res.ok) {
        toast.success('Completed tasks pruned.')
        await (target === 'gdrive' ? fetchGDriveQueue() : fetchQueue())
      }
    } catch (err: any) {
      toast.error('Clear failed: ' + err.message)
    }
  }

  return {
    queue,
    queuePage,
    setQueuePage,
    queueLimit,
    setQueueLimit,
    queueStatus,
    setQueueStatus,
    queueMeta,
    gdriveQueue,
    gdriveQueuePage,
    setGDriveQueuePage,
    gdriveQueueLimit,
    setGDriveQueueLimit,
    gdriveQueueStatus,
    setGDriveQueueStatus,
    gdriveQueueMeta,
    fetchQueue,
    fetchGDriveQueue,
    handleRetryQueue,
    handleClearCompleted,
  }
}
