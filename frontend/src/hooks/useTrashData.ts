import { useCallback, useEffect, useMemo, useState } from 'react'
import { toast } from 'sonner'
import { type TrashItem } from '../components/trash/trashTypes'

const API_BASE = import.meta.env.VITE_API_BASE ?? '/api'

export function useTrashData(
  authFetch: (url: string, init?: RequestInit) => Promise<Response>,
) {
  const [items, setItems] = useState<TrashItem[]>([])
  const [loading, setLoading] = useState(false)
  const [search, setSearch] = useState('')
  const [selectedBucket, setSelectedBucket] = useState('')
  const [selectedIDs, setSelectedIDs] = useState<Set<number>>(new Set())
  const [sortKey, setSortKey] = useState<'key' | 'bucket' | 'deleted_at' | 'size'>('deleted_at')
  const [sortAsc, setSortAsc] = useState(false)
  const [confirmDialog, setConfirmDialog] = useState<{
    title: string
    desc: string
    action: () => Promise<void>
  } | null>(null)

  const fetchTrash = useCallback(async () => {
    setLoading(true)
    setSelectedIDs(new Set())
    try {
      const params = new URLSearchParams()
      if (selectedBucket) params.set('bucket', selectedBucket)
      if (search) params.set('search', search)
      const res = await authFetch(`${API_BASE}/admin/trash?${params}`)
      if (res.ok) {
        const raw: any[] = (await res.json()) || []
        setItems(
          raw.map((i) => ({
            id: i.id ?? i.ID ?? 0,
            bucket: i.bucket ?? i.Bucket ?? '',
            key: i.key ?? i.Key ?? '',
            version_id: i.version_id ?? i.VersionID ?? i.versionId ?? '',
            size: i.size ?? i.Size ?? 0,
            deleted_at: i.deleted_at ?? i.DeletedAt ?? null,
            content_type: i.content_type ?? i.ContentType ?? null,
          })),
        )
      } else {
        toast.error(`Failed to load trash: ${await res.text()}`)
      }
    } catch (e: any) {
      toast.error('Network error: ' + e.message)
    } finally {
      setLoading(false)
    }
  }, [authFetch, selectedBucket, search])

  useEffect(() => {
    void fetchTrash()
  }, [selectedBucket])

  const buckets = useMemo(
    () => [...new Set(items.map((i) => i.bucket))].filter(Boolean).sort(),
    [items],
  )

  const filtered = useMemo(() => {
    const q = search.toLowerCase()
    const list = items.filter((i) => {
      const matchBucket = !selectedBucket || i.bucket === selectedBucket
      const matchSearch =
        !q || i.key?.toLowerCase().includes(q) || i.bucket?.toLowerCase().includes(q)
      return matchBucket && matchSearch
    })
    return [...list].sort((a, b) => {
      const av = sortKey === 'size' ? Number(a[sortKey] ?? 0) : String(a[sortKey] ?? '')
      const bv = sortKey === 'size' ? Number(b[sortKey] ?? 0) : String(b[sortKey] ?? '')
      return sortAsc ? (av > bv ? 1 : -1) : av < bv ? 1 : -1
    })
  }, [items, search, selectedBucket, sortKey, sortAsc])

  function toggleSort(key: typeof sortKey) {
    if (sortKey === key) setSortAsc((a) => !a)
    else {
      setSortKey(key)
      setSortAsc(true)
    }
  }

  const allSelected = filtered.length > 0 && filtered.every((i) => selectedIDs.has(i.id))
  const toggleAll = () =>
    setSelectedIDs(allSelected ? new Set() : new Set(filtered.map((i) => i.id)))
  const toggleItem = (id: number) =>
    setSelectedIDs((prev) => {
      const next = new Set(prev)
      next.has(id) ? next.delete(id) : next.add(id)
      return next
    })

  async function handleVerifyAndExecute(password: string) {
    if (!confirmDialog) return
    const res = await authFetch(`${API_BASE}/admin/auth/verify`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ password }),
    })
    if (!res.ok) {
      toast.error('Incorrect password')
      throw new Error('Incorrect password')
    }
    await confirmDialog.action()
  }

  function restoreItem(item: TrashItem) {
    toast.promise(
      (async () => {
        const res = await authFetch(`${API_BASE}/admin/trash/restore`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ bucket: item.bucket, key: item.key, version_id: item.version_id }),
        })
        if (!res.ok) throw new Error(await res.text())
        setItems((prev) => prev.filter((i) => i.id !== item.id))
        setSelectedIDs((prev) => {
          const n = new Set(prev)
          n.delete(item.id)
          return n
        })
      })(),
      {
        loading: `Restoring "${item.key}"`,
        success: `"${item.key}" restored.`,
        error: (e) => `Failed: ${e.message}`,
      },
    )
  }

  function bulkRestore() {
    const selected = filtered.filter((i) => selectedIDs.has(i.id))
    if (!selected.length) return
    toast.promise(
      (async () => {
        const res = await authFetch(`${API_BASE}/admin/trash/restore-bulk`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            items: selected.map((i) => ({ bucket: i.bucket, key: i.key, version_id: i.version_id })),
          }),
        })
        if (!res.ok) throw new Error(await res.text())
        const ids = new Set(selected.map((i) => i.id))
        setItems((prev) => prev.filter((i) => !ids.has(i.id)))
        setSelectedIDs(new Set())
      })(),
      {
        loading: `Restoring ${selected.length} objects`,
        success: `${selected.length} objects restored.`,
        error: (e) => `Failed: ${e.message}`,
      },
    )
  }

  function deleteItem(item: TrashItem) {
    setConfirmDialog({
      title: 'Permanently delete object',
      desc: `"${item.key}" will be permanently removed. This cannot be undone.`,
      action: async () => {
        const params = new URLSearchParams({ bucket: item.bucket, key: item.key, version_id: item.version_id })
        const res = await authFetch(`${API_BASE}/admin/trash?${params}`, { method: 'DELETE' })
        if (!res.ok) throw new Error(await res.text())
        setItems((prev) => prev.filter((i) => i.id !== item.id))
        setSelectedIDs((prev) => {
          const n = new Set(prev)
          n.delete(item.id)
          return n
        })
        toast.success('Object permanently deleted.')
      },
    })
  }

  function bulkDelete() {
    const selected = filtered.filter((i) => selectedIDs.has(i.id))
    if (!selected.length) return
    setConfirmDialog({
      title: `Permanently delete ${selected.length} objects`,
      desc: `${selected.length} selected objects will be permanently removed. This cannot be undone.`,
      action: async () => {
        const res = await authFetch(`${API_BASE}/admin/trash-bulk`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            items: selected.map((i) => ({ bucket: i.bucket, key: i.key, version_id: i.version_id })),
          }),
        })
        if (!res.ok) throw new Error(await res.text())
        const data = await res.json().catch(() => null)
        const deletedCount = typeof data?.deleted_count === 'number' ? data.deleted_count : selected.length
        const failedCount = typeof data?.failed_count === 'number' ? data.failed_count : 0
        if (failedCount > 0) {
          const failedKeys = new Set(
            (data?.errors || []).map((e: any) => `${e.bucket ?? ''}::${e.key ?? ''}`),
          )
          setItems((prev) =>
            prev.filter((i) => !selectedIDs.has(i.id) || failedKeys.has(`${i.bucket}::${i.key}`)),
          )
          setSelectedIDs(new Set())
          const firstErr = data?.errors?.[0]?.error
          toast.error(
            `Deleted ${deletedCount} of ${selected.length} objects (${failedCount} failed)${firstErr ? `: ${firstErr}` : ''}`,
          )
          return
        }
        const ids = new Set(selected.map((i) => i.id))
        setItems((prev) => prev.filter((i) => !ids.has(i.id)))
        setSelectedIDs(new Set())
        toast.success(`${deletedCount} objects permanently deleted.`)
      },
    })
  }

  function emptyTrash() {
    const scope = selectedBucket ? `bucket "${selectedBucket}"` : 'all buckets'
    setConfirmDialog({
      title: 'Empty trash',
      desc: `All objects in ${scope} will be permanently deleted. This cannot be undone.`,
      action: async () => {
        const params = selectedBucket ? `?bucket=${encodeURIComponent(selectedBucket)}` : ''
        const res = await authFetch(`${API_BASE}/admin/trash/empty${params}`, { method: 'DELETE' })
        if (!res.ok) throw new Error(await res.text())
        if (selectedBucket) setItems((prev) => prev.filter((i) => i.bucket !== selectedBucket))
        else setItems([])
        setSelectedIDs(new Set())
        toast.success('Trash emptied.')
      },
    })
  }

  return {
    items, loading, search, setSearch, selectedBucket, setSelectedBucket,
    selectedIDs, sortKey, sortAsc, confirmDialog, setConfirmDialog,
    buckets, filtered, allSelected, fetchTrash, toggleSort, toggleAll, toggleItem,
    handleVerifyAndExecute, restoreItem, bulkRestore, deleteItem, bulkDelete, emptyTrash,
  }
}
