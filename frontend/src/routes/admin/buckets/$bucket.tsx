import { createFileRoute, useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import { Upload } from 'lucide-react'
import { useAuth } from '../../../hooks/useAuth'
import { useTransfers } from '../../../hooks/useTransfers'
import { BucketObjectTable } from '../../../components/bucket/BucketObjectTable'
import { BucketHeader } from '../../../components/bucket/BucketHeader'
import { BucketDetailDialogs } from '../../../components/bucket/BucketDetailDialogs'
import { useBucketUploads } from '../../../components/bucket/useBucketUploads'
import { useBucketFederation } from '../../../components/bucket/useBucketFederation'
import { useBucketDetailData } from '../../../components/bucket/useBucketDetailData'

interface BucketSearch {
  prefix?: string
}

export const Route = createFileRoute('/admin/buckets/$bucket')({
  component: BucketDetailPage,
  validateSearch: (search: Record<string, unknown>): BucketSearch => ({
    prefix: typeof search.prefix === 'string' ? search.prefix : undefined,
  }),
})

const API_BASE = import.meta.env.VITE_API_BASE ?? '/api'

export interface S3Object {
  Key: string
  Size: number
  LastModified?: string
  ModTime?: string
  ETag?: string
  ContentType?: string
  VersionID?: string
  IsLatest?: boolean
  LockMode?: string
  LockUntil?: string
}

export interface BucketInfo {
  VersioningEnabled?: boolean
  ObjectLockEnabled?: boolean
  CurrentSize?: number
  QuotaBytes?: number
  SoftDeleteEnabled?: boolean
  soft_delete_enabled?: boolean
  SoftDeleteRetention?: number
  soft_delete_retention?: number
  DefaultRetentionMode?: string
  DefaultRetentionDays?: number
}

function BucketDetailPage() {
  const { bucket: bucketName } = Route.useParams()
  const navigate = useNavigate()
  const { authFetch } = useAuth()
  const { activeTransfersCount, addTransfer, updateProgress, setError } = useTransfers()
  const search = Route.useSearch()
  const searchPrefix = search.prefix || ''
  const { shares, inboundShares, gdriveShares, refreshFederation, dismissInbound } =
    useBucketFederation(API_BASE, authFetch, bucketName)

  const {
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
  } = useBucketDetailData({
    bucketName,
    searchPrefix,
    apiBase: API_BASE,
    authFetch,
    refreshFederation,
    addTransfer,
    updateProgress,
    setError,
  })

  const {
    dragActive,
    fileInputRef,
    folderInputRef,
    uploadFiles,
    uploadFolder,
    handleDrag,
    handleDrop,
  } = useBucketUploads({
    bucketName,
    currentPrefix,
    apiBase: API_BASE,
    authFetch,
    addTransfer,
    updateProgress,
    setError,
    fetchObjects: async () => {
      await fetchObjects(currentPrefix, showVersions)
    },
  })

  const [showCreateFolderDialog, setShowCreateFolderDialog] = useState(false)
  const [previewObject, setPreviewObject] = useState<S3Object | null>(null)
  const [shareObject, setShareObject] = useState<S3Object | null>(null)
  const [tagObject, setTagObject] = useState<S3Object | null>(null)
  const [lockObject, setLockObject] = useState<S3Object | null>(null)
  const [explorerObject, setExplorerObject] = useState<S3Object | null>(null)
  const [showBucketSettings, setShowBucketSettings] = useState(false)
  const [showConnectDrawer, setShowConnectDrawer] = useState(false)
  const [shareGDrivePrefix, setShareGDrivePrefix] = useState<string | null>(null)

  const prefixParts = currentPrefix.split('/').filter(Boolean)

  return (
    <div className="flex-1 flex flex-col overflow-hidden bg-slate-50/50 dark:bg-slate-950/50">
      <BucketHeader
        bucketName={bucketName}
        currentPrefix={currentPrefix}
        prefixParts={prefixParts}
        bucketInfo={bucketInfo}
        shares={shares}
        inboundShares={inboundShares}
        gdriveShares={gdriveShares}
        onDismissInbound={dismissInbound}
        searchQuery={searchQuery}
        showVersions={showVersions}
        onToggleShowVersions={() => {
          const next = !showVersions
          setShowVersions(next)
          fetchObjects(currentPrefix, next)
        }}
        onSearchChange={setSearchQuery}
        onNavigate={navigateTo}
        onBack={() => navigate({ to: '/admin/buckets' })}
        onNewFolder={() => setShowCreateFolderDialog(true)}
        onUploadFilesClick={() => fileInputRef.current?.click()}
        onUploadFolderClick={() => folderInputRef.current?.click()}
        onSync={handleSyncBucket}
        onOpenSettings={() => setShowBucketSettings(true)}
        onOpenConnectSDK={() => setShowConnectDrawer(true)}
        loading={loading}
        syncing={syncing}
        activeTransfersCount={activeTransfersCount}
      />

      <input type="file" multiple onChange={uploadFiles} className="hidden" ref={fileInputRef} />
      <input
        type="file"
        multiple
        onChange={uploadFolder}
        className="hidden"
        ref={folderInputRef}
        {...({ webkitdirectory: '', directory: '' } as any)}
      />

      <main
        className="flex-1 overflow-auto p-3.5 sm:p-6 relative"
        onDragEnter={handleDrag}
        onDragOver={handleDrag}
        onDragLeave={handleDrag}
        onDrop={handleDrop}
      >
        {dragActive && (
          <div className="absolute inset-0 bg-primary/10 border-2 border-dashed border-[#4FB8B2] m-6 rounded-xl z-50 flex flex-col items-center justify-center pointer-events-none">
            <div className="bg-card p-6 rounded-2xl shadow-xl border border-border flex flex-col items-center gap-3">
              <Upload className="w-9 h-9 text-[#4FB8B2]" />
              <p className="text-sm font-semibold tracking-tight">Drop files or folders to upload</p>
              <p className="text-xs text-muted-foreground">
                Uploading directly to <span className="font-mono font-bold">{currentPrefix || '/'}</span>
              </p>
            </div>
          </div>
        )}

        <BucketObjectTable
          bucketName={bucketName}
          items={filteredItems}
          loading={loading}
          currentPrefix={currentPrefix}
          showVersions={showVersions}
          selectedItems={selectedItems}
          onSelectChange={setSelectedItems}
          onNavigate={navigateTo}
          onNavigateUp={navigateUp}
          onDownload={downloadObject}
          onDelete={deleteObject}
          onPreview={(obj) => setPreviewObject(obj)}
          onShare={(obj) => setShareObject(obj)}
          onTags={(obj) => setTagObject(obj)}
          onLock={(obj) => setLockObject(obj)}
          onVersionExplorer={(obj) => setExplorerObject(obj)}
          isPublic={isPublic}
          onTogglePublic={togglePublic}
          authFetch={authFetch}
          apiBase={API_BASE}
          bucketInfo={bucketInfo}
          shares={shares}
          inboundShares={inboundShares}
          gdriveShares={gdriveShares}
          onDismissInbound={dismissInbound}
          onRefresh={() => fetchObjects()}
          onShareToGDrive={(keyOrPrefix) => setShareGDrivePrefix(keyOrPrefix)}
        />
      </main>

      <BucketDetailDialogs
        bucketName={bucketName}
        currentPrefix={currentPrefix}
        bucketInfo={bucketInfo}
        showCreateFolderDialog={showCreateFolderDialog}
        setShowCreateFolderDialog={setShowCreateFolderDialog}
        previewObject={previewObject}
        setPreviewObject={setPreviewObject}
        shareObject={shareObject}
        setShareObject={setShareObject}
        tagObject={tagObject}
        setTagObject={setTagObject}
        lockObject={lockObject}
        setLockObject={setLockObject}
        explorerObject={explorerObject}
        setExplorerObject={setExplorerObject}
        showBucketSettings={showBucketSettings}
        setShowBucketSettings={setShowBucketSettings}
        showConnectDrawer={showConnectDrawer}
        setShowConnectDrawer={setShowConnectDrawer}
        shareGDrivePrefix={shareGDrivePrefix}
        setShareGDrivePrefix={setShareGDrivePrefix}
        onRefreshObjects={() => fetchObjects()}
        onRefreshInfo={fetchBucketInfo}
        onDownload={downloadObject}
        authFetch={authFetch}
        apiBase={API_BASE}
      />
    </div>
  )
}
