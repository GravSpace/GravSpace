import { Switch, SwitchThumb } from '@ui-sdk/react/switch'
import { ArrowDown, ArrowUp, Folder, HardDrive, KeyRound, RefreshCw, RotateCcw, Trash2 } from 'lucide-react'
import { Badge } from '../ui/badge'
import { Button } from '../ui/button'
import { formatBytes, type GDriveAccount, type RoutingStrategy } from './gdriveTypes'

interface Props {
  accounts: GDriveAccount[]
  strategy: RoutingStrategy
  rootFolderName?: string
  onRefreshAccount: (id: number) => void
  onUpdateAccount: (id: number, patch: { enabled?: boolean; priority_order?: number }) => void
  onDeleteAccount: (id: number, email: string) => void
  onReloginOAuth?: (email: string) => void
  onReloginManual?: (email: string) => void
}

function getInitials(acc: GDriveAccount): string {
  const source = (acc.display_name || acc.email || 'GD').trim()
  const parts = source.split(/[\s.@_-]+/).filter(Boolean)
  if (parts.length >= 2) {
    return `${parts[0][0]}${parts[1][0]}`.toUpperCase()
  }
  return source.slice(0, 2).toUpperCase()
}

export function QuotaTrackerGrid({
  accounts,
  strategy,
  rootFolderName = 'gDrive',
  onRefreshAccount,
  onUpdateAccount,
  onDeleteAccount,
  onReloginOAuth,
  onReloginManual,
}: Props) {
  if (accounts.length === 0) {
    return (
      <div className="rounded-xl border border-dashed bg-card/50 p-10 text-center space-y-2">
        <HardDrive className="w-8 h-8 mx-auto text-muted-foreground/40" />
        <p className="text-sm font-medium text-foreground">No Google Drive accounts connected</p>
        <p className="text-xs text-muted-foreground max-w-md mx-auto">
          Connect one or more Google accounts to pool their quotas and enable automatic routing into /{rootFolderName}.
        </p>
      </div>
    )
  }

  return (
    <section
      className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-3.5"
      aria-label="Quota tracker per account"
    >
      {accounts.map((acc, idx) => {
        const limit = acc.quota_limit_bytes
        const usedPct =
          acc.is_unlimited || limit <= 0
            ? 0
            : Math.min(100, (acc.quota_usage_bytes / limit) * 100)
        const drivePct =
          acc.is_unlimited || limit <= 0
            ? 0
            : Math.min(100, (acc.quota_drive_bytes / limit) * 100)
        const trashPct =
          acc.is_unlimited || limit <= 0
            ? 0
            : Math.min(100 - drivePct, (acc.quota_trash_bytes / limit) * 100)

        return (
          <article
            key={acc.id}
            className={`rounded-xl border border-border/80 bg-card p-4 flex flex-col justify-between gap-3.5 shadow-xs transition-opacity ${
              acc.enabled ? 'opacity-100' : 'opacity-65'
            }`}
          >
            <div className="flex items-start justify-between gap-2.5 min-w-0">
              <div className="flex items-center gap-2.5 min-w-0 flex-1">
                {acc.avatar_url ? (
                  <img
                    src={acc.avatar_url}
                    alt={acc.display_name || acc.email}
                    className="h-9 w-9 rounded-full border border-border/70 object-cover shrink-0"
                  />
                ) : (
                  <div className="h-9 w-9 rounded-full border border-border/70 bg-muted flex items-center justify-center text-xs font-semibold text-foreground shrink-0">
                    {getInitials(acc)}
                  </div>
                )}
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5 min-w-0">
                    <span className="text-[11px] font-mono text-muted-foreground shrink-0">
                      #{idx + 1}
                    </span>
                    <h3 className="text-sm font-semibold truncate text-foreground" title={acc.email}>
                      {acc.display_name || acc.email}
                    </h3>
                  </div>
                  <p className="text-xs font-mono text-muted-foreground truncate">{acc.email}</p>
                </div>
              </div>

              <div className="flex items-center gap-2.5 shrink-0">
                <Badge
                  variant="outline"
                  className={
                    acc.status === 'healthy'
                      ? 'border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-400 text-[11px] gap-1'
                      : 'border-rose-500/30 bg-rose-500/10 text-rose-700 dark:text-rose-400 text-[11px]'
                  }
                >
                  <span
                    className={`w-1.5 h-1.5 rounded-full ${
                      acc.status === 'healthy' ? 'bg-emerald-500' : 'bg-rose-500'
                    }`}
                  />
                  {acc.status}
                </Badge>

                <Switch
                  checked={acc.enabled}
                  aria-label={`Enable ${acc.email}`}
                  onCheckedChange={(checked) => onUpdateAccount(acc.id, { enabled: checked })}
                  className="[--ui-primary:#10b981] [--ui-primary-foreground:#ffffff] [--ui-muted:var(--muted)]"
                >
                  <SwitchThumb />
                </Switch>
              </div>
            </div>

            <div className="space-y-2">
              <div className="flex items-baseline justify-between text-xs tabular-nums">
                <span className="text-muted-foreground">
                  <strong className="font-semibold text-foreground">
                    {formatBytes(acc.quota_usage_bytes)}
                  </strong>{' '}
                  / {acc.is_unlimited ? 'Unlimited' : formatBytes(limit)}
                </span>
                <span className="font-medium text-foreground">
                  {acc.is_unlimited
                    ? 'Unlimited free'
                    : `${formatBytes(acc.quota_free_bytes)} free (${Math.round(usedPct)}%)`}
                </span>
              </div>

              <div className="h-2 w-full rounded-full bg-muted overflow-hidden flex">
                {acc.is_unlimited ? (
                  <div className="h-full w-2/12 bg-emerald-500/70" />
                ) : (
                  <>
                    {drivePct > 0 && (
                      <div
                        className={`h-full transition-[width] ${
                          usedPct >= 90 ? 'bg-rose-500' : usedPct >= 75 ? 'bg-amber-500' : 'bg-sky-500'
                        }`}
                        style={{ width: `${Math.max(drivePct, 1.5)}%` }}
                      />
                    )}
                    {trashPct > 0 && (
                      <div
                        className="h-full bg-amber-500/80 transition-[width]"
                        style={{ width: `${Math.max(trashPct, 1)}%` }}
                      />
                    )}
                  </>
                )}
              </div>

              <div className="flex items-center justify-between text-[11px] text-muted-foreground tabular-nums">
                <span>
                  Drive: {formatBytes(acc.quota_drive_bytes)} · Trash: {formatBytes(acc.quota_trash_bytes)}
                </span>
                {acc.root_folder_id && (
                  <span className="inline-flex items-center gap-1 font-mono text-foreground/80">
                    <Folder className="w-3 h-3 text-emerald-500" /> /{rootFolderName}
                  </span>
                )}
              </div>
            </div>

            {acc.last_error && (
              <p className="text-[11px] text-rose-600 dark:text-rose-400 truncate" title={acc.last_error}>
                {acc.last_error}
              </p>
            )}

            {acc.status === 'auth_error' && (onReloginOAuth || onReloginManual) && (
              <div className="rounded-lg border border-amber-500/30 bg-amber-500/10 px-2.5 py-2 flex items-center justify-between gap-2 flex-wrap">
                <span className="text-[11px] font-medium text-amber-800 dark:text-amber-300">
                  Token expired or revoked — re-login required
                </span>
                <div className="flex items-center gap-1.5">
                  {onReloginOAuth && (
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      className="h-6 px-2 text-[11px] gap-1"
                      onClick={() => onReloginOAuth(acc.email)}
                    >
                      <RotateCcw className="w-3 h-3" /> Re-login OAuth
                    </Button>
                  )}
                  {onReloginManual && (
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      className="h-6 px-2 text-[11px] gap-1"
                      onClick={() => onReloginManual(acc.email)}
                    >
                      <KeyRound className="w-3 h-3" /> Manual Token
                    </Button>
                  )}
                </div>
              </div>
            )}

            <div className="flex items-center justify-between pt-2.5 border-t border-border/70 gap-2">
              <div className="flex items-center gap-1">
                <span className="text-[11px] font-medium text-muted-foreground mr-1">
                  Priority {acc.priority_order}
                  {strategy === 'priority_order' ? ' · Active' : ''}
                </span>
                <Button
                  type="button"
                  variant="outline"
                  size="icon"
                  className="h-7 w-7"
                  aria-label={`Increase priority for ${acc.email}`}
                  onClick={() =>
                    onUpdateAccount(acc.id, { priority_order: Math.max(1, acc.priority_order - 1) })
                  }
                >
                  <ArrowUp className="w-3 h-3" />
                </Button>
                <Button
                  type="button"
                  variant="outline"
                  size="icon"
                  className="h-7 w-7"
                  aria-label={`Decrease priority for ${acc.email}`}
                  onClick={() =>
                    onUpdateAccount(acc.id, { priority_order: acc.priority_order + 1 })
                  }
                >
                  <ArrowDown className="w-3 h-3" />
                </Button>
              </div>

              <div className="flex items-center gap-1">
                {onReloginManual && (
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    className="h-7 w-7"
                    aria-label={`Re-login ${acc.email}`}
                    title="Re-login / update refresh token"
                    onClick={() => onReloginManual(acc.email)}
                  >
                    <KeyRound className="w-3.5 h-3.5" />
                  </Button>
                )}
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  className="h-7 w-7"
                  aria-label={`Refresh quota for ${acc.email}`}
                  onClick={() => onRefreshAccount(acc.id)}
                >
                  <RefreshCw className="w-3.5 h-3.5" />
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  className="h-7 w-7 text-muted-foreground hover:text-destructive"
                  aria-label={`Disconnect ${acc.email}`}
                  onClick={() => onDeleteAccount(acc.id, acc.email)}
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </Button>
              </div>
            </div>
          </article>
        )
      })}
    </section>
  )
}
