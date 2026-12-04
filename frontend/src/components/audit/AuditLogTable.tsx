import { CheckCircle2, ShieldOff, XCircle } from 'lucide-react'
import { Badge } from '../ui/badge'
import { Button } from '../ui/button'
import type { AuditLogEntry } from '../../hooks/useAuditLogs'

function getActionStyle(action?: string): string {
  const a = (action || '').toLowerCase()
  if (a.includes('put') || a.includes('create') || a.includes('upload')) {
    return 'bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 border-emerald-500/20'
  }
  if (a.includes('get') || a.includes('list') || a.includes('head') || a.includes('download')) {
    return 'bg-sky-500/10 text-sky-600 dark:text-sky-400 border-sky-500/20'
  }
  if (a.includes('delete') || a.includes('remove')) {
    return 'bg-rose-500/10 text-rose-600 dark:text-rose-400 border-rose-500/20'
  }
  if (a.includes('login') || a.includes('auth')) {
    return 'bg-[#4FB8B2]/10 text-[#328F97] dark:text-[#60D7CF] border-[#4FB8B2]/25'
  }
  return 'bg-muted text-muted-foreground border-border'
}

function formatTime(ts: string) {
  if (!ts) return '—'
  const d = new Date(ts)
  return Number.isNaN(d.getTime()) ? ts : d.toLocaleString()
}

interface Props {
  logs: AuditLogEntry[]
  loading: boolean
  hasActiveFilter: boolean
  onClearFilters: () => void
}

export function AuditLogTable({ logs, loading, hasActiveFilter, onClearFilters }: Props) {
  return (
    <div className="rounded-xl border border-border overflow-hidden bg-card flex-1">
      <div className="overflow-x-auto h-full">
        <table className="w-full text-xs">
          <thead className="bg-muted/40 sticky top-0 z-10 border-b border-border">
            <tr className="text-left text-[11px] font-medium text-muted-foreground">
              <th className="px-4 py-2.5 w-44">Timestamp</th>
              <th className="px-4 py-2.5 w-32">User</th>
              <th className="px-4 py-2.5 w-44">Action</th>
              <th className="px-4 py-2.5">Resource</th>
              <th className="px-4 py-2.5 text-center w-24">Result</th>
              <th className="px-4 py-2.5 w-32">Origin IP</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-border/70">
            {logs.map((log) => (
              <tr key={log.id} className="hover:bg-muted/25 transition-colors">
                <td className="px-4 py-2.5 font-mono text-[11px] text-muted-foreground whitespace-nowrap tabular-nums">
                  {formatTime(log.timestamp)}
                </td>
                <td className="px-4 py-2.5">
                  <div className="flex items-center gap-2">
                    <div className="w-6 h-6 rounded-full bg-muted border border-border flex items-center justify-center text-[10px] font-medium text-foreground shrink-0">
                      {log.username.substring(0, 2).toUpperCase()}
                    </div>
                    <span className="font-medium truncate max-w-[96px]" title={log.username}>
                      {log.username}
                    </span>
                  </div>
                </td>
                <td className="px-4 py-2.5">
                  <Badge variant="outline" className={`text-[10px] font-mono px-1.5 border ${getActionStyle(log.action)}`}>
                    {log.action}
                  </Badge>
                </td>
                <td className="px-4 py-2.5 font-mono text-[11px] text-muted-foreground max-w-[260px]">
                  <span className="truncate block" title={log.resource}>
                    {log.resource || '—'}
                  </span>
                </td>
                <td className="px-4 py-2.5 text-center">
                  {log.result === 'success' ? (
                    <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[10px] font-medium bg-emerald-500/10 text-emerald-600 dark:text-emerald-400">
                      <CheckCircle2 className="w-3 h-3" /> Ok
                    </span>
                  ) : (
                    <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[10px] font-medium bg-rose-500/10 text-rose-600 dark:text-rose-400">
                      <XCircle className="w-3 h-3" /> Denied
                    </span>
                  )}
                </td>
                <td className="px-4 py-2.5 font-mono text-[11px] text-muted-foreground tabular-nums">
                  {log.ip || '—'}
                </td>
              </tr>
            ))}

            {logs.length === 0 && !loading && (
              <tr>
                <td colSpan={6} className="px-4 py-16 text-center">
                  <div className="flex flex-col items-center gap-2 text-muted-foreground">
                    <ShieldOff className="w-8 h-8 opacity-40" />
                    <p className="text-sm font-medium text-foreground">
                      {hasActiveFilter ? 'No matching events' : 'No audit events recorded'}
                    </p>
                    <p className="text-xs">
                      {hasActiveFilter ? 'Try clearing filters' : 'Events will appear here as requests arrive.'}
                    </p>
                    {hasActiveFilter && (
                      <Button variant="ghost" size="sm" onClick={onClearFilters}>
                        Clear filters
                      </Button>
                    )}
                  </div>
                </td>
              </tr>
            )}

            {loading && logs.length === 0 && (
              Array.from({ length: 6 }).map((_, i) => (
                <tr key={`skel-${i}`}>
                  <td colSpan={6} className="px-4 py-2.5">
                    <div className="h-5 rounded bg-muted/60" />
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>
    </div>
  )
}
