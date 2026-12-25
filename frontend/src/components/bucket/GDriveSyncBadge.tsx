import { UploadCloud } from 'lucide-react'
import type { GDriveBucketShare } from '../gdrive/gdriveTypes'
import { Badge } from '../ui/badge'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '../ui/tooltip'
import { BADGE_TOOLTIP_PANEL, TONAL_CHIP } from './bucketBadgeStyles'

function renderTooltipList(rules: GDriveBucketShare[]) {
  return (
    <TooltipContent side="top" sideOffset={6} className={BADGE_TOOLTIP_PANEL}>
      <div className="flex items-center justify-between border-b border-border/40 pb-2">
        <div className="flex items-center gap-1.5 font-semibold text-[11px] text-emerald-400">
          <UploadCloud className="w-3.5 h-3.5" />
          <span>Google Drive Pool Sync</span>
        </div>
        <span className="text-[9.5px] font-medium px-1.5 py-0.5 rounded border border-emerald-500/30 bg-emerald-500/10 text-emerald-400">
          Auto Push
        </span>
      </div>
      <div className="space-y-1.5">
        {rules.map((r) => (
          <div
            key={r.id}
            className="flex items-center justify-between gap-2 p-1.5 rounded-lg bg-muted/40 border border-border/50 text-[10.5px] font-mono"
          >
            <span className="text-foreground truncate max-w-[110px]">
              {r.source_prefix ? `/${r.source_prefix}` : '/* (Bucket)'}
            </span>
            <span className="text-emerald-400 truncate max-w-[125px]">
              /gDrive/{r.target_subdir || r.source_bucket}
            </span>
          </div>
        ))}
      </div>
    </TooltipContent>
  )
}

export function GDriveBucketBadge({
  bucket,
  gdriveShares = [],
}: {
  bucket: string
  gdriveShares?: GDriveBucketShare[]
}) {
  const matching = gdriveShares.filter((s) => s.enabled && s.source_bucket === bucket)
  if (matching.length === 0) return null

  const label =
    matching.length === 1
      ? `gDrive: /${matching[0].target_subdir || bucket}`
      : `gDrive (${matching.length})`

  return (
    <TooltipProvider delayDuration={150}>
      <Tooltip>
        <TooltipTrigger asChild>
          <Badge
            variant="outline"
            onClick={(e) => e.stopPropagation()}
            className={TONAL_CHIP.gdrive}
          >
            <UploadCloud className="w-3 h-3 shrink-0" />
            <span className="truncate max-w-[140px]">{label}</span>
          </Badge>
        </TooltipTrigger>
        {renderTooltipList(matching)}
      </Tooltip>
    </TooltipProvider>
  )
}

export function GDriveFolderBadge({
  currentBucket,
  folderPrefix,
  gdriveShares = [],
}: {
  currentBucket: string
  folderPrefix: string
  gdriveShares?: GDriveBucketShare[]
}) {
  const cleanFolder = folderPrefix.replace(/^\/+|\/+$/g, '')
  if (!cleanFolder) return null

  const matching = gdriveShares.filter((s) => {
    if (!s.enabled || s.source_bucket !== currentBucket) return false
    const sPrefix = (s.source_prefix || '').replace(/^\/+|\/+$/g, '')
    if (!sPrefix) return false
    return sPrefix === cleanFolder || cleanFolder.startsWith(`${sPrefix}/`)
  })
  if (matching.length === 0) return null

  const target = matching[0].target_subdir || currentBucket
  return (
    <TooltipProvider delayDuration={150}>
      <Tooltip>
        <TooltipTrigger asChild>
          <Badge
            variant="outline"
            onClick={(e) => e.stopPropagation()}
            className={TONAL_CHIP.gdrive}
          >
            <UploadCloud className="w-3 h-3 shrink-0" />
            <span className="truncate max-w-[150px]">gDrive: /{target}</span>
          </Badge>
        </TooltipTrigger>
        {renderTooltipList(matching)}
      </Tooltip>
    </TooltipProvider>
  )
}
