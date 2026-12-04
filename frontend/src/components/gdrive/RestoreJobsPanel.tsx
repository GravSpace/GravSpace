import { Button } from '@ui-sdk/react/button'
import { FolderSync, Pause, Play, RotateCcw, ScrollText, Trash2, X } from 'lucide-react'
import { formatBytes, type RestoreJob } from './gdriveTypes'

interface Props {
  jobs: RestoreJob[]
  rootFolderName?: string
  onPause: (id: number) => void
  onResume: (id: number) => void
  onRetry: (id: number) => void
  onCancel: (id: number) => void
  onDelete: (id: number) => void
  onOpenLogs?: (job: RestoreJob | null) => void
}

const STATUS_STYLE: Record<string, string> = {
  queued: 'bg-muted text-muted-foreground border-border',
  running: 'bg-sky-500/10 text-sky-600 dark:text-sky-400 border-sky-500/30',
  paused: 'bg-amber-500/10 text-amber-600 dark:text-amber-400 border-amber-500/30',
  completed: 'bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 border-emerald-500/30',
  completed_with_errors: 'bg-amber-500/10 text-amber-600 dark:text-amber-400 border-amber-500/30',
  cancelled: 'bg-muted text-muted-foreground border-border',
}

export function RestoreJobsPanel({
  jobs,
  rootFolderName = 'gDrive',
  onPause,
  onResume,
  onRetry,
  onCancel,
  onDelete,
  onOpenLogs,
}: Props) {
  if (jobs.length === 0) return null

  return (
    <section
      aria-label="Restore Jobs Monitor"
      className="mt-4 rounded-xl border bg-card/85 shadow-sm overflow-hidden"
    >
      <div className="px-4 py-2.5 border-b bg-muted/25 flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <FolderSync className="w-4 h-4 text-primary shrink-0" />
          <h2 className="text-xs font-semibold tracking-tight">
            Large Restore Jobs Monitor ({jobs.length})
          </h2>
        </div>
        <div className="flex items-center gap-2">
          <span className="hidden sm:inline text-[11px] text-muted-foreground">
            Resumable Range staging + live WebSocket updates
          </span>
          {onOpenLogs && (
            <Button
              type="button"
              onClick={() => onOpenLogs(null)}
              className="h-7 px-2.5 rounded-md border bg-background hover:bg-muted text-[11px] font-medium inline-flex items-center gap-1 cursor-pointer"
            >
              <ScrollText className="w-3 h-3" />
              Activity Logs
            </Button>
          )}
        </div>
      </div>

      <div className="divide-y">
        {jobs.map((job) => {
          const pct =
            job.total_bytes > 0
              ? Math.min(100, Math.round((job.restored_bytes / job.total_bytes) * 100))
              : job.total_files > 0
                ? Math.min(
                    100,
                    Math.round(
                      ((job.restored_files + job.skipped_files + job.failed_files) /
                        job.total_files) *
                        100,
                    ),
                  )
                : 100
          const isActive = job.status === 'queued' || job.status === 'running'
          const isPaused = job.status === 'paused'
          const isTerminal =
            job.status === 'completed' ||
            job.status === 'completed_with_errors' ||
            job.status === 'cancelled'
          const srcLabel = job.source_prefix
            ? `/${rootFolderName}/${job.source_prefix}`
            : `/${rootFolderName}/*`
          const dstLabel = `s3://${job.target_bucket}${
            job.target_prefix ? `/${job.target_prefix}` : ''
          }`

          return (
            <div key={job.id} className="px-4 py-3 space-y-2 text-xs">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-2 min-w-0">
                  <span className="font-mono text-[11px] text-muted-foreground">#{job.id}</span>
                  <span
                    className={`px-2 py-0.5 rounded-md border text-[10px] font-semibold uppercase tracking-wide ${
                      STATUS_STYLE[job.status] ?? STATUS_STYLE.queued
                    }`}
                  >
                    {job.status.replace(/_/g, ' ')}
                  </span>
                  <span className="font-mono text-[11px] font-medium truncate">
                    {srcLabel} {'->'} {dstLabel}
                  </span>
                </div>

                <div className="flex items-center gap-1.5 shrink-0">
                  {onOpenLogs && (
                    <Button
                      type="button"
                      aria-label={`View logs for restore job #${job.id}`}
                      onClick={() => onOpenLogs(job)}
                      className="h-7 px-2.5 rounded-md border bg-background hover:bg-muted text-[11px] font-medium inline-flex items-center gap-1 cursor-pointer"
                    >
                      <ScrollText className="w-3 h-3" />
                      Logs
                    </Button>
                  )}
                  {isActive && (
                    <Button
                      type="button"
                      onClick={() => onPause(job.id)}
                      className="h-7 px-2.5 rounded-md border bg-background hover:bg-muted text-[11px] font-medium inline-flex items-center gap-1 cursor-pointer"
                    >
                      <Pause className="w-3 h-3" />
                      Pause
                    </Button>
                  )}
                  {isPaused && (
                    <Button
                      type="button"
                      onClick={() => onResume(job.id)}
                      className="h-7 px-2.5 rounded-md border bg-background hover:bg-muted text-[11px] font-medium inline-flex items-center gap-1 cursor-pointer"
                    >
                      <Play className="w-3 h-3" />
                      Resume
                    </Button>
                  )}
                  {job.failed_files > 0 && job.status !== 'running' && (
                    <Button
                      type="button"
                      onClick={() => onRetry(job.id)}
                      className="h-7 px-2.5 rounded-md border bg-background hover:bg-muted text-[11px] font-medium inline-flex items-center gap-1 cursor-pointer"
                    >
                      <RotateCcw className="w-3 h-3" />
                      Retry Failed
                    </Button>
                  )}
                  {(isActive || isPaused) && (
                    <Button
                      type="button"
                      onClick={() => onCancel(job.id)}
                      className="h-7 px-2.5 rounded-md border border-destructive/30 text-destructive hover:bg-destructive/10 text-[11px] font-medium inline-flex items-center gap-1 cursor-pointer"
                    >
                      <X className="w-3 h-3" />
                      Cancel
                    </Button>
                  )}
                  {isTerminal && (
                    <Button
                      type="button"
                      aria-label={`Dismiss restore job #${job.id}`}
                      onClick={() => onDelete(job.id)}
                      className="h-7 w-7 rounded-md text-muted-foreground hover:text-foreground hover:bg-muted inline-flex items-center justify-center cursor-pointer"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </Button>
                  )}
                </div>
              </div>

              <div className="space-y-1">
                <div className="h-1.5 w-full rounded-full bg-muted overflow-hidden">
                  <div
                    className={`h-full transition-[width] duration-300 ${
                      job.status === 'completed_with_errors'
                        ? 'bg-amber-500'
                        : job.status === 'cancelled'
                          ? 'bg-muted-foreground/50'
                          : 'bg-primary'
                    }`}
                    style={{ width: `${pct}%` }}
                  />
                </div>
                <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-muted-foreground tabular-nums">
                  <span>
                    {job.restored_files}/{job.total_files} files ({pct}%) ·{' '}
                    {formatBytes(job.restored_bytes)} / {formatBytes(job.total_bytes)}
                    {job.skipped_files > 0 ? ` · ${job.skipped_files} skipped` : ''}
                    {job.failed_files > 0 ? ` · ${job.failed_files} failed` : ''}
                  </span>
                  {job.current_file && (
                    <span className="font-mono truncate max-w-xs" title={job.current_file}>
                      Active: {job.current_file}
                    </span>
                  )}
                </div>
                {job.last_error && (
                  <p className="text-[11px] text-amber-600 dark:text-amber-400 font-mono truncate">
                    {job.last_error}
                  </p>
                )}
              </div>
            </div>
          )
        })}
      </div>
    </section>
  )
}
