import { createFileRoute } from '@tanstack/react-router'
import { useState } from 'react'
import { CheckCircle2, ChevronLeft, ChevronRight, Filter, RefreshCw, Search, Wifi, WifiOff, X, XCircle } from 'lucide-react'
import { AdminPageHeader } from '../../components/AdminPageHeader'
import { AuditLogTable } from '../../components/audit/AuditLogTable'
import { Button } from '../../components/ui/button'
import { Input } from '../../components/ui/input'
import { AUDIT_PAGE_LIMIT, useAuditLogs } from '../../hooks/useAuditLogs'
import { useAuth } from '../../hooks/useAuth'

export const Route = createFileRoute('/admin/audit')({
  component: AuditPage,
  head: () => ({ meta: [{ title: 'Audit Logs | GravSpace' }] }),
})

function AuditPage() {
  const { authFetch, authState } = useAuth()
  const token = (authState as any)?.token || ''
  const { logs, loading, wsConnected, offset, hasMore, fetchLogs } = useAuditLogs(authFetch, token)
  const [search, setSearch] = useState('')
  const [filterResult, setFilterResult] = useState<'' | 'success' | 'denied'>('')

  const filtered = logs.filter((l) => {
    const q = search.trim().toLowerCase()
    const matchSearch =
      !q || [l.username, l.action, l.resource, l.ip].some((v) => (v || '').toLowerCase().includes(q))
    const matchResult = !filterResult || l.result === filterResult
    return matchSearch && matchResult
  })

  const hasActiveFilter = Boolean(search || filterResult)

  return (
    <div className="flex-1 flex flex-col overflow-hidden bg-background">
      <AdminPageHeader
        title="Audit Logs"
        description="Compliance and security event history"
        actions={
          <>
            <div className="flex items-center gap-1.5 px-2.5 py-1 rounded-md border border-border bg-muted/40 text-xs">
              {wsConnected ? (
                <Wifi className="w-3.5 h-3.5 text-[#4FB8B2]" />
              ) : (
                <WifiOff className="w-3.5 h-3.5 text-rose-500" />
              )}
              <span className={wsConnected ? 'text-foreground font-medium' : 'text-rose-500 font-medium'}>
                {wsConnected ? 'Live' : 'Offline'}
              </span>
            </div>

            <div className="relative flex-1 min-w-[160px] sm:flex-none" suppressHydrationWarning>
              <Search className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none" />
              <Input
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search logs"
                aria-label="Search audit logs"
                autoComplete="off"
                className="h-8 w-full sm:w-52 pl-8 text-xs"
              />
              {search && (
                <button
                  type="button"
                  aria-label="Clear audit search"
                  onClick={() => setSearch('')}
                  className="absolute right-2 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-foreground cursor-pointer"
                >
                  <X className="w-3 h-3" />
                </button>
              )}
            </div>

            <div className="flex flex-wrap gap-1">
              <Button variant={filterResult === '' ? 'secondary' : 'ghost'} size="sm" className="h-8 text-xs px-2.5" onClick={() => setFilterResult('')}>
                <Filter className="w-3 h-3 mr-1" /> All
              </Button>
              <Button
                variant={filterResult === 'success' ? 'secondary' : 'ghost'}
                size="sm"
                className="h-8 text-xs px-2.5"
                onClick={() => setFilterResult(filterResult === 'success' ? '' : 'success')}
              >
                <CheckCircle2 className="w-3 h-3 mr-1 text-emerald-600 dark:text-emerald-400" /> Success
              </Button>
              <Button
                variant={filterResult === 'denied' ? 'destructive' : 'ghost'}
                size="sm"
                className="h-8 text-xs px-2.5"
                onClick={() => setFilterResult(filterResult === 'denied' ? '' : 'denied')}
              >
                <XCircle className="w-3 h-3 mr-1" /> Denied
              </Button>
            </div>

            <Button variant="outline" size="sm" onClick={() => void fetchLogs(0)} disabled={loading} className="h-8" aria-label="Refresh audit logs">
              <RefreshCw className={`w-3.5 h-3.5 sm:mr-1.5 ${loading ? 'animate-spin' : ''}`} />
              <span className="hidden sm:inline">Refresh</span>
            </Button>
          </>
        }
      />

      <main className="flex-1 overflow-auto p-4 sm:p-5 flex flex-col gap-3">
        <AuditLogTable
          logs={filtered}
          loading={loading}
          hasActiveFilter={hasActiveFilter}
          onClearFilters={() => {
            setSearch('')
            setFilterResult('')
          }}
        />

        <div className="flex items-center justify-between px-1 shrink-0 text-xs text-muted-foreground">
          <div className="flex items-center gap-3">
            <span>{wsConnected ? 'Real-time logging active' : 'Disconnected — reconnecting'}</span>
            {hasActiveFilter && (
              <span className="tabular-nums">
                Showing <strong className="text-foreground">{filtered.length}</strong> of {logs.length}
              </span>
            )}
          </div>
          <div className="flex items-center gap-2.5 tabular-nums">
            <span>
              {logs.length === 0 ? 0 : offset + 1}–{offset + Math.min(AUDIT_PAGE_LIMIT, logs.length)}
              {hasMore ? '+' : ''}
            </span>
            <div className="flex gap-1">
              <Button variant="outline" size="icon" className="h-8 w-8" disabled={offset === 0 || loading} onClick={() => void fetchLogs(Math.max(0, offset - AUDIT_PAGE_LIMIT))}>
                <ChevronLeft className="w-4 h-4" />
              </Button>
              <Button variant="outline" size="icon" className="h-8 w-8" disabled={!hasMore || loading} onClick={() => void fetchLogs(offset + AUDIT_PAGE_LIMIT)}>
                <ChevronRight className="w-4 h-4" />
              </Button>
            </div>
          </div>
        </div>
      </main>
    </div>
  )
}
