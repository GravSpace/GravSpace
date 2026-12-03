import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import type {
  GDriveBucketShare,
  GDriveFileItem,
  GDriveOverview,
  GDriveQueueItem,
  RoutingStrategy,
} from './gdriveTypes'

interface UseGDriveParams {
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
}

export function useGDriveData({ apiBase, authFetch }: UseGDriveParams) {
  const [overview, setOverview] = useState<GDriveOverview | null>(null)
  const [files, setFiles] = useState<GDriveFileItem[]>([])
  const [shares, setShares] = useState<GDriveBucketShare[]>([])
  const [queue, setQueue] = useState<GDriveQueueItem[]>([])
  const [buckets, setBuckets] = useState<string[]>([])
  const [prefix, setPrefix] = useState('')
  const [search, setSearch] = useState('')
  const [accountFilter, setAccountFilter] = useState<string>('all')
  const [loading, setLoading] = useState(false)
  const [syncingDrive, setSyncingDrive] = useState(false)
  const [uploading, setUploading] = useState(false)

  const loadOverview = useCallback(async () => {
    try {
      const res = await authFetch(`${apiBase}/admin/gdrive/overview`)
      if (res.ok) setOverview(await res.json())
    } catch {}
  }, [apiBase, authFetch])

  const loadFiles = useCallback(async () => {
    const params = new URLSearchParams()
    if (prefix) params.set('prefix', prefix)
    if (search.trim()) params.set('search', search.trim())
    if (accountFilter !== 'all') params.set('account_id', accountFilter)
    try {
      const res = await authFetch(`${apiBase}/admin/gdrive/files?${params.toString()}`)
      if (res.ok) setFiles((await res.json()) || [])
    } catch {}
  }, [apiBase, authFetch, prefix, search, accountFilter])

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
        setBuckets(
          bData.map((b) => (typeof b === 'string' ? b : b.name || b.Name || '')).filter(Boolean),
        )
      }
    } catch {}
  }, [apiBase, authFetch])

  const refreshAll = useCallback(async () => {
    setLoading(true)
    await Promise.all([loadOverview(), loadFiles(), loadSharesAndQueue()])
    setLoading(false)
  }, [loadOverview, loadFiles, loadSharesAndQueue])

  useEffect(() => {
    refreshAll()
  }, [refreshAll])

  useEffect(() => {
    loadFiles()
  }, [loadFiles])

  useEffect(() => {
    const onMessage = (event: MessageEvent) => {
      if (event.data?.type === 'gdrive_oauth_success') {
        toast.success(`Connected ${event.data.email}`)
        refreshAll()
      } else if (event.data?.type === 'gdrive_oauth_error') {
        toast.error(`OAuth error: ${event.data.error}`)
      }
    }
    window.addEventListener('message', onMessage)
    return () => window.removeEventListener('message', onMessage)
  }, [refreshAll])

  async function updateSettings(patch: {
    routing_strategy?: RoutingStrategy
    root_folder_name?: string
    client_id?: string
    client_secret?: string
  }) {
    const res = await authFetch(`${apiBase}/admin/gdrive/settings`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(patch),
    })
    if (!res.ok) {
      toast.error(await res.text())
      return false
    }
    toast.success('gDrive pool settings saved.')
    await loadOverview()
    return true
  }

  async function startOAuthConnect() {
    const redirectUri = `${window.location.origin}/api/admin/gdrive/oauth/callback`
    const res = await authFetch(
      `${apiBase}/admin/gdrive/oauth/start?redirect_uri=${encodeURIComponent(redirectUri)}`,
    )
    if (!res.ok) {
      toast.error(await res.text())
      return false
    }
    const { auth_url } = await res.json()
    const popup = window.open(auth_url, 'gdrive_oauth', 'width=540,height=680')
    if (!popup) {
      window.location.href = auth_url
    }
    return true
  }

  async function connectManualAccount(payload: {
    refresh_token: string
    client_id?: string
    client_secret?: string
  }) {
    const res = await authFetch(`${apiBase}/admin/gdrive/accounts/manual`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    })
    if (!res.ok) {
      toast.error(await res.text())
      return false
    }
    const data = await res.json()
    toast.success(`Connected ${data.email}`)
    await refreshAll()
    return true
  }

  async function refreshAccountQuota(id: number) {
    const res = await authFetch(`${apiBase}/admin/gdrive/accounts/${id}/refresh`, { method: 'POST' })
    if (!res.ok) {
      toast.error(await res.text())
      return
    }
    toast.success('Account quota refreshed.')
    await loadOverview()
  }

  async function updateAccount(id: number, patch: { enabled?: boolean; priority_order?: number }) {
    const res = await authFetch(`${apiBase}/admin/gdrive/accounts/${id}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(patch),
    })
    if (!res.ok) {
      toast.error(await res.text())
      return
    }
    await loadOverview()
  }

  async function deleteAccount(id: number, email: string) {
    const res = await authFetch(`${apiBase}/admin/gdrive/accounts/${id}`, { method: 'DELETE' })
    if (!res.ok) {
      toast.error(await res.text())
      return
    }
    toast.success(`Disconnected ${email}`)
    await refreshAll()
  }

  async function syncDrive() {
    setSyncingDrive(true)
    try {
      const res = await authFetch(`${apiBase}/admin/gdrive/sync`, { method: 'POST' })
      if (!res.ok) {
        toast.error(await res.text())
        return
      }
      const sum = await res.json()
      const errNote = sum.errors?.length ? ` (${sum.errors.length} errors)` : ''
      toast.success(
        `Sync Drive complete: ${sum.accounts_synced} accounts, ${sum.files_upserted} indexed, ${sum.files_pruned} pruned${errNote}.`,
      )
      await Promise.all([loadOverview(), loadFiles()])
    } finally {
      setSyncingDrive(false)
    }
  }

  async function uploadFiles(fileList: FileList) {
    setUploading(true)
    try {
      for (const file of Array.from(fileList)) {
        const fd = new FormData()
        if (prefix) fd.append('subdir', prefix)
        fd.append('file', file)
        const res = await authFetch(`${apiBase}/admin/gdrive/files/upload`, {
          method: 'POST',
          body: fd,
        })
        if (!res.ok) {
          toast.error(`${file.name}: ${await res.text()}`)
          continue
        }
        const info = await res.json()
        toast.success(
          `Uploaded ${info.name} -> ${info.routed_account_email} (${info.strategy_used.replace('_', ' ')})`,
        )
      }
      await Promise.all([loadOverview(), loadFiles()])
    } finally {
      setUploading(false)
    }
  }

  async function createFolder(name: string) {
    const res = await authFetch(`${apiBase}/admin/gdrive/folders`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name, parent_prefix: prefix }),
    })
    if (!res.ok) {
      toast.error(await res.text())
      return false
    }
    toast.success(`Created folder "${name}"`)
    await loadFiles()
    return true
  }

  async function deleteFile(item: GDriveFileItem) {
    const res = await authFetch(`${apiBase}/admin/gdrive/files/${item.id}`, { method: 'DELETE' })
    if (!res.ok) {
      toast.error(await res.text())
      return
    }
    toast.success(`Removed "${item.name}" from Drive`)
    await Promise.all([loadOverview(), loadFiles()])
  }

  async function downloadFile(item: GDriveFileItem) {
    const res = await authFetch(`${apiBase}/admin/gdrive/files/${item.id}/download`)
    if (!res.ok) {
      toast.error(await res.text())
      return
    }
    const blob = await res.blob()
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = item.name
    a.click()
    URL.revokeObjectURL(url)
  }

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
    overview,
    files,
    shares,
    queue,
    buckets,
    prefix,
    setPrefix,
    search,
    setSearch,
    accountFilter,
    setAccountFilter,
    loading,
    syncingDrive,
    uploading,
    refreshAll,
    loadSharesAndQueue,
    updateSettings,
    startOAuthConnect,
    connectManualAccount,
    refreshAccountQuota,
    updateAccount,
    deleteAccount,
    syncDrive,
    uploadFiles,
    createFolder,
    deleteFile,
    downloadFile,
    toggleShare,
    reconcileShare,
    deleteShare,
    retryQueue,
    clearCompletedQueue,
  }
}
