import { Switch, SwitchThumb } from '@ui-sdk/react/switch'
import { ArrowRight, Play, Plus, RefreshCw, Trash2 } from 'lucide-react'
import { Badge } from '../ui/badge'
import { Button } from '../ui/button'
import { formatBytes, type GDriveBucketShare, type GDriveQueueItem } from './gdriveTypes'

interface Props {
  shares: GDriveBucketShare[]
  queue: GDriveQueueItem[]
  rootFolderName: string
  onOpenNewShare: () => void
  onToggleShare: (id: number, enabled: boolean) => void
  onReconcileShare: (id: number) => void
  onDeleteShare: (id: number) => void
  onRetryQueue: () => void
  onClearCompleted: () => void
}

export function GDriveSharesTable({
  shares,
  queue,
  rootFolderName,
  onOpenNewShare,
  onToggleShare,
  onReconcileShare,
  onDeleteShare,
  onRetryQueue,
  onClearCompleted,
}: Props) {
  return (
    <div className="space-y-4">
      <section className="rounded-xl border bg-card overflow-hidden" aria-label="Bucket to gDrive sync rules">
        <div className="px-4 py-3 border-b bg-muted/20 flex items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-semibold">Bucket to gDrive Share Rules</h3>
            <p className="text-xs text-muted-foreground">
              Automatically mirror new bucket uploads or sync folders into /{rootFolderName || 'gDrive'}.
            </p>
          </div>
          <Button type="button" size="sm" className="h-8 text-xs gap-1.5" onClick={onOpenNewShare}>
            <Plus className="w-3.5 h-3.5" />
            Share Bucket
          </Button>
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b bg-muted/15 text-left text-muted-foreground">
                <th className="py-2.5 px-4 font-medium">Rule</th>
                <th className="py-2.5 px-4 font-medium">Mapping</th>
                <th className="py-2.5 px-4 font-medium">Routing</th>
                <th className="py-2.5 px-4 font-medium">Status</th>
                <th className="py-2.5 px-4 font-medium text-center">Active</th>
                <th className="py-2.5 px-4 font-medium text-right">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y">
              {shares.length === 0 ? (
                <tr>
                  <td colSpan={6} className="py-8 text-center text-muted-foreground">
                    No bucket-to-gDrive share rules yet. Click "Share Bucket" or share directly from Buckets.
                  </td>
                </tr>
              ) : (
                shares.map((s) => (
                  <tr key={s.id} className="hover:bg-muted/25">
                    <td className="py-2.5 px-4 font-medium">
                      <div>{s.name}</div>
                      {s.propagate_delete && (
                        <span className="text-[11px] text-amber-600 dark:text-amber-400">
                          Mirrors deletes
                        </span>
                      )}
                    </td>
                    <td className="py-2.5 px-4 font-mono">
                      <span className="inline-flex items-center gap-1.5 flex-wrap">
                        <span>
                          {s.source_bucket}
                          {s.source_prefix ? `/${s.source_prefix}` : ''}
                        </span>
                        <ArrowRight className="w-3 h-3 text-muted-foreground" />
                        <span className="text-foreground font-semibold">
                          /{rootFolderName}/{s.target_subdir}
                        </span>
                      </span>
                    </td>
                    <td className="py-2.5 px-4 text-muted-foreground">
                      {s.routing_override ? s.routing_override.replace('_', ' ') : 'Pool default'}
                    </td>
                    <td className="py-2.5 px-4">
                      <Badge variant="outline" className="text-[11px]">
                        {s.status}
                      </Badge>
                    </td>
                    <td className="py-2.5 px-4 text-center">
                      <Switch
                        checked={s.enabled}
                        aria-label={`Toggle ${s.name}`}
                        onCheckedChange={(checked) => onToggleShare(s.id, checked)}
                        className="[--ui-primary:#10b981] [--ui-primary-foreground:#ffffff] [--ui-muted:var(--muted)]"
                      >
                        <SwitchThumb />
                      </Switch>
                    </td>
                    <td className="py-2.5 px-4 text-right">
                      <div className="inline-flex items-center gap-1">
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          className="h-7 px-2 text-xs gap-1"
                          onClick={() => onReconcileShare(s.id)}
                        >
                          <Play className="w-3 h-3" /> Sync Now
                        </Button>
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon"
                          className="h-7 w-7 text-muted-foreground hover:text-destructive"
                          aria-label={`Delete rule ${s.name}`}
                          onClick={() => onDeleteShare(s.id)}
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </Button>
                      </div>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </section>

      <section className="rounded-xl border bg-card overflow-hidden" aria-label="gDrive transfer queue">
        <div className="px-4 py-3 border-b bg-muted/20 flex items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-semibold">Transfer Outbox Queue</h3>
            <p className="text-xs text-muted-foreground">
              Recent objects queued from buckets to Google Drive ({queue.length} entries).
            </p>
          </div>
          <div className="flex items-center gap-2">
            <Button type="button" variant="outline" size="sm" className="h-7 text-xs gap-1" onClick={onRetryQueue}>
              <RefreshCw className="w-3 h-3" /> Retry Failed
            </Button>
            <Button type="button" variant="ghost" size="sm" className="h-7 text-xs" onClick={onClearCompleted}>
              Clear Completed
            </Button>
          </div>
        </div>

        <div className="overflow-x-auto max-h-64">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b bg-muted/15 text-left text-muted-foreground">
                <th className="py-2 px-4 font-medium">Object</th>
                <th className="py-2 px-4 font-medium">Destination</th>
                <th className="py-2 px-4 font-medium text-right">Size</th>
                <th className="py-2 px-4 font-medium">Status</th>
              </tr>
            </thead>
            <tbody className="divide-y">
              {queue.length === 0 ? (
                <tr>
                  <td colSpan={4} className="py-6 text-center text-muted-foreground">
                    Transfer queue is idle.
                  </td>
                </tr>
              ) : (
                queue.slice(0, 25).map((q) => (
                  <tr key={q.id}>
                    <td className="py-2 px-4 font-mono truncate max-w-60">
                      {q.source_bucket}/{q.source_key}
                    </td>
                    <td className="py-2 px-4 font-mono text-muted-foreground truncate max-w-60">
                      /{rootFolderName}/{q.target_subdir ? `${q.target_subdir}/` : ''}
                      {q.target_name}
                    </td>
                    <td className="py-2 px-4 text-right font-mono tabular-nums">
                      {formatBytes(q.size_bytes)}
                    </td>
                    <td className="py-2 px-4">
                      <Badge
                        variant="outline"
                        className={
                          q.status === 'completed'
                            ? 'border-emerald-500/30 text-emerald-600 dark:text-emerald-400 text-[11px]'
                            : q.status === 'failed'
                            ? 'border-rose-500/30 text-rose-600 dark:text-rose-400 text-[11px]'
                            : 'text-[11px]'
                        }
                        title={q.last_error || undefined}
                      >
                        {q.status}
                      </Badge>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  )
}
