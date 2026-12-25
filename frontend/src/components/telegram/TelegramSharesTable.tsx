import { Lock, Plus, RefreshCw, RotateCcw, Trash2 } from 'lucide-react'
import { Button } from '../ui/button'
import { Badge } from '../ui/badge'
import { formatTgBytes, type TelegramBucketShare, type TelegramQueueItem } from './telegramTypes'

interface Props {
  shares: TelegramBucketShare[]
  queue: TelegramQueueItem[]
  onNewShare: () => void
  onToggleShare: (id: number, enabled: boolean) => void
  onReconcileShare: (id: number) => void
  onDeleteShare: (id: number) => void
  onRetryQueue: () => void
  onClearCompleted: () => void
}

export function TelegramSharesTable({
  shares, queue, onNewShare, onToggleShare, onReconcileShare, onDeleteShare, onRetryQueue, onClearCompleted,
}: Props) {
  return (
    <div className="space-y-4">
      <div className="rounded-xl border border-border bg-card overflow-x-auto">
        <div className="flex items-center justify-between px-4 py-3 border-b border-border">
          <h3 className="text-xs font-semibold text-foreground">Bucket backup rules ({shares.length})</h3>
          <Button type="button" size="sm" onClick={onNewShare} className="h-7 text-xs gap-1.5">
            <Plus className="w-3.5 h-3.5" /> New rule
          </Button>
        </div>
        <table className="w-full text-xs">
          <thead className="border-b border-border bg-muted/40 text-muted-foreground">
            <tr>
              <th className="text-left font-medium px-4 py-2">Rule</th>
              <th className="text-left font-medium px-3 py-2">Source</th>
              <th className="text-left font-medium px-3 py-2">Security</th>
              <th className="text-left font-medium px-3 py-2">Status</th>
              <th className="text-right font-medium px-4 py-2">Actions</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-border/60">
            {shares.length === 0 ? (
              <tr><td colSpan={5} className="px-4 py-6 text-center text-muted-foreground">No Telegram backup rules configured</td></tr>
            ) : shares.map((s) => (
              <tr key={s.id} className="hover:bg-muted/30">
                <td className="px-4 py-2.5 font-medium text-foreground">{s.name}</td>
                <td className="px-3 py-2.5 font-mono text-muted-foreground">{s.source_bucket}{s.source_prefix ? `/${s.source_prefix}` : ''}</td>
                <td className="px-3 py-2.5">
                  {s.encrypt_enabled ? (
                    <Badge variant="outline" className="text-[10px] gap-1 font-normal"><Lock className="w-2.5 h-2.5" /> Encrypted</Badge>
                  ) : (
                    <span className="text-muted-foreground">Plaintext</span>
                  )}
                </td>
                <td className="px-3 py-2.5">
                  <span className="inline-flex items-center gap-1.5 text-muted-foreground">
                    <span className={`w-1.5 h-1.5 rounded-full ${!s.enabled ? 'bg-muted-foreground/40' : s.status === 'in_sync' ? 'bg-emerald-500' : s.status === 'syncing' ? 'bg-sky-500' : 'bg-amber-500'}`} />
                    {s.enabled ? s.status : 'paused'}
                  </span>
                </td>
                <td className="px-4 py-2.5 text-right">
                  <div className="inline-flex items-center gap-1">
                    <Button type="button" variant="ghost" size="icon" className="h-7 w-7" title="Reconcile" onClick={() => onReconcileShare(s.id)}><RefreshCw className="w-3.5 h-3.5" /></Button>
                    <Button type="button" variant="ghost" size="sm" className="h-7 text-xs px-2" onClick={() => onToggleShare(s.id, !s.enabled)}>{s.enabled ? 'Pause' : 'Enable'}</Button>
                    <Button type="button" variant="ghost" size="icon" className="h-7 w-7 hover:text-rose-500" title="Delete" onClick={() => onDeleteShare(s.id)}><Trash2 className="w-3.5 h-3.5" /></Button>
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      <div className="rounded-xl border border-border bg-card overflow-x-auto">
        <div className="flex items-center justify-between px-4 py-3 border-b border-border gap-2">
          <h3 className="text-xs font-semibold text-foreground">Sync queue ({queue.length})</h3>
          <div className="flex items-center gap-1.5">
            <Button type="button" variant="outline" size="sm" onClick={onRetryQueue} className="h-7 text-xs gap-1">
              <RotateCcw className="w-3 h-3" /> Retry failed
            </Button>
            <Button type="button" variant="ghost" size="sm" onClick={onClearCompleted} className="h-7 text-xs">
              Clear completed
            </Button>
          </div>
        </div>
        <table className="w-full text-xs">
          <thead className="border-b border-border bg-muted/40 text-muted-foreground">
            <tr>
              <th className="text-left font-medium px-4 py-2">Object</th>
              <th className="text-left font-medium px-3 py-2">Progress</th>
              <th className="text-left font-medium px-3 py-2">Status</th>
              <th className="text-right font-medium px-4 py-2">Size</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-border/60">
            {queue.length === 0 ? (
              <tr><td colSpan={4} className="px-4 py-6 text-center text-muted-foreground">Queue is empty</td></tr>
            ) : queue.slice(0, 50).map((q) => (
              <tr key={q.id}>
                <td className="px-4 py-2.5">
                  <div className="font-mono text-foreground truncate max-w-xs">{q.source_bucket}/{q.source_key}</div>
                  {q.last_error && <div className="text-[11px] text-amber-600 dark:text-amber-400 truncate max-w-sm">{q.last_error}</div>}
                </td>
                <td className="px-3 py-2.5 font-mono tabular-nums text-muted-foreground">
                  Part {q.completed_parts}/{q.total_parts}
                </td>
                <td className="px-3 py-2.5">
                  <Badge variant="outline" className="text-[10px] font-normal">{q.status}</Badge>
                </td>
                <td className="px-4 py-2.5 text-right font-mono tabular-nums text-foreground">
                  {formatTgBytes(q.size_bytes)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  )
}
