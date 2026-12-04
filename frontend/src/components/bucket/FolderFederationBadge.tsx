import { ArrowSwapHorizontal, ArrowRight2, Driver2, FolderConnection } from '#/lib/iconsax-adapter'
import { Badge } from '../ui/badge'
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '../ui/tooltip'
import type { CrossServerShare } from '../federation/federationTypes'
import type { GDriveBucketShare } from '../gdrive/gdriveTypes'
import type { InboundFederationBinding } from './federationBadgeTypes'
import { GDriveFolderBadge } from './GDriveSyncBadge'
import { InboundFolderBadge } from './InboundFederationBadge'

export function FolderFederationBadge({
  currentBucket,
  folderPrefix,
  shares = [],
  inboundShares = [],
  gdriveShares = [],
  onDismissInbound,
}: {
  currentBucket: string
  folderPrefix: string
  shares?: CrossServerShare[]
  inboundShares?: InboundFederationBinding[]
  gdriveShares?: GDriveBucketShare[]
  onDismissInbound?: (id: number) => void
}) {
  const cleanFolder = folderPrefix.replace(/\/$/, '')
  const matching = shares.find((s) => {
    if (s.source_bucket !== currentBucket || !s.enabled) return false
    const sPrefix = (s.source_prefix || '').replace(/\/$/, '')
    if (!sPrefix) return false
    return sPrefix === cleanFolder || cleanFolder.startsWith(sPrefix)
  })

  const inboundBadge = (
    <>
      <GDriveFolderBadge
        currentBucket={currentBucket}
        folderPrefix={folderPrefix}
        gdriveShares={gdriveShares}
      />
      <InboundFolderBadge
        currentBucket={currentBucket}
        folderPrefix={folderPrefix}
        shares={shares}
        inboundShares={inboundShares}
        onDismissInbound={onDismissInbound}
      />
    </>
  )

  if (!matching) return inboundBadge

  const isTwoWay = matching.sync_mode === 'two_way'

  return (
    <div className="inline-flex items-center gap-1.5 shrink-0">
      <TooltipProvider delayDuration={150}>
        <Tooltip>
          <TooltipTrigger asChild>
            <Badge
              variant="outline"
              className={`text-[10px] h-5 px-2 py-0 gap-1.5 font-medium cursor-default shrink-0 outline-none select-none rounded-full transition-colors ${
                isTwoWay
                  ? 'bg-[#4FB8B2]/10 text-[#173A40] dark:text-[#4FB8B2] border-[#4FB8B2]/35 hover:bg-[#4FB8B2]/15'
                  : 'bg-sky-500/10 text-sky-600 dark:text-sky-400 border-sky-500/30 hover:bg-sky-500/15'
              }`}
              onClick={(e) => e.stopPropagation()}
            >
              {isTwoWay ? (
                <ArrowSwapHorizontal size={12} variant="Linear" color="currentColor" className="shrink-0" />
              ) : (
                <FolderConnection size={12} variant="Linear" color="currentColor" className="shrink-0" />
              )}
              <span>
                {isTwoWay
                  ? `2-Way: ${matching.remote_server_name || 'Peer'}`
                  : `Sync: ${matching.remote_server_name || 'Peer'}`}
              </span>
            </Badge>
          </TooltipTrigger>
          <TooltipContent
            side="top"
            sideOffset={6}
            className="p-3 bg-zinc-950 border border-border text-foreground shadow-xl rounded-xl min-w-[270px] max-w-sm space-y-2.5 pointer-events-none select-none"
          >
            <div className="flex items-center justify-between gap-3 border-b border-border/40 pb-2">
              <div className="flex items-center gap-1.5 font-semibold text-[11px] text-foreground">
                <span className={`w-1.5 h-1.5 rounded-full ${isTwoWay ? 'bg-[#4FB8B2]' : 'bg-sky-400'}`} />
                <span>{isTwoWay ? 'Bidirectional Sync' : 'Replication Pipeline'}</span>
              </div>
              <span
                className={`text-[10px] font-medium px-1.5 py-0.5 rounded-md border ${
                  isTwoWay
                    ? 'border-[#4FB8B2]/30 bg-[#4FB8B2]/10 text-[#4FB8B2]'
                    : 'border-sky-500/30 bg-sky-500/10 text-sky-400'
                }`}
              >
                {isTwoWay ? 'Continuous 2-Way' : '1-Way Outbound'}
              </span>
            </div>

            <div className="flex items-center justify-between gap-2 p-2 rounded-lg bg-muted/40 border border-border/50 text-[10.5px] font-mono">
              <div className="flex items-center gap-1.5 min-w-0">
                <FolderConnection size={12} variant="Linear" color="currentColor" className="text-sky-400 shrink-0" />
                <span className="text-foreground font-semibold truncate max-w-[90px]" title={folderPrefix}>
                  {folderPrefix}
                </span>
              </div>

              <div className="shrink-0 text-muted-foreground/60 px-1">
                {isTwoWay ? (
                  <ArrowSwapHorizontal size={12} variant="Linear" className="text-[#4FB8B2]" />
                ) : (
                  <ArrowRight2 size={12} variant="Linear" className="text-sky-400" />
                )}
              </div>

              <div className="flex items-center gap-1.5 min-w-0 justify-end text-right">
                <Driver2 size={12} variant="Linear" className="text-sky-400 shrink-0" />
                <span
                  className="text-muted-foreground truncate max-w-[120px]"
                  title={`${matching.remote_server_name || 'Remote'}: ${matching.target_bucket}/${matching.target_prefix || ''}`}
                >
                  <span className="text-foreground font-medium">{matching.remote_server_name || 'Remote'}</span>
                  <span className="opacity-60">:</span>
                  <span className="text-sky-400/90">
                    {matching.target_bucket}/{matching.target_prefix || ''}
                  </span>
                </span>
              </div>
            </div>

            <div className="flex items-center justify-between text-[10px] text-muted-foreground">
              <span>Target Cluster</span>
              <span className="font-mono text-foreground/80">
                {matching.remote_server_name || 'Remote'} ({matching.target_bucket})
              </span>
            </div>
          </TooltipContent>
        </Tooltip>
      </TooltipProvider>
      {inboundBadge}
    </div>
  )
}
