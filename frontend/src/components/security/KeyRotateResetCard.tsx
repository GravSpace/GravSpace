import { useState } from 'react'
import { RefreshCw } from 'lucide-react'
import { Input } from '@ui-sdk/react/input'
import { Button } from '../ui/button'
import { UnlockKeyGenerator } from './UnlockKeyGenerator'
import type { KeyStatus } from './CloudKeyManagerPanel'

interface Props {
  providerLabel: string
  status: KeyStatus
  busy: boolean
  onRotate: (oldPassphrase: string, newPassphrase: string) => Promise<boolean>
  onReset: (newPassphrase: string) => Promise<boolean>
}

export function KeyRotateResetCard({ providerLabel, status, busy, onRotate, onReset }: Props) {
  const [keyAction, setKeyAction] = useState<'rotate' | 'reset'>('rotate')
  const [oldPass, setOldPass] = useState('')
  const [newPass, setNewPass] = useState('')
  const [confirmResetPass, setConfirmResetPass] = useState('')
  const [confirmingReset, setConfirmingReset] = useState(false)

  return (
    <div className="rounded-2xl border border-border bg-card p-5 space-y-4">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <RefreshCw className="w-4 h-4 text-[#4FB8B2]" />
          <h2 className="text-sm font-semibold text-foreground">
            {keyAction === 'rotate' ? 'Rotate unlock key' : 'Reset via active key'}
          </h2>
        </div>
        <div className="inline-flex rounded-full border border-border p-0.5 text-[11px]">
          <button
            type="button"
            onClick={() => {
              setKeyAction('rotate')
              setConfirmingReset(false)
            }}
            className={`px-2.5 py-0.5 rounded-full transition-colors cursor-pointer ${
              keyAction === 'rotate'
                ? 'bg-muted text-foreground font-medium'
                : 'text-muted-foreground hover:text-foreground'
            }`}
          >
            Rotate
          </button>
          <button
            type="button"
            onClick={() => {
              setKeyAction('reset')
              setConfirmingReset(false)
            }}
            className={`px-2.5 py-0.5 rounded-full transition-colors cursor-pointer ${
              keyAction === 'reset'
                ? 'bg-muted text-foreground font-medium'
                : 'text-muted-foreground hover:text-foreground'
            }`}
          >
            Reset
          </button>
        </div>
      </div>

      <UnlockKeyGenerator
        disabled={busy || (keyAction === 'reset' && !status.is_unlocked)}
        onUseKey={(val) => {
          setNewPass(val)
          setConfirmResetPass(val)
          setConfirmingReset(false)
        }}
      />

      {keyAction === 'rotate' ? (
        <>
          <p className="text-xs text-muted-foreground">
            Re-wraps each file&apos;s DEK with a new key without re-uploading files to {providerLabel}.
          </p>
          <form
            onSubmit={async (e) => {
              e.preventDefault()
              if (await onRotate(oldPass, newPass)) {
                setOldPass('')
                setNewPass('')
              }
            }}
            className="space-y-3"
          >
            <Input
              type="password"
              value={oldPass}
              onChange={(e) => setOldPass(e.target.value)}
              placeholder="Current unlock key"
              required
              className="h-9 text-xs"
            />
            <Input
              type="password"
              value={newPass}
              onChange={(e) => setNewPass(e.target.value)}
              placeholder="New unlock key (min 8 chars)"
              minLength={8}
              required
              className="h-9 text-xs"
            />
            <Button
              type="submit"
              variant="outline"
              size="sm"
              disabled={busy || newPass.length < 8}
              className="h-8 rounded-full px-3.5 text-xs"
            >
              Rotate &amp; re-wrap DEKs
            </Button>
          </form>
        </>
      ) : (
        <>
          <p className="text-xs text-muted-foreground">
            {status.is_unlocked
              ? 'Set a new unlock key without the old one while the active KEK is unlocked in memory. All file DEKs are re-wrapped and the previous passphrase stops working immediately.'
              : status.storage_mode === 'stored'
                ? 'Key is locked. Unlock it first, or restart the server to reload the stored KEK into memory before resetting.'
                : 'Key is locked in memory-only mode. Unlock it first to reset without the old passphrase.'}
          </p>
          <form
            onSubmit={async (e) => {
              e.preventDefault()
              if (!status.is_unlocked || newPass.trim().length < 8 || newPass !== confirmResetPass) return
              if (!confirmingReset) {
                setConfirmingReset(true)
                return
              }
              if (await onReset(newPass)) {
                setNewPass('')
                setConfirmResetPass('')
                setConfirmingReset(false)
              }
            }}
            className="space-y-3"
          >
            <Input
              type="password"
              value={newPass}
              onChange={(e) => {
                setNewPass(e.target.value)
                setConfirmingReset(false)
              }}
              placeholder="New unlock key (min 8 chars)"
              minLength={8}
              disabled={!status.is_unlocked || busy}
              required
              className="h-9 text-xs"
            />
            <Input
              type="password"
              value={confirmResetPass}
              onChange={(e) => {
                setConfirmResetPass(e.target.value)
                setConfirmingReset(false)
              }}
              placeholder="Confirm new unlock key"
              minLength={8}
              disabled={!status.is_unlocked || busy}
              required
              className="h-9 text-xs"
            />
            {confirmResetPass && newPass !== confirmResetPass && (
              <p className="text-[11px] text-amber-600 dark:text-amber-400">
                New unlock keys do not match.
              </p>
            )}
            <div className="flex items-center gap-2">
              <Button
                type="submit"
                variant={confirmingReset ? 'default' : 'outline'}
                size="sm"
                disabled={
                  busy ||
                  !status.is_unlocked ||
                  newPass.trim().length < 8 ||
                  newPass !== confirmResetPass
                }
                className="h-8 rounded-full px-3.5 text-xs"
              >
                {confirmingReset ? 'Confirm reset & re-wrap DEKs' : 'Reset unlock key'}
              </Button>
              {confirmingReset && (
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  disabled={busy}
                  onClick={() => setConfirmingReset(false)}
                  className="h-8 rounded-full text-xs"
                >
                  Cancel
                </Button>
              )}
            </div>
          </form>
        </>
      )}
    </div>
  )
}
