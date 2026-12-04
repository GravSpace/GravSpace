import { useState, useEffect, useCallback } from 'react'
import { toast } from 'sonner'
import type { IamUser, Policy } from './userTypes'
import { parsePolicyRecord } from '../policy/policyUtils'

export function useUsersData(
  apiBase: string,
  authFetch: (url: string, init?: RequestInit) => Promise<Response>,
) {
  const [users, setUsers] = useState<Record<string, IamUser>>({})
  const [loading, setLoading] = useState(false)
  const [searchQuery, setSearchQuery] = useState('')
  const [policyTemplates, setPolicyTemplates] = useState<Policy[]>([])
  const [newKeyInfo, setNewKeyInfo] = useState<{
    open: boolean
    username: string
    accessKeyId: string
    secretAccessKey: string
  }>({ open: false, username: '', accessKeyId: '', secretAccessKey: '' })

  const fetchUsers = useCallback(async () => {
    setLoading(true)
    try {
      const res = await authFetch(`${apiBase}/admin/users`)
      if (res.ok) {
        const data = await res.json()
        if (Array.isArray(data)) {
          const map: Record<string, IamUser> = {}
          data.forEach((u: any) => {
            if (u?.username) map[u.username] = u
          })
          setUsers(map)
        } else {
          setUsers(data || {})
        }
      }
    } catch {
      toast.error('Failed to sync users.')
    } finally {
      setLoading(false)
    }
  }, [apiBase, authFetch])

  const fetchPolicyTemplates = useCallback(async () => {
    try {
      const res = await authFetch(`${apiBase}/admin/policies`)
      if (res.ok) {
        const data = await res.json()
        setPolicyTemplates(Array.isArray(data) ? data.map(parsePolicyRecord) : [])
      }
    } catch {}
  }, [apiBase, authFetch])

  useEffect(() => {
    fetchUsers()
    fetchPolicyTemplates()
  }, [fetchUsers, fetchPolicyTemplates])

  async function handleCreateUser(username: string) {
    try {
      const res = await authFetch(`${apiBase}/admin/users`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ username }),
      })
      if (res.ok) {
        toast.success(`Principal "${username}" initialized.`)
        fetchUsers()
      } else {
        toast.error(`Provisioning failed: ${await res.text()}`)
      }
    } catch {
      toast.error('Failed to provision user.')
    }
  }

  async function handleDeleteUser(username: string) {
    toast.promise(
      async () => {
        const res = await authFetch(`${apiBase}/admin/users/${username}`, { method: 'DELETE' })
        if (!res.ok) throw new Error('Failed')
        fetchUsers()
      },
      { loading: `Purging "${username}"...`, success: 'User eradicated.', error: 'Failed to purge user.' },
    )
  }

  async function handleGenerateKey(username: string) {
    try {
      const res = await authFetch(`${apiBase}/admin/users/${username}/keys`, { method: 'POST' })
      if (!res.ok) {
        toast.error(`Failed to issue key: ${await res.text()}`)
        return
      }
      const data = await res.json()
      setNewKeyInfo({
        open: true,
        username,
        accessKeyId: data.accessKeyId || data.access_key_id || '',
        secretAccessKey: data.secretAccessKey || data.secret_access_key || data.secretKey || '',
      })
      toast.success('New access key pair minted.')
      fetchUsers()
    } catch {
      toast.error('Failed to issue key.')
    }
  }

  async function handleDeleteKey(username: string, keyId: string) {
    toast.promise(
      async () => {
        const res = await authFetch(`${apiBase}/admin/users/${username}/keys/${keyId}`, { method: 'DELETE' })
        if (!res.ok) throw new Error('Failed')
        fetchUsers()
      },
      {
        loading: `Revoking key "${keyId.slice(0, 12)}..."`,
        success: 'Access key revoked.',
        error: 'Failed to revoke key.',
      },
    )
  }

  async function handleChangePassword(passwordTarget: string, password: string) {
    try {
      const res = await authFetch(`${apiBase}/admin/users/${passwordTarget}/password`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ password }),
      })
      if (res.ok) toast.success(`Password reset for "${passwordTarget}".`)
      else toast.error('Failed to update password.')
    } catch {
      toast.error('Failed to reset credentials.')
    }
  }

  async function handleAttachTemplate(policyTarget: string, templateName: string) {
    try {
      const res = await authFetch(`${apiBase}/admin/users/${policyTarget}/policies/attach`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ policy_name: templateName }),
      })
      if (res.ok) {
        toast.success('Policy attached.')
        fetchUsers()
      } else {
        toast.error(`Failed: ${await res.text()}`)
      }
    } catch {
      toast.error('Failed to attach policy.')
    }
  }

  async function handleAttachInline(policyTarget: string, policy: any) {
    try {
      const res = await authFetch(`${apiBase}/admin/users/${policyTarget}/policies`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          ...policy,
          policy: policy.policy || {
            Version: policy.version || '2012-10-17',
            Statement: policy.statement || [],
          },
        }),
      })
      if (res.ok) {
        toast.success('Inline policy attached.')
        fetchUsers()
      } else {
        toast.error(`Failed: ${await res.text()}`)
      }
    } catch {
      toast.error('Failed to attach inline policy.')
    }
  }

  async function handleRemovePolicy(username: string, policyName: string) {
    toast.promise(
      async () => {
        const res = await authFetch(`${apiBase}/admin/users/${username}/policies/${policyName}`, {
          method: 'DELETE',
        })
        if (!res.ok) throw new Error('Failed')
        fetchUsers()
      },
      {
        loading: `Removing policy "${policyName}"...`,
        success: 'Policy removed.',
        error: 'Failed to remove policy.',
      },
    )
  }

  const filteredUsers = Object.entries(users).filter(([username]) =>
    username.toLowerCase().includes(searchQuery.toLowerCase()),
  )

  return {
    filteredUsers,
    loading,
    searchQuery,
    setSearchQuery,
    policyTemplates,
    newKeyInfo,
    setNewKeyInfo,
    fetchUsers,
    handleCreateUser,
    handleDeleteUser,
    handleGenerateKey,
    handleDeleteKey,
    handleChangePassword,
    handleAttachTemplate,
    handleAttachInline,
    handleRemovePolicy,
  }
}
