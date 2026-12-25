import { Send, ShieldCheck, ShieldOff, Trash2 } from 'lucide-react'
import { Button } from '../ui/button'
import { Badge } from '../ui/badge'
import { formatTgBytes, type TelegramAccount, type TelegramRoutingStrategy } from './telegramTypes'

interface Props {
  accounts: TelegramAccount[]
  strategy: TelegramRoutingStrategy
  onUpdateAccount: (id: number, patch: { enabled?: boolean; priority_order?: number }) => void
  onDeleteAccount: (id: number) => void
  onConnect: () => void
}

const STRATEGY_LABEL: Record<TelegramRoutingStrategy, string> = {
  least_used: 'Least used',
  round_robin: 'Round robin',
  priority_order: 'Priority order',
}

export function TelegramAccountsGrid({ accounts, strategy, onUpdateAccount, onDeleteAccount, onConnect }: Props) {
  if (accounts.length === 0) {
    return (
      <div className="rounded-xl border border-dashed border-border bg-card p-10 text-center space-y-3">
        <Send className="w-6 h-6 text-muted-foreground mx-auto" />
        <div className="space-y-1">
          <p className="text-sm font-medium text-foreground">No Telegram accounts connected</p>
          <p className="text-xs text-muted-foreground max-w-md mx-auto">
            Connect one or more Telegram user accounts to store encrypted bucket backups with automatic splitting above 2 GB.
          </p>
        </div>
        <Button type="button" size="sm" onClick={onConnect} className="h-8 text-xs">
          Connect account
        </Button>
      </div>
    )
  }

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between text-xs text-muted-foreground px-0.5">
        <span>Active routing strategy: <span className="text-foreground font-medium">{STRATEGY_LABEL[strategy]}</span></span>
        <span className="tabular-nums">{accounts.length} account(s)</span>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-3">
        {accounts.map((acc) => {
          const isHealthy = acc.status === 'healthy'
          return (
            <div key={acc.id} className="rounded-xl border border-border bg-card p-4 space-y-3">
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span
                      className={`w-2 h-2 rounded-full shrink-0 ${
                        !acc.enabled ? 'bg-muted-foreground/40' : isHealthy ? 'bg-emerald-500' : 'bg-amber-500'
                      }`}
                    />
                    <p className="text-sm font-medium text-foreground truncate">
                      {acc.display_name || acc.username || acc.phone_masked}
                    </p>
                  </div>
                  <p className="text-xs text-muted-foreground mt-0.5 truncate font-mono">
                    {acc.username ? `@${acc.username}` : acc.phone_masked}
                  </p>
                </div>
                <Badge variant="outline" className="text-[10px] font-mono shrink-0">
                  {acc.is_premium ? '4 GB limit' : '2 GB limit'}
                </Badge>
              </div>

              <div className="grid grid-cols-2 gap-2 pt-2 border-t border-border/60 text-xs">
                <div>
                  <span className="text-muted-foreground block">Target</span>
                  <span className="text-foreground font-medium truncate block">
                    {acc.storage_peer_type === 'saved_messages'
                      ? 'Saved Messages'
                      : acc.storage_channel_title || 'Private Channel'}
                  </span>
                </div>
                <div>
                  <span className="text-muted-foreground block">Uploaded</span>
                  <span className="text-foreground font-mono tabular-nums">{formatTgBytes(acc.used_bytes)}</span>
                </div>
                <div>
                  <span className="text-muted-foreground block">Part ceiling</span>
                  <span className="text-foreground font-mono tabular-nums">{formatTgBytes(acc.max_part_bytes)}</span>
                </div>
                <div>
                  <span className="text-muted-foreground block">Priority</span>
                  <span className="text-foreground font-mono tabular-nums">#{acc.priority_order}</span>
                </div>
              </div>

              {acc.last_error && (
                <p className="text-[11px] text-amber-600 dark:text-amber-400 bg-amber-500/10 rounded-md px-2.5 py-1.5 break-words">
                  {acc.last_error}
                </p>
              )}

              <div className="flex items-center justify-between pt-2 border-t border-border/60 gap-2">
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="h-7 text-xs gap-1.5"
                  onClick={() => onUpdateAccount(acc.id, { enabled: !acc.enabled })}
                >
                  {acc.enabled ? <ShieldOff className="w-3 h-3" /> : <ShieldCheck className="w-3 h-3" />}
                  {acc.enabled ? 'Disable' : 'Enable'}
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className="h-7 text-xs text-muted-foreground hover:text-rose-500 gap-1"
                  onClick={() => onDeleteAccount(acc.id)}
                >
                  <Trash2 className="w-3 h-3" />
                  Disconnect
                </Button>
              </div>
            </div>
          )
        })}
      </div>
    </div>
  )
}
