import { ArrowSwapHorizontal, Transmit, ArrowRight2, FolderConnection } from '#/lib/iconsax-adapter'
import { Badge } from '../ui/badge'
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '../ui/tooltip'
import type { CrossServerShare } from '../federation/federationTypes'
import type { GDriveBucketShare } from '../gdrive/gdriveTypes'
import type { InboundFederationBinding } from './federationBadgeTypes'
import { GDriveBucketBadge } from './GDriveSyncBadge'
import { InboundBucketBadge, InboundHeaderBadge } from './InboundFederationBadge'
export { FolderFederationBadge } from './FolderFederationBadge'

export function BucketFederationBadge({
  bucket,
  shares = [],
  inboundShares = [],
  gdriveShares = [],
  onDismissInbound,
}: {
  bucket: string
  shares?: CrossServerShare[]
  inboundShares?: InboundFederationBinding[]
  gdriveShares?: GDriveBucketShare[]
  onDismissInbound?: (id: number) => void
}) {
  const enabledShares = shares.filter((s) => s.enabled)
  const twoWay = enabledShares.filter((s) => s.source_bucket === bucket && s.sync_mode === 'two_way')
  const outboundOneWay = enabledShares.filter((s) => s.source_bucket === bucket && s.sync_mode !== 'two_way')

  const inboundBadge = (
    <>
      <GDriveBucketBadge bucket={bucket} gdriveShares={gdriveShares} />
      <InboundBucketBadge
        bucket={bucket}
        shares={shares}
        inboundShares={inboundShares}
        onDismissInbound={onDismissInbound}
      />
    </>
  )

  if (twoWay.length === 0 && outboundOneWay.length === 0) return inboundBadge

  if (twoWay.length > 0) {
    return (
      <div className="inline-flex items-center gap-1.5 shrink-0">
        <TooltipProvider delayDuration={150}>
          <Tooltip>
            <TooltipTrigger asChild>
              <Badge
                variant="outline"
                onClick={(e) => e.stopPropagation()}
                className="text-[10px] h-4.5 py-0 px-2 rounded-full font-medium border-[#4FB8B2]/35 text-[#173A40] dark:text-[#4FB8B2] bg-[#4FB8B2]/10 shrink-0 gap-1.5 flex items-center cursor-default outline-none select-none hover:bg-[#4FB8B2]/15 transition-colors"
              >
                <ArrowSwapHorizontal size={12} variant="Linear" color="currentColor" className="shrink-0" />
                <span>2-Way Sync</span>
              </Badge>
            </TooltipTrigger>
            <TooltipContent
              side="top"
              sideOffset={6}
              className="p-3 bg-zinc-950 border border-border shadow-xl rounded-xl min-w-[270px] max-w-sm space-y-2 select-none"
            >
              <div className="flex items-center justify-between border-b border-border/40 pb-2">
                <div className="flex items-center gap-1.5 font-semibold text-[11px] text-foreground">
                  <span className="w-1.5 h-1.5 rounded-full bg-[#4FB8B2]" />
                  <span>Bidirectional Cluster Sync</span>
                </div>
                <span className="text-[10px] font-medium px-1.5 py-0.5 rounded border border-[#4FB8B2]/30 bg-[#4FB8B2]/10 text-[#4FB8B2]">
                  Continuous
                </span>
              </div>
              <div className="space-y-1.5">
                {twoWay.map((s) => {
                  const partnerBucket = s.source_bucket === bucket ? s.target_bucket : s.source_bucket
                  return (
                    <div
                      key={s.id}
                      className="flex items-center justify-between gap-2 p-1.5 rounded-lg bg-muted/40 border border-border/50 text-[10.5px] font-mono"
                    >
                      <span className="text-foreground font-semibold truncate max-w-[120px]">
                        {s.remote_server_name || 'Remote Peer'}
                      </span>
                      <span className="text-muted-foreground text-[10px]">({partnerBucket})</span>
                    </div>
                  )
                })}
              </div>
              <p className="text-[10px] text-muted-foreground pt-0.5">
                Real-time two-way synchronization active with connected clusters.
              </p>
            </TooltipContent>
          </Tooltip>
        </TooltipProvider>
        {inboundBadge}
      </div>
    )
  }

  const isFullBucket = outboundOneWay.some((s) => !s.source_prefix || s.source_prefix === '/')

  return (
    <div className="inline-flex items-center gap-1.5 shrink-0">
      <TooltipProvider delayDuration={150}>
        <Tooltip>
          <TooltipTrigger asChild>
            {isFullBucket ? (
              <Badge
                variant="outline"
                onClick={(e) => e.stopPropagation()}
                className="text-[10px] h-4.5 py-0 px-2 rounded-full font-medium border-sky-500/30 text-sky-600 dark:text-sky-400 bg-sky-500/10 shrink-0 gap-1.5 flex items-center cursor-default outline-none select-none hover:bg-sky-500/15 transition-colors"
              >
                <Transmit size={12} variant="Linear" color="currentColor" className="shrink-0" />
                <span>1-Way Outbound</span>
              </Badge>
            ) : (
              <Badge
                variant="outline"
                onClick={(e) => e.stopPropagation()}
                className="text-[10px] h-4.5 py-0 px-2 rounded-full font-medium border-[#4FB8B2]/35 text-[#173A40] dark:text-[#4FB8B2] bg-[#4FB8B2]/10 shrink-0 gap-1.5 flex items-center cursor-default outline-none select-none hover:bg-[#4FB8B2]/15 transition-colors"
              >
                <FolderConnection size={12} variant="Linear" color="currentColor" className="shrink-0" />
                <span>
                  {outboundOneWay.length} {outboundOneWay.length === 1 ? 'Prefix' : 'Prefixes'}
                </span>
              </Badge>
            )}
          </TooltipTrigger>
          <TooltipContent
            side="top"
            sideOffset={6}
            className="p-3 bg-zinc-950 border border-border shadow-xl rounded-xl min-w-[280px] max-w-sm space-y-2 select-none"
          >
            <div className="flex items-center justify-between border-b border-border/40 pb-2">
              <div className="flex items-center gap-1.5 font-semibold text-[11px] text-foreground">
                <span className="w-1.5 h-1.5 rounded-full bg-sky-400" />
                <span>{isFullBucket ? 'Outbound Mirror Rule' : 'Replication Prefix Rules'}</span>
              </div>
              <span className="text-[10px] font-medium px-1.5 py-0.5 rounded border border-sky-500/30 bg-sky-500/10 text-sky-400">
                1-Way Push
              </span>
            </div>
            <div className="space-y-1.5">
              {outboundOneWay.map((s) => (
                <div
                  key={s.id}
                  className="flex items-center justify-between gap-2 p-1.5 rounded-lg bg-muted/40 border border-border/50 text-[10.5px] font-mono"
                >
                  <span className="text-foreground font-semibold truncate max-w-[100px]">
                    {s.source_prefix || '/'}
                  </span>
                  <ArrowRight2 size={12} variant="Linear" className="text-sky-400 shrink-0" />
                  <span className="text-muted-foreground truncate max-w-[130px] text-right">
                    {s.remote_server_name || 'Remote'}:{' '}
                    <span className="text-sky-400">{s.target_bucket}</span>
                  </span>
                </div>
              ))}
            </div>
          </TooltipContent>
        </Tooltip>
      </TooltipProvider>
      {inboundBadge}
    </div>
  )
}

