import { Activity } from 'lucide-react'
import { Badge } from '../ui/badge'

interface Props {
  liveLogs: any[]
}

export function LiveActivityFeed({ liveLogs }: Props) {
  return (
    <div className="rounded-xl border border-border bg-card overflow-hidden flex flex-col">
      <div className="px-4 py-2.5 border-b border-border flex items-center justify-between">
        <div className="flex items-center gap-2">
          <Activity className="w-3.5 h-3.5 text-[#4FB8B2]" />
          <span className="text-xs font-semibold tracking-tight">System Activity Feed</span>
        </div>
        <span className="text-[11px] font-mono text-muted-foreground px-2 py-0.5 rounded bg-muted border border-border">
          Stream
        </span>
      </div>
      <div className="max-h-72 overflow-y-auto divide-y divide-border/70 font-mono text-[11px] bg-muted/15">
        {liveLogs.length > 0 ? (
          liveLogs.map((log, idx) => {
            const action = log.Action || log.action || ''
            const status = log.Status || log.status || ''
            const user = log.User || log.user || 'system'
            const resource = log.Resource || log.resource || '—'
            const timestamp = log.Timestamp || log.timestamp || ''
            const formattedTime = timestamp
              ? new Date(timestamp).toLocaleTimeString()
              : new Date().toLocaleTimeString()
            const isSuccess = status === 'success' || status === 'allowed'

            return (
              <div key={`${timestamp}-${idx}`} className="px-4 py-2 flex items-center justify-between hover:bg-muted/25 transition-colors">
                <div className="flex items-center gap-3 min-w-0">
                  <span className="text-muted-foreground shrink-0 tabular-nums">{formattedTime}</span>
                  <Badge
                    variant="outline"
                    className={`text-[10px] font-medium px-1.5 h-5 shrink-0 ${
                      action.includes('Put')
                        ? 'border-emerald-500/25 text-emerald-600 dark:text-emerald-400 bg-emerald-500/5'
                        : action.includes('Delete')
                          ? 'border-rose-500/25 text-rose-600 dark:text-rose-400 bg-rose-500/5'
                          : 'border-border text-foreground bg-muted/40'
                    }`}
                  >
                    {action.replace('s3:', '')}
                  </Badge>
                  <span className="text-foreground font-medium shrink-0 truncate max-w-28" title={user}>
                    @{user}
                  </span>
                  <span className="text-muted-foreground truncate" title={resource}>
                    {resource}
                  </span>
                </div>
                <span
                  className={`text-[10px] font-medium px-1.5 py-0.5 rounded shrink-0 ${
                    isSuccess
                      ? 'text-emerald-600 dark:text-emerald-400 bg-emerald-500/10'
                      : 'text-rose-600 dark:text-rose-400 bg-rose-500/10'
                  }`}
                >
                  {isSuccess ? 'Allowed' : 'Denied'}
                </span>
              </div>
            )
          })
        ) : (
          <div className="text-center py-8 text-muted-foreground">
            Waiting for incoming system activity
          </div>
        )}
      </div>
    </div>
  )
}
