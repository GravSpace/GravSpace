import { useState, useMemo } from 'react'
import { useNavigate } from '@tanstack/react-router'
import { File, ChevronUp, Loader2 } from 'lucide-react'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '../ui/table'
import { Checkbox } from '../ui/checkbox'
import { useBatchOperations } from './useBatchOperations'
import { BulkActionsBar } from './BulkActionsBar'
import { BulkDeleteDialog } from './BulkDeleteDialog'
import { FolderRow, ObjectRow } from './BucketObjectRows'
import type { CrossServerShare } from '../federation/federationTypes'
import type { GDriveBucketShare } from '../gdrive/gdriveTypes'
import type { InboundFederationBinding } from './federationBadgeTypes'
import type { S3Object, BucketInfo } from '../../routes/admin/buckets/$bucket'

interface Props {
  bucketName: string
  items: (string | S3Object)[]
  loading: boolean
  currentPrefix: string
  selectedItems: Set<string>
  onSelectChange: (s: Set<string>) => void
  onNavigate: (prefix: string) => void
  onNavigateUp: () => void
  onDownload: (key: string, versionId?: string) => void
  onDelete: (key: string, versionId?: string) => void
  onPreview: (obj: S3Object) => void
  onShare: (obj: S3Object) => void
  onTags: (obj: S3Object) => void
  onLock: (obj: S3Object) => void
  onVersionExplorer: (obj: S3Object) => void
  isPublic: (key: string) => boolean
  onTogglePublic: (prefix: string) => void
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  apiBase: string
  bucketInfo: BucketInfo | null
  shares?: CrossServerShare[]
  inboundShares?: InboundFederationBinding[]
  gdriveShares?: GDriveBucketShare[]
  onDismissInbound?: (id: number) => void
  showVersions?: boolean
  onRefresh?: () => void
  onShareToGDrive?: (prefixOrKey: string) => void
}

