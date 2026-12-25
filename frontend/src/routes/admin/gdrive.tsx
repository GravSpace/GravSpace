import { useState } from 'react'
import { createFileRoute } from '@tanstack/react-router'
import { Tabs, TabsList, TabsPanel, TabsTab } from '@ui-sdk/react/tabs'
import { FolderSync, HardDrive, KeyRound, Layers, Plus, RefreshCw, Settings2 } from 'lucide-react'
import { Button } from '../../components/ui/button'
import { useAuth } from '../../hooks/useAuth'
import { useGDriveData } from '../../components/gdrive/useGDriveData'
import { useGDriveKeys } from '../../components/gdrive/useGDriveKeys'
import { useGDriveRestoreJobs } from '../../components/gdrive/useGDriveRestoreJobs'
import { CloudKeyManagerPanel } from '../../components/security/CloudKeyManagerPanel'
import { QuotaOverviewBanner } from '../../components/gdrive/QuotaOverviewBanner'
import { RoutingStrategyBar } from '../../components/gdrive/RoutingStrategyBar'
import { QuotaTrackerGrid } from '../../components/gdrive/QuotaTrackerGrid'
import { GDriveFileExplorer } from '../../components/gdrive/GDriveFileExplorer'
import { RestoreJobsPanel } from '../../components/gdrive/RestoreJobsPanel'
import { RestoreJobLogsDialog } from '../../components/gdrive/RestoreJobLogsDialog'
import { GDriveSharesTable } from '../../components/gdrive/GDriveSharesTable'
import { ConnectAccountDialog } from '../../components/gdrive/ConnectAccountDialog'
import { PoolSettingsDialog } from '../../components/gdrive/PoolSettingsDialog'
import { RestoreToBucketDialog, type RestoreTargetSpec } from '../../components/gdrive/RestoreToBucketDialog'
import { ShareToGDriveDialog } from '../../components/gdrive/ShareToGDriveDialog'
import { AdminPageHeader } from '../../components/AdminPageHeader'

const API_BASE = import.meta.env.VITE_API_BASE ?? '/api'

export const Route = createFileRoute('/admin/gdrive')({
  component: GDrivePage,
  head: () => ({ meta: [{ title: 'Google Drive Pool | GravSpace' }] }),
})

