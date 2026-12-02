import { useState } from 'react'
import { createFileRoute } from '@tanstack/react-router'
import { Tabs, TabsList, TabsPanel, TabsTab } from '@ui-sdk/react/tabs'
import { FolderSync, HardDrive, Layers, Plus, RefreshCw, Settings2 } from 'lucide-react'
import { Button } from '../../components/ui/button'
import { useAuth } from '../../hooks/useAuth'
import { useGDriveData } from '../../components/gdrive/useGDriveData'
import { QuotaOverviewBanner } from '../../components/gdrive/QuotaOverviewBanner'
import { RoutingStrategyBar } from '../../components/gdrive/RoutingStrategyBar'
import { QuotaTrackerGrid } from '../../components/gdrive/QuotaTrackerGrid'
import { GDriveFileExplorer } from '../../components/gdrive/GDriveFileExplorer'
import { GDriveSharesTable } from '../../components/gdrive/GDriveSharesTable'
import { ConnectAccountDialog } from '../../components/gdrive/ConnectAccountDialog'
import { PoolSettingsDialog } from '../../components/gdrive/PoolSettingsDialog'
import { ShareToGDriveDialog } from '../../components/gdrive/ShareToGDriveDialog'

const API_BASE = import.meta.env.VITE_API_BASE ?? '/api'

export const Route = createFileRoute('/admin/gdrive')({
  component: GDrivePage,
  head: () => ({ meta: [{ title: 'Google Drive Pool | GravSpace' }] }),
})

