import { useState } from 'react'
import { createFileRoute } from '@tanstack/react-router'
import { Button } from '@/components/ui/button'
import { useAuth } from '@/hooks/useAuth'
import { useFederationStream } from '@/hooks/useFederationStream'
import { Network, Plus, RefreshCw, Send, Server, UploadCloud } from 'lucide-react'
import { ConfirmActionDialog } from '@/components/federation/ConfirmActionDialog'
import { ConnectPeerDialog } from '@/components/federation/ConnectPeerDialog'
import { CreateShareDialog } from '@/components/federation/CreateShareDialog'
import { FederationMetricsBanner } from '@/components/federation/FederationMetricsBanner'
import { FederationTabsBar } from '@/components/federation/FederationTabsBar'
import { GDriveQueueTable } from '@/components/federation/GDriveQueueTable'
import { NodeNetworkCard } from '@/components/federation/NodeNetworkCard'
import { PeerFormDialog } from '@/components/federation/PeerFormDialog'
import { PeersTable } from '@/components/federation/PeersTable'
import { QueueTable } from '@/components/federation/QueueTable'
import { ShareFormDialog } from '@/components/federation/ShareFormDialog'
import { SharesTable } from '@/components/federation/SharesTable'
import { TelegramFederationSection } from '@/components/federation/TelegramFederationSection'
import { useFederationData } from '@/components/federation/useFederationData'
import type { EditingShareTarget, RemoteServer } from '@/components/federation/federationTypes'

const API_BASE = import.meta.env.VITE_API_BASE ?? '/api'

export const Route = createFileRoute('/admin/federation')({
  component: FederationPage,
  head: () => ({ meta: [{ title: 'Federation & Sync | GravSpace' }] }),
})

