import { AlertTriangle, CheckCircle2, Clock, FolderSync, Server } from 'lucide-react'

interface FederationMetricsBannerProps {
  activeTab: 'shares' | 'peers' | 'queue'
  onSelectTab: (tab: 'shares' | 'peers' | 'queue') => void
  peersCount: number
  onlinePeersCount: number
  sharesCount: number
  pendingQueueCount: number
  failedQueueCount: number
}

export function FederationMetricsBanner({
  activeTab,
  onSelectTab,
  peersCount,
  onlinePeersCount,
  sharesCount,
  pendingQueueCount,
  failedQueueCount,
}: FederationMetricsBannerProps) {
  return (
    <div className="grid grid-cols-2 md:grid-cols-4 gap-2.5">
      <div
        onClick={() => onSelectTab('peers')}
        className={`p-3 rounded-xl border border-border bg-card shadow-2xs cursor-pointer transition-colors hover:border-primary/40 ${
          activeTab === 'peers' ? 'ring-1 ring-primary/35 border-primary/50' : ''
        }`}
      >
        <div className="flex items-center justify-between">
          <span className="text-[11px] font-medium text-muted-foreground">Remote Peers</span>
          <div className="p-1.5 rounded-lg bg-muted/60 text-[#4FB8B2]">
            <Server className="w-3.5 h-3.5" />
          </div>
        </div>
        <div className="flex items-baseline gap-2 mt-1.5 tabular-nums">
          <span className="text-lg font-bold font-mono text-foreground">{peersCount}</span>
          <span className="text-[11px] text-emerald-500 font-medium">{onlinePeersCount} online</span>
        </div>
      </div>

      <div
        onClick={() => onSelectTab('shares')}
        className={`p-3 rounded-xl border border-border bg-card shadow-2xs cursor-pointer transition-colors hover:border-primary/40 ${
          activeTab === 'shares' ? 'ring-1 ring-primary/35 border-primary/50' : ''
        }`}
      >
        <div className="flex items-center justify-between">
          <span className="text-[11px] font-medium text-muted-foreground">Active Shares</span>
          <div className="p-1.5 rounded-lg bg-muted/60 text-[#4FB8B2]">
            <FolderSync className="w-3.5 h-3.5" />
          </div>
        </div>
        <div className="flex items-baseline gap-2 mt-1.5 tabular-nums">
          <span className="text-lg font-bold font-mono text-foreground">{sharesCount}</span>
          <span className="text-[11px] text-muted-foreground">replication rules</span>
        </div>
      </div>

      <div
        onClick={() => onSelectTab('queue')}
        className={`p-3 rounded-xl border border-border bg-card shadow-2xs cursor-pointer transition-colors hover:border-primary/40 ${
          activeTab === 'queue' ? 'ring-1 ring-primary/35 border-primary/50' : ''
        }`}
      >
        <div className="flex items-center justify-between">
          <span className="text-[11px] font-medium text-muted-foreground">Outbox Queue</span>
          <div className="p-1.5 rounded-lg bg-amber-500/10 text-amber-500">
            <Clock className="w-3.5 h-3.5" />
          </div>
        </div>
        <div className="flex items-baseline gap-2 mt-1.5 tabular-nums">
          <span className="text-lg font-bold font-mono text-foreground">{pendingQueueCount}</span>
          <span className="text-[11px] text-muted-foreground">active tasks</span>
        </div>
      </div>

      <div
        onClick={() => onSelectTab('queue')}
        className={`p-3 rounded-xl border bg-card shadow-2xs cursor-pointer transition-colors hover:border-primary/40 ${
          failedQueueCount > 0 ? 'border-rose-500/35' : 'border-border'
        }`}
      >
        <div className="flex items-center justify-between">
          <span className="text-[11px] font-medium text-muted-foreground">RTO / Failover</span>
          <div
            className={`p-1.5 rounded-lg ${
              failedQueueCount > 0 ? 'bg-rose-500/10 text-rose-500' : 'bg-emerald-500/10 text-emerald-500'
            }`}
          >
            {failedQueueCount > 0 ? (
              <AlertTriangle className="w-3.5 h-3.5" />
            ) : (
              <CheckCircle2 className="w-3.5 h-3.5" />
            )}
          </div>
        </div>
        <div className="flex items-baseline gap-2 mt-1.5 tabular-nums">
          <span
            className={`text-xs font-bold ${failedQueueCount > 0 ? 'text-rose-500' : 'text-emerald-500'}`}
          >
            {failedQueueCount > 0 ? `${failedQueueCount} Retrying / Failed` : 'Mesh Synchronized'}
          </span>
        </div>
      </div>
    </div>
  )
}