function GDrivePage() {
  const { authFetch } = useAuth()
  const [activeTab, setActiveTab] = useState<'overview' | 'files' | 'shares'>('overview')
  const [openConnect, setOpenConnect] = useState(false)
  const [openSettings, setOpenSettings] = useState(false)
  const [openShareDialog, setOpenShareDialog] = useState(false)

  const {
    overview,
    files,
    shares,
    queue,
    buckets,
    prefix,
    setPrefix,
    search,
    setSearch,
    accountFilter,
    setAccountFilter,
    loading,
    syncingDrive,
    uploading,
    refreshAll,
    loadSharesAndQueue,
    updateSettings,
    startOAuthConnect,
    connectManualAccount,
    refreshAccountQuota,
    updateAccount,
    deleteAccount,
    syncDrive,
    uploadFiles,
    createFolder,
    deleteFile,
    downloadFile,
    toggleShare,
    reconcileShare,
    deleteShare,
    retryQueue,
    clearCompletedQueue,
  } = useGDriveData({ apiBase: API_BASE, authFetch })

  const accounts = overview?.accounts ?? []
  const settings = overview?.settings
  const rootFolderName = settings?.root_folder_name || 'gDrive'

  return (
    <div className="flex-1 flex flex-col overflow-hidden bg-slate-50/50 dark:bg-slate-950/50">
      <header className="min-h-14 py-2 sm:py-0 border-b bg-card/70 backdrop-blur-md px-4 sm:px-6 flex flex-wrap items-center justify-between gap-2.5 sticky top-0 z-10 shrink-0">
        <div className="flex items-center gap-2.5 min-w-0">
          <div className="h-8 w-8 rounded-lg bg-muted border flex items-center justify-center shrink-0">
            <HardDrive className="w-4 h-4 text-foreground" />
          </div>
          <div className="min-w-0">
            <h1 className="text-sm font-semibold tracking-tight truncate">
              Google Drive Multi-Account Pool
            </h1>
            <p className="hidden sm:block text-xs text-muted-foreground truncate">
              Unified quota aggregation, automatic upload routing, /{rootFolderName} explorer, and bucket sharing.
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button
            type="button"
            variant="ghost"
            size="icon"
            onClick={refreshAll}
            disabled={loading}
            className="h-8 w-8"
            aria-label="Refresh gDrive overview"
            title="Refresh"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? 'animate-spin' : ''}`} />
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={syncDrive}
            disabled={syncingDrive}
            className="h-8 text-xs gap-1.5"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${syncingDrive ? 'animate-spin' : ''}`} />
            {syncingDrive ? 'Syncing Drive...' : 'Sync Drive'}
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => setOpenSettings(true)}
            className="h-8 text-xs gap-1.5"
          >
            <Settings2 className="w-3.5 h-3.5" />
            Pool Settings
          </Button>
          <Button type="button" size="sm" onClick={() => setOpenConnect(true)} className="h-8 text-xs gap-1.5">
            <Plus className="w-3.5 h-3.5" />
            Connect Account
          </Button>
        </div>
      </header>

      <main className="flex-1 overflow-auto p-3.5 sm:p-5">
        <div className="max-w-7xl w-full mx-auto space-y-4">
          <QuotaOverviewBanner
            summary={overview?.summary}
            accounts={accounts}
            rootFolderName={rootFolderName}
          />

          <RoutingStrategyBar
            settings={settings}
            onChangeStrategy={(routing_strategy) => updateSettings({ routing_strategy })}
          />

          <Tabs value={activeTab} onValueChange={(v) => v && setActiveTab(v as any)}>
            <TabsList
              aria-label="Google Drive workspace sections"
              className="gap-1 border-b border-border/80"
            >
              <TabsTab value="overview" className="gap-1.5 text-xs">
                <HardDrive className="w-3.5 h-3.5" />
                Quota Tracker ({accounts.length})
              </TabsTab>
              <TabsTab value="files" className="gap-1.5 text-xs">
                <Layers className="w-3.5 h-3.5" />
                /{rootFolderName} Files
              </TabsTab>
              <TabsTab value="shares" className="gap-1.5 text-xs">
                <FolderSync className="w-3.5 h-3.5" />
                Bucket Shares ({shares.length})
              </TabsTab>
            </TabsList>

            <TabsPanel value="overview">
              <QuotaTrackerGrid
                accounts={accounts}
                strategy={settings?.routing_strategy ?? 'most_available'}
                rootFolderName={rootFolderName}
                onRefreshAccount={refreshAccountQuota}
                onUpdateAccount={updateAccount}
                onDeleteAccount={deleteAccount}
              />
            </TabsPanel>

            <TabsPanel value="files">
              <GDriveFileExplorer
                rootFolderName={rootFolderName}
                files={files}
                accounts={accounts}
                prefix={prefix}
                search={search}
                accountFilter={accountFilter}
                uploading={uploading}
                syncingDrive={syncingDrive}
                onPrefixChange={setPrefix}
                onSearchChange={setSearch}
                onAccountFilterChange={setAccountFilter}
                onUploadFiles={uploadFiles}
                onCreateFolder={createFolder}
                onSyncDrive={syncDrive}
                onDownload={downloadFile}
                onDelete={deleteFile}
              />
            </TabsPanel>

            <TabsPanel value="shares">
              <GDriveSharesTable
                shares={shares}
                queue={queue}
                rootFolderName={rootFolderName}
                onOpenNewShare={() => setOpenShareDialog(true)}
                onToggleShare={toggleShare}
                onReconcileShare={reconcileShare}
                onDeleteShare={deleteShare}
                onRetryQueue={retryQueue}
                onClearCompleted={clearCompletedQueue}
              />
            </TabsPanel>
          </Tabs>
        </div>
      </main>

      <ConnectAccountDialog
        open={openConnect}
        onClose={() => setOpenConnect(false)}
        settings={settings}
        onSaveOAuth={(patch) => updateSettings(patch)}
        onStartOAuth={startOAuthConnect}
        onConnectManual={connectManualAccount}
      />

      <PoolSettingsDialog
        open={openSettings}
        onClose={() => setOpenSettings(false)}
        settings={settings}
        onSave={(patch) => updateSettings(patch)}
      />

      <ShareToGDriveDialog
        open={openShareDialog}
        onClose={() => setOpenShareDialog(false)}
        onSuccess={loadSharesAndQueue}
        buckets={buckets}
        rootFolderName={rootFolderName}
        authFetch={authFetch}
        apiBase={API_BASE}
      />
    </div>
  )
}
