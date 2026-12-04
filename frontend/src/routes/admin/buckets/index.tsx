import { createFileRoute, useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import { Search, RefreshCw, Plus, Database, Loader2 } from 'lucide-react'
import { Input } from '@ui-sdk/react/input'
import { Button } from '../../../components/ui/button'
import { useAuth } from '../../../hooks/useAuth'
import { CreateBucketDialog } from '../../../components/bucket/CreateBucketDialog'
import { ShareToGDriveDialog } from '../../../components/gdrive/ShareToGDriveDialog'
import { AdminPageHeader } from '../../../components/AdminPageHeader'
import { BucketCardRow } from '../../../components/bucket/BucketCardRow'
import { useBucketsList } from '../../../components/bucket/useBucketsList'

export const Route = createFileRoute('/admin/buckets/')({
  component: BucketsPage,
  head: () => ({ meta: [{ title: 'Buckets | GravSpace' }] }),
})

const API_BASE = import.meta.env.VITE_API_BASE ?? '/api'

function BucketsPage() {
  const { authFetch } = useAuth()
  const navigate = useNavigate()
  const [shareGDriveBucket, setShareGDriveBucket] = useState<string | null>(null)
  const {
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
  } = useBucketsList(API_BASE, authFetch)

  return (
    <div className="flex-1 flex flex-col overflow-hidden bg-slate-50/50 dark:bg-slate-950/50">
      <AdminPageHeader
        title="Buckets"
        description="Manage your cloud storage infrastructure."
        actions={
          <>
            <div className="relative flex-1 min-w-[140px] sm:flex-none" suppressHydrationWarning>
              <Search className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none" />
              <Input
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                type="text"
                autoComplete="off"
                data-protonpass-ignore="true"
                data-1p-ignore="true"
                suppressHydrationWarning
                aria-label="Filter buckets"
                placeholder="Filter buckets..."
                className="h-8 w-full sm:w-44 pl-8 pr-3 text-xs"
              />
            </div>
            <Button
              variant="outline"
              size="sm"
              onClick={handleSyncAll}
              disabled={loading || syncing}
              aria-label="Sync Filesystem"
              className="h-8"
            >
              <RefreshCw
                className={`w-3.5 h-3.5 sm:mr-2 ${loading || syncing ? 'animate-spin' : ''}`}
              />
              <span className="hidden sm:inline">Sync Filesystem</span>
            </Button>
            <Button size="sm" onClick={() => setShowCreateDialog(true)} className="h-8">
              <Plus className="w-3.5 h-3.5 mr-1.5" /> New Bucket
            </Button>
          </>
        }
      />

      <main className="flex-1 overflow-auto p-3.5 sm:p-6">
        {loading && buckets.length === 0 && (
          <div className="flex items-center justify-center h-48 text-muted-foreground gap-2 text-sm">
            <Loader2 className="w-4 h-4 animate-spin text-[#4FB8B2]" />
            <span>Loading buckets...</span>
          </div>
        )}

        {!loading && filteredBuckets.length === 0 && (
          <div className="flex flex-col items-center justify-center h-64 text-center text-muted-foreground">
            <Database className="w-12 h-12 opacity-25 mb-3" />
            <p className="text-sm font-medium">No buckets found</p>
            <p className="text-xs text-muted-foreground mt-1">
              {searchQuery ? 'Try a different search term' : 'Create your first bucket to get started'}
            </p>
          </div>
        )}

        {filteredBuckets.length > 0 && (
          <div className="space-y-2.5">
            {filteredBuckets.map((bucket) => (
              <BucketCardRow
                key={bucket}
                bucket={bucket}
                info={bucketInfoCache[bucket]}
                isPublicBucket={isPublic(bucket)}
                shares={shares}
                inboundShares={inboundShares}
                gdriveShares={gdriveShares}
                onDismissInbound={dismissInbound}
                onOpen={(name) => navigate({ to: '/admin/buckets/$bucket', params: { bucket: name } })}
                onSync={handleSyncBucket}
                onShareGDrive={setShareGDriveBucket}
                onTogglePublic={togglePublic}
                onDelete={deleteBucket}
              />
            ))}
          </div>
        )}
      </main>

      <CreateBucketDialog
        open={showCreateDialog}
        onOpenChange={setShowCreateDialog}
        bucketName={newBucketName}
        onBucketNameChange={setNewBucketName}
        creating={creating}
        onSubmit={createBucket}
      />

      <ShareToGDriveDialog
        open={!!shareGDriveBucket}
        onClose={() => setShareGDriveBucket(null)}
        buckets={buckets}
        initialBucket={shareGDriveBucket ?? undefined}
        authFetch={authFetch}
        apiBase={API_BASE}
      />
    </div>
  )
}
