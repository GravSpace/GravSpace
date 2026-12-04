import { useCallback, useEffect, useRef, useState } from 'react'
import { toast } from 'sonner'
import type { GDriveBucketShare, GDriveOverview } from '../gdrive/gdriveTypes'
import type { CrossServerShare, RemoteServer } from './federationTypes'
import { useFederationQueue } from './useFederationQueue'

export interface PendingConfirmAction {
  kind: 'peer' | 'share' | 'gdrive_share'
  id: number
  name: string
}

interface UseFederationDataOptions {
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  activeTab: 'shares' | 'peers' | 'queue'
  searchQuery: string
}

export function useFederationData({
  apiBase,
  authFetch,
  activeTab,
  searchQuery,
}: UseFederationDataOptions) {
  const [peers, setPeers] = useState<RemoteServer[]>([])
  const [shares, setShares] = useState<CrossServerShare[]>([])
  const [gdriveShares, setGDriveShares] = useState<GDriveBucketShare[]>([])
  const [gdriveOverview, setGDriveOverview] = useState<GDriveOverview | null>(null)
  const [localBuckets, setLocalBuckets] = useState<string[]>([])
  const [loading, setLoading] = useState(false)
  const [pingingId, setPingingId] = useState<number | null>(null)
  const [reconcilingId, setReconcilingId] = useState<string | null>(null)
  const [pendingDelete, setPendingDelete] = useState<PendingConfirmAction | null>(null)

  const queueState = useFederationQueue({ apiBase, authFetch, activeTab, searchQuery })
  const { fetchQueue, fetchGDriveQueue } = queueState
  const refreshTimers = useRef<Record<string, ReturnType<typeof setTimeout>>>({})

  const fetchPeers = useCallback(async () => {
    const res = await authFetch(`${apiBase}/admin/federation/peers`)
    if (res.ok) setPeers((await res.json()) || [])
  }, [apiBase, authFetch])

  const fetchShares = useCallback(async () => {
    const res = await authFetch(`${apiBase}/admin/federation/shares`)
    if (res.ok) setShares((await res.json()) || [])
  }, [apiBase, authFetch])

  const fetchGDriveShares = useCallback(async () => {
    try {
      const [sRes, ovRes] = await Promise.all([
        authFetch(`${apiBase}/admin/gdrive/shares`),
        authFetch(`${apiBase}/admin/gdrive/overview`),
      ])
      if (sRes.ok) setGDriveShares((await sRes.json()) || [])
      if (ovRes.ok) setGDriveOverview(await ovRes.json())
    } catch {}
  }, [apiBase, authFetch])

  const fetchBuckets = useCallback(async () => {
    const res = await authFetch(`${apiBase}/admin/buckets`)
    if (res.ok) {
      const bData: any[] = (await res.json()) || []
      setLocalBuckets(
        bData.map((b) => (typeof b === 'string' ? b : b.name || b.Name || '')).filter(Boolean),
      )
    }
  }, [apiBase, authFetch])

  const loadData = useCallback(
    async (silent = false) => {
      if (!silent) setLoading(true)
      try {
        await Promise.all([
          fetchPeers(),
          fetchShares(),
          fetchGDriveShares(),
          fetchQueue(),
          fetchGDriveQueue(),
          fetchBuckets(),
        ])
      } catch (e: any) {
        if (!silent) toast.error('Failed to load federation data: ' + e.message)
      } finally {
        if (!silent) setLoading(false)
      }
    },
    [fetchPeers, fetchShares, fetchGDriveShares, fetchQueue, fetchGDriveQueue, fetchBuckets],
  )

  useEffect(() => {
    loadData()
  }, [loadData])

  useEffect(() => {
    return () => {
      Object.values(refreshTimers.current).forEach(clearTimeout)
    }
  }, [])

  const scheduleStreamRefresh = useCallback(
    (eventType: string) => {
      const bucket = eventType.startsWith('gdrive')
        ? 'gdrive'
        : eventType.startsWith('peer')
          ? 'peers'
          : eventType.startsWith('share')
            ? 'shares'
            : 'queue'

      clearTimeout(refreshTimers.current[bucket])
      refreshTimers.current[bucket] = setTimeout(() => {
        if (bucket === 'gdrive') {
          void fetchGDriveShares()
          void fetchGDriveQueue()
        } else if (bucket === 'peers') {
          void fetchPeers()
        } else {
          void fetchShares()
          void fetchQueue()
        }
      }, 300)
    },
    [fetchPeers, fetchShares, fetchGDriveShares, fetchQueue, fetchGDriveQueue],
  )

  async function handlePingPeer(id: number) {
    setPingingId(id)
    try {
      const res = await authFetch(`${apiBase}/admin/federation/peers/${id}/ping`, { method: 'POST' })
      if (res.ok) {
        const data = await res.json()
        if (data.status === 'healthy') {
          const detail =
            data.s3_latency_ms != null
              ? ` (Admin: ${data.admin_latency_ms}ms, S3: ${data.s3_latency_ms}ms)`
              : ` (${data.latency_ms} ms)`
          toast.success(`Peer healthy${detail}`)
        } else if (data.status === 'degraded') {
          toast.warning(`Peer degraded: Admin ${data.admin_ok ? 'OK' : 'Fail'}, S3 ${data.s3_ok ? 'OK' : 'Fail'}`)
        } else {
          toast.warning(`Peer unreachable: ${data.error || 'Connection timed out'}`)
        }
        await fetchPeers()
      }
    } catch (err: any) {
      toast.error('Ping failed: ' + err.message)
    } finally {
      setPingingId(null)
    }
  }

  async function handleToggleShare(id: number, enabled: boolean) {
    try {
      const res = await authFetch(`${apiBase}/admin/federation/shares/${id}/toggle`, {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ enabled }),
      })
      if (res.ok) {
        toast.success(enabled ? 'Share rule resumed & queued for sync.' : 'Share rule paused.')
        await fetchShares()
      } else {
        toast.error('Failed to update share rule status')
      }
    } catch (err: any) {
      toast.error('Toggle failed: ' + err.message)
    }
  }

  async function handleToggleGDriveShare(id: number, enabled: boolean) {
    try {
      const res = await authFetch(`${apiBase}/admin/gdrive/shares/${id}`, {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ enabled }),
      })
      if (res.ok) {
        toast.success(enabled ? 'gDrive share resumed.' : 'gDrive share paused.')
        await fetchGDriveShares()
      } else {
        toast.error('Failed to update gDrive share status')
      }
    } catch (err: any) {
      toast.error('Toggle failed: ' + err.message)
    }
  }

  async function executePendingDelete() {
    if (!pendingDelete) return
    const { kind, id, name } = pendingDelete
    setPendingDelete(null)
    try {
      const path =
        kind === 'peer'
          ? `${apiBase}/admin/federation/peers/${id}`
          : kind === 'gdrive_share'
            ? `${apiBase}/admin/gdrive/shares/${id}`
            : `${apiBase}/admin/federation/shares/${id}`
      const res = await authFetch(path, { method: 'DELETE' })
      if (res.ok) {
        toast.success(kind === 'peer' ? `Peer "${name}" removed.` : `Share rule "${name}" removed.`)
        await loadData(true)
      }
    } catch (err: any) {
      toast.error('Delete failed: ' + err.message)
    }
  }

  async function handleReconcile(id: number, name: string) {
    setReconcilingId(`peer-${id}`)
    try {
      const res = await authFetch(`${apiBase}/admin/federation/shares/${id}/reconcile`, { method: 'POST' })
      if (res.ok) {
        const data = await res.json()
        toast.success(`Reconciliation initiated for "${name}": ${data.enqueued_count || 0} items enqueued.`)
        await Promise.all([fetchShares(), fetchQueue()])
      }
    } catch (err: any) {
      toast.error('Reconciliation failed: ' + err.message)
    } finally {
      setReconcilingId(null)
    }
  }

  async function handleReconcileGDrive(id: number, name: string) {
    setReconcilingId(`gdrive-${id}`)
    try {
      const res = await authFetch(`${apiBase}/admin/gdrive/shares/${id}/reconcile`, { method: 'POST' })
      if (res.ok) {
        const data = await res.json()
        toast.success(`gDrive sync queued for "${name}": ${data.queued || 0} new/changed items.`)
        await Promise.all([fetchGDriveShares(), fetchGDriveQueue()])
      }
    } catch (err: any) {
      toast.error('gDrive reconciliation failed: ' + err.message)
    } finally {
      setReconcilingId(null)
    }
  }

  return {
    peers,
    shares,
    gdriveShares,
    gdriveOverview,
    ...queueState,
    localBuckets,
    loading,
    pingingId,
    reconcilingId,
    pendingDelete,
    setPendingDelete,
    loadData,
    scheduleStreamRefresh,
    handlePingPeer,
    handleToggleShare,
    handleToggleGDriveShare,
    executePendingDelete,
    handleReconcile,
    handleReconcileGDrive,
  }
}
