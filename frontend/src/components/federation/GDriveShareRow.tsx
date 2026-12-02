import { Button } from '@ui-sdk/react/button'
import { Switch, SwitchThumb } from '@ui-sdk/react/switch'
import {
  AlertCircle,
  ArrowRight,
  Clock,
  Database,
  Edit2,
  Folder,
  Loader2,
  RotateCw,
  Trash2,
  UploadCloud,
} from 'lucide-react'
import type { GDriveBucketShare } from '../gdrive/gdriveTypes'
import { formatTimeAgo } from './federationTypes'

interface GDriveShareRowProps {
  share: GDriveBucketShare
  rootFolderName: string
  reconcilingId: string | null
  onReconcile: (id: number, name: string) => void
  onEdit: (share: GDriveBucketShare) => void
  onToggle: (id: number, enabled: boolean) => void
  onDelete: (id: number, name: string) => void
}

export function GDriveShareRow({
  share,
  rootFolderName,
  reconcilingId,
  onReconcile,
  onEdit,
  onToggle,
  onDelete,
}: GDriveShareRowProps) {
  const isBusy = reconcilingId === `gdrive-${share.id}`
  const routingLabel =
    share.routing_override === 'round_robin'
      ? 'Round Robin'
      : share.routing_override === 'priority_order'
      ? 'Priority'
      : share.routing_override === 'most_available'
      ? 'Most Free'
      : 'Pool Default'

  return (
    <tr className={`hover:bg-muted/25 transition-colors ${!share.enabled ? 'opacity-65' : ''}`}>
      <td className="px-3.5 py-2.5">
        <div className="flex items-center gap-2.5 min-w-0">
          <div className="w-7 h-7 rounded-lg bg-emerald-500/10 border border-emerald-500/20 flex items-center justify-center text-emerald-500 shrink-0">
            <UploadCloud className="w-3.5 h-3.5" />
          </div>
          <div className="flex flex-col gap-0.5 min-w-0">
            <span className="font-semibold text-foreground text-xs truncate max-w-[180px]" title={share.name}>
              {share.name}
            </span>
            <div className="flex items-center gap-1 flex-wrap">
              <span className="w-fit inline-flex items-center px-1.5 py-0.2 rounded text-[9.5px] font-medium border border-emerald-500/30 bg-emerald-500/10 text-emerald-600 dark:text-emerald-400">
                ↗ gDrive Push
              </span>
              <span className="text-[9.5px] font-mono text-muted-foreground">{routingLabel}</span>
              {share.propagate_delete && (
                <span className="text-[9.5px] font-mono text-amber-500">· Mirror Del</span>
              )}
            </div>
          </div>
        </div>
      </td>

      <td className="px-3.5 py-2.5">
        <div className="flex items-center gap-1.5 text-xs">
          <div className="flex items-center gap-1 px-2 py-1 rounded-md bg-muted/40 border border-border/60">
            <Database className="w-3 h-3 text-primary shrink-0" />
            <span className="font-semibold text-foreground text-[11px]">{share.source_bucket}</span>
            {share.source_prefix ? (
              <span className="inline-flex items-center gap-1 font-mono text-[10px] text-muted-foreground">
                <Folder className="w-2.5 h-2.5 shrink-0" />
                <span className="truncate max-w-[110px]" title={share.source_prefix}>{share.source_prefix}</span>
              </span>
            ) : (
              <span className="text-muted-foreground/50 text-[10px] font-mono">/*</span>
            )}
          </div>

          <ArrowRight className="w-3 h-3 text-muted-foreground/60 shrink-0" />

          <div className="flex items-center gap-1 px-2 py-1 rounded-md bg-emerald-500/5 border border-emerald-500/20">
            <UploadCloud className="w-3 h-3 text-emerald-500 shrink-0" />
            <span className="font-mono text-[11px] font-semibold text-foreground truncate max-w-[180px]" title={`/${rootFolderName}/${share.target_subdir}`}>
              /{rootFolderName}/{share.target_subdir || share.source_bucket}
            </span>
          </div>
        </div>
      </td>

      <td className="px-3.5 py-2.5">
        <Switch
          checked={share.enabled}
          aria-label={`Toggle gDrive share ${share.name}`}
          onCheckedChange={(checked) => onToggle(share.id, checked)}
          className="cursor-pointer"
        >
          <SwitchThumb />
        </Switch>
      </td>

      <td className="px-3.5 py-2.5">
        {!share.enabled ? (
          <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10.5px] font-medium bg-muted text-muted-foreground border border-border/60">
            Paused
          </span>
        ) : share.status === 'in_sync' ? (
          <span className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[10.5px] font-medium bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 border border-emerald-500/20">
            <span className="w-1.5 h-1.5 rounded-full bg-emerald-500" />
            <span>In Sync</span>
          </span>
        ) : share.status === 'syncing' ? (
          <span className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[10.5px] font-medium bg-sky-500/10 text-sky-600 dark:text-sky-400 border border-sky-500/20">
            <Loader2 className="w-3 h-3 animate-spin text-sky-500" />
            <span>Syncing</span>
          </span>
        ) : (
          <span className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[10.5px] font-medium bg-amber-500/10 text-amber-600 dark:text-amber-400 border border-amber-500/20">
            <AlertCircle className="w-3 h-3 text-amber-500" />
            <span>Retrying</span>
          </span>
        )}
      </td>

      <td className="px-3.5 py-2.5">
        <div className="flex items-center gap-1 text-muted-foreground font-mono tabular-nums text-[11px]" title={share.last_synced_at || undefined}>
          <Clock className="w-3 h-3 opacity-60 shrink-0" />
          <span>{formatTimeAgo(share.last_synced_at)}</span>
        </div>
      </td>

      <td className="px-3.5 py-2.5 text-right">
        <div className="flex items-center justify-end gap-1">
          <Button
            aria-label={`Sync gDrive share ${share.name}`}
            onClick={() => onReconcile(share.id, share.name)}
            disabled={isBusy}
            className="h-7 px-2 rounded-md border border-border/70 bg-background/90 hover:bg-emerald-500/10 hover:text-emerald-500 text-[11px] font-medium inline-flex items-center gap-1 transition-colors cursor-pointer disabled:opacity-50"
          >
            <RotateCw className={`w-3 h-3 ${isBusy ? 'animate-spin text-emerald-500' : ''}`} aria-hidden="true" />
            <span>Reconcile</span>
          </Button>
          <Button
            aria-label={`Edit gDrive share ${share.name}`}
            onClick={() => onEdit(share)}
            className="h-7 px-2 rounded-md border border-border/60 bg-background/80 hover:bg-muted text-foreground text-[11px] font-medium inline-flex items-center gap-1 transition-colors cursor-pointer"
          >
            <Edit2 className="w-3 h-3 text-muted-foreground" aria-hidden="true" />
            <span>Edit</span>
          </Button>
          <Button
            aria-label={`Delete gDrive share ${share.name}`}
            onClick={() => onDelete(share.id, share.name)}
            className="h-7 w-7 p-0 rounded-md text-muted-foreground hover:text-rose-500 hover:bg-rose-500/10 inline-flex items-center justify-center transition-colors cursor-pointer"
          >
            <Trash2 className="w-3.5 h-3.5" aria-hidden="true" />
          </Button>
        </div>
      </td>
    </tr>
  )
}
