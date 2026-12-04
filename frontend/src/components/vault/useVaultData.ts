import { useState, useEffect, useCallback, useMemo } from 'react'
import { toast } from 'sonner'
import {
  type VaultSecret,
  type AccessRequest,
  type VaultEnvironment,
  type VaultProject,
  downloadSecretFile,
  downloadKeyStoreBundle,
} from './vaultTypes'

const DEFAULT_PROJECTS: VaultProject[] = [
  { id: 'proj_default', slug: 'default', name: 'Default Project', color: 'teal', icon: 'folder', secrets_count: 0 },
]

const DEFAULT_ENVS: VaultEnvironment[] = [
  { id: 'env_dev', slug: 'development', name: 'Development', color: 'sky', position: 1 },
  { id: 'env_staging', slug: 'staging', name: 'Staging', color: 'amber', position: 2 },
  { id: 'env_prod', slug: 'production', name: 'Production', color: 'rose', position: 3 },
]

export function useVaultData(
  apiBase: string,
  authFetch: (url: string, init?: RequestInit) => Promise<Response>,
  onRequirePamApproval: (secret: VaultSecret) => void,
) {
  const [projects, setProjects] = useState<VaultProject[]>(DEFAULT_PROJECTS)
  const [currentProject, setCurrentProject] = useState<string>('default')
  const [environments, setEnvironments] = useState<VaultEnvironment[]>(DEFAULT_ENVS)
  const [currentEnv, setCurrentEnv] = useState<string>('development')
  const [selectedType, setSelectedType] = useState<string>('all')
  const [searchQuery, setSearchQuery] = useState('')

  const [secrets, setSecrets] = useState<VaultSecret[]>([])
  const [accessRequests, setAccessRequests] = useState<AccessRequest[]>([])
  const [loadingSecrets, setLoadingSecrets] = useState(false)
  const [loadingRequests, setLoadingRequests] = useState(false)

  const [revealedMap, setRevealedMap] = useState<Record<string, string>>({})
  const [revealingId, setRevealingId] = useState<string | null>(null)

  const fetchProjects = useCallback(async () => {
    try {
      const res = await authFetch(`${apiBase}/admin/vault/projects`)
      if (res.ok) {
        const data = await res.json()
        if (Array.isArray(data) && data.length > 0) setProjects(data)
      }
    } catch {}
  }, [apiBase, authFetch])

  const fetchEnvironments = useCallback(
    async (projectSlug?: string) => {
      try {
        const proj = projectSlug !== undefined ? projectSlug : currentProject
        const q = proj && proj !== 'all' ? `?project=${proj}` : ''
        const res = await authFetch(`${apiBase}/admin/vault/environments${q}`)
        if (res.ok) {
          const data = await res.json()
          if (Array.isArray(data) && data.length > 0) setEnvironments(data)
        }
      } catch {}
    },
    [apiBase, authFetch, currentProject],
  )

  const fetchSecrets = useCallback(async () => {
    setLoadingSecrets(true)
    try {
      const q = new URLSearchParams()
      if (currentProject && currentProject !== 'all') q.set('project', currentProject)
      if (currentEnv) q.set('env', currentEnv)
      if (selectedType !== 'all') q.set('type', selectedType)
      if (searchQuery.trim()) q.set('q', searchQuery.trim())

      const res = await authFetch(`${apiBase}/admin/vault/secrets?${q.toString()}`)
      if (res.ok) setSecrets(await res.json())
    } catch {
      toast.error('Failed to load secrets.')
    } finally {
      setLoadingSecrets(false)
    }
  }, [apiBase, authFetch, currentProject, currentEnv, selectedType, searchQuery])

  const fetchAccessRequests = useCallback(async () => {
    setLoadingRequests(true)
    try {
      const res = await authFetch(`${apiBase}/admin/vault/access-requests`)
      if (res.ok) setAccessRequests(await res.json())
    } catch {} finally {
      setLoadingRequests(false)
    }
  }, [apiBase, authFetch])

  useEffect(() => {
    fetchEnvironments()
    fetchProjects()
    fetchAccessRequests()
  }, [fetchEnvironments, fetchProjects, fetchAccessRequests])

  useEffect(() => {
    fetchSecrets()
  }, [fetchSecrets])

  const pendingRequestsCount = useMemo(
    () => accessRequests.filter((r) => r.status === 'pending').length,
    [accessRequests],
  )

  const pamGuardedCount = useMemo(
    () => secrets.filter((s) => s.requires_approval).length,
    [secrets],
  )

  const totalSecretsCount = useMemo(() => {
    const sum = environments.reduce((acc, e) => acc + (e.secrets_count ?? 0), 0)
    return currentEnv === 'all' ? secrets.length : sum
  }, [environments, secrets, currentEnv])

  const realtimeEnvCounts = useMemo(() => {
    const counts: Record<string, number> = {}
    for (const e of environments) counts[e.slug] = e.secrets_count ?? 0
    if (currentEnv === 'all') {
      const live: Record<string, number> = {}
      for (const s of secrets) live[s.environment] = (live[s.environment] || 0) + 1
      for (const e of environments) counts[e.slug] = live[e.slug] ?? 0
    } else {
      counts[currentEnv] = secrets.length
    }
    return counts
  }, [environments, secrets, currentEnv])

  const currentEnvName = useMemo(() => {
    if (currentEnv === 'all') return 'All Environments'
    const found = environments.find((e) => e.slug === currentEnv)
    return found ? found.name : currentEnv
  }, [currentEnv, environments])

  async function revealSecretPlaintext(s: VaultSecret): Promise<string | null> {
    if (revealedMap[s.id]) return revealedMap[s.id]
    setRevealingId(s.id)
    try {
      const res = await authFetch(`${apiBase}/admin/vault/secrets/${s.id}/reveal`)
      const data = await res.json()
      if (res.ok && data.value) {
        setRevealedMap((prev) => ({ ...prev, [s.id]: data.value }))
        return data.value
      } else if (res.status === 403 && data.status === 'requires_pam_approval') {
        toast.warning('PAM Protected: You need to request access approval first.')
        onRequirePamApproval(s)
      } else {
        toast.error(data.message || 'Access denied.')
      }
    } catch {
      toast.error('Failed to decrypt secret.')
    } finally {
      setRevealingId(null)
    }
    return null
  }

  async function handleToggleReveal(s: VaultSecret) {
    if (revealedMap[s.id]) {
      setRevealedMap((prev) => {
        const next = { ...prev }
        delete next[s.id]
        return next
      })
      return
    }
    const val = await revealSecretPlaintext(s)
    if (val) toast.success(`Secret "${s.name}" decrypted.`)
  }

  async function handleCopy(s: VaultSecret) {
    const val = await revealSecretPlaintext(s)
    if (val) {
      navigator.clipboard.writeText(val)
      toast.success(`Copied "${s.name}" to clipboard.`)
    }
  }

  async function handleDeleteSecret(id: string) {
    if (!confirm('Are you sure you want to permanently delete this secret and all versions?')) return
    try {
      const res = await authFetch(`${apiBase}/admin/vault/secrets/${id}`, { method: 'DELETE' })
      if (res.ok) {
        toast.success('Secret permanently deleted.')
        fetchSecrets()
        fetchEnvironments()
        fetchProjects()
      } else {
        toast.error('Failed to delete secret.')
      }
    } catch {
      toast.error('Error deleting secret.')
    }
  }

  async function handleDownload(s: VaultSecret, mode: 'file' | 'bundle' = 'file') {
    const plaintext = await revealSecretPlaintext(s)
    if (!plaintext) return
    try {
      if (
        s.secret_type === 'keystore' &&
        (mode === 'bundle' || s.metadata?.key_alias || s.metadata?.store_password)
      ) {
        downloadKeyStoreBundle(s, plaintext)
        toast.success(`Downloaded ${s.name} bundle (.zip) with credentials`)
      } else {
        downloadSecretFile(s, plaintext)
        toast.success(`Downloaded ${s.name}`)
      }
    } catch {
      toast.error('Failed to prepare download file.')
    }
  }

  function refreshAll() {
    fetchProjects()
    fetchSecrets()
    fetchEnvironments()
    fetchAccessRequests()
  }

  return {
    projects,
    currentProject,
    setCurrentProject,
    environments,
    currentEnv,
    setCurrentEnv,
    selectedType,
    setSelectedType,
    searchQuery,
    setSearchQuery,
    secrets,
    accessRequests,
    loadingSecrets,
    loadingRequests,
    revealedMap,
    revealingId,
    pendingRequestsCount,
    pamGuardedCount,
    totalSecretsCount,
    realtimeEnvCounts,
    currentEnvName,
    fetchProjects,
    fetchEnvironments,
    fetchSecrets,
    fetchAccessRequests,
    refreshAll,
    handleToggleReveal,
    handleCopy,
    handleDeleteSecret,
    handleDownload,
  }
}
