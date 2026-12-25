import { KeySetupCard } from './KeySetupCard'
import { KeyStatusCard } from './KeyStatusCard'
import { KeyRotateResetCard } from './KeyRotateResetCard'

export type KeyStorageMode = 'stored' | 'memory_only'

export interface KeyStatus {
  is_initialized: boolean
  is_unlocked: boolean
  storage_mode: KeyStorageMode
  active_version: number
  fingerprint: string
  key_versions: number[]
}

export interface CloudKeyDetails {
  status: KeyStatus
  idle_lock_minutes: number
  encrypted_files: number
  encryption_enabled?: boolean
}

interface Props {
  providerLabel: string
  details: CloudKeyDetails | null
  busy: boolean
  showEncryptionToggle?: boolean
  onSetup: (
    passphrase: string,
    mode: KeyStorageMode,
    idleMinutes: number,
    encryptionEnabled?: boolean,
  ) => Promise<boolean>
  onUnlock: (passphrase: string) => Promise<boolean>
  onLock: () => Promise<void>
  onVerify: (passphrase: string) => Promise<boolean | null>
  onRotate: (oldPassphrase: string, newPassphrase: string) => Promise<boolean>
  onReset: (newPassphrase: string) => Promise<boolean>
  onUpdateMode: (mode: KeyStorageMode, idleMinutes: number) => Promise<boolean>
  onToggleEncryption?: (enabled: boolean) => Promise<boolean>
}

export function CloudKeyManagerPanel({
  providerLabel,
  details,
  busy,
  showEncryptionToggle = false,
  onSetup,
  onUnlock,
  onLock,
  onVerify,
  onRotate,
  onReset,
  onUpdateMode,
  onToggleEncryption,
}: Props) {
  const status = details?.status

  if (!status?.is_initialized) {
    return (
      <KeySetupCard
        providerLabel={providerLabel}
        defaultStorageMode={status?.storage_mode ?? 'stored'}
        defaultIdleMinutes={details?.idle_lock_minutes ?? 0}
        showEncryptionToggle={showEncryptionToggle}
        busy={busy}
        onSetup={onSetup}
      />
    )
  }

  return (
    <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
      <KeyStatusCard
        status={status}
        idleLockMinutes={details?.idle_lock_minutes ?? 0}
        encryptedFiles={details?.encrypted_files ?? 0}
        busy={busy}
        encryptionEnabled={details?.encryption_enabled}
        onToggleEncryption={showEncryptionToggle ? onToggleEncryption : undefined}
        onUnlock={onUnlock}
        onLock={onLock}
        onVerify={onVerify}
        onUpdateMode={onUpdateMode}
      />
      <KeyRotateResetCard
        providerLabel={providerLabel}
        status={status}
        busy={busy}
        onRotate={onRotate}
        onReset={onReset}
      />
    </div>
  )
}
