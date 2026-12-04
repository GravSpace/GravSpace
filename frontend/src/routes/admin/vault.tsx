import { useState } from 'react'
import { createFileRoute } from '@tanstack/react-router'
import { useAuth } from '../../hooks/useAuth'
import { VaultFilterBar } from '../../components/vault/VaultFilterBar'
import type { VaultSecret } from '../../components/vault/vaultTypes'
import { VaultHeader } from '../../components/vault/VaultHeader'
import { ProjectSwitcher } from '../../components/vault/ProjectSwitcher'
import { EnvironmentBar } from '../../components/vault/EnvironmentBar'
import { SecretsTable } from '../../components/vault/SecretsTable'
import { AccessRequestsTable } from '../../components/vault/AccessRequestsTable'
import { CreateSecretDialog } from '../../components/vault/CreateSecretDialog'
import { SecretDetailDialog } from '../../components/vault/SecretDetailDialog'
import { AccessRequestDialog } from '../../components/vault/AccessRequestDialog'
import { ImportExportDialog } from '../../components/vault/ImportExportDialog'
import { ExportSecretsDialog } from '../../components/vault/ExportSecretsDialog'
import { ManageEnvironmentsDialog } from '../../components/vault/ManageEnvironmentsDialog'
import { ManageProjectsDialog } from '../../components/vault/ManageProjectsDialog'
import { useVaultData } from '../../components/vault/useVaultData'

export const Route = createFileRoute('/admin/vault')({
  component: VaultPage,
  head: () => ({ meta: [{ title: 'Secrets Management & Vault | GravSpace' }] }),
})

const API_BASE = import.meta.env.VITE_API_BASE ?? '/api'

