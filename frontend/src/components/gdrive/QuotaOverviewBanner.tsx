import { Database, Folder, HardDrive, Layers, Users } from 'lucide-react'
import { formatBytes, type GDriveAccount, type GDriveSummary } from './gdriveTypes'

interface Props {
  summary: GDriveSummary | undefined
  accounts?: GDriveAccount[]
  rootFolderName?: string
}

export function QuotaOverviewBanner({ summary, accounts = [], rootFolderName = 'gDrive' }: Props) {
  const totalLimit = summary?.total_limit_bytes ?? 0
  const totalUsage = summary?.total_usage_bytes ?? 0
  const totalFree = summary?.total_free_bytes ?? 0
  const driveTotal = accounts.reduce((acc, a) => acc + (a.quota_drive_bytes || 0), 0)
  const trashTotal = accounts.reduce((acc, a) => acc + (a.quota_trash_bytes || 0), 0)

  const usedPct = totalLimit > 0 ? Math.min(100, (totalUsage / totalLimit) * 100) : 0
  const drivePct = totalLimit > 0 ? Math.min(100, (driveTotal / totalLimit) * 100) : 0
  const trashPct = totalLimit > 0 ? Math.min(100 - drivePct, (trashTotal / totalLimit) * 100) : 0
  const displayPct = totalLimit > 0 ? Math.round(usedPct) : 0

  return (
    <section
      className="rounded-xl border border-border/80 bg-card shadow-xs overflow-hidden"
      aria-label="Combined storage quota"
    >
      <div className="grid grid-cols-2 lg:grid-cols-4 divide-y lg:divide-y-0 lg:divide-x divide-border/70">
        <div className="p-4 space-y-1.5 border-r lg:border-r-0 border-border/70">
          <div className="flex items-center justify-between text-xs text-muted-foreground">
            <span>Combined Capacity</span>
            <HardDrive className="w-3.5 h-3.5 opacity-70" />
          </div>
          <div className="flex items-baseline gap-2 flex-wrap">
            <span className="text-xl font-semibold tracking-tight tabular-nums text-foreground">
              {totalLimit > 0 ? formatBytes(totalLimit) : '—'}
            </span>
            {!!summary?.unlimited_accounts && (
              <span className="text-[11px] font-medium px-1.5 py-0.5 rounded-md bg-emerald-500/10 text-emerald-600 dark:text-emerald-400">
                +{summary.unlimited_accounts} Unlimited
              </span>
            )}
          </div>
        </div>

        <div className="p-4 space-y-1.5">
          <div className="flex items-center justify-between text-xs text-muted-foreground">
            <span>Total Used</span>
            <Layers className="w-3.5 h-3.5 opacity-70" />
          </div>
          <div className="flex items-baseline gap-2">
            <span className="text-xl font-semibold tracking-tight tabular-nums text-foreground">
              {formatBytes(totalUsage)}
            </span>
            <span className="text-[11px] text-muted-foreground tabular-nums">{displayPct}%</span>
          </div>
        </div>

        <div className="p-4 space-y-1.5 border-r lg:border-r-0 border-border/70">
          <div className="flex items-center justify-between text-xs text-muted-foreground">
            <span>Available Space</span>
            <Database className="w-3.5 h-3.5 opacity-70" />
          </div>
          <div className="text-xl font-semibold tracking-tight tabular-nums text-foreground">
            {totalFree > 0 ? formatBytes(totalFree) : summary?.unlimited_accounts ? 'Unlimited' : '0 B'}
          </div>
        </div>

        <div className="p-4 space-y-1.5">
          <div className="flex items-center justify-between text-xs text-muted-foreground">
            <span>Connected Accounts</span>
            <Users className="w-3.5 h-3.5 opacity-70" />
          </div>
          <div className="flex items-baseline justify-between gap-2">
            <span className="text-xl font-semibold tracking-tight tabular-nums text-foreground">
              {summary?.active_accounts ?? 0}
              <span className="text-xs font-normal text-muted-foreground ml-1">
                / {summary?.total_accounts ?? 0} active
              </span>
            </span>
            <span className="hidden sm:inline-flex items-center gap-1 rounded-md border bg-muted/40 px-2 py-0.5 text-[11px] font-mono text-muted-foreground">
              <Folder className="w-3 h-3 text-amber-500" />
              /{rootFolderName}
            </span>
          </div>
        </div>
      </div>

      <div className="px-4 py-3 border-t border-border/70 bg-muted/20 space-y-2">
        <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-muted-foreground tabular-nums">
          <div className="flex flex-wrap items-center gap-3">
            <span className="inline-flex items-center gap-1.5">
              <span className="w-2 h-2 rounded-full bg-sky-500" />
              Drive: <strong className="font-medium text-foreground">{formatBytes(driveTotal)}</strong>
            </span>
            <span className="inline-flex items-center gap-1.5">
              <span className="w-2 h-2 rounded-full bg-amber-500" />
              Trash: <strong className="font-medium text-foreground">{formatBytes(trashTotal)}</strong>
            </span>
            <span className="inline-flex items-center gap-1.5">
              <span className="w-2 h-2 rounded-full bg-muted-foreground/30" />
              Free: <strong className="font-medium text-foreground">{formatBytes(totalFree)}</strong>
            </span>
          </div>
          <span className="font-mono">{displayPct}% pooled usage</span>
        </div>

        <div className="h-2 w-full rounded-full bg-muted overflow-hidden flex">
          {drivePct > 0 && (
            <div
              className="h-full bg-sky-500 transition-[width] duration-300"
              style={{ width: `${Math.max(drivePct, 1)}%` }}
            />
          )}
          {trashPct > 0 && (
            <div
              className="h-full bg-amber-500 transition-[width] duration-300"
              style={{ width: `${Math.max(trashPct, 0.5)}%` }}
            />
          )}
        </div>
      </div>
    </section>
  )
}
