import { useState, useEffect, useCallback, useMemo } from 'react'
import { toast } from 'sonner'
import { useBucketFederation } from './useBucketFederation'

export interface BucketInfo {
  VersioningEnabled?: boolean
  ObjectLockEnabled?: boolean
  CurrentSize?: number
  QuotaBytes?: number
  SoftDeleteEnabled?: boolean
}

export function useBucketsList(
  apiBase: string,
  authFetch: (url: string, options?: RequestInit) => Promise<Response>,
) {
  const [buckets, setBuckets] = useState<string[]>([])
  const { shares, inboundShares, gdriveShares, refreshFederation, dismissInbound } =
    useBucketFederation(apiBase, authFetch)
  const [users, setUsers] = useState<Record<string, any>>({})
  const [loading, setLoading] = useState(false)
  const [syncing, setSyncing] = useState(false)
  const [searchQuery, setSearchQuery] = useState('')
  const [bucketInfoCache, setBucketInfoCache] = useState<Record<string, BucketInfo>>({})
  const [showCreateDialog, setShowCreateDialog] = useState(false)
  const [newBucketName, setNewBucketName] = useState('')
  const [creating, setCreating] = useState(false)

  const filteredBuckets = useMemo(() => {
    if (!searchQuery.trim()) return buckets
    const q = searchQuery.toLowerCase()
    return buckets.filter((b) => b.toLowerCase().includes(q))
  }, [buckets, searchQuery])

  const fetchBuckets = useCallback(async () => {
    setLoading(true)
    try {
      const [res] = await Promise.all([
        authFetch(`${apiBase}/admin/buckets`),
        refreshFederation(),
      ])
      if (res.ok) {
        const list: string[] = await res.json()
        setBuckets(list)
        const infos = await Promise.allSettled(
          list.map(async (name) => {
            const r = await authFetch(`${apiBase}/admin/buckets/${name}/info`)
            if (r.ok) return { name, info: await r.json() }
            return null
          }),
        )
        const cache: Record<string, BucketInfo> = {}
        infos.forEach((r) => {
          if (r.status === 'fulfilled' && r.value) {
            cache[r.value.name] = r.value.info
          }
        })
        setBucketInfoCache(cache)
      } else {
        toast.error('Sync failed: Could not synchronize buckets.')
      }
    } finally {
      setLoading(false)
    }
  }, [apiBase, authFetch, refreshFederation])

  const fetchUsers = useCallback(async () => {
    try {
      const res = await authFetch(`${apiBase}/admin/users`)
      if (res.ok) setUsers(await res.json())
    } catch {}
  }, [apiBase, authFetch])

  useEffect(() => {
    fetchBuckets()
    fetchUsers()
  }, [])

  function isPublic(bucket: string): boolean {
    const anon = users['anonymous']
    if (!anon?.policies || !Array.isArray(anon.policies)) return false
    const resource = `arn:aws:s3:::${bucket}/*`
    return anon.policies.some((p: any) => {
      let statements: any[] = []
      if (Array.isArray(p?.statement)) statements = p.statement
      else if (Array.isArray(p?.Statement)) statements = p.Statement
      else if (typeof p?.data === 'string') {
        try {
          const parsed = JSON.parse(p.data)
          statements = parsed.Statement || parsed.statement || []
        } catch {}
      }

      return (
        Array.isArray(statements) &&
        statements.some((s: any) => {
          if (!s) return false
          const effect = s.effect || s.Effect || ''
          if (effect !== 'Allow') return false
          const rawAction = s.action || s.Action || []
          const actions = Array.isArray(rawAction) ? rawAction : [rawAction]
          const hasGet = actions.some(
            (a: any) =>
              typeof a === 'string' && (a === '*' || a === 's3:*' || a.includes('s3:GetObject')),
          )
          if (!hasGet) return false
          const rawRes = s.resource || s.Resource || []
          const resources = Array.isArray(rawRes) ? rawRes : [rawRes]
          return resources.some(
            (r: any) =>
              typeof r === 'string' &&
              (r === '*' || r === resource || (r.endsWith('*') && resource.startsWith(r.slice(0, -1)))),
          )
        })
      )
    })
  }

  async function togglePublic(bucket: string) {
    const currentlyPublic = isPublic(bucket)
    const resource = `arn:aws:s3:::${bucket}/*`
    let policyToDelete = `PublicAccess-${bucket}-Root`

    const anon = users['anonymous']
    if (anon?.policies && Array.isArray(anon.policies)) {
      const match = anon.policies.find((p: any) => {
        let stmts = p.statement || p.Statement || []
        if (typeof p.data === 'string' && !stmts.length) {
          try {
            stmts = JSON.parse(p.data).Statement || []
          } catch {}
        }
        return (
          Array.isArray(stmts) &&
          stmts.some((s: any) => {
            const raw = s.resource || s.Resource || []
            const list = Array.isArray(raw) ? raw : [raw]
            return list.some((r: any) => r === '*' || r === resource)
          })
        )
      })
      if (match?.name) policyToDelete = match.name
    }

    try {
      if (currentlyPublic) {
        const res = await authFetch(
          `${apiBase}/admin/users/anonymous/policies/${encodeURIComponent(policyToDelete)}`,
          { method: 'DELETE' },
        )
        if (!res.ok) throw new Error('Failed to remove public policy')
        toast.success(`Public access removed from "${bucket}".`)
      } else {
        const res = await authFetch(`${apiBase}/admin/users/anonymous/policies`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            name: policyToDelete,
            version: '2012-10-17',
            statement: [{ effect: 'Allow', action: ['s3:GetObject', 's3:ListBucket'], resource: [resource] }],
            policy: {
              Version: '2012-10-17',
              Statement: [{ Effect: 'Allow', Action: ['s3:GetObject', 's3:ListBucket'], Resource: [resource] }],
            },
          }),
        })
        if (!res.ok) throw new Error('Failed to apply public policy')
        toast.success(`"${bucket}" is now publicly accessible.`)
      }
      await fetchUsers()
    } catch (err: any) {
      toast.error(err?.message || 'Policy update failed.')
    }
  }

  async function createBucket() {
    const name = newBucketName.trim()
    if (!name) return
    setCreating(true)
    try {
      const res = await authFetch(`${apiBase}/admin/buckets/${name}`, { method: 'PUT' })
      if (res.ok) {
        toast.success(`Bucket "${name}" provisioned successfully.`)
        setShowCreateDialog(false)
        setNewBucketName('')
        await fetchBuckets()
      } else {
        const err = await res.text()
        toast.error(`Provision failed: ${err || 'Unknown error'}`)
      }
    } finally {
      setCreating(false)
    }
  }

  async function handleSyncAll() {
    setSyncing(true)
    toast.promise(
      async () => {
        const res = await authFetch(`${apiBase}/admin/buckets/sync`, { method: 'POST' })
        if (!res.ok) throw new Error(await res.text())
        const data = await res.json()
        await fetchBuckets()
        return data
      },
      {
        loading: 'Synchronizing all buckets with filesystem...',
        success: (data: any) =>
          `Sync completed: ${data.synced ?? 0} indexed, ${data.pruned ?? 0} pruned (${data.duration ?? ''})`,
        error: (err: Error) => `Sync failed: ${err.message}`,
        finally: () => setSyncing(false),
      },
    )
  }

  async function handleSyncBucket(name: string) {
    toast.promise(
      async () => {
        const res = await authFetch(`${apiBase}/admin/buckets/${name}/sync`, { method: 'POST' })
        if (!res.ok) throw new Error(await res.text())
        const data = await res.json()
        await fetchBuckets()
        return data
      },
      {
        loading: `Synchronizing bucket "${name}"...`,
        success: (data: any) =>
          `Bucket "${name}" synchronized: ${data.synced ?? 0} indexed, ${data.pruned ?? 0} pruned`,
        error: (err: Error) => `Sync failed: ${err.message}`,
      },
    )
  }

  async function deleteBucket(name: string) {
    toast.promise(
      async () => {
        const res = await authFetch(`${apiBase}/admin/buckets/${name}`, { method: 'DELETE' })
        if (!res.ok) throw new Error('Failed to delete bucket')
        await fetchBuckets()
      },
      {
        loading: `Deleting bucket "${name}"...`,
        success: `Bucket "${name}" has been decommissioned.`,
        error: (err: Error) => `Failed to delete: ${err.message}`,
      },
    )
  }

  return {
    buckets,
    filteredBuckets,
    bucketInfoCache,
    loading,
    syncing,
    searchQuery,
    setSearchQuery,
    showCreateDialog,
    setShowCreateDialog,
    newBucketName,
    setNewBucketName,
    creating,
    shares,
    inboundShares,
    gdriveShares,
    dismissInbound,
    isPublic,
    togglePublic,
    createBucket,
    handleSyncAll,
    handleSyncBucket,
    deleteBucket,
  }
}
