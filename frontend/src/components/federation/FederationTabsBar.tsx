import { Clock, FolderSync, Search, Server, X } from 'lucide-react'
import { Input } from '@ui-sdk/react/input'

interface Props {
  activeTab: 'shares' | 'peers' | 'queue'
  onSelectTab: (tab: 'shares' | 'peers' | 'queue') => void
  totalSharesCount: number
  peersCount: number
  pendingQueueCount: number
  totalQueueCount: number
  searchQuery: string
  searchPlaceholder: string
  onSearchChange: (value: string) => void
}

export function FederationTabsBar({
  activeTab,
  onSelectTab,
  totalSharesCount,
  peersCount,
  pendingQueueCount,
  totalQueueCount,
  searchQuery,
  searchPlaceholder,
  onSearchChange,
}: Props) {
  return (
    <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-2.5 pt-1">
      <div className="inline-flex items-center gap-1 p-1 rounded-xl bg-muted/60 border border-border/50 w-fit text-xs">
        <button
          type="button"
          onClick={() => onSelectTab('shares')}
          className={`px-3 py-1.5 rounded-lg font-medium transition-colors flex items-center gap-1.5 cursor-pointer ${
            activeTab === 'shares' ? 'bg-card text-foreground font-semibold shadow-2xs' : 'text-muted-foreground hover:text-foreground'
          }`}
        >
          <FolderSync className="w-3.5 h-3.5 text-[#4FB8B2]" />
          <span>Share Rules</span>
          <span className="text-[10px] font-mono px-1.5 rounded-full bg-muted font-semibold tabular-nums">
            {totalSharesCount}
          </span>
        </button>

        <button
          type="button"
          onClick={() => onSelectTab('peers')}
          className={`px-3 py-1.5 rounded-lg font-medium transition-colors flex items-center gap-1.5 cursor-pointer ${
            activeTab === 'peers' ? 'bg-card text-foreground font-semibold shadow-2xs' : 'text-muted-foreground hover:text-foreground'
          }`}
        >
          <Server className="w-3.5 h-3.5 text-[#4FB8B2]" />
          <span>Remote Peers</span>
          <span className="text-[10px] font-mono px-1.5 rounded-full bg-muted font-semibold tabular-nums">
            {peersCount}
          </span>
        </button>

        <button
          type="button"
          onClick={() => onSelectTab('queue')}
          className={`px-3 py-1.5 rounded-lg font-medium transition-colors flex items-center gap-1.5 cursor-pointer ${
            activeTab === 'queue' ? 'bg-card text-foreground font-semibold shadow-2xs' : 'text-muted-foreground hover:text-foreground'
          }`}
        >
          <Clock className="w-3.5 h-3.5 text-amber-500" />
          <span>Outbox & RTO Monitor</span>
          {pendingQueueCount > 0 ? (
            <span className="text-[10px] font-mono px-1.5 rounded-full bg-amber-500 text-white font-semibold tabular-nums">
              {pendingQueueCount}
            </span>
          ) : (
            <span className="text-[10px] font-mono px-1.5 rounded-full bg-muted font-semibold tabular-nums">
              {totalQueueCount}
            </span>
          )}
        </button>
      </div>

      <div className="relative max-w-xs w-full">
        <Search className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none" />
        <Input
          value={searchQuery}
          onChange={(e) => onSearchChange(e.target.value)}
          aria-label="Filter federation items"
          placeholder={searchPlaceholder}
          className="h-8 text-xs pl-8 pr-7 bg-card"
        />
        {searchQuery && (
          <button
            type="button"
            onClick={() => onSearchChange('')}
            aria-label="Clear filter"
            className="absolute right-2 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-foreground cursor-pointer"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        )}
      </div>
    </div>
  )
}
