import { useState } from 'react'
import { Check, Lock, ShieldCheck } from 'lucide-react'
import { Input } from '@ui-sdk/react/input'
import { Switch, SwitchThumb } from '@ui-sdk/react/switch'
import { Button } from '../ui/button'
import type { KeyStatus, KeyStorageMode } from './CloudKeyManagerPanel'

interface Props {
  status: KeyStatus
  idleLockMinutes: number
  encryptedFiles: number
  busy: boolean
  encryptionEnabled?: boolean
  onToggleEncryption?: (enabled: boolean) => Promise<boolean>
  onUnlock: (passphrase: string) => Promise<boolean>
  onLock: () => Promise<void>
  onVerify: (passphrase: string) => Promise<boolean | null>
  onUpdateMode: (mode: KeyStorageMode, idleMinutes: number) => Promise<boolean>
}

export function KeyStatusCard({
  status,
  idleLockMinutes,
  encryptedFiles,
  busy,
  encryptionEnabled,
  onToggleEncryption,
  onUnlock,
  onLock,
  onVerify,
  onUpdateMode,
}: Props) {
  const [unlockInput, setUnlockInput] = useState('')
  const [verifyInput, setVerifyInput] = useState('')

  return (
    <div className="rounded-2xl border border-border bg-card p-5 space-y-4">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          {status.is_unlocked ? (
            <ShieldCheck className="w-4 h-4 text-emerald-500" />
          ) : (
            <Lock className="w-4 h-4 text-amber-500" />
          )}
          <h2 className="text-sm font-semibold text-foreground">
            {status.is_unlocked ? 'Key unlocked' : 'Key locked'}
          </h2>
        </div>
        <span className="text-xs font-mono text-muted-foreground tabular-nums">
          v{status.active_version} · {status.fingerprint}
        </span>
      </div>

      <div className="grid grid-cols-2 gap-2 text-xs border-y border-border/60 py-3">
        <div>
          <span className="text-muted-foreground block">Storage mode</span>
          <span className="text-foreground font-medium">
            {status.storage_mode === 'memory_only' ? 'Memory-only' : 'Stored encrypted'}
          </span>
        </div>
        <div>
          <span className="text-muted-foreground block">Protected files</span>
          <span className="text-foreground font-mono tabular-nums">{encryptedFiles}</span>
        </div>
      </div>

      {onToggleEncryption && (
        <div className="flex items-center justify-between rounded-xl border border-border/70 bg-muted/25 px-3.5 py-2.5 text-xs">
          <div>
            <span className="font-medium text-foreground block">Encrypt new uploads</span>
            <span className="text-muted-foreground text-[11px]">
              Applies to new manual uploads and bucket sync tasks.
            </span>
          </div>
          <Switch
            checked={Boolean(encryptionEnabled)}
            disabled={busy}
            onCheckedChange={(checked) => void onToggleEncryption(checked)}
            aria-label="Toggle encryption for new uploads"
            className="[--ui-primary:#4FB8B2] [--ui-primary-foreground:#042f2e] [--ui-muted:var(--muted)]"
          >
            <SwitchThumb />
          </Switch>
        </div>
      )}

      {!status.is_unlocked ? (
        <form
          onSubmit={async (e) => {
            e.preventDefault()
            if (await onUnlock(unlockInput)) setUnlockInput('')
          }}
          className="flex gap-2"
        >
          <Input
            type="password"
            value={unlockInput}
            onChange={(e) => setUnlockInput(e.target.value)}
            placeholder="Enter unlock key"
            required
            className="h-8 text-xs flex-1"
          />
          <Button type="submit" size="sm" disabled={busy} className="h-8 rounded-full px-3.5 text-xs">
            Unlock
          </Button>
        </form>
      ) : (
        <div className="flex flex-wrap gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={busy}
            onClick={() => void onLock()}
            className="h-8 rounded-full text-xs gap-1.5"
          >
            <Lock className="w-3.5 h-3.5" /> Lock now
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={busy}
            onClick={() =>
              void onUpdateMode(
                status.storage_mode === 'stored' ? 'memory_only' : 'stored',
                idleLockMinutes,
              )
            }
            className="h-8 rounded-full text-xs"
          >
            Switch to {status.storage_mode === 'stored' ? 'Memory-only' : 'Stored encrypted'}
          </Button>
        </div>
      )}

      <form
        onSubmit={async (e) => {
          e.preventDefault()
          await onVerify(verifyInput)
        }}
        className="pt-2 border-t border-border/60 flex gap-2"
      >
        <Input
          type="password"
          value={verifyInput}
          onChange={(e) => setVerifyInput(e.target.value)}
          placeholder="Verify a saved recovery key"
          className="h-8 text-xs flex-1"
        />
        <Button
          type="submit"
          variant="outline"
          size="sm"
          disabled={busy || !verifyInput}
          className="h-8 rounded-full text-xs gap-1"
        >
          <Check className="w-3.5 h-3.5" /> Verify
        </Button>
      </form>
    </div>
  )
}
