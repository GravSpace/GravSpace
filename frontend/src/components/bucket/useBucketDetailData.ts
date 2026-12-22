import { useState, useEffect, useCallback, useMemo } from 'react'
import { toast } from 'sonner'
import { encKey } from './bucketUploadHelpers'
import type { S3Object, BucketInfo } from '../../routes/admin/buckets/$bucket'

interface UseBucketDetailDataArgs {
  bucketName: string
  searchPrefix: string
  apiBase: string
  authFetch: (url: string, options?: RequestInit) => Promise<Response>
  refreshFederation: () => Promise<void>
  addTransfer: (item: { id: string; name: string; bucket: string; type: 'upload' | 'download'; size: number }) => void
  updateProgress: (id: string, progress: number) => void
  setError: (id: string, error: string) => void
}

export function useBucketDetailData({
  bucketName,
  searchPrefix,
  apiBase,
  authFetch,
  refreshFederation,
  addTransfer,
  updateProgress,
  setError,
}: UseBucketDetailDataArgs) {
  const [currentPrefix, setCurrentPrefix] = useState(searchPrefix)
  const [allItems, setAllItems] = useState<(string | S3Object)[]>([])
  const [loading, setLoading] = useState(false)
  const [showVersions, setShowVersions] = useState(false)
  const [bucketInfo, setBucketInfo] = useState<BucketInfo | null>(null)
  const [users, setUsers] = useState<Record<string, any>>({})
  const [selectedItems, setSelectedItems] = useState<Set<string>>(new Set())
  const [searchQuery, setSearchQuery] = useState('')
  const [syncing, setSyncing] = useState(false)

  const fetchObjects = useCallback(
    async (prefix = currentPrefix, versions = showVersions) => {
      setLoading(true)
      try {
        const vParam = versions ? '&versions=true' : ''
        const res = await authFetch(
          `${apiBase}/admin/buckets/${encodeURIComponent(bucketName)}/objects?delimiter=/&prefix=${encodeURIComponent(prefix)}${vParam}`,
        )
        if (res.ok) {
          const data = await res.json()
          const folders: string[] = (data.common_prefixes || []).filter((p: string) => p !== prefix)
          const rawList =
            versions && Array.isArray(data.versions) && data.versions.length > 0
              ? data.versions
              : Array.isArray(data)
                ? data
                : data.objects || data.Contents || []
          const objects: S3Object[] = rawList
            .map((o: any) => ({
              Key: o.Key || o.key || '',
              Size: Number(o.Size ?? o.size ?? 0),
              ModTime: o.ModTime || o.mod_time || o.ModifiedAt || o.modified_at,
              LastModified: o.LastModified || o.last_modified || o.ModTime || o.ModifiedAt,
              ETag: o.ETag || o.etag,
              ContentType: o.ContentType || o.content_type,
              VersionID: o.VersionID || o.version_id,
              IsLatest: o.IsLatest ?? o.is_latest,
              LockMode: o.LockMode || o.lock_mode,
              LockUntil: o.LockUntil || o.lock_until || o.RetainUntilDate || o.retain_until_date,
            }))
            .filter((o: S3Object) => o.Key && o.Key !== prefix)
          setAllItems([...folders, ...objects])
        }
      } finally {
        setLoading(false)
      }
    },
    [bucketName, authFetch, currentPrefix, showVersions, apiBase],
  )

  const fetchBucketInfo = useCallback(async () => {
    try {
      const [infoRes, usersRes] = await Promise.all([
        authFetch(`${apiBase}/admin/buckets/${bucketName}/info`),
        authFetch(`${apiBase}/admin/users`),
        refreshFederation(),
      ])
      if (infoRes.ok) setBucketInfo(await infoRes.json())
      if (usersRes.ok) setUsers(await usersRes.json())
    } catch {}
  }, [bucketName, authFetch, refreshFederation, apiBase])

  const handleSyncBucket = async () => {
    setSyncing(true)
    toast.promise(
      async () => {
        const res = await authFetch(`${apiBase}/admin/buckets/${bucketName}/sync`, { method: 'POST' })
        if (!res.ok) throw new Error(await res.text())
        const data = await res.json()
        await Promise.all([fetchObjects(), fetchBucketInfo()])
        return data
      },
      {
        loading: `Synchronizing bucket "${bucketName}" with filesystem...`,
        success: (data: any) =>
          `Bucket synchronized: ${data.synced ?? 0} indexed, ${data.pruned ?? 0} pruned (${data.duration ?? ''})`,
        error: (err: Error) => `Sync failed: ${err.message}`,
        finally: () => setSyncing(false),
      },
    )
  }

  useEffect(() => {
    setCurrentPrefix(searchPrefix)
    fetchObjects(searchPrefix)
    fetchBucketInfo()
  }, [bucketName, searchPrefix])

  function navigateTo(prefix: string) {
    setCurrentPrefix(prefix)
    setSelectedItems(new Set())
    fetchObjects(prefix, showVersions)
  }

  function navigateUp() {
    const parts = currentPrefix.split('/').filter(Boolean)
    parts.pop()
    navigateTo(parts.length > 0 ? parts.join('/') + '/' : '')
  }

  const filteredItems = useMemo(() => {
    if (!searchQuery.trim()) return allItems
    const q = searchQuery.toLowerCase()
    return allItems.filter((item) =>
      typeof item === 'string' ? item.toLowerCase().includes(q) : item.Key.toLowerCase().includes(q),
    )
  }, [allItems, searchQuery])

  function isPublic(key: string): boolean {
    const anon = users['anonymous']
    if (!anon?.policies || !Array.isArray(anon.policies)) return false
    const targetResource = key ? `arn:aws:s3:::${bucketName}/${key}` : `arn:aws:s3:::${bucketName}/*`
    return anon.policies.some((p: any) => {
      const statements = Array.isArray(p.statement)
        ? p.statement
        : Array.isArray(p.Statement)
          ? p.Statement
          : []
      return statements.some((s: any) => {
        const effect = s.effect || s.Effect
        if (effect !== 'Allow') return false
        const actions = Array.isArray(s.action)
          ? s.action
          : Array.isArray(s.Action)
            ? s.Action
            : [s.action || s.Action]
        if (!actions.some((a: any) => typeof a === 'string' && (a === '*' || a === 's3:*' || a.includes('s3:GetObject')))) {
          return false
        }
        const rawRes = s.resource ?? s.Resource ?? []
        const resources = Array.isArray(rawRes) ? rawRes : [rawRes]
        return resources.some(
          (r: any) =>
            typeof r === 'string' &&
            (r === '*' ||
              r === `arn:aws:s3:::${bucketName}/*` ||
              r === targetResource ||
              (r.endsWith('*') && targetResource.startsWith(r.slice(0, -1)))),
        )
      })
    })
  }

  async function togglePublic(prefix = '') {
    const currentlyPublic = isPublic(prefix)
    const isDirectory = prefix.endsWith('/') || prefix === ''
    const cleanPrefix = prefix.replace(/[\/\.]/g, '-').replace(/-+$/, '')
    const defaultPName = `Public-${bucketName}-${cleanPrefix || 'Root'}`
    const targetResource = prefix ? `arn:aws:s3:::${bucketName}/${prefix}` : `arn:aws:s3:::${bucketName}/*`
    const finalResource = isDirectory
      ? prefix
        ? `arn:aws:s3:::${bucketName}/${prefix.replace(/\/+$/, '')}/*`
        : `arn:aws:s3:::${bucketName}/*`
      : targetResource

    const anon = users['anonymous']
    let policyToDelete = defaultPName
    if (anon?.policies && Array.isArray(anon.policies)) {
      const match = anon.policies.find((p: any) => {
        const statements = Array.isArray(p.statement)
          ? p.statement
          : Array.isArray(p.Statement)
            ? p.Statement
            : []
        return statements.some((s: any) => {
          const rawRes = s.resource ?? s.Resource ?? []
          const resources = Array.isArray(rawRes) ? rawRes : [rawRes]
          return resources.some(
            (r: any) =>
              typeof r === 'string' &&
              (r === finalResource ||
                r === targetResource ||
                (!prefix && (r === '*' || r === `arn:aws:s3:::${bucketName}/*`))),
          )
        })
      })
      if (match?.name) policyToDelete = match.name
    }

    try {
      if (currentlyPublic) {
        const res = await authFetch(
          `${apiBase}/admin/users/anonymous/policies/${encodeURIComponent(policyToDelete)}`,
          { method: 'DELETE' },
        )
        if (!res.ok) {
          const errData = await res.json().catch(() => ({}))
          throw new Error(errData.message || 'Failed to remove public policy')
        }
        toast.success('Public access removed.')
      } else {
        const res = await authFetch(`${apiBase}/admin/users/anonymous/policies`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            name: defaultPName,
            version: '2012-10-17',
            statement: [{ effect: 'Allow', action: ['s3:GetObject', 's3:ListBucket'], resource: [finalResource] }],
            policy: { Version: '2012-10-17', Statement: [{ Effect: 'Allow', Action: ['s3:GetObject', 's3:ListBucket'], Resource: [finalResource] }] },
          }),
        })
        if (!res.ok) {
          const errData = await res.json().catch(() => ({}))
          throw new Error(errData.message || 'Failed to apply public policy')
        }
        toast.success('Access set to public.')
      }
      await fetchBucketInfo()
    } catch (err: any) {
      toast.error(err?.message || 'Failed to update public access.')
    }
  }

  async function downloadObject(key: string, versionId?: string) {
    const id = crypto.randomUUID()
    const fileName = key.split('/').pop() || key
    addTransfer({ id, name: fileName, bucket: bucketName, type: 'download', size: 0 })
    try {
      const url = `${apiBase}/admin/buckets/${bucketName}/objects/${encKey(key)}${versionId ? `?versionId=${versionId}` : ''}`
      const res = await authFetch(url)
      if (!res.ok) throw new Error('Download failed')
      const blob = await res.blob()
      const objectUrl = URL.createObjectURL(blob)
      const a = document.createElement('a')
      a.href = objectUrl
      a.download = fileName
      a.click()
      URL.revokeObjectURL(objectUrl)
      updateProgress(id, 100)
    } catch (err) {
      setError(id, String(err))
      toast.error(`Download failed: ${err}`)
    }
  }

  async function deleteObject(key: string, versionId?: string) {
    const url = `${apiBase}/admin/buckets/${bucketName}/objects/${encKey(key)}${versionId ? `?versionId=${versionId}` : ''}`
    toast.promise(
      async () => {
        const res = await authFetch(url, { method: 'DELETE' })
        if (!res.ok) throw new Error('Delete failed')
        await fetchObjects()
      },
      {
        loading: `Deleting ${key}...`,
        success: `"${key}" has been removed.`,
        error: (e: Error) => `Delete failed: ${e.message}`,
      },
    )
  }

  return {
    currentPrefix,
    filteredItems,
    loading,
    showVersions,
    setShowVersions,
    bucketInfo,
    selectedItems,
    setSelectedItems,
    searchQuery,
    setSearchQuery,
    syncing,
    fetchObjects,
    fetchBucketInfo,
    handleSyncBucket,
    navigateTo,
    navigateUp,
    isPublic,
    togglePublic,
    downloadObject,
    deleteObject,
  }
}