function FederationPage() {
  const { authFetch } = useAuth()
  const [activeTab, setActiveTab] = useState<'shares' | 'peers' | 'queue'>('shares')
  const [queueSource, setQueueSource] = useState<'peer' | 'gdrive' | 'telegram'>('peer')
  const [searchQuery, setSearchQuery] = useState('')
  const [openConnectPeer, setOpenConnectPeer] = useState(false)
  const [editingPeer, setEditingPeer] = useState<RemoteServer | null>(null)
  const [openCreateShare, setOpenCreateShare] = useState(false)
  const [editingShare, setEditingShare] = useState<EditingShareTarget>(null)

  const {
    peers, shares, gdriveShares, gdriveOverview,
    queue, queueLimit, setQueueLimit, setQueuePage, queueStatus, setQueueStatus, queueMeta,
    gdriveQueue, gdriveQueueLimit, setGDriveQueueLimit, setGDriveQueuePage,
    gdriveQueueStatus, setGDriveQueueStatus, gdriveQueueMeta,
    localBuckets, loading, pingingId, reconcilingId, pendingDelete, setPendingDelete,
    loadData, scheduleStreamRefresh, handlePingPeer, handleToggleShare, handleToggleGDriveShare,
    executePendingDelete, handleReconcile, handleReconcileGDrive, handleRetryQueue, handleClearCompleted,
  } = useFederationData({ apiBase: API_BASE, authFetch, activeTab, searchQuery })

  const { isConnected } = useFederationStream({
    onEvent: (msg) => scheduleStreamRefresh(msg.event),
  })

  const peerPending = queueMeta.counts.pending + queueMeta.counts.syncing + queueMeta.counts.failed
  const gdrivePending =
    gdriveQueueMeta.counts.pending + gdriveQueueMeta.counts.syncing + gdriveQueueMeta.counts.failed
  const pendingQueueCount = peerPending + gdrivePending
  const failedQueueCount = queueMeta.counts.failed + gdriveQueueMeta.counts.failed
  const onlinePeersCount = peers.filter((p) => p.status === 'healthy').length
  const totalSharesCount = shares.length + gdriveShares.length
  const totalQueueCount = queueMeta.counts.all + gdriveQueueMeta.counts.all
  const gdriveRootFolder = gdriveOverview?.settings.root_folder_name || 'gDrive'

  const searchPlaceholder =
    activeTab === 'shares'
      ? 'Filter shares by rule name, local bucket, prefix, peer or gDrive target...'
      : activeTab === 'peers'
        ? 'Filter peers by server name, endpoint URL, or health status...'
        : 'Filter outbox tasks by object key, bucket, action, or error...'

  return (
    <div className="flex-1 flex flex-col overflow-hidden bg-slate-50/50 dark:bg-slate-950/50">
      <header className="min-h-14 h-auto py-2.5 sm:py-0 border-b border-border bg-card px-3.5 sm:px-6 flex flex-wrap items-center justify-between gap-2.5 sticky top-0 z-10 shrink-0">
        <div className="flex items-center gap-2.5 sm:gap-3">
          <div className="p-2 rounded-lg bg-muted/60 border border-border text-[#4FB8B2] shrink-0">
            <Network className="w-4 h-4" />
          </div>
          <div>
            <div className="flex items-center gap-2">
              <h1 className="text-sm font-bold tracking-tight text-foreground">Federation & Sync</h1>
              <span className="text-[10px] font-mono px-1.5 py-0.5 rounded-full bg-muted border border-border text-muted-foreground font-medium">
                Mesh Node
              </span>
            </div>
            <p className="hidden sm:block text-[11px] text-muted-foreground">
              Cross-cluster S3 replication, Google Drive Pool sharing, and fault-tolerant outbox.
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2 w-full sm:w-auto justify-end">
          {isConnected ? (
            <div className="hidden sm:flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-emerald-500/10 border border-emerald-500/25 text-emerald-600 dark:text-emerald-400 text-[11px] font-semibold">
              <span className="w-1.5 h-1.5 rounded-full bg-emerald-500" />
              <span>Live Stream</span>
            </div>
          ) : (
            <div className="hidden sm:flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-muted border border-border text-muted-foreground text-[11px] font-medium">
              <span className="w-1.5 h-1.5 rounded-full bg-muted-foreground/50" />
              <span>Connecting Stream...</span>
            </div>
          )}

          <Button variant="outline" size="sm" onClick={() => loadData()} disabled={loading} className="h-8 text-xs font-medium" aria-label="Refresh federation">
            <RefreshCw className={`w-3.5 h-3.5 sm:mr-1.5 ${loading ? 'animate-spin' : ''}`} />
            <span className="hidden sm:inline">Refresh</span>
          </Button>
          <Button variant="outline" size="sm" onClick={() => setOpenConnectPeer(true)} className="h-8 text-xs font-medium">
            <Server className="w-3.5 h-3.5 mr-1.5" />
            <span>Connect Server</span>
          </Button>
          <Button size="sm" onClick={() => setOpenCreateShare(true)} className="h-8 text-xs font-medium">
            <Plus className="w-3.5 h-3.5 mr-1.5" />
            <span>New Share Rule</span>
          </Button>
        </div>
      </header>

      <main className="flex-1 overflow-auto p-3.5 sm:p-4 flex flex-col gap-3.5 max-w-7xl w-full mx-auto">
        <NodeNetworkCard apiBase={API_BASE} />

        <FederationMetricsBanner
          activeTab={activeTab}
          onSelectTab={setActiveTab}
          peersCount={peers.length}
          onlinePeersCount={onlinePeersCount}
          sharesCount={totalSharesCount}
          pendingQueueCount={pendingQueueCount}
          failedQueueCount={failedQueueCount}
        />

        <FederationTabsBar
          activeTab={activeTab}
          onSelectTab={setActiveTab}
          totalSharesCount={totalSharesCount}
          peersCount={peers.length}
          pendingQueueCount={pendingQueueCount}
          totalQueueCount={totalQueueCount}
          searchQuery={searchQuery}
          searchPlaceholder={searchPlaceholder}
          onSearchChange={(value) => {
            setSearchQuery(value)
            setQueuePage(1)
            setGDriveQueuePage(1)
          }}
        />

        {activeTab === 'shares' && (
          <div className="space-y-4">
            <SharesTable
              shares={shares}
              gdriveShares={gdriveShares}
              gdriveRootFolder={gdriveRootFolder}
              searchQuery={searchQuery}
              reconcilingId={reconcilingId}
              onReconcile={handleReconcile}
              onEdit={(s) => setEditingShare({ kind: 'peer', share: s })}
              onToggle={handleToggleShare}
              onDelete={(id, name) => setPendingDelete({ kind: 'share', id, name })}
              onReconcileGDrive={handleReconcileGDrive}
              onEditGDrive={(s) => setEditingShare({ kind: 'gdrive', share: s })}
              onToggleGDrive={handleToggleGDriveShare}
              onDeleteGDrive={(id, name) => setPendingDelete({ kind: 'gdrive_share', id, name })}
              onCreateNew={() => setOpenCreateShare(true)}
            />
            <TelegramFederationSection
              apiBase={API_BASE}
              authFetch={authFetch}
              localBuckets={localBuckets}
              mode="shares"
            />
          </div>
        )}

        {activeTab === 'peers' && (
          <PeersTable
            peers={peers}
            shares={shares}
            searchQuery={searchQuery}
            pingingId={pingingId}
            onPing={handlePingPeer}
            onEdit={setEditingPeer}
            onDelete={(id, name) => setPendingDelete({ kind: 'peer', id, name })}
            onConnectNew={() => setOpenConnectPeer(true)}
          />
        )}

        {activeTab === 'queue' && (
          <div className="space-y-2.5">
            <div className="inline-flex items-center gap-1 p-1 rounded-lg bg-muted/50 border border-border/60 text-[11px]">
              <button
                type="button"
                onClick={() => setQueueSource('peer')}
                className={`h-6.5 px-2.5 rounded-md font-medium transition-colors inline-flex items-center gap-1.5 cursor-pointer ${
                  queueSource === 'peer'
                    ? 'bg-background text-foreground font-semibold shadow-2xs border border-border/60'
                    : 'text-muted-foreground hover:text-foreground'
                }`}
              >
                <Server className="w-3 h-3 text-sky-500" />
                <span>S3 Peers ({queueMeta.counts.all})</span>
              </button>
              <button
                type="button"
                onClick={() => setQueueSource('gdrive')}
                className={`h-6.5 px-2.5 rounded-md font-medium transition-colors inline-flex items-center gap-1.5 cursor-pointer ${
                  queueSource === 'gdrive'
                    ? 'bg-background text-foreground font-semibold shadow-2xs border border-border/60'
                    : 'text-muted-foreground hover:text-foreground'
                }`}
              >
                <UploadCloud className="w-3 h-3 text-emerald-500" />
                <span>gDrive Pool ({gdriveQueueMeta.counts.all})</span>
              </button>
              <button
                type="button"
                onClick={() => setQueueSource('telegram')}
                className={`h-6.5 px-2.5 rounded-md font-medium transition-colors inline-flex items-center gap-1.5 cursor-pointer ${
                  queueSource === 'telegram'
                    ? 'bg-background text-foreground font-semibold shadow-2xs border border-border/60'
                    : 'text-muted-foreground hover:text-foreground'
                }`}
              >
                <Send className="w-3 h-3 text-[#4FB8B2]" />
                <span>Telegram Drive</span>
              </button>
            </div>

            {queueSource === 'peer' ? (
              <QueueTable
                queue={queue}
                counts={queueMeta.counts}
                pendingBytes={queueMeta.pending_bytes}
                total={queueMeta.total}
                page={queueMeta.page}
                limit={queueLimit}
                totalPages={queueMeta.total_pages}
                statusFilter={queueStatus}
                onStatusFilterChange={(next) => { setQueueStatus(next); setQueuePage(1) }}
                onPageChange={setQueuePage}
                onLimitChange={(nextLimit) => { setQueueLimit(nextLimit); setQueuePage(1) }}
                onRetryAll={() => handleRetryQueue('peer')}
                onClearCompleted={() => handleClearCompleted('peer')}
              />
            ) : queueSource === 'gdrive' ? (
              <GDriveQueueTable
                queue={gdriveQueue}
                rootFolderName={gdriveRootFolder}
                counts={gdriveQueueMeta.counts}
                pendingBytes={gdriveQueueMeta.pending_bytes}
                total={gdriveQueueMeta.total}
                page={gdriveQueueMeta.page}
                limit={gdriveQueueLimit}
                totalPages={gdriveQueueMeta.total_pages}
                statusFilter={gdriveQueueStatus}
                onStatusFilterChange={(next) => { setGDriveQueueStatus(next); setGDriveQueuePage(1) }}
                onPageChange={setGDriveQueuePage}
                onLimitChange={(nextLimit) => { setGDriveQueueLimit(nextLimit); setGDriveQueuePage(1) }}
                onRetryAll={() => handleRetryQueue('gdrive')}
                onClearCompleted={() => handleClearCompleted('gdrive')}
              />
            ) : (
              <TelegramFederationSection
                apiBase={API_BASE}
                authFetch={authFetch}
                localBuckets={localBuckets}
                mode="queue"
              />
            )}
          </div>
        )}
      </main>

      <ConnectPeerDialog open={openConnectPeer} onClose={() => setOpenConnectPeer(false)} onSuccess={loadData} authFetch={authFetch} apiBase={API_BASE} />
      <PeerFormDialog open={editingPeer !== null} peer={editingPeer} onClose={() => setEditingPeer(null)} onSuccess={loadData} authFetch={authFetch} apiBase={API_BASE} />
      <CreateShareDialog open={openCreateShare} onClose={() => setOpenCreateShare(false)} onSuccess={loadData} localBuckets={localBuckets} peers={peers} gdriveOverview={gdriveOverview} authFetch={authFetch} apiBase={API_BASE} />
      <ShareFormDialog open={editingShare !== null} editingTarget={editingShare} onClose={() => setEditingShare(null)} onSuccess={loadData} localBuckets={localBuckets} peers={peers} gdriveOverview={gdriveOverview} authFetch={authFetch} apiBase={API_BASE} />

      <ConfirmActionDialog
        open={pendingDelete !== null}
        title={pendingDelete?.kind === 'peer' ? `Remove peer "${pendingDelete.name}"?` : `Delete share rule "${pendingDelete?.name ?? ''}"?`}
        description={
          pendingDelete?.kind === 'peer'
            ? 'Removing this remote peer permanently deletes all cross-server share rules linked to it.'
            : pendingDelete?.kind === 'gdrive_share'
              ? 'Deleting this gDrive share rule stops future automatic uploads. Files already uploaded in Google Drive remain intact.'
              : 'Deleting this share rule stops future replication. Files already replicated on the remote peer remain intact.'
        }
        confirmLabel={pendingDelete?.kind === 'peer' ? 'Remove peer permanently' : 'Delete share rule'}
        confirmAgentHint={pendingDelete?.kind === 'peer' ? 'Removes the remote peer and its linked share rules' : 'Deletes the replication share rule'}
        onConfirm={executePendingDelete}
        onCancel={() => setPendingDelete(null)}
      />
    </div>
  )
}
