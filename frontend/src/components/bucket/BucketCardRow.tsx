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
      className="group rounded-xl border border-border bg-card shadow-2xs hover:border-primary/40 transition-colors cursor-pointer"
      onClick={() => onOpen(bucket)}
    >
      <div className="flex items-center justify-between px-4 sm:px-5 py-3.5">
        <div className="flex items-center gap-3.5 min-w-0 flex-1">
          <div className="h-10 w-10 rounded-lg bg-muted/60 border border-border flex items-center justify-center shrink-0 group-hover:border-primary/40 transition-colors">
            <Database className="w-4.5 h-4.5 text-[#4FB8B2]" />
          </div>
          <div className="flex flex-col min-w-0">
            <div className="flex items-center flex-wrap gap-2">
              <span className="font-semibold text-sm truncate tracking-tight" title={bucket}>
                {bucket}
              </span>
              <Badge
                variant={isPublicBucket ? 'default' : 'outline'}
                className={`text-[10px] h-4.5 py-0 px-1.5 font-medium shrink-0 ${
                  isPublicBucket
                    ? 'bg-emerald-600 hover:bg-emerald-600 text-white'
                    : 'border-border text-muted-foreground'
                }`}
              >
                {isPublicBucket ? 'Public' : 'Private'}
              </Badge>
              {info?.VersioningEnabled && (
                <Badge
                  variant="outline"
                  className="text-[10px] h-4.5 py-0 px-1.5 font-medium border-[#4FB8B2]/40 text-[#4FB8B2] shrink-0"
                >
                  Versioned
                </Badge>
              )}
              {info?.ObjectLockEnabled && (
                <Badge
                  variant="outline"
                  className="text-[10px] h-4.5 py-0 px-1.5 font-medium border-amber-500/40 text-amber-500 shrink-0"
                >
                  <Lock className="w-2.5 h-2.5 mr-0.5" /> Locked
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
            <div className="flex items-center gap-3 mt-0.5">
              <span className="text-[11px] text-muted-foreground">Standard Storage</span>
              {info?.CurrentSize !== undefined && (
                <span className="text-[11px] text-muted-foreground font-mono tabular-nums">
                  {formatBytes(info.CurrentSize)}
                </span>
              )}
            </div>
            {!!(info?.QuotaBytes && info.QuotaBytes > 0) && (
              <div className="mt-1.5 flex items-center gap-2">
                <div className="w-24 h-1 bg-muted rounded-full overflow-hidden">
                  <div
                    className={`h-full transition-[width] ${
                      quotaPct >= 90 ? 'bg-rose-500' : quotaPct >= 75 ? 'bg-amber-500' : 'bg-emerald-500'
                    }`}
                    style={{ width: `${quotaPct}%` }}
                  />
                </div>
                <span className="text-[10px] text-muted-foreground font-mono tabular-nums">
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
                className="h-8 w-8 sm:opacity-0 sm:group-hover:opacity-100 focus-visible:opacity-100 transition-opacity"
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
