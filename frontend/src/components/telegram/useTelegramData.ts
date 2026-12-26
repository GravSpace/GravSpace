import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import type {
  TelegramBucketShare,
  TelegramFileItem,
  TelegramOverview,
  TelegramQueueItem,
  TelegramRestoreJob,
  TelegramSettings,
} from './telegramTypes'

interface Options {
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
}

export function useTelegramData({ apiBase, authFetch }: Options) {
  const [overview, setOverview] = useState<TelegramOverview | null>(null)
  const [files, setFiles] = useState<TelegramFileItem[]>([])
  const [shares, setShares] = useState<TelegramBucketShare[]>([])
  const [queue, setQueue] = useState<TelegramQueueItem[]>([])
  const [restoreJobs, setRestoreJobs] = useState<TelegramRestoreJob[]>([])
  const [buckets, setBuckets] = useState<string[]>([])
  const [prefix, setPrefix] = useState('')
  const [search, setSearch] = useState('')
  const [accountFilter, setAccountFilter] = useState<number | null>(null)
  const [loading, setLoading] = useState(true)
  const [uploading, setUploading] = useState(false)

  const loadOverview = useCallback(async () => {
    const res = await authFetch(`${apiBase}/admin/telegram/overview`)
    if (res.ok) setOverview(await res.json())
  }, [apiBase, authFetch])

  const loadFiles = useCallback(async () => {
    const params = new URLSearchParams()
    if (prefix) params.set('prefix', prefix)
    if (search) params.set('search', search)
    if (accountFilter != null) params.set('account_id', String(accountFilter))
    const res = await authFetch(`${apiBase}/admin/telegram/files?${params.toString()}`)
    if (res.ok) setFiles((await res.json()) || [])
  }, [apiBase, authFetch, prefix, search, accountFilter])

  const loadSharesAndQueue = useCallback(async () => {
    const [sRes, qRes] = await Promise.all([
      authFetch(`${apiBase}/admin/telegram/shares`),
      authFetch(`${apiBase}/admin/telegram/queue?limit=100`),
    ])
    if (sRes.ok) setShares((await sRes.json()) || [])
    if (qRes.ok) {
      const data = await qRes.json()
      setQueue(data?.items || [])
    }
  }, [apiBase, authFetch])

  const loadRestoreJobs = useCallback(async () => {
    const res = await authFetch(`${apiBase}/admin/telegram/restore/jobs`)
    if (res.ok) setRestoreJobs((await res.json()) || [])
  }, [apiBase, authFetch])

  const loadBuckets = useCallback(async () => {
    const res = await authFetch(`${apiBase}/admin/buckets`).catch(() => null)
    if (res?.ok) {
      const rows = (await res.json()) || []
      setBuckets(rows.map((r: any) => (typeof r === 'string' ? r : r.name)).filter(Boolean))
    }
  }, [apiBase, authFetch])

  const refreshAll = useCallback(async () => {
    setLoading(true)
    try {
      await Promise.all([loadOverview(), loadFiles(), loadSharesAndQueue(), loadRestoreJobs(), loadBuckets()])
    } finally {
      setLoading(false)
    }
  }, [loadOverview, loadFiles, loadSharesAndQueue, loadRestoreJobs, loadBuckets])

  useEffect(() => {
    void refreshAll()
  }, [refreshAll])

  useEffect(() => {
    void loadFiles()
  }, [loadFiles])

  async function updateSettings(patch: Partial<TelegramSettings> & { api_hash?: string }) {
    const res = await authFetch(`${apiBase}/admin/telegram/settings`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(patch),
    })
    if (!res.ok) {
      const err = await res.json().catch(() => ({}))
      toast.error(err.error || 'Failed to save Telegram settings')
      return false
    }
    toast.success('Telegram settings saved')
    await loadOverview()
    return true
  }

  async function updateAccount(id: number, patch: { enabled?: boolean; priority_order?: number }) {
    const res = await authFetch(`${apiBase}/admin/telegram/accounts/${id}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(patch),
    })
    if (res.ok) {
      await loadOverview()
    } else {
      toast.error('Failed to update Telegram account')
    }
  }

  async function deleteAccount(id: number) {
    const res = await authFetch(`${apiBase}/admin/telegram/accounts/${id}`, { method: 'DELETE' })
    if (res.ok) {
      toast.success('Telegram account disconnected')
      await refreshAll()
    } else {
      toast.error('Failed to disconnect account')
    }
  }

  async function uploadFiles(fileList: FileList, encrypt: boolean) {
    setUploading(true)
    try {
      for (const file of Array.from(fileList)) {
        const form = new FormData()
        if (prefix) form.append('subdir', prefix)
        form.append('encrypt', encrypt ? 'true' : 'false')
        form.append('file', file)
        const res = await authFetch(`${apiBase}/admin/telegram/files/upload`, {
          method: 'POST',
          body: form,
        })
        if (!res.ok) {
          const err = await res.json().catch(() => ({}))
          toast.error(err.error || `Upload failed for ${file.name}`)
        } else {
          const out = await res.json()
          toast.success(
            out.total_parts > 1
              ? `Uploaded ${file.name} (${out.total_parts} parts)`
              : `Uploaded ${file.name}`,
          )
        }
      }
      await Promise.all([loadOverview(), loadFiles()])
    } finally {
      setUploading(false)
    }
  }

  async function createFolder(name: string) {
    const res = await authFetch(`${apiBase}/admin/telegram/folders`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name, parent_prefix: prefix }),
    })
    if (res.ok) {
      toast.success(`Folder "${name}" created`)
      await loadFiles()
    } else {
      toast.error('Failed to create folder')
    }
  }

  async function downloadFile(item: TelegramFileItem) {
    toast.info(`Preparing ${item.name}...`)
    const res = await authFetch(`${apiBase}/admin/telegram/files/${item.id}/download`)
    if (!res.ok) {
      const err = await res.json().catch(() => ({}))
      toast.error(err.error || 'Download failed')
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

  async function deleteFile(item: TelegramFileItem) {
    const res = await authFetch(`${apiBase}/admin/telegram/files/${item.id}`, { method: 'DELETE' })
    if (res.ok) {
      toast.success(`Deleted ${item.name}`)
      await Promise.all([loadOverview(), loadFiles()])
    } else {
      toast.error('Failed to delete file')
    }
  }

  async function startRestore(payload: {
    file_id?: number
    source_prefix?: string
    target_bucket: string
    target_prefix: string
    overwrite: boolean
  }) {
    const res = await authFetch(`${apiBase}/admin/telegram/restore`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    })
    if (res.ok) {
      toast.success('Restore job queued')
      await loadRestoreJobs()
      return true
    }
    const err = await res.json().catch(() => ({}))
    toast.error(err.error || 'Failed to queue restore')
    return false
  }

  async function toggleShare(id: number, enabled: boolean) {
    const res = await authFetch(`${apiBase}/admin/telegram/shares/${id}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ enabled }),
    })
    if (res.ok) {
      await loadSharesAndQueue()
    } else {
      const err = await res.json().catch(() => ({}))
      toast.error(err.error || 'Failed to update backup rule')
    }
  }

  async function reconcileShare(id: number) {
    const res = await authFetch(`${apiBase}/admin/telegram/shares/${id}/reconcile`, { method: 'POST' })
    if (res.ok) {
      const data = await res.json()
      toast.success(`Queued ${data.queued ?? 0} file(s)`)
      await loadSharesAndQueue()
    } else {
      const err = await res.json().catch(() => ({}))
      toast.error(err.error || 'Failed to reconcile backup rule')
    }
  }

  async function deleteShare(id: number) {
    const res = await authFetch(`${apiBase}/admin/telegram/shares/${id}`, { method: 'DELETE' })
    if (res.ok) {
      toast.success('Share rule deleted')
      await loadSharesAndQueue()
    } else {
      const err = await res.json().catch(() => ({}))
      toast.error(err.error || 'Failed to delete backup rule')
    }
  }

  async function retryQueue() {
    const res = await authFetch(`${apiBase}/admin/telegram/queue/retry`, { method: 'POST' })
    if (res.ok) {
      await loadSharesAndQueue()
    } else {
      const err = await res.json().catch(() => ({}))
      toast.error(err.error || 'Failed to retry queue')
    }
  }

  async function clearCompletedQueue() {
    const res = await authFetch(`${apiBase}/admin/telegram/queue/completed`, { method: 'DELETE' })
    if (res.ok) {
      await loadSharesAndQueue()
    } else {
      const err = await res.json().catch(() => ({}))
      toast.error(err.error || 'Failed to clear completed tasks')
    }
  }

  return {
    overview, files, shares, queue, restoreJobs, buckets,
    prefix, setPrefix, search, setSearch, accountFilter, setAccountFilter,
    loading, uploading, refreshAll, loadOverview, loadFiles, loadSharesAndQueue,
    updateSettings, updateAccount, deleteAccount,
    uploadFiles, createFolder, downloadFile, deleteFile, startRestore,
    toggleShare, reconcileShare, deleteShare, retryQueue, clearCompletedQueue,
  }
}
