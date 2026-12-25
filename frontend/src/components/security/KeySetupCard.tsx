import { useState } from 'react'
import { KeyRound } from 'lucide-react'
import { Input } from '@ui-sdk/react/input'
import { Button } from '../ui/button'
import { Switch, SwitchThumb } from '@ui-sdk/react/switch'
import { UnlockKeyGenerator } from './UnlockKeyGenerator'
import type { KeyStorageMode } from './CloudKeyManagerPanel'

interface Props {
  providerLabel: string
  defaultStorageMode: KeyStorageMode
  defaultIdleMinutes: number
  showEncryptionToggle?: boolean
  busy: boolean
  onSetup: (
    passphrase: string,
    mode: KeyStorageMode,
    idleMinutes: number,
    encryptionEnabled?: boolean,
  ) => Promise<boolean>
}

export function KeySetupCard({
  providerLabel,
  defaultStorageMode,
  defaultIdleMinutes,
  showEncryptionToggle = false,
  busy,
  onSetup,
}: Props) {
  const [passphrase, setPassphrase] = useState('')
  const [confirmPass, setConfirmPass] = useState('')
  const [storageMode, setStorageMode] = useState<KeyStorageMode>(defaultStorageMode)
  const [idleMinutes, setIdleMinutes] = useState(String(defaultIdleMinutes))
  const [encryptOnSetup, setEncryptOnSetup] = useState(true)

  return (
    <div className="rounded-2xl border border-border bg-card p-5 max-w-2xl space-y-4">
      <div className="flex items-start gap-3">
        <div className="h-10 w-10 rounded-xl bg-[#4FB8B2]/12 flex items-center justify-center shrink-0">
          <KeyRound className="w-5 h-5 text-[#17595d] dark:text-[#60d7cf]" />
        </div>
        <div>
          <h2 className="text-sm font-semibold text-foreground">
            Configure {providerLabel} unlock key
          </h2>
          <p className="text-xs text-muted-foreground mt-1">
            Every encrypted file uses its own random AES-256-GCM key wrapped by this unlock key
            (PBKDF2-HMAC-SHA256, 210,000 iterations). Store a copy safely; losing it makes
            encrypted backups unrecoverable.
          </p>
        </div>
      </div>

      <UnlockKeyGenerator
        disabled={busy}
        onUseKey={(val) => {
          setPassphrase(val)
          setConfirmPass(val)
        }}
      />

      <form
        onSubmit={async (e) => {
          e.preventDefault()
          if (passphrase !== confirmPass) return
          const ok = await onSetup(
            passphrase,
            storageMode,
            Number(idleMinutes) || 0,
            showEncryptionToggle ? encryptOnSetup : undefined,
          )
          if (ok) {
            setPassphrase('')
            setConfirmPass('')
          }
        }}
        className="space-y-3"
      >
        <div className="grid sm:grid-cols-2 gap-3">
          <label className="space-y-1 text-xs">
            <span className="text-muted-foreground">Unlock key (min 8 chars)</span>
            <Input
              type="password"
              value={passphrase}
              onChange={(e) => setPassphrase(e.target.value)}
              minLength={8}
              required
              className="h-9 text-xs"
            />
          </label>
          <label className="space-y-1 text-xs">
            <span className="text-muted-foreground">Confirm unlock key</span>
            <Input
              type="password"
              value={confirmPass}
              onChange={(e) => setConfirmPass(e.target.value)}
              minLength={8}
              required
              className="h-9 text-xs"
            />
          </label>
        </div>

        <div className="grid sm:grid-cols-2 gap-2 text-xs">
          <button
            type="button"
            onClick={() => setStorageMode('stored')}
            className={`rounded-xl border p-3 text-left transition-colors cursor-pointer ${
              storageMode === 'stored'
                ? 'border-[#4FB8B2] bg-[#4FB8B2]/10'
                : 'border-border hover:bg-muted/40'
            }`}
          >
            <span className="font-medium text-foreground block">Stored encrypted (auto-backup)</span>
            <span className="text-muted-foreground text-[11px]">
              Wrapped with server Vault key so background sync resumes after restart.
            </span>
          </button>
          <button
            type="button"
            onClick={() => setStorageMode('memory_only')}
            className={`rounded-xl border p-3 text-left transition-colors cursor-pointer ${
              storageMode === 'memory_only'
                ? 'border-[#4FB8B2] bg-[#4FB8B2]/10'
                : 'border-border hover:bg-muted/40'
            }`}
          >
            <span className="font-medium text-foreground block">Memory-only (strict)</span>
            <span className="text-muted-foreground text-[11px]">
              Never stored on disk. Requires manual unlock after restart.
            </span>
          </button>
        </div>

        {storageMode === 'memory_only' && (
          <label className="space-y-1 text-xs block max-w-xs">
            <span className="text-muted-foreground">Idle auto-lock (minutes, 0 = disabled)</span>
            <Input
              type="number"
              min={0}
              value={idleMinutes}
              onChange={(e) => setIdleMinutes(e.target.value)}
              className="h-8 text-xs font-mono"
            />
          </label>
        )}

        {showEncryptionToggle && (
          <div className="flex items-center justify-between rounded-xl border border-border/70 bg-muted/25 px-3.5 py-2.5 text-xs">
            <div>
              <span className="font-medium text-foreground block">Encrypt new uploads immediately</span>
              <span className="text-muted-foreground text-[11px]">
                Existing plaintext files in {providerLabel} remain readable.
              </span>
            </div>
            <Switch
              checked={encryptOnSetup}
              onCheckedChange={setEncryptOnSetup}
              aria-label="Enable encryption for new uploads"
              className="[--ui-primary:#4FB8B2] [--ui-primary-foreground:#042f2e] [--ui-muted:var(--muted)]"
            >
              <SwitchThumb />
            </Switch>
          </div>
        )}

        <Button
          type="submit"
          size="sm"
          disabled={busy || passphrase !== confirmPass || passphrase.length < 8}
          className="h-8 rounded-full px-4 text-xs"
        >
          Save unlock key
        </Button>
      </form>
    </div>
  )
}
