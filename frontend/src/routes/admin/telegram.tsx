import { useRef, useState } from 'react'
import { createFileRoute } from '@tanstack/react-router'
import { Tabs, TabsList, TabsPanel, TabsTab } from '@ui-sdk/react/tabs'
import { FolderSync, KeyRound, Layers, Plus, RefreshCw, Send, Settings2, Users } from 'lucide-react'
import { Button } from '../../components/ui/button'
import { AdminPageHeader } from '../../components/AdminPageHeader'
import { useAuth } from '../../hooks/useAuth'
import { useFederationStream } from '../../hooks/useFederationStream'
import { useTelegramData } from '../../components/telegram/useTelegramData'
import { useTelegramKeys } from '../../components/telegram/useTelegramKeys'
import { TelegramStatusBanner } from '../../components/telegram/TelegramStatusBanner'
import { TelegramAccountsGrid } from '../../components/telegram/TelegramAccountsGrid'
import { ConnectTelegramDialog } from '../../components/telegram/ConnectTelegramDialog'
import { EncryptionKeyPanel } from '../../components/telegram/EncryptionKeyPanel'
import { TelegramFileExplorer } from '../../components/telegram/TelegramFileExplorer'
import { TelegramSharesTable } from '../../components/telegram/TelegramSharesTable'
import { TelegramSettingsDialog } from '../../components/telegram/TelegramSettingsDialog'
import { CreateTelegramShareDialog } from '../../components/telegram/CreateTelegramShareDialog'

const API_BASE = import.meta.env.VITE_API_BASE ?? '/api'

export const Route = createFileRoute('/admin/telegram')({
  component: TelegramDrivePage,
  head: () => ({ meta: [{ title: 'Telegram Drive | GravSpace' }] }),
})

