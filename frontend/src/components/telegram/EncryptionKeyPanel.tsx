import { CloudKeyManagerPanel } from '../security/CloudKeyManagerPanel'
import type { TelegramKeyDetailsResponse, TelegramKeyStorageMode } from './telegramTypes'

interface Props {
  details: TelegramKeyDetailsResponse | null
  busy: boolean
  onSetup: (passphrase: string, mode: TelegramKeyStorageMode, idleMinutes: number) => Promise<boolean>
  onUnlock: (passphrase: string) => Promise<boolean>
  onLock: () => Promise<void>
  onVerify: (passphrase: string) => Promise<boolean | null>
  onRotate: (oldPassphrase: string, newPassphrase: string) => Promise<boolean>
  onReset: (newPassphrase: string) => Promise<boolean>
  onUpdateMode: (mode: TelegramKeyStorageMode, idleMinutes: number) => Promise<boolean>
}

export function EncryptionKeyPanel({
  details,
  busy,
  onSetup,
  onUnlock,
  onLock,
  onVerify,
  onRotate,
  onReset,
  onUpdateMode,
}: Props) {
  return (
    <CloudKeyManagerPanel
      providerLabel="Telegram"
      details={details}
      busy={busy}
      onSetup={(passphrase, mode, idleMinutes) => onSetup(passphrase, mode, idleMinutes)}
      onUnlock={onUnlock}
      onLock={onLock}
      onVerify={onVerify}
      onRotate={onRotate}
      onReset={onReset}
      onUpdateMode={onUpdateMode}
    />
  )
}
