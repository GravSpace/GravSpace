import {
  RefreshCw,
  Database,
  Lock,
  MoreHorizontal,
  Trash2,
  ShieldCheck,
  ShieldOff,
  UploadCloud,
} from 'lucide-react'
import { Button } from '../ui/button'
import { Badge } from '../ui/badge'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '../ui/dropdown-menu'
import { BucketFederationBadge } from './FederationBadge'
import { TONAL_CHIP } from './bucketBadgeStyles'
import type { CrossServerShare } from '../federation/federationTypes'
import type { GDriveBucketShare } from '../gdrive/gdriveTypes'
import type { InboundFederationBinding } from './federationBadgeTypes'
import type { BucketInfo } from './useBucketsList'
import { formatBytes } from '../../lib/utils'

interface BucketCardRowProps {
  bucket: string
  info?: BucketInfo
  isPublicBucket: boolean
  shares: CrossServerShare[]
  inboundShares: InboundFederationBinding[]
  gdriveShares: GDriveBucketShare[]
  onDismissInbound: (id: number) => void
  onOpen: (bucket: string) => void
  onSync: (bucket: string) => void
  onShareGDrive: (bucket: string) => void
  onTogglePublic: (bucket: string) => void
  onDelete: (bucket: string) => void
}

export function BucketCardRow({
  bucket,
  info,
  isPublicBucket,
  shares,
  inboundShares,
  gdriveShares,
  onDismissInbound,
  onOpen,
  onSync,
  onShareGDrive,
  onTogglePublic,
  onDelete,
}: BucketCardRowProps) {
  const quotaPct =
    info?.QuotaBytes && info.QuotaBytes > 0 && info.CurrentSize !== undefined
      ? Math.min(100, Math.round((info.CurrentSize / info.QuotaBytes) * 100))
      : 0

  return (
    <div
      className="group rounded-2xl border border-border/80 bg-card hover:bg-accent/35 hover:border-[#4FB8B2]/45 transition-all cursor-pointer"
      onClick={() => onOpen(bucket)}
    >
      <div className="flex items-center justify-between gap-3 px-4 sm:px-5 py-4">
        <div className="flex items-center gap-3.5 min-w-0 flex-1">
          <div className="h-11 w-11 rounded-2xl bg-[#4FB8B2]/12 text-[#17595d] dark:bg-[#4FB8B2]/16 dark:text-[#60d7cf] flex items-center justify-center shrink-0 transition-colors group-hover:bg-[#4FB8B2]/18">
            <Database className="w-5 h-5" />
          </div>
          <div className="flex flex-col min-w-0 gap-1">
            <div className="flex items-center flex-wrap gap-1.5">
              <span className="font-semibold text-[14.5px] leading-tight truncate tracking-tight text-foreground" title={bucket}>
                {bucket}
              </span>
              <Badge variant="outline" className={isPublicBucket ? TONAL_CHIP.public : TONAL_CHIP.private}>
                {isPublicBucket ? 'Public' : 'Private'}
              </Badge>
              {info?.VersioningEnabled && (
                <Badge variant="outline" className={TONAL_CHIP.versioned}>
                  Versioned
                </Badge>
              )}
              {info?.ObjectLockEnabled && (
                <Badge variant="outline" className={TONAL_CHIP.locked}>
                  <Lock className="w-3 h-3" /> Locked
                </Badge>
              )}
              <BucketFederationBadge
                bucket={bucket}
                shares={shares}
                inboundShares={inboundShares}
                gdriveShares={gdriveShares}
                onDismissInbound={onDismissInbound}
              />
            </div>
            <div className="flex items-center flex-wrap gap-2 text-xs text-muted-foreground">
              <span>Standard Storage</span>
              {info?.CurrentSize !== undefined && (
                <>
                  <span aria-hidden="true" className="opacity-40">·</span>
                  <span className="font-mono tabular-nums">{formatBytes(info.CurrentSize)}</span>
                </>
              )}
            </div>
            {!!(info?.QuotaBytes && info.QuotaBytes > 0) && (
              <div className="mt-1 flex items-center gap-2.5">
                <div className="w-28 h-1.5 bg-muted rounded-full overflow-hidden">
                  <div
                    className={`h-full rounded-full transition-[width] ${
                      quotaPct >= 90 ? 'bg-rose-500' : quotaPct >= 75 ? 'bg-amber-500' : 'bg-[#4FB8B2]'
                    }`}
                    style={{ width: `${quotaPct}%` }}
                  />
                </div>
                <span className="text-[11px] text-muted-foreground font-mono tabular-nums">
                  {quotaPct}% of {formatBytes(info.QuotaBytes)}
                </span>
              </div>
            )}
          </div>
        </div>

        <div className="flex items-center gap-2" onClick={(e) => e.stopPropagation()}>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button
                variant="ghost"
                size="icon"
                aria-label={`Actions for bucket ${bucket}`}
                className="h-9 w-9 rounded-full sm:opacity-0 sm:group-hover:opacity-100 focus-visible:opacity-100 transition-opacity"
              >
                <MoreHorizontal className="w-4 h-4" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-48">
              <DropdownMenuItem onClick={() => onOpen(bucket)}>
                <Database className="w-4 h-4 mr-2" /> Browse Objects
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => onSync(bucket)}>
                <RefreshCw className="w-4 h-4 mr-2" /> Sync Filesystem
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => onShareGDrive(bucket)}>
                <UploadCloud className="w-4 h-4 mr-2" /> Share to gDrive
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem onClick={() => onTogglePublic(bucket)}>
                {isPublicBucket ? (
                  <ShieldOff className="w-4 h-4 mr-2" />
                ) : (
                  <ShieldCheck className="w-4 h-4 mr-2" />
                )}
                {isPublicBucket ? 'Make Private' : 'Make Public'}
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem
                onClick={() => onDelete(bucket)}
                className="text-destructive focus:text-destructive"
              >
                <Trash2 className="w-4 h-4 mr-2" /> Delete Bucket
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>
    </div>
  )
}
