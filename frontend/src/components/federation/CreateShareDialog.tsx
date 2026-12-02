import type { GDriveOverview } from '../gdrive/gdriveTypes'
import { ShareFormDialog } from './ShareFormDialog'
import type { RemoteServer, ShareDestinationType } from './federationTypes'

interface CreateShareDialogProps {
  open: boolean
  defaultDestination?: ShareDestinationType
  onClose: () => void
  onSuccess: () => void
  localBuckets: string[]
  peers: RemoteServer[]
  gdriveOverview?: GDriveOverview | null
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  apiBase: string
}

export function CreateShareDialog(props: CreateShareDialogProps) {
  return <ShareFormDialog {...props} />
}
