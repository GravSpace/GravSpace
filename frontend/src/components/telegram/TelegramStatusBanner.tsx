import { Lock, Layers, ShieldCheck, Users } from 'lucide-react'
import { Button } from '../ui/button'
import { formatTgBytes, type TelegramKeyStatus, type TelegramSummary } from './telegramTypes'

interface Props {
  summary: TelegramSummary | undefined
  keyStatus: TelegramKeyStatus | undefined
  onManageKey: () => void
}

export function TelegramStatusBanner({ summary, keyStatus, onManageKey }: Props) {
  const initialized = keyStatus?.is_initialized ?? false
  const unlocked = keyStatus?.is_unlocked ?? false

  return (
    <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
      <div className="rounded-xl border border-border bg-card p-4">
        <div className="flex items-center gap-2 text-xs text-muted-foreground">
          <Users className="w-3.5 h-3.5" />
          <span>Connected accounts</span>
        </div>
        <div className="mt-2 flex items-baseline gap-2">
          <span className="text-2xl font-semibold tabular-nums text-foreground">
            {summary?.active_accounts ?? 0}
          </span>
          <span className="text-xs text-muted-foreground tabular-nums">
            of {summary?.total_accounts ?? 0} total
          </span>
        </div>
      </div>

      <div className="rounded-xl border border-border bg-card p-4">
        <div className="flex items-center gap-2 text-xs text-muted-foreground">
          <ShieldCheck className="w-3.5 h-3.5" />
          <span>Encrypted backup</span>
        </div>
        <div className="mt-2 flex items-baseline gap-2">
          <span className="text-2xl font-semibold tabular-nums text-foreground">
            {formatTgBytes(summary?.total_plaintext_bytes)}
          </span>
          <span className="text-xs text-muted-foreground tabular-nums">
            {summary?.encrypted_files ?? 0} files
          </span>
        </div>
      </div>

      <div className="rounded-xl border border-border bg-card p-4">
        <div className="flex items-center gap-2 text-xs text-muted-foreground">
          <Layers className="w-3.5 h-3.5" />
          <span>Auto-split files</span>
        </div>
        <div className="mt-2 flex items-baseline gap-2">
          <span className="text-2xl font-semibold tabular-nums text-foreground">
            {summary?.multipart_files ?? 0}
          </span>
          <span className="text-xs text-muted-foreground">over 2 GB limit</span>
        </div>
      </div>

      <div className="rounded-xl border border-border bg-card p-4 flex flex-col justify-between gap-2">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-xs text-muted-foreground">
            {unlocked ? (
              <ShieldCheck className="w-3.5 h-3.5 text-emerald-500" />
            ) : (
              <Lock className="w-3.5 h-3.5 text-amber-500" />
            )}
            <span>Encryption key</span>
          </div>
          <Button type="button" variant="outline" size="sm" onClick={onManageKey} className="h-6 px-2 text-[11px]">
            {initialized ? (unlocked ? 'Manage' : 'Unlock') : 'Setup'}
          </Button>
        </div>
        <div className="flex items-center gap-2 min-w-0">
          <span
            className={`w-2 h-2 rounded-full shrink-0 ${
              !initialized ? 'bg-muted-foreground/50' : unlocked ? 'bg-emerald-500' : 'bg-amber-500'
            }`}
          />
          <span className="text-xs font-medium text-foreground truncate">
            {!initialized
              ? 'Not configured'
              : unlocked
                ? `Unlocked · v${keyStatus?.active_version}`
                : 'Locked in memory'}
          </span>
          {keyStatus?.fingerprint && (
            <span className="text-[11px] font-mono text-muted-foreground ml-auto shrink-0">
              {keyStatus.fingerprint.slice(0, 8)}
            </span>
          )}
        </div>
      </div>
    </div>
  )
}
