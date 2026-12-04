import { createFileRoute } from '@tanstack/react-router'
import { useState } from 'react'
import { RefreshCw, Search, Users, UserPlus } from 'lucide-react'
import { Input } from '@ui-sdk/react/input'
import { Button } from '../../components/ui/button'
import { useAuth } from '../../hooks/useAuth'
import { CreateUserDialog } from '../../components/user/CreateUserDialog'
import { ChangePasswordDialog } from '../../components/user/ChangePasswordDialog'
import { AttachPolicyDialog } from '../../components/user/AttachPolicyDialog'
import { UserCard } from '../../components/user/UserCard'
import { NewKeyDialog } from '../../components/user/NewKeyDialog'
import { AdminPageHeader } from '../../components/AdminPageHeader'
import { useUsersData } from '../../components/user/useUsersData'

export const Route = createFileRoute('/admin/users')({
  component: UsersPage,
  head: () => ({ meta: [{ title: 'IAM Engine | GravSpace' }] }),
})

const API_BASE = import.meta.env.VITE_API_BASE ?? '/api'

function UsersPage() {
  const { authFetch } = useAuth()
  const [showCreateDialog, setShowCreateDialog] = useState(false)
  const [showPasswordDialog, setShowPasswordDialog] = useState(false)
  const [passwordTarget, setPasswordTarget] = useState('')
  const [showPolicyDialog, setShowPolicyDialog] = useState(false)
  const [policyTarget, setPolicyTarget] = useState('')

  const {
    filteredUsers,
    loading,
    searchQuery,
    setSearchQuery,
    policyTemplates,
    newKeyInfo,
    setNewKeyInfo,
    fetchUsers,
    handleCreateUser,
    handleDeleteUser,
    handleGenerateKey,
    handleDeleteKey,
    handleChangePassword,
    handleAttachTemplate,
    handleAttachInline,
    handleRemovePolicy,
  } = useUsersData(API_BASE, authFetch)

  return (
    <div className="flex-1 flex flex-col overflow-hidden bg-slate-50/50 dark:bg-slate-950/50">
      <AdminPageHeader
        title="Identity & Access Management"
        description="Control security credentials and access permissions."
        actions={
          <>
            <div className="relative flex-1 min-w-[140px] sm:flex-none" suppressHydrationWarning>
              <Search className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none" />
              <Input
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Filter principals..."
                aria-label="Filter principals"
                autoComplete="off"
                data-protonpass-ignore="true"
                data-1p-ignore="true"
                className="h-8 w-full sm:w-48 pl-8 text-xs"
              />
            </div>
            <Button
              variant="outline"
              size="sm"
              className="h-8"
              onClick={fetchUsers}
              disabled={loading}
              aria-label="Refresh users"
            >
              <RefreshCw className={`w-3.5 h-3.5 sm:mr-2 ${loading ? 'animate-spin' : ''}`} />
              <span className="hidden sm:inline">Refresh</span>
            </Button>
            <Button size="sm" className="h-8" onClick={() => setShowCreateDialog(true)}>
              <UserPlus className="w-3.5 h-3.5 mr-1.5" />
              Provision User
            </Button>
          </>
        }
      />

      <main className="flex-1 overflow-auto p-3.5 sm:p-6 space-y-3">
        {filteredUsers.length === 0 && !loading && (
          <div className="flex flex-col items-center justify-center py-20 text-muted-foreground">
            <div className="h-14 w-14 rounded-xl bg-muted/50 border border-border flex items-center justify-center mb-4">
              <Users className="w-7 h-7 opacity-30" />
            </div>
            <span className="text-sm font-medium">
              {searchQuery ? 'No matching principals' : 'No principals configured'}
            </span>
            <span className="text-xs text-muted-foreground mt-1">
              {searchQuery ? 'Try adjusting your search' : 'Create your first user to get started'}
            </span>
          </div>
        )}

        {filteredUsers.map(([username, user]) => (
          <UserCard
            key={username}
            username={username}
            user={user}
            onGenerateKey={handleGenerateKey}
            onDeleteKey={handleDeleteKey}
            onChangePassword={(name) => {
              setPasswordTarget(name)
              setShowPasswordDialog(true)
            }}
            onDeleteUser={handleDeleteUser}
            onAttachPolicy={(name) => {
              setPolicyTarget(name)
              setShowPolicyDialog(true)
            }}
            onRemovePolicy={handleRemovePolicy}
          />
        ))}
      </main>

      <CreateUserDialog
        open={showCreateDialog}
        onClose={() => setShowCreateDialog(false)}
        onCreate={handleCreateUser}
      />

      <ChangePasswordDialog
        open={showPasswordDialog}
        targetUser={passwordTarget}
        onClose={() => setShowPasswordDialog(false)}
        onSave={(password) => handleChangePassword(passwordTarget, password)}
      />

      <AttachPolicyDialog
        open={showPolicyDialog}
        targetUser={policyTarget}
        templates={policyTemplates}
        onClose={() => setShowPolicyDialog(false)}
        onAttachTemplate={(name) => handleAttachTemplate(policyTarget, name)}
        onAttachInline={(policy) => handleAttachInline(policyTarget, policy)}
      />

      <NewKeyDialog
        open={newKeyInfo.open}
        onClose={() => setNewKeyInfo((prev) => ({ ...prev, open: false }))}
        username={newKeyInfo.username}
        accessKeyId={newKeyInfo.accessKeyId}
        secretAccessKey={newKeyInfo.secretAccessKey}
      />
    </div>
  )
}
