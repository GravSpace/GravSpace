import { createFileRoute } from '@tanstack/react-router'
import { Loader2, RefreshCw, RotateCcw, Search, Trash2, X } from 'lucide-react'
import { AdminPageHeader } from '../../components/AdminPageHeader'
import { TrashConfirmDialog } from '../../components/trash/TrashConfirmDialog'
import { TrashTable } from '../../components/trash/TrashTable'
import { formatSize } from '../../components/trash/trashTypes'
import { Button } from '../../components/ui/button'
import { Input } from '../../components/ui/input'
import { useAuth } from '../../hooks/useAuth'
import { useTrashData } from '../../hooks/useTrashData'

export const Route = createFileRoute('/admin/trash')({
  component: TrashPage,
  head: () => ({ meta: [{ title: 'Recycle Bin | GravSpace' }] }),
})

function TrashPage() {
  const { authFetch } = useAuth()
  const {
    items, loading, search, setSearch, selectedBucket, setSelectedBucket,
    selectedIDs, sortKey, sortAsc, confirmDialog, setConfirmDialog,
    buckets, filtered, allSelected, fetchTrash, toggleSort, toggleAll, toggleItem,
    handleVerifyAndExecute, restoreItem, bulkRestore, deleteItem, bulkDelete, emptyTrash,
  } = useTrashData(authFetch)

  const selectedCount = selectedIDs.size

  return (
    <div className="flex-1 flex flex-col overflow-hidden bg-background">
      <AdminPageHeader
        title="Recycle Bin"
        description="Soft-deleted objects pending permanent removal"
        icon={<Trash2 className="w-4 h-4 text-rose-500" />}
        actions={
          <>
            {selectedCount > 0 && (
              <div className="flex items-center gap-1.5 px-2.5 py-1 bg-muted border border-border rounded-md">
                <span className="text-xs font-medium tabular-nums mr-1">{selectedCount} selected</span>
                <Button variant="ghost" size="sm" className="h-6 px-2 text-xs text-emerald-600 dark:text-emerald-400" onClick={bulkRestore}>
                  <RotateCcw className="w-3 h-3 mr-1" /> Restore
                </Button>
                <div className="w-px h-3 bg-border" />
                <Button variant="ghost" size="sm" className="h-6 px-2 text-xs text-rose-600 dark:text-rose-400" onClick={bulkDelete}>
                  <Trash2 className="w-3 h-3 mr-1" /> Delete
                </Button>
              </div>
            )}

            <div className="relative flex-1 min-w-[140px] sm:flex-none" suppressHydrationWarning>
              <Search className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none" />
              <Input
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                onKeyDown={(e) => e.key === 'Enter' && void fetchTrash()}
                placeholder="Search key or bucket"
                aria-label="Search recycle bin"
                autoComplete="off"
                className="h-8 w-full sm:w-44 pl-8 text-xs"
              />
              {search && (
                <button
                  type="button"
                  aria-label="Clear search"
                  className="absolute right-2 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-foreground cursor-pointer"
                  onClick={() => setSearch('')}
                >
                  <X className="w-3 h-3" />
                </button>
              )}
            </div>

            <select
              value={selectedBucket}
              onChange={(e) => {
                setSelectedBucket(e.target.value)
              }}
              aria-label="Filter by bucket"
              className="h-8 rounded-md border border-input bg-background px-2.5 text-xs focus:outline-none focus:ring-2 focus:ring-ring"
            >
              <option value="">All buckets</option>
              {buckets.map((b) => (
                <option key={b} value={b}>{b}</option>
              ))}
            </select>

            <Button variant="outline" size="sm" onClick={() => void fetchTrash()} disabled={loading} className="h-8" aria-label="Refresh recycle bin">
              <RefreshCw className={`w-3.5 h-3.5 sm:mr-1.5 ${loading ? 'animate-spin' : ''}`} />
              <span className="hidden sm:inline">Refresh</span>
            </Button>

            <Button variant="destructive" size="sm" className="h-8" onClick={emptyTrash} disabled={items.length === 0}>
              <Trash2 className="w-3.5 h-3.5 mr-1.5" />
              Empty {selectedBucket ? `"${selectedBucket}"` : 'all'}
            </Button>
          </>
        }
      />

      <main className="flex-1 overflow-auto p-4 flex flex-col gap-3">
        {loading && items.length === 0 && (
          <div className="flex flex-col items-center justify-center h-64 gap-2 text-muted-foreground">
            <Loader2 className="w-6 h-6 animate-spin text-[#4FB8B2]" />
            <p className="text-xs font-medium">Scanning trash storage</p>
          </div>
        )}

        {!loading && filtered.length === 0 && (
          <div className="flex flex-col items-center justify-center p-12 border border-dashed border-border rounded-xl bg-card mt-2">
            <Trash2 className="w-8 h-8 text-muted-foreground/50 mb-3" />
            <h3 className="text-sm font-medium mb-1">
              {search || selectedBucket ? 'No matching objects' : 'Recycle bin is empty'}
            </h3>
            <p className="text-xs text-muted-foreground text-center max-w-sm mb-4">
              {search || selectedBucket
                ? 'Try clearing your search or bucket filter.'
                : 'Deleted objects from buckets with Soft Delete enabled will appear here.'}
            </p>
            {(search || selectedBucket) && (
              <Button variant="outline" size="sm" onClick={() => { setSearch(''); setSelectedBucket('') }}>
                Clear filters
              </Button>
            )}
          </div>
        )}

        {filtered.length > 0 && (
          <TrashTable
            items={filtered}
            selectedIDs={selectedIDs}
            allSelected={allSelected}
            sortKey={sortKey}
            sortAsc={sortAsc}
            onToggleAll={toggleAll}
            onToggleItem={toggleItem}
            onToggleSort={toggleSort}
            onRestore={restoreItem}
            onDelete={deleteItem}
          />
        )}

        {filtered.length > 0 && (
          <div className="flex items-center justify-between px-1 text-xs text-muted-foreground shrink-0 tabular-nums">
            <span>
              <strong className="text-foreground">{filtered.length}</strong> object{filtered.length !== 1 ? 's' : ''} in trash
              {selectedCount > 0 && <> · <strong className="text-foreground">{selectedCount}</strong> selected</>}
            </span>
            <span>
              Total: <strong className="text-foreground">{formatSize(filtered.reduce((acc, i) => acc + (i.size || 0), 0))}</strong>
            </span>
          </div>
        )}
      </main>

      <TrashConfirmDialog
        open={Boolean(confirmDialog)}
        title={confirmDialog?.title || ''}
        desc={confirmDialog?.desc || ''}
        onClose={() => setConfirmDialog(null)}
        onConfirm={handleVerifyAndExecute}
      />
    </div>
  )
}