function TelegramDrivePage() {
  const { authFetch } = useAuth()
  const [activeTab, setActiveTab] = useState<'accounts' | 'files' | 'shares' | 'keys'>('accounts')
  const [openConnect, setOpenConnect] = useState(false)
  const [openSettings, setOpenSettings] = useState(false)
  const [openNewShare, setOpenNewShare] = useState(false)

  const tg = useTelegramData({ apiBase: API_BASE, authFetch })
  const keys = useTelegramKeys({
    apiBase: API_BASE,
    authFetch,
    onUpdated: () => { void tg.loadOverview(); void tg.loadSharesAndQueue() },
  })

  const lastSseRefreshRef = useRef(0)
  useFederationStream({
    onEvent: (msg) => {
      if (!msg.event.startsWith('telegram_')) return
      const now = Date.now()
      if (now - lastSseRefreshRef.current < 1000) return
      lastSseRefreshRef.current = now
      void tg.loadOverview()
      void tg.loadSharesAndQueue()
      void keys.loadKeyDetails()
      if (msg.event === 'telegram_files_synced') {
        void tg.loadFiles()
      }
    },
  })

  const accounts = tg.overview?.accounts ?? []
  const settings = tg.overview?.settings
  const keyStatus = keys.details?.status ?? tg.overview?.key_status

  return (
    <div className="flex-1 flex flex-col overflow-hidden bg-slate-50/50 dark:bg-slate-950/50">
      <AdminPageHeader
        title="Telegram Drive Pool"
        description="Encrypted multi-account cloud backup over Telegram MTProto with automatic splitting above 2 GB."
        icon={<Send className="w-4 h-4 text-[#4FB8B2]" />}
        actions={
          <>
            <Button type="button" variant="ghost" size="icon" onClick={tg.refreshAll} disabled={tg.loading} className="h-8 w-8" aria-label="Refresh Telegram Drive">
              <RefreshCw className={`w-3.5 h-3.5 ${tg.loading ? 'animate-spin' : ''}`} />
            </Button>
            <Button type="button" variant="outline" size="sm" onClick={() => setOpenSettings(true)} className="h-8 text-xs gap-1.5">
              <Settings2 className="w-3.5 h-3.5" /> Pool Settings
            </Button>
            <Button type="button" size="sm" onClick={() => setOpenConnect(true)} className="h-8 text-xs gap-1.5">
              <Plus className="w-3.5 h-3.5" /> Connect Account
            </Button>
          </>
        }
      />

      <main className="flex-1 overflow-auto p-3.5 sm:p-5">
        <div className="max-w-7xl w-full mx-auto space-y-4">
          <TelegramStatusBanner
            summary={tg.overview?.summary}
            keyStatus={keyStatus}
            onManageKey={() => setActiveTab('keys')}
          />

          <Tabs value={activeTab} onValueChange={(v) => v && setActiveTab(v as typeof activeTab)}>
            <TabsList aria-label="Telegram Drive sections" className="gap-1 border-b border-border/80">
              <TabsTab value="accounts" className="gap-1.5 text-xs">
                <Users className="w-3.5 h-3.5" /> Accounts ({accounts.length})
              </TabsTab>
              <TabsTab value="files" className="gap-1.5 text-xs">
                <Layers className="w-3.5 h-3.5" /> Files ({tg.overview?.summary.total_files ?? 0})
              </TabsTab>
              <TabsTab value="shares" className="gap-1.5 text-xs">
                <FolderSync className="w-3.5 h-3.5" /> Backup Rules ({tg.shares.length})
              </TabsTab>
              <TabsTab value="keys" className="gap-1.5 text-xs">
                <KeyRound className="w-3.5 h-3.5" /> Encryption Key
              </TabsTab>
            </TabsList>

            <TabsPanel value="accounts">
              <TelegramAccountsGrid
                accounts={accounts}
                strategy={settings?.routing_strategy ?? 'least_used'}
                onUpdateAccount={tg.updateAccount}
                onDeleteAccount={tg.deleteAccount}
                onConnect={() => setOpenConnect(true)}
              />
            </TabsPanel>

            <TabsPanel value="files">
              <TelegramFileExplorer
                files={tg.files}
                accounts={accounts}
                buckets={tg.buckets}
                totalEstimate={tg.totalEstimate}
                hasMore={tg.hasMore}
                loadingMore={tg.loadingMore}
                syncing={tg.syncing}
                prefix={tg.prefix}
                search={tg.search}
                accountFilter={tg.accountFilter}
                originFilter={tg.originFilter}
                uploading={tg.uploading}
                keyUnlocked={Boolean(keyStatus?.is_unlocked)}
                onPrefixChange={tg.setPrefix}
                onSearchChange={tg.setSearch}
                onAccountFilterChange={tg.setAccountFilter}
                onOriginFilterChange={tg.setOriginFilter}
                onLoadMore={tg.loadMore}
                onSyncNow={tg.triggerSync}
                onUploadFiles={tg.uploadFiles}
                onCreateFolder={tg.createFolder}
                onDownload={tg.downloadFile}
                onDelete={tg.deleteFile}
                onRestore={tg.startRestore}
              />
            </TabsPanel>

            <TabsPanel value="shares">
              <TelegramSharesTable
                shares={tg.shares}
                queue={tg.queue}
                onNewShare={() => setOpenNewShare(true)}
                onToggleShare={tg.toggleShare}
                onReconcileShare={tg.reconcileShare}
                onDeleteShare={tg.deleteShare}
                onRetryQueue={tg.retryQueue}
                onClearCompleted={tg.clearCompletedQueue}
              />
            </TabsPanel>

            <TabsPanel value="keys">
              <EncryptionKeyPanel
                details={keys.details}
                busy={keys.busy}
                onSetup={keys.setupKey}
                onUnlock={keys.unlockKey}
                onLock={keys.lockKey}
                onVerify={keys.verifyKey}
                onRotate={keys.rotateKey}
                onReset={keys.resetKey}
                onUpdateMode={(mode, idleMinutes) => tg.updateSettings({ key_storage_mode: mode, idle_lock_minutes: idleMinutes }).then((ok) => { void keys.loadKeyDetails(); return ok })}
              />
            </TabsPanel>
          </Tabs>
        </div>
      </main>

      <ConnectTelegramDialog
        open={openConnect}
        onClose={() => setOpenConnect(false)}
        onConnected={() => { void tg.refreshAll() }}
        settings={settings}
        apiBase={API_BASE}
        authFetch={authFetch}
      />
      <TelegramSettingsDialog
        open={openSettings}
        onClose={() => setOpenSettings(false)}
        settings={settings}
        onSave={tg.updateSettings}
      />
      <CreateTelegramShareDialog
        open={openNewShare}
        onClose={() => setOpenNewShare(false)}
        onCreated={() => { void tg.loadSharesAndQueue() }}
        buckets={tg.buckets}
        apiBase={API_BASE}
        authFetch={authFetch}
      />
    </div>
  )
}
