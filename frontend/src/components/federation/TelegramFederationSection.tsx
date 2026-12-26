import { useState } from 'react'
import { Link } from '@tanstack/react-router'
import { KeyRound, Send } from 'lucide-react'
import { Button } from '../ui/button'
import { TelegramSharesTable } from '../telegram/TelegramSharesTable'
import { CreateTelegramShareDialog } from '../telegram/CreateTelegramShareDialog'
import { useFederationStream } from '../../hooks/useFederationStream'
import { useTelegramData } from '../telegram/useTelegramData'

interface Props {
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  localBuckets: string[]
  mode: 'shares' | 'queue'
}

export function TelegramFederationSection({ apiBase, authFetch, localBuckets, mode }: Props) {
  const tg = useTelegramData({ apiBase, authFetch })
  const [openCreate, setOpenCreate] = useState(false)
  const keyUnlocked = Boolean(tg.overview?.key_status.is_unlocked)

  useFederationStream({
    onEvent: (msg) => {
      if (msg.event.startsWith('telegram_')) {
        void tg.loadOverview()
        void tg.loadSharesAndQueue()
      }
    },
  })

  if (mode === 'shares') {
    return (
      <div className="space-y-3 pt-2">
        <div className="flex flex-wrap items-center justify-between gap-2 px-0.5">
          <div className="flex items-center gap-2 text-xs font-medium text-foreground">
            <Send className="w-3.5 h-3.5 text-[#4FB8B2]" />
            <span>Telegram Drive encrypted backups ({tg.shares.length})</span>
            {!keyUnlocked && (
              <span className="inline-flex items-center gap-1 text-[11px] text-amber-600 dark:text-amber-400">
                <KeyRound className="w-3 h-3" /> Key locked
              </span>
            )}
          </div>
          <Link to="/admin/telegram" className="text-xs text-muted-foreground hover:text-foreground underline underline-offset-4">
            Open Telegram Drive &amp; key settings
          </Link>
        </div>

        <TelegramSharesTable
          shares={tg.shares}
          queue={tg.queue.slice(0, 10)}
          onNewShare={() => setOpenCreate(true)}
          onToggleShare={tg.toggleShare}
          onReconcileShare={tg.reconcileShare}
          onDeleteShare={tg.deleteShare}
          onRetryQueue={tg.retryQueue}
          onClearCompleted={tg.clearCompletedQueue}
        />

        <CreateTelegramShareDialog
          open={openCreate}
          onClose={() => setOpenCreate(false)}
          onCreated={() => { void tg.loadSharesAndQueue() }}
          buckets={localBuckets.length > 0 ? localBuckets : tg.buckets}
          apiBase={apiBase}
          authFetch={authFetch}
        />
      </div>
    )
  }

  return (
    <div className="space-y-2.5">
      {!keyUnlocked && (
        <div className="flex items-center justify-between gap-2 rounded-lg border border-amber-500/30 bg-amber-500/10 px-3.5 py-2 text-xs text-amber-700 dark:text-amber-300">
          <span className="inline-flex items-center gap-1.5">
            <KeyRound className="w-3.5 h-3.5" /> Telegram encryption key is locked. Encrypted backup tasks wait until unlocked.
          </span>
          <Link to="/admin/telegram">
            <Button type="button" variant="outline" size="sm" className="h-7 text-xs">Unlock key</Button>
          </Link>
        </div>
      )}
      <TelegramSharesTable
        shares={tg.shares}
        queue={tg.queue}
        onNewShare={() => setOpenCreate(true)}
        onToggleShare={tg.toggleShare}
        onReconcileShare={tg.reconcileShare}
        onDeleteShare={tg.deleteShare}
        onRetryQueue={tg.retryQueue}
        onClearCompleted={tg.clearCompletedQueue}
      />
      <CreateTelegramShareDialog
        open={openCreate}
        onClose={() => setOpenCreate(false)}
        onCreated={() => { void tg.loadSharesAndQueue() }}
        buckets={localBuckets.length > 0 ? localBuckets : tg.buckets}
        apiBase={apiBase}
        authFetch={authFetch}
      />
    </div>
  )
}
