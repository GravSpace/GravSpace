import { Folder, Download, Share2, Tag, Lock, Clock, Trash2, MoreHorizontal, UploadCloud } from 'lucide-react'
import { TableCell, TableRow } from '../ui/table'
import { Button } from '../ui/button'
import { Checkbox } from '../ui/checkbox'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '../ui/dropdown-menu'
import { Badge } from '../ui/badge'
import { TONAL_CHIP } from './bucketBadgeStyles'
import { formatSize, formatDate, getFileIcon, isPreviewable, getDisplayName } from './bucketTableHelpers'
import type { S3Object, BucketInfo } from '../../routes/admin/buckets/$bucket'

interface ObjectRowProps {
  obj: S3Object
  currentPrefix: string
  selected: boolean
  isPublicObj: boolean
  showVersions: boolean
  bucketInfo: BucketInfo | null
  onToggleSelect: (key: string) => void
  onNavigate: (prefix: string) => void
  onPreview: (obj: S3Object) => void
  onDownload: (key: string, versionId?: string) => void
  onShare: (obj: S3Object) => void
  onShareToGDrive?: (key: string) => void
  onTogglePublic: (key: string) => void
  onTags: (obj: S3Object) => void
  onLock: (obj: S3Object) => void
  onVersionExplorer: (obj: S3Object) => void
  onDelete: (key: string, versionId?: string) => void
}

export function ObjectRow({
  obj,
  currentPrefix,
  selected,
  isPublicObj,
  showVersions,
  bucketInfo,
  onToggleSelect,
  onNavigate,
  onPreview,
  onDownload,
  onShare,
  onShareToGDrive,
  onTogglePublic,
  onTags,
  onLock,
  onVersionExplorer,
  onDelete,
}: ObjectRowProps) {
  const name = getDisplayName(obj.Key, currentPrefix)
  const isDir = obj.ContentType === 'application/x-directory' || obj.Key.endsWith('/')

  return (
    <TableRow className={`group hover:bg-accent/30 transition-colors ${selected ? 'bg-[#4FB8B2]/10 dark:bg-[#4FB8B2]/12' : ''}`}>
      <TableCell
        onClick={(e) => {
          e.stopPropagation()
          onToggleSelect(obj.Key)
        }}
        className="w-10 px-3 cursor-pointer select-none"
      >
        <div className="flex items-center justify-center pointer-events-none">
          <Checkbox checked={selected} tabIndex={-1} aria-label={`Select ${obj.Key}`} />
        </div>
      </TableCell>
      <TableCell
        className="cursor-pointer py-2.5"
        onClick={() => {
          if (isDir) onNavigate(obj.Key.endsWith('/') ? obj.Key : obj.Key + '/')
          else if (isPreviewable(obj.Key)) onPreview(obj)
        }}
      >
        <div className="flex items-center gap-2.5">
          <div className={`h-9 w-9 flex items-center justify-center rounded-xl shrink-0 ${isDir ? 'bg-amber-500/12 text-amber-600 dark:bg-amber-400/15 dark:text-amber-300' : 'bg-muted/80'}`}>
            {isDir ? <Folder className="w-4 h-4" /> : getFileIcon(obj.Key)}
          </div>
          <div className="flex flex-col min-w-0">
            <span
              className={`text-[13.5px] font-medium truncate ${isDir || isPreviewable(obj.Key) ? 'hover:text-primary cursor-pointer' : ''}`}
              title={obj.Key}
            >
              {name}
            </span>
            <div className="flex items-center gap-1.5 mt-0.5 flex-wrap">
              {obj.ContentType && <span className="text-[10.5px] text-muted-foreground font-mono">{obj.ContentType}</span>}
              {showVersions && (
                <Badge variant="outline" className={obj.IsLatest ? TONAL_CHIP.latest : TONAL_CHIP.versionOld}>
                  {obj.IsLatest ? 'latest' : `v: ${(obj.VersionID || '').slice(0, 8)}`}
                </Badge>
              )}
              {!showVersions && obj.VersionID && bucketInfo?.VersioningEnabled && (
                <span className="text-[10.5px] text-muted-foreground font-mono" title={`Version ID: ${obj.VersionID}`}>
                  v: {obj.VersionID.slice(0, 8)}...
                </span>
              )}
              {isPublicObj && (
                <Badge variant="outline" className={TONAL_CHIP.public}>
                  Public
                </Badge>
              )}
              {obj.LockMode && (
                <Badge variant="outline" className={TONAL_CHIP.locked}>
                  <Lock className="w-3 h-3" />
                  {obj.LockMode}
                </Badge>
              )}
            </div>
          </div>
        </div>
      </TableCell>
      <TableCell className="text-right text-xs font-mono text-muted-foreground hidden md:table-cell tabular-nums">
        {formatSize(obj.Size)}
      </TableCell>
      <TableCell className="text-xs text-muted-foreground hidden lg:table-cell tabular-nums">
        {formatDate(obj.ModTime || obj.LastModified)}
      </TableCell>
      <TableCell className="text-right">
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="ghost" size="icon" aria-label={`Actions for ${name}`} className="h-8 w-8 rounded-full">
              <MoreHorizontal className="w-4 h-4" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="w-48">
            {!isDir && isPreviewable(obj.Key) && <DropdownMenuItem onClick={() => onPreview(obj)}>Preview</DropdownMenuItem>}
            <DropdownMenuItem onClick={() => onDownload(obj.Key, obj.VersionID)}>
              <Download className="w-4 h-4 mr-2" /> Download
            </DropdownMenuItem>
            {!isDir && (
              <DropdownMenuItem onClick={() => onShare(obj)}>
                <Share2 className="w-4 h-4 mr-2" /> Share / Presign
              </DropdownMenuItem>
            )}
            {!isDir && onShareToGDrive && (
              <DropdownMenuItem onClick={() => onShareToGDrive(obj.Key)}>
                <UploadCloud className="w-4 h-4 mr-2" /> Share to gDrive
              </DropdownMenuItem>
            )}
            <DropdownMenuItem onClick={() => onTogglePublic(obj.Key)}>
              {isPublicObj ? 'Make Private' : 'Make Public'}
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem onClick={() => onTags(obj)}>
              <Tag className="w-4 h-4 mr-2" /> Tags
            </DropdownMenuItem>
            {bucketInfo?.ObjectLockEnabled && (
              <DropdownMenuItem onClick={() => onLock(obj)}>
                <Lock className="w-4 h-4 mr-2" /> Object Lock
              </DropdownMenuItem>
            )}
            {bucketInfo?.VersioningEnabled && (
              <DropdownMenuItem onClick={() => onVersionExplorer(obj)}>
                <Clock className="w-4 h-4 mr-2" /> Version History
              </DropdownMenuItem>
            )}
            <DropdownMenuSeparator />
            <DropdownMenuItem onClick={() => onDelete(obj.Key, obj.VersionID)} className="text-destructive focus:text-destructive">
              <Trash2 className="w-4 h-4 mr-2" /> Delete
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </TableCell>
    </TableRow>
  )
}
