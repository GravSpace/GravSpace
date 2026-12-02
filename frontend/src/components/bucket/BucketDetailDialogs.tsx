import { CreateFolderDialog } from './CreateFolderDialog'
import { PreviewDialog } from './PreviewDialog'
import { ShareDialog } from './ShareDialog'
import { TagEditorDialog } from './TagEditorDialog'
import { ObjectLockDialog } from './ObjectLockDialog'
import { VersionExplorerDialog } from './VersionExplorerDialog'
import { BucketSettingsDialog } from './BucketSettingsDialog'
import { ConnectCodeDrawer } from './ConnectCodeDrawer'
import { ShareToGDriveDialog } from '../gdrive/ShareToGDriveDialog'
import type { S3Object, BucketInfo } from '../../routes/admin/buckets/$bucket'

interface Props {
  bucketName: string
  currentPrefix: string
  bucketInfo: BucketInfo | null
  showCreateFolderDialog: boolean
  setShowCreateFolderDialog: (open: boolean) => void
  previewObject: S3Object | null
  setPreviewObject: (obj: S3Object | null) => void
  shareObject: S3Object | null
  setShareObject: (obj: S3Object | null) => void
  tagObject: S3Object | null
  setTagObject: (obj: S3Object | null) => void
  lockObject: S3Object | null
  setLockObject: (obj: S3Object | null) => void
  explorerObject: S3Object | null
  setExplorerObject: (obj: S3Object | null) => void
  showBucketSettings: boolean
  setShowBucketSettings: (open: boolean) => void
  showConnectDrawer: boolean
  setShowConnectDrawer: (open: boolean) => void
  shareGDrivePrefix: string | null
  setShareGDrivePrefix: (val: string | null) => void
  onRefreshObjects: () => void
  onRefreshInfo: () => void
  onDownload: (key: string, versionId?: string) => void
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  apiBase: string
}

export function BucketDetailDialogs(props: Props) {
  const { bucketName, currentPrefix, bucketInfo, authFetch, apiBase } = props
  return (
    <>
      <CreateFolderDialog
        open={props.showCreateFolderDialog}
        onClose={() => props.setShowCreateFolderDialog(false)}
        bucketName={bucketName}
        currentPrefix={currentPrefix}
        onCreated={props.onRefreshObjects}
        authFetch={authFetch}
        apiBase={apiBase}
      />
      {props.previewObject && (
        <PreviewDialog
          onClose={() => props.setPreviewObject(null)}
          object={props.previewObject}
          bucketName={bucketName}
          onDownload={props.onDownload}
          authFetch={authFetch}
          apiBase={apiBase}
        />
      )}
      {props.shareObject && (
        <ShareDialog
          onClose={() => props.setShareObject(null)}
          object={props.shareObject}
          bucketName={bucketName}
          authFetch={authFetch}
          apiBase={apiBase}
        />
      )}
      {props.tagObject && (
        <TagEditorDialog
          onClose={() => props.setTagObject(null)}
          object={props.tagObject}
          bucketName={bucketName}
          authFetch={authFetch}
          apiBase={apiBase}
        />
      )}
      {props.lockObject && (
        <ObjectLockDialog
          object={props.lockObject}
          bucketName={bucketName}
          onClose={() => props.setLockObject(null)}
          onSaved={props.onRefreshObjects}
          authFetch={authFetch}
          apiBase={apiBase}
        />
      )}
      {props.explorerObject && (
        <VersionExplorerDialog
          onClose={() => props.setExplorerObject(null)}
          object={props.explorerObject}
          bucketName={bucketName}
          onDownload={props.onDownload}
          authFetch={authFetch}
          apiBase={apiBase}
        />
      )}
      <BucketSettingsDialog
        open={props.showBucketSettings}
        onClose={() => props.setShowBucketSettings(false)}
        bucketName={bucketName}
        bucketInfo={bucketInfo}
        onInfoUpdated={() => {
          props.onRefreshInfo()
          props.onRefreshObjects()
        }}
        authFetch={authFetch}
        apiBase={apiBase}
      />
      <ConnectCodeDrawer
        open={props.showConnectDrawer}
        onClose={() => props.setShowConnectDrawer(false)}
        bucketName={bucketName}
      />
      <ShareToGDriveDialog
        open={props.shareGDrivePrefix !== null}
        onClose={() => props.setShareGDrivePrefix(null)}
        buckets={[bucketName]}
        initialBucket={bucketName}
        initialPrefix={props.shareGDrivePrefix ?? ''}
        authFetch={authFetch}
        apiBase={apiBase}
      />
    </>
  )
}