function GDrivePage() {
  const { authFetch } = useAuth()
  const [activeTab, setActiveTab] = useState<'overview' | 'files' | 'shares' | 'keys'>('overview')
  const [connectModal, setConnectModal] = useState<{
    open: boolean
    tab: 'oauth' | 'manual'
    email: string | null
  }>({ open: false, tab: 'oauth', email: null })
  const [openSettings, setOpenSettings] = useState(false)
  const [openShareDialog, setOpenShareDialog] = useState(false)
  const [restoreTarget, setRestoreTarget] = useState<RestoreTargetSpec | null>(null)
  const [logsModal, setLogsModal] = useState<{ open: boolean; jobId: number | null }>({ open: false, jobId: null })

  const gdrive = useGDriveData({ apiBase: API_BASE, authFetch })
  const keys = useGDriveKeys({
    apiBase: API_BASE,
    authFetch,
    onUpdated: () => {
      void gdrive.refreshAll()
    },
  })
  const restore = useGDriveRestoreJobs({
    apiBase: API_BASE,
    authFetch,
    accountFilter: gdrive.accountFilter,
    onQueueUpdated: gdrive.loadSharesAndQueue,
  })

  const accounts = gdrive.overview?.accounts ?? []
  const settings = gdrive.overview?.settings
  const rootFolderName = settings?.root_folder_name || 'gDrive'

  return (
    <div className="flex-1 flex flex-col overflow-hidden bg-slate-50/50 dark:bg-slate-950/50">
      <AdminPageHeader
        title="Google Drive Multi-Account Pool"
        description={`Unified quota aggregation, automatic upload routing, /${rootFolderName} explorer, and bucket sharing.`}
        icon={<HardDrive className="w-4 h-4 text-[#4FB8B2]" />}
        actions={
          <>
            <Button
              type="button"
              variant="ghost"
              size="icon"
              onClick={gdrive.refreshAll}
              disabled={gdrive.loading}
              className="h-8 w-8"
              aria-label="Refresh gDrive overview"
              title="Refresh"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${gdrive.loading ? 'animate-spin' : ''}`} />
            </Button>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={gdrive.syncDrive}
              disabled={gdrive.syncingDrive}
              className="h-8 text-xs gap-1.5"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${gdrive.syncingDrive ? 'animate-spin' : ''}`} />
              {gdrive.syncingDrive ? 'Syncing Drive...' : 'Sync Drive'}
            </Button>
            <Button type="button" variant="outline" size="sm" onClick={() => setOpenSettings(true)} className="h-8 text-xs gap-1.5">
              <Settings2 className="w-3.5 h-3.5" />
              Pool Settings
            </Button>
            <Button type="button" size="sm" onClick={() => setConnectModal({ open: true, tab: 'oauth', email: null })} className="h-8 text-xs gap-1.5">
              <Plus className="w-3.5 h-3.5" />
              Connect Account
            </Button>
          </>
        }
      />

      <main className="flex-1 overflow-auto p-3.5 sm:p-5">
        <div className="max-w-7xl w-full mx-auto space-y-4">
          <QuotaOverviewBanner summary={gdrive.overview?.summary} accounts={accounts} rootFolderName={rootFolderName} />
          <RoutingStrategyBar settings={settings} onChangeStrategy={(routing_strategy) => gdrive.updateSettings({ routing_strategy })} />

          <Tabs value={activeTab} onValueChange={(v) => v && setActiveTab(v as any)}>
            <TabsList aria-label="Google Drive workspace sections" className="gap-1 border-b border-border/80">
              <TabsTab value="overview" className="gap-1.5 text-xs">
                <HardDrive className="w-3.5 h-3.5" /> Quota Tracker ({accounts.length})
              </TabsTab>
              <TabsTab value="files" className="gap-1.5 text-xs">
                <Layers className="w-3.5 h-3.5" /> /{rootFolderName} Files
              </TabsTab>
              <TabsTab value="shares" className="gap-1.5 text-xs">
                <FolderSync className="w-3.5 h-3.5" /> Bucket Shares ({gdrive.shares.length})
              </TabsTab>
              <TabsTab value="keys" className="gap-1.5 text-xs">
                <KeyRound className="w-3.5 h-3.5" /> Encryption Key
              </TabsTab>
            </TabsList>

            <TabsPanel value="overview">
              <QuotaTrackerGrid
                accounts={accounts}
                strategy={settings?.routing_strategy ?? 'most_available'}
                rootFolderName={rootFolderName}
                onRefreshAccount={gdrive.refreshAccountQuota}
                onUpdateAccount={gdrive.updateAccount}
                onDeleteAccount={gdrive.deleteAccount}
                onReloginOAuth={(email) => void gdrive.startOAuthConnect(email)}
                onReloginManual={(email) => setConnectModal({ open: true, tab: 'manual', email })}
              />
            </TabsPanel>

            <TabsPanel value="files">
              <GDriveFileExplorer
                rootFolderName={rootFolderName}
                files={gdrive.files}
                accounts={accounts}
                prefix={gdrive.prefix}
                search={gdrive.search}
                accountFilter={gdrive.accountFilter}
                uploading={gdrive.uploading}
                syncingDrive={gdrive.syncingDrive}
                onPrefixChange={gdrive.setPrefix}
                onSearchChange={gdrive.setSearch}
                onAccountFilterChange={gdrive.setAccountFilter}
                onUploadFiles={gdrive.uploadFiles}
                onCreateFolder={gdrive.createFolder}
                onSyncDrive={() => {
                  void gdrive.syncDrive()
                  void restore.loadRestoreFolders()
                }}
                onDownload={gdrive.downloadFile}
                onDelete={gdrive.deleteFile}
                onRestoreItem={(item) => setRestoreTarget({ mode: 'item', file: item, label: item.virtual_path })}
                onRestoreFolder={(pfx) => setRestoreTarget({ mode: 'prefix', sourcePrefix: pfx, label: pfx || rootFolderName })}
                onOpenRestoreLogs={() => setLogsModal({ open: true, jobId: null })}
              />
              <RestoreJobsPanel
                jobs={restore.restoreJobs}
                rootFolderName={rootFolderName}
                onPause={(id) => restore.controlRestoreJob(id, 'pause')}
                onResume={(id) => restore.controlRestoreJob(id, 'resume')}
                onRetry={(id) => restore.controlRestoreJob(id, 'retry')}
                onCancel={(id) => restore.controlRestoreJob(id, 'cancel')}
                onDelete={restore.deleteRestoreJob}
                onOpenLogs={(job) => setLogsModal({ open: true, jobId: job?.id ?? null })}
              />
            </TabsPanel>

            <TabsPanel value="shares">
              <GDriveSharesTable
                shares={gdrive.shares}
                queue={gdrive.queue}
                rootFolderName={rootFolderName}
                onOpenNewShare={() => setOpenShareDialog(true)}
                onToggleShare={gdrive.toggleShare}
                onReconcileShare={gdrive.reconcileShare}
                onDeleteShare={gdrive.deleteShare}
                onRetryQueue={gdrive.retryQueue}
                onClearCompleted={gdrive.clearCompletedQueue}
              />
            </TabsPanel>

            <TabsPanel value="keys">
              <CloudKeyManagerPanel
                providerLabel="Google Drive"
                details={keys.details}
                busy={keys.busy}
                showEncryptionToggle
                onSetup={keys.setupKey}
                onUnlock={keys.unlockKey}
                onLock={keys.lockKey}
                onVerify={keys.verifyKey}
                onRotate={keys.rotateKey}
                onReset={keys.resetKey}
                onUpdateMode={keys.updateMode}
                onToggleEncryption={keys.toggleEncryption}
              />
            </TabsPanel>
          </Tabs>
        </div>
      </main>

      <ConnectAccountDialog
        open={connectModal.open}
        onClose={() => setConnectModal((prev) => ({ ...prev, open: false }))}
        settings={settings}
        onSaveOAuth={(patch) => gdrive.updateSettings(patch)}
        onStartOAuth={gdrive.startOAuthConnect}
        onConnectManual={gdrive.connectManualAccount}
        initialTab={connectModal.tab}
        reloginEmail={connectModal.email}
      />
      <PoolSettingsDialog open={openSettings} onClose={() => setOpenSettings(false)} settings={settings} onSave={(patch) => gdrive.updateSettings(patch)} />
      <ShareToGDriveDialog
        open={openShareDialog}
        onClose={() => setOpenShareDialog(false)}
        onSuccess={gdrive.loadSharesAndQueue}
        buckets={gdrive.buckets}
        rootFolderName={rootFolderName}
        authFetch={authFetch}
        apiBase={API_BASE}
      />
      <RestoreToBucketDialog
        open={restoreTarget !== null}
        target={restoreTarget}
        onClose={() => setRestoreTarget(null)}
        onRestored={() => {
          void gdrive.loadSharesAndQueue()
          void restore.loadRestoreJobs()
        }}
        buckets={gdrive.buckets}
        folders={restore.restoreFolders}
        rootFolderName={rootFolderName}
        accountIdFilter={gdrive.accountFilter}
        authFetch={authFetch}
        apiBase={API_BASE}
      />
      <RestoreJobLogsDialog
        open={logsModal.open}
        job={logsModal.jobId !== null ? restore.restoreJobs.find((j) => j.id === logsModal.jobId) ?? null : null}
        rootFolderName={rootFolderName}
        liveTick={restore.restoreEventTick}
        onClose={() => setLogsModal({ open: false, jobId: null })}
        fetchLogs={restore.fetchRestoreLogs}
        fetchItems={restore.fetchRestoreJobItems}
        onRetryJob={(jobId, itemId) => restore.controlRestoreJob(jobId, 'retry', itemId)}
      />
    </div>
  )
}
