import { useCallback, useEffect, useRef, useState } from 'react'
import { toast } from 'sonner'
import type { TelegramFileItem, TelegramFilesPage, TelegramSyncResult } from './telegramTypes'

const PAGE_SIZE = 50

interface Options {
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  onMutated?: () => Promise<void> | void
}

export function useTelegramFiles({ apiBase, authFetch, onMutated }: Options) {
  const [files, setFiles] = useState<TelegramFileItem[]>([])
  const [totalEstimate, setTotalEstimate] = useState(0)
  const [nextCursor, setNextCursor] = useState<string | null>(null)
  const [prefix, setPrefix] = useState('')
  const [search, setSearch] = useState('')
  const [debouncedSearch, setDebouncedSearch] = useState('')
  const [accountFilter, setAccountFilter] = useState<number | null>(null)
  const [originFilter, setOriginFilter] = useState<'all' | 'app' | 'external'>('all')
  const [loadingMore, setLoadingMore] = useState(false)
  const [syncing, setSyncing] = useState(false)
  const reqSeqRef = useRef(0)

  useEffect(() => {
    const timer = window.setTimeout(() => setDebouncedSearch(search.trim()), 300)
    return () => window.clearTimeout(timer)
  }, [search])

  const fetchPage = useCallback(
    async (cursor: string | null, append: boolean) => {
      const seq = ++reqSeqRef.current
      const params = new URLSearchParams({ paginated: 'true', limit: String(PAGE_SIZE) })
      if (prefix) params.set('prefix', prefix)
      if (debouncedSearch) params.set('search', debouncedSearch)
      if (accountFilter != null) params.set('account_id', String(accountFilter))
      if (originFilter !== 'all') params.set('origin', originFilter)
      if (cursor) params.set('cursor', cursor)

      if (append) setLoadingMore(true)
      try {
        const res = await authFetch(`${apiBase}/admin/telegram/files?${params.toString()}`)
        if (!res.ok || seq !== reqSeqRef.current) return
        const data = (await res.json()) as TelegramFilesPage | TelegramFileItem[]
        if (Array.isArray(data)) {
          setFiles(data)
          setTotalEstimate(data.length)
          setNextCursor(null)
          return
        }
        setTotalEstimate(data.total_estimate ?? 0)
        setNextCursor(data.next_cursor ?? null)
        setFiles((prev) => (append ? [...prev, ...(data.items || [])] : data.items || []))
      } finally {
        if (append && seq === reqSeqRef.current) setLoadingMore(false)
      }
    },
    [apiBase, authFetch, prefix, debouncedSearch, accountFilter, originFilter],
  )

  const loadFiles = useCallback(() => fetchPage(null, false), [fetchPage])

  const loadMore = useCallback(async () => {
    if (!nextCursor || loadingMore) return
    await fetchPage(nextCursor, true)
  }, [fetchPage, nextCursor, loadingMore])

  useEffect(() => {
    void loadFiles()
  }, [loadFiles])

  const triggerSync = useCallback(async (reconcile = false) => {
    setSyncing(true)
    try {
      const body: Record<string, unknown> = { reconcile }
      if (accountFilter != null) body.account_id = accountFilter
      const res = await authFetch(`${apiBase}/admin/telegram/sync`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
      })
      if (!res.ok) {
        const err = await res.json().catch(() => ({}))
        toast.error(err.error || 'Telegram sync failed')
        return
      }
      const data = (await res.json()) as TelegramSyncResult
      if (data.busy) {
        toast.info('Telegram sync is already running')
      } else if (data.indexed > 0 || data.removed > 0) {
        toast.success(`Synced: +${data.indexed} indexed${data.removed > 0 ? `, -${data.removed} removed` : ''}`)
      } else {
        toast.success('Telegram Drive is up to date')
      }
      await loadFiles()
      await onMutated?.()
    } finally {
      setSyncing(false)
    }
  }, [apiBase, authFetch, accountFilter, loadFiles, onMutated])

  const deleteFile = useCallback(
    async (item: TelegramFileItem, deleteRemote?: boolean) => {
      const qs = deleteRemote == null ? '' : `?delete_remote=${deleteRemote ? 'true' : 'false'}`
      const res = await authFetch(`${apiBase}/admin/telegram/files/${item.id}${qs}`, { method: 'DELETE' })
      if (res.ok) {
        const out = await res.json().catch(() => ({}))
        toast.success(
          out.deleted_remote ? `Deleted ${item.name} from app and Telegram` : `Removed ${item.name} from index`,
        )
        await loadFiles()
        await onMutated?.()
      } else {
        toast.error('Failed to delete file')
      }
    },
    [apiBase, authFetch, loadFiles, onMutated],
  )

  return {
    files,
    totalEstimate,
    hasMore: Boolean(nextCursor),
    loadingMore,
    syncing,
    prefix,
    setPrefix,
    search,
    setSearch,
    accountFilter,
    setAccountFilter,
    originFilter,
    setOriginFilter,
    loadFiles,
    loadMore,
    triggerSync,
    deleteFile,
  }
}