export function BucketHeaderFederationBadge({
  bucketName,
  shares = [],
  inboundShares = [],
  gdriveShares = [],
  onDismissInbound,
}: {
  bucketName: string
  shares?: CrossServerShare[]
  inboundShares?: InboundFederationBinding[]
  gdriveShares?: GDriveBucketShare[]
  onDismissInbound?: (id: number) => void
}) {
  const enabledShares = shares.filter((s) => s.enabled)
  const inboundBadge = (
    <>
      <GDriveBucketBadge bucket={bucketName} gdriveShares={gdriveShares} />
      <InboundHeaderBadge
        bucketName={bucketName}
        shares={shares}
        inboundShares={inboundShares}
        onDismissInbound={onDismissInbound}
      />
    </>
  )

  const twoWay = enabledShares.find((s) => s.source_bucket === bucketName && s.sync_mode === 'two_way')
  if (twoWay) {
    return (
      <div className="inline-flex items-center gap-1.5 shrink-0">
        <TooltipProvider delayDuration={150}>
          <Tooltip>
            <TooltipTrigger asChild>
              <Badge
                variant="outline"
                className="text-[10px] h-5 py-0 px-2.5 rounded-full font-medium border-[#4FB8B2]/35 text-[#173A40] dark:text-[#4FB8B2] bg-[#4FB8B2]/10 gap-1.5 flex items-center cursor-default shrink-0 outline-none select-none hover:bg-[#4FB8B2]/15 transition-colors"
              >
                <ArrowSwapHorizontal size={12} variant="Linear" color="currentColor" className="shrink-0" />
                <span>2-Way Sync</span>
              </Badge>
            </TooltipTrigger>
            <TooltipContent
              side="bottom"
              sideOffset={6}
              className="p-3 bg-zinc-950 border border-border shadow-xl rounded-xl min-w-[270px] max-w-sm space-y-1.5 select-none"
            >
              <div className="font-semibold text-[#4FB8B2] text-xs">Two-Way Continuous Sync</div>
              <p className="text-[11px] text-muted-foreground leading-relaxed">
                Bidirectional real-time replication with{' '}
                <span className="text-foreground font-semibold">{twoWay.remote_server_name || 'remote cluster'}</span>.
              </p>
            </TooltipContent>
          </Tooltip>
        </TooltipProvider>
        {inboundBadge}
      </div>
    )
  }

  const matchingOutbound = enabledShares.filter(
    (s) => s.source_bucket === bucketName && s.sync_mode !== 'two_way',
  )
  if (matchingOutbound.length === 0) return inboundBadge

  const isFull = matchingOutbound.some((s) => !s.source_prefix || s.source_prefix === '/')

  return (
    <div className="inline-flex items-center gap-1.5 shrink-0">
      <TooltipProvider delayDuration={150}>
        <Tooltip>
          <TooltipTrigger asChild>
            <Badge
              variant="outline"
              className="text-[10px] h-5 py-0 px-2.5 rounded-full font-medium border-sky-500/30 text-sky-600 dark:text-sky-400 bg-sky-500/10 gap-1.5 flex items-center cursor-default shrink-0 outline-none select-none hover:bg-sky-500/15 transition-colors"
            >
              <Transmit size={12} variant="Linear" color="currentColor" className="shrink-0" />
              <span>{isFull ? '1-Way Outbound' : `${matchingOutbound.length} Shared`}</span>
            </Badge>
          </TooltipTrigger>
          <TooltipContent
            side="bottom"
            sideOffset={6}
            className="p-3 bg-zinc-950 border border-border shadow-xl rounded-xl min-w-[270px] max-w-sm space-y-1.5 select-none"
          >
            <div className="font-semibold text-sky-400 text-xs">Cross-Server Share Active</div>
            <p className="text-[11px] text-muted-foreground leading-relaxed">
              This bucket continuously pushes data to remote GravSpace clusters in real-time.
            </p>
          </TooltipContent>
        </Tooltip>
      </TooltipProvider>
      {inboundBadge}
    </div>
  )
}