export function BucketObjectTable({
  bucketName,
  items,
  loading,
  currentPrefix,
  selectedItems,
  onSelectChange,
  onNavigate,
  onNavigateUp,
  onDownload,
  onDelete,
  onPreview,
  onShare,
  onTags,
  onLock,
  onVersionExplorer,
  isPublic,
  onTogglePublic,
  authFetch,
  apiBase,
  bucketInfo,
  shares,
  inboundShares,
  gdriveShares,
  onDismissInbound,
  showVersions = false,
  onRefresh,
  onShareToGDrive,
}: Props) {
  const navigate = useNavigate()
  const folders = items.filter((i) => typeof i === 'string') as string[]
  const objects = items.filter((i) => typeof i !== 'string') as S3Object[]

  const [showBulkDeleteDialog, setShowBulkDeleteDialog] = useState(false)
  const batchOps = useBatchOperations(items, selectedItems, onSelectChange)

  const allKeys = useMemo(() => items.map((i) => (typeof i === 'string' ? i : i.Key)), [items])
  const allSelected = allKeys.length > 0 && allKeys.every((k) => selectedItems.has(k))
  const isIndeterminate = !allSelected && allKeys.some((k) => selectedItems.has(k))

  if (loading && items.length === 0) {
    return (
      <div className="rounded-xl border border-border bg-card h-48 flex items-center justify-center gap-2 text-sm text-muted-foreground">
        <Loader2 className="w-4 h-4 animate-spin text-[#4FB8B2]" />
        <span>Loading objects...</span>
      </div>
    )
  }

  return (
    <>
      <div className="rounded-xl border border-border overflow-hidden bg-card shadow-2xs">
        <Table>
          <TableHeader className="bg-muted/30">
            <TableRow>
              <TableHead className="w-10">
                {allKeys.length > 0 && (
                  <Checkbox
                    checked={allSelected ? true : isIndeterminate ? 'indeterminate' : false}
                    onCheckedChange={(checked) => batchOps.toggleAll(items, !!checked)}
                    aria-label="Select all files and folders"
                  />
                )}
              </TableHead>
              <TableHead className="text-xs font-semibold text-muted-foreground">
                <div className="flex items-center gap-2">
                  <span>Name</span>
                  {selectedItems.size > 0 && (
                    <span className="text-[11px] font-mono font-medium text-emerald-600 dark:text-emerald-400 bg-emerald-500/10 px-2 py-0.5 rounded-full tabular-nums">
                      {selectedItems.size} selected
                    </span>
                  )}
                </div>
              </TableHead>
              <TableHead className="text-xs font-semibold text-muted-foreground text-right w-32 hidden md:table-cell">
                Size
              </TableHead>
              <TableHead className="text-xs font-semibold text-muted-foreground w-48 hidden lg:table-cell">
                Last Modified
              </TableHead>
              <TableHead className="w-12 text-right" />
            </TableRow>
          </TableHeader>

          <TableBody>
            {currentPrefix && (
              <TableRow onClick={onNavigateUp} className="cursor-pointer hover:bg-muted/30 transition-colors">
                <TableCell />
                <TableCell className="font-medium text-sm flex items-center gap-2 text-muted-foreground">
                  <ChevronUp className="w-4 h-4" />
                  ..
                </TableCell>
                <TableCell />
                <TableCell />
                <TableCell />
              </TableRow>
            )}

            {folders.map((prefix) => (
              <FolderRow
                key={prefix}
                bucketName={bucketName}
                prefix={prefix}
                currentPrefix={currentPrefix}
                selected={selectedItems.has(prefix)}
                isPublicFolder={isPublic(prefix)}
                shares={shares}
                inboundShares={inboundShares}
                gdriveShares={gdriveShares}
                onDismissInbound={onDismissInbound}
                onToggleSelect={batchOps.toggleKey}
                onNavigate={onNavigate}
                onTogglePublic={onTogglePublic}
                onViewFederation={() => navigate({ to: '/admin/federation' })}
                onShareToGDrive={onShareToGDrive}
                onDelete={onDelete}
              />
            ))}

            {objects.map((obj) => (
              <ObjectRow
                key={`${obj.Key}:${obj.VersionID || 'latest'}`}
                obj={obj}
                currentPrefix={currentPrefix}
                selected={selectedItems.has(obj.Key)}
                isPublicObj={isPublic(obj.Key)}
                showVersions={showVersions}
                bucketInfo={bucketInfo}
                onToggleSelect={batchOps.toggleKey}
                onNavigate={onNavigate}
                onPreview={onPreview}
                onDownload={onDownload}
                onShare={onShare}
                onShareToGDrive={onShareToGDrive}
                onTogglePublic={onTogglePublic}
                onTags={onTags}
                onLock={onLock}
                onVersionExplorer={onVersionExplorer}
                onDelete={onDelete}
              />
            ))}

            {folders.length === 0 && objects.length === 0 && !loading && (
              <TableRow>
                <TableCell colSpan={5}>
                  <div className="flex flex-col items-center justify-center py-14 text-center text-muted-foreground gap-3">
                    <div className="h-14 w-14 rounded-xl border border-dashed border-border flex items-center justify-center">
                      <File className="w-6 h-6 opacity-30" />
                    </div>
                    <div>
                      <p className="text-sm font-medium">Empty folder</p>
                      <p className="text-xs text-muted-foreground mt-1">
                        Upload files or create a folder to get started
                      </p>
                    </div>
                  </div>
                </TableCell>
              </TableRow>
            )}
          </TableBody>
        </Table>
      </div>

      <BulkActionsBar
        summary={batchOps.summary}
        onClear={batchOps.clearSelection}
        onDownload={() => {
          const fileKeys = batchOps.summary.keys.filter((k) => !k.endsWith('/'))
          fileKeys.forEach((k) => onDownload(k))
        }}
        onDelete={() => setShowBulkDeleteDialog(true)}
        onTogglePublic={async (makePublic) => {
          for (const key of batchOps.summary.keys) {
            if (isPublic(key) !== makePublic) {
              await onTogglePublic(key)
            }
          }
        }}
      />

      <BulkDeleteDialog
        open={showBulkDeleteDialog}
        onClose={() => setShowBulkDeleteDialog(false)}
        summary={batchOps.summary}
        isDeleting={batchOps.isDeleting}
        softDeleteEnabled={bucketInfo?.SoftDeleteEnabled}
        onConfirm={() => {
          batchOps.executeBulkDelete(apiBase, bucketName, authFetch, () => {
            setShowBulkDeleteDialog(false)
            onRefresh?.()
          })
        }}
      />
    </>
  )
}