function VaultPage() {
  const { authFetch } = useAuth()
  const [activeTab, setActiveTab] = useState<'secrets' | 'pam'>('secrets')
  const [showCreateDialog, setShowCreateDialog] = useState(false)
  const [showDetailDialog, setShowDetailDialog] = useState(false)
  const [selectedSecret, setSelectedSecret] = useState<VaultSecret | null>(null)
  const [showPamDialog, setShowPamDialog] = useState(false)
  const [pamTargetSecret, setPamTargetSecret] = useState<VaultSecret | null>(null)
  const [showImportDialog, setShowImportDialog] = useState(false)
  const [showExportDialog, setShowExportDialog] = useState(false)
  const [showManageEnvDialog, setShowManageEnvDialog] = useState(false)
  const [showManageProjectsDialog, setShowManageProjectsDialog] = useState(false)
  const [manageProjectsInitialTab, setManageProjectsInitialTab] = useState<'list' | 'create'>('list')

  const {
    projects,
    currentProject,
    setCurrentProject,
    environments,
    currentEnv,
    setCurrentEnv,
    selectedType,
    setSelectedType,
    searchQuery,
    setSearchQuery,
    secrets,
    accessRequests,
    loadingSecrets,
    loadingRequests,
    revealedMap,
    revealingId,
    pendingRequestsCount,
    pamGuardedCount,
    totalSecretsCount,
    realtimeEnvCounts,
    currentEnvName,
    fetchProjects,
    fetchEnvironments,
    fetchSecrets,
    fetchAccessRequests,
    refreshAll,
    handleToggleReveal,
    handleCopy,
    handleDeleteSecret,
    handleDownload,
  } = useVaultData(API_BASE, authFetch, (secret) => {
    setPamTargetSecret(secret)
    setShowPamDialog(true)
  })

  return (
    <div className="flex-1 flex flex-col h-full overflow-y-auto bg-slate-50/50 dark:bg-slate-950/50">
      <div className="p-4 sm:p-6 max-w-7xl w-full mx-auto space-y-4">
        <VaultHeader
          activeTab={activeTab}
          onTabChange={setActiveTab}
          totalSecrets={totalSecretsCount}
          pamGuardedCount={pamGuardedCount}
          pendingRequestsCount={pendingRequestsCount}
          onOpenCreate={() => setShowCreateDialog(true)}
          onOpenImport={() => setShowImportDialog(true)}
          onOpenExport={() => setShowExportDialog(true)}
          onRefresh={refreshAll}
          loading={loadingSecrets}
        />

        <main>
          {activeTab === 'pam' ? (
            <div className="space-y-3">
              <div className="flex items-center justify-between">
                <span className="text-xs font-semibold text-foreground">
                  Privileged Access Management (PAM) Elevation Queue
                </span>
              </div>
              <AccessRequestsTable
                requests={accessRequests}
                loading={loadingRequests}
                apiBase={API_BASE}
                authFetch={authFetch}
                onRefresh={() => {
                  fetchAccessRequests()
                  fetchSecrets()
                }}
              />
            </div>
          ) : (
            <div className="space-y-3">
              <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2.5">
                <ProjectSwitcher
                  projects={projects}
                  currentProject={currentProject}
                  onSelectProject={setCurrentProject}
                  onOpenCreateProject={() => {
                    setManageProjectsInitialTab('create')
                    setShowManageProjectsDialog(true)
                  }}
                  onOpenManageProjects={() => {
                    setManageProjectsInitialTab('list')
                    setShowManageProjectsDialog(true)
                  }}
                  totalAllSecrets={totalSecretsCount}
                />

                <EnvironmentBar
                  environments={environments}
                  currentEnv={currentEnv}
                  onSelectEnv={setCurrentEnv}
                  onOpenManageEnv={() => setShowManageEnvDialog(true)}
                  totalCount={totalSecretsCount}
                  counts={realtimeEnvCounts}
                />
              </div>

              <VaultFilterBar
                searchQuery={searchQuery}
                onSearchChange={setSearchQuery}
                selectedType={selectedType}
                onSelectType={setSelectedType}
              />

              <SecretsTable
                secrets={secrets}
                projects={projects}
                currentProject={currentProject}
                revealedMap={revealedMap}
                revealingId={revealingId}
                currentEnv={currentEnv}
                envLabel={currentEnvName}
                onToggleReveal={handleToggleReveal}
                onCopy={handleCopy}
                onDownload={handleDownload}
                onSelectDetail={(s) => {
                  setSelectedSecret(s)
                  setShowDetailDialog(true)
                }}
                onDelete={handleDeleteSecret}
                onOpenCreate={() => setShowCreateDialog(true)}
                onOpenImport={() => setShowImportDialog(true)}
              />
            </div>
          )}
        </main>

        <CreateSecretDialog
          open={showCreateDialog}
          onClose={() => setShowCreateDialog(false)}
          projects={projects}
          currentProject={currentProject}
          environments={environments}
          currentEnv={currentEnv}
          apiBase={API_BASE}
          authFetch={authFetch}
          onSecretCreated={() => {
            fetchSecrets()
            fetchEnvironments()
            fetchProjects()
          }}
        />

        <SecretDetailDialog
          open={showDetailDialog}
          onClose={() => setShowDetailDialog(false)}
          secret={selectedSecret}
          apiBase={API_BASE}
          authFetch={authFetch}
          onSecretUpdated={() => {
            fetchSecrets()
            fetchEnvironments()
            fetchProjects()
          }}
          onDeleteRequested={handleDeleteSecret}
          onDownload={handleDownload}
        />

        <AccessRequestDialog
          open={showPamDialog}
          onClose={() => setShowPamDialog(false)}
          secret={pamTargetSecret}
          environment={currentEnv}
          apiBase={API_BASE}
          authFetch={authFetch}
          onRequestCreated={fetchAccessRequests}
        />

        <ImportExportDialog
          open={showImportDialog}
          onClose={() => setShowImportDialog(false)}
          projects={projects}
          currentProject={currentProject}
          environments={environments}
          currentEnv={currentEnv}
          mode="import"
          apiBase={API_BASE}
          authFetch={authFetch}
          onImportComplete={() => {
            fetchSecrets()
            fetchEnvironments()
            fetchProjects()
          }}
        />

        <ExportSecretsDialog
          open={showExportDialog}
          onClose={() => setShowExportDialog(false)}
          projects={projects}
          currentProject={currentProject}
          environments={environments}
          currentEnv={currentEnv}
          apiBase={API_BASE}
          authFetch={authFetch}
        />

        <ManageEnvironmentsDialog
          open={showManageEnvDialog}
          onClose={() => setShowManageEnvDialog(false)}
          environments={environments}
          apiBase={API_BASE}
          authFetch={authFetch}
          onEnvironmentsUpdated={() => {
            fetchEnvironments()
            fetchSecrets()
          }}
        />

        <ManageProjectsDialog
          open={showManageProjectsDialog}
          onClose={() => setShowManageProjectsDialog(false)}
          projects={projects}
          apiBase={API_BASE}
          authFetch={authFetch}
          onProjectsUpdated={() => {
            fetchProjects()
            fetchSecrets()
          }}
          initialTab={manageProjectsInitialTab}
        />
      </div>
    </div>
  )
}
