import { useCallback, useEffect, useState } from 'react'
import { Button } from '@ui-sdk/react/button'
import {
  Dialog,
  DialogBackdrop,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from '@ui-sdk/react/dialog'
import { Tabs, TabsList, TabsPanel, TabsTab } from '@ui-sdk/react/tabs'
import { Copy, RefreshCw, RotateCcw, ScrollText, X } from 'lucide-react'
import { toast } from 'sonner'
import {
  formatBytes,
  type RestoreJob,
  type RestoreJobItem,
  type RestoreLogEntry,
} from './gdriveTypes'

interface Props {
  open: boolean
  job: RestoreJob | null
  rootFolderName?: string
  liveTick?: number
  onClose: () => void
  fetchLogs: (jobId?: number | null, level?: string) => Promise<RestoreLogEntry[]>
  fetchItems: (jobId: number, status?: string) => Promise<RestoreJobItem[]>
  onRetryJob: (jobId: number, itemId?: number) => Promise<boolean> | void
}

const LEVEL_BADGE: Record<string, string> = {
  info: 'bg-muted text-muted-foreground border-border',
  warn: 'bg-amber-500/10 text-amber-600 dark:text-amber-400 border-amber-500/30',
  error: 'bg-destructive/10 text-destructive border-destructive/30',
}

export function RestoreJobLogsDialog({
  open,
  job,
  rootFolderName = 'gDrive',
  liveTick = 0,
  onClose,
  fetchLogs,
  fetchItems,
  onRetryJob,
}: Props) {
  const [tab, setTab] = useState<'logs' | 'items'>('logs')
  const [levelFilter, setLevelFilter] = useState<'all' | 'issues'>('all')
  const [itemStatusFilter, setItemStatusFilter] = useState<'all' | 'failed'>('all')
  const [logs, setLogs] = useState<RestoreLogEntry[]>([])
  const [items, setItems] = useState<RestoreJobItem[]>([])
  const [loading, setLoading] = useState(false)

  const reload = useCallback(async () => {
    if (!open) return
    setLoading(true)
    try {
      const [l, it] = await Promise.all([
        fetchLogs(job?.id ?? null, levelFilter),
        job ? fetchItems(job.id, itemStatusFilter) : Promise.resolve([]),
      ])
      setLogs(l)
      setItems(it)
    } finally {
      setLoading(false)
    }
  }, [open, job, levelFilter, itemStatusFilter, fetchLogs, fetchItems])

  useEffect(() => {
    if (!open) return
    setTab('logs')
  }, [open, job?.id])

  useEffect(() => {
    void reload()
  }, [reload, liveTick])

  const hasFailures = Boolean(
    (job && job.failed_files > 0) || items.some((i) => i.status === 'failed'),
  )

  async function handleCopy() {
    const text = logs
      .map(
        (l) =>
          `[${l.created_at}] [${l.level.toUpperCase()}] [${l.event_type}] ${l.source_path || '-'} -> ${l.target_key || '-'} | ${l.message}`,
      )
      .join('\n')
    try {
      await navigator.clipboard.writeText(text)
      toast.success(`Copied ${logs.length} log entries.`)
    } catch {
      toast.error('Clipboard copy unavailable.')
    }
  }

  return (
    <Dialog open={open} onOpenChange={(next) => { if (!next) onClose() }}>
      <DialogBackdrop className="fixed inset-0 z-50 bg-black/55 backdrop-blur-[2px]" />
      <DialogContent className="fixed left-1/2 top-1/2 z-50 w-[min(48rem,calc(100%-2rem))] max-h-[85vh] flex flex-col -translate-x-1/2 -translate-y-1/2 rounded-xl border bg-popover p-5 text-popover-foreground shadow-2xl space-y-3 outline-none">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-2.5 min-w-0">
            <div className="h-9 w-9 rounded-lg bg-muted border flex items-center justify-center shrink-0">
              <ScrollText className="w-4 h-4 text-foreground" />
            </div>
            <div className="min-w-0">
              <DialogTitle className="text-sm font-semibold">
                {job ? `Restore Job #${job.id} Process Logs` : 'gDrive Restore Process Logs'}
              </DialogTitle>
              <DialogDescription className="text-xs text-muted-foreground truncate mt-0.5 font-mono">
                {job
                  ? `/${rootFolderName}/${job.source_prefix || '*'} -> s3://${job.target_bucket}${job.target_prefix ? `/${job.target_prefix}` : ''}`
                  : 'Chronological timeline of fast-path and background restore jobs'}
              </DialogDescription>
            </div>
          </div>
          <div className="flex items-center gap-1.5 shrink-0">
            {job && hasFailures && job.status !== 'running' && (
              <Button
                type="button"
                onClick={() => void onRetryJob(job.id)}
                className="h-7 px-2.5 rounded-md border border-amber-500/40 bg-amber-500/10 text-amber-700 dark:text-amber-300 hover:bg-amber-500/20 text-[11px] font-medium inline-flex items-center gap-1 cursor-pointer"
              >
                <RotateCcw className="w-3 h-3" />
                Retry Failed
              </Button>
            )}
            <Button
              type="button"
              onClick={handleCopy}
              disabled={logs.length === 0}
              className="h-7 px-2.5 rounded-md border bg-background hover:bg-muted text-[11px] font-medium inline-flex items-center gap-1 cursor-pointer disabled:opacity-50"
            >
              <Copy className="w-3 h-3" />
              Copy Logs
            </Button>
            <Button
              type="button"
              aria-label="Refresh restore logs"
              onClick={() => void reload()}
              className="h-7 w-7 rounded-md border bg-background hover:bg-muted inline-flex items-center justify-center cursor-pointer"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${loading ? 'animate-spin' : ''}`} />
            </Button>
            <DialogClose
              aria-label="Close restore logs dialog"
              className="h-7 w-7 inline-flex items-center justify-center rounded-md text-muted-foreground hover:bg-muted cursor-pointer"
            >
              <X className="w-4 h-4" />
            </DialogClose>
          </div>
        </div>

        <Tabs value={tab} onValueChange={(v) => v && setTab(v as 'logs' | 'items')} className="flex-1 flex flex-col min-h-0">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b pb-2">
            <TabsList aria-label="Restore log views" className="gap-1">
              <TabsTab value="logs" className="text-xs px-2.5 py-1">
                Process Logs ({logs.length})
              </TabsTab>
              {job && (
                <TabsTab value="items" className="text-xs px-2.5 py-1">
                  File Items ({items.length})
                </TabsTab>
              )}
            </TabsList>

            {tab === 'logs' ? (
              <div className="flex items-center gap-1">
                <Button
                  type="button"
                  onClick={() => setLevelFilter('all')}
                  className={`h-7 px-2.5 rounded-md text-[11px] font-medium cursor-pointer ${levelFilter === 'all' ? 'bg-primary text-primary-foreground' : 'border bg-background hover:bg-muted'}`}
                >
                  All Events
                </Button>
                <Button
                  type="button"
                  onClick={() => setLevelFilter('issues')}
                  className={`h-7 px-2.5 rounded-md text-[11px] font-medium cursor-pointer ${levelFilter === 'issues' ? 'bg-primary text-primary-foreground' : 'border bg-background hover:bg-muted'}`}
                >
                  Warnings & Errors
                </Button>
              </div>
            ) : (
              <div className="flex items-center gap-1">
                <Button
                  type="button"
                  onClick={() => setItemStatusFilter('all')}
                  className={`h-7 px-2.5 rounded-md text-[11px] font-medium cursor-pointer ${itemStatusFilter === 'all' ? 'bg-primary text-primary-foreground' : 'border bg-background hover:bg-muted'}`}
                >
                  All Files
                </Button>
                <Button
                  type="button"
                  onClick={() => setItemStatusFilter('failed')}
                  className={`h-7 px-2.5 rounded-md text-[11px] font-medium cursor-pointer ${itemStatusFilter === 'failed' ? 'bg-primary text-primary-foreground' : 'border bg-background hover:bg-muted'}`}
                >
                  Failed Only
                </Button>
              </div>
            )}
          </div>

          <TabsPanel value="logs" className="flex-1 overflow-auto mt-2 rounded-lg border bg-muted/20 divide-y max-h-[52vh]">
            {logs.length === 0 ? (
              <div className="p-8 text-center text-xs text-muted-foreground">
                No restore process logs match this filter yet.
              </div>
            ) : (
              logs.map((entry) => (
                <div key={entry.id} className="px-3 py-2 text-[11px] space-y-1 font-mono">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-1.5 min-w-0">
                      <span className={`px-1.5 py-0.5 rounded border text-[10px] font-semibold uppercase ${LEVEL_BADGE[entry.level] ?? LEVEL_BADGE.info}`}>
                        {entry.level}
                      </span>
                      <span className="px-1.5 py-0.5 rounded bg-muted text-foreground text-[10px]">
                        {entry.event_type}
                      </span>
                      {entry.job_id !== null && (
                        <span className="text-muted-foreground text-[10px]">#{entry.job_id}</span>
                      )}
                    </div>
                    <span className="text-[10px] text-muted-foreground tabular-nums">{entry.created_at}</span>
                  </div>
                  <p className="text-foreground break-words">{entry.message}</p>
                  {(entry.source_path || entry.target_key) && (
                    <p className="text-[10px] text-muted-foreground truncate">
                      {entry.source_path || '*'} {'->'} {entry.target_key || '*'}
                    </p>
                  )}
                </div>
              ))
            )}
          </TabsPanel>

          {job && (
            <TabsPanel value="items" className="flex-1 overflow-auto mt-2 rounded-lg border bg-muted/20 divide-y max-h-[52vh]">
              {items.length === 0 ? (
                <div className="p-8 text-center text-xs text-muted-foreground">
                  No file items match this filter.
                </div>
              ) : (
                items.map((item) => (
                  <div key={item.id} className="px-3 py-2 text-[11px] flex items-center justify-between gap-3">
                    <div className="min-w-0 space-y-0.5">
                      <div className="flex items-center gap-2">
                        <span className="font-semibold uppercase text-[10px] px-1.5 py-0.5 rounded bg-muted">
                          {item.status}
                        </span>
                        <span className="font-mono truncate">{item.virtual_path} {'->'} {item.target_key}</span>
                      </div>
                      <p className="text-[10px] text-muted-foreground tabular-nums">
                        {formatBytes(item.bytes_downloaded)} / {formatBytes(item.size_bytes)} · attempts {item.attempts}/{item.max_attempts}
                        {item.last_error ? ` · ${item.last_error}` : ''}
                      </p>
                    </div>
                    {item.status === 'failed' && (
                      <Button
                        type="button"
                        onClick={() => void onRetryJob(job.id, item.id)}
                        className="h-7 px-2.5 rounded-md border bg-background hover:bg-muted text-[11px] font-medium inline-flex items-center gap-1 shrink-0 cursor-pointer"
                      >
                        <RotateCcw className="w-3 h-3" />
                        Retry File
                      </Button>
                    )}
                  </div>
                ))
              )}
            </TabsPanel>
          )}
        </Tabs>
      </DialogContent>
    </Dialog>
  )
}
