import { useEffect, useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import type { GDriveBucketShare } from '../gdrive/gdriveTypes'
import type {
  CrossServerShare,
  EditingShareTarget,
  RemoteServer,
  ShareDestinationType,
} from './federationTypes'

interface UseShareFormOptions {
  open: boolean
  share?: CrossServerShare | null
  editingTarget?: EditingShareTarget
  defaultDestination?: ShareDestinationType
  peers: RemoteServer[]
  onClose: () => void
  onSuccess: () => void
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  apiBase: string
}

export function useShareForm({
  open,
  share,
  editingTarget,
  defaultDestination = 'peer',
  peers,
  onClose,
  onSuccess,
  authFetch,
  apiBase,
}: UseShareFormOptions) {
  const peerShare: CrossServerShare | null =
    editingTarget?.kind === 'peer' ? editingTarget.share : share ?? null
  const gdriveShare: GDriveBucketShare | null =
    editingTarget?.kind === 'gdrive' ? editingTarget.share : null

  const isEdit = Boolean(peerShare || gdriveShare)
  const [destinationType, setDestinationType] = useState<ShareDestinationType>(defaultDestination)
  const [name, setName] = useState('')
  const [sourceBucket, setSourceBucket] = useState('')
  const [sourcePrefix, setSourcePrefix] = useState('')
  const [remoteServerId, setRemoteServerId] = useState('')
  const [targetBucket, setTargetBucket] = useState('')
  const [targetPrefix, setTargetPrefix] = useState('')
  const [syncMode, setSyncMode] = useState<'one_way' | 'two_way'>('one_way')
  const [targetSubdir, setTargetSubdir] = useState('')
  const [routingOverride, setRoutingOverride] = useState<string>('default')
  const [propagateDelete, setPropagateDelete] = useState(false)
  const [enabled, setEnabled] = useState(true)
  const [saving, setSaving] = useState(false)

  useEffect(() => {
    if (!open) return
    if (gdriveShare) {
      setDestinationType('gdrive')
      setName(gdriveShare.name)
      setSourceBucket(gdriveShare.source_bucket)
      setSourcePrefix(gdriveShare.source_prefix)
      setTargetSubdir(gdriveShare.target_subdir)
      setRoutingOverride(gdriveShare.routing_override || 'default')
      setPropagateDelete(gdriveShare.propagate_delete)
      setEnabled(gdriveShare.enabled)
      return
    }
    if (peerShare) {
      setDestinationType('peer')
      setName(peerShare.name)
      setSourceBucket(peerShare.source_bucket)
      setSourcePrefix(peerShare.source_prefix)
      setRemoteServerId(String(peerShare.remote_server_id))
      setTargetBucket(peerShare.target_bucket)
      setTargetPrefix(peerShare.target_prefix)
      setSyncMode(peerShare.sync_mode === 'two_way' ? 'two_way' : 'one_way')
      setEnabled(peerShare.enabled)
      return
    }
    setDestinationType(defaultDestination)
    setName('')
    setSourceBucket('')
    setSourcePrefix('')
    setRemoteServerId('')
    setTargetBucket('')
    setTargetPrefix('')
    setSyncMode('one_way')
    setTargetSubdir('')
    setRoutingOverride('default')
    setPropagateDelete(false)
    setEnabled(true)
  }, [open, peerShare, gdriveShare, defaultDestination])

  const selectedPeer = peers.find((p) => String(p.id) === remoteServerId)

  async function handleSubmit(e: FormEvent) {
    e.preventDefault()
    if (!name.trim() || !sourceBucket) {
      toast.error('Please enter a Rule Identifier Name and Source Bucket')
      return
    }
    if (destinationType === 'peer' && (!remoteServerId || !targetBucket.trim())) {
      toast.error('Please select a Remote Server and Target Bucket')
      return
    }

    setSaving(true)
    try {
      if (destinationType === 'gdrive') {
        const isEditingGDrive = Boolean(gdriveShare)
        const url = isEditingGDrive
          ? `${apiBase}/admin/gdrive/shares/${gdriveShare!.id}`
          : `${apiBase}/admin/gdrive/shares`
        const method = isEditingGDrive ? 'PUT' : 'POST'
        const payload = {
          name: name.trim(),
          ...(isEditingGDrive ? {} : { source_bucket: sourceBucket }),
          source_prefix: sourcePrefix.trim(),
          target_subdir: targetSubdir.trim() || sourceBucket,
          routing_override: routingOverride === 'default' ? null : routingOverride,
          propagate_delete: propagateDelete,
          ...(isEditingGDrive ? { enabled } : { sync_existing: true }),
        }
        const res = await authFetch(url, {
          method,
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(payload),
        })
        if (res.ok) {
          toast.success(
            isEditingGDrive
              ? `gDrive share "${name.trim()}" updated.`
              : `gDrive share "${name.trim()}" created & queued.`,
          )
          onSuccess()
          onClose()
        } else {
          toast.error(`${isEditingGDrive ? 'Update' : 'Creation'} failed: ${await res.text()}`)
        }
        return
      }

      const url = peerShare
        ? `${apiBase}/admin/federation/shares/${peerShare.id}`
        : `${apiBase}/admin/federation/shares`
      const method = peerShare ? 'PUT' : 'POST'
      const bodyPayload: Record<string, unknown> = {
        name: name.trim(),
        source_bucket: sourceBucket,
        source_prefix: sourcePrefix.trim(),
        remote_server_id: Number(remoteServerId),
        target_bucket: targetBucket.trim(),
        target_prefix: targetPrefix.trim(),
        sync_mode: syncMode,
      }
      if (peerShare) {
        bodyPayload.enabled = enabled
      }

      const res = await authFetch(url, {
        method,
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(bodyPayload),
      })
      if (res.ok) {
        toast.success(
          peerShare
            ? `Share rule "${name.trim()}" updated.`
            : `Share rule "${name.trim()}" activated.`,
        )
        onSuccess()
        onClose()
      } else {
        toast.error(`${peerShare ? 'Update' : 'Creation'} failed: ${await res.text()}`)
      }
    } catch (err: any) {
      toast.error(`Network error: ${err.message}`)
    } finally {
      setSaving(false)
    }
  }

  return {
    isEdit,
    editingGDriveId: gdriveShare?.id ?? null,
    editingPeerId: peerShare?.id ?? null,
    destinationType,
    setDestinationType,
    name,
    setName,
    sourceBucket,
    setSourceBucket,
    sourcePrefix,
    setSourcePrefix,
    remoteServerId,
    setRemoteServerId,
    targetBucket,
    setTargetBucket,
    targetPrefix,
    setTargetPrefix,
    syncMode,
    setSyncMode,
    targetSubdir,
    setTargetSubdir,
    routingOverride,
    setRoutingOverride,
    propagateDelete,
    setPropagateDelete,
    enabled,
    setEnabled,
    selectedPeer,
    saving,
    handleSubmit,
  }
}
