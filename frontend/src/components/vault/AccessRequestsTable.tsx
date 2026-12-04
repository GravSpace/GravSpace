import { useState, useMemo } from 'react'
import {
  ShieldAlert,
  Filter,
  RefreshCw,
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
} from 'lucide-react'
import { Button } from '../ui/button'
import { toast } from 'sonner'
import type { AccessRequest } from './vaultTypes'
import { AccessRequestRow } from './AccessRequestRow'

interface Props {
  requests: AccessRequest[]
  loading: boolean
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  onRefresh: () => void
  onReviewed?: () => void
}

export function AccessRequestsTable({
  requests,
  loading,
  apiBase,
  authFetch,
  onRefresh,
  onReviewed,
}: Props) {
  const [filterStatus, setFilterStatus] = useState<string>('all')
  const [processingId, setProcessingId] = useState<string | null>(null)
  const [page, setPage] = useState(1)
  const [pageSize, setPageSize] = useState(10)

  const filtered = useMemo(() => {
    return requests.filter((r) => (filterStatus === 'all' ? true : r.status === filterStatus))
  }, [requests, filterStatus])

  const totalPages = Math.max(1, Math.ceil(filtered.length / pageSize))
  const paginatedRequests = useMemo(() => {
    const start = (page - 1) * pageSize
    return filtered.slice(start, start + pageSize)
  }, [filtered, page, pageSize])

  async function handleApprove(id: string, durationMinutes: number) {
    setProcessingId(id)
    try {
      const res = await authFetch(`${apiBase}/admin/vault/access-requests/${id}/approve`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ duration_minutes: durationMinutes }),
      })
      if (!res.ok) throw new Error('Failed to approve request')
      toast.success('Access request approved. Grant is now active.')
      if (onReviewed) onReviewed()
      else onRefresh()
    } catch (err: any) {
      toast.error(err.message || 'Error approving request.')
    } finally {
      setProcessingId(null)
    }
  }

  async function handleReject(id: string) {
    const reason = window.prompt('Alasan penolakan (opsional):', 'Policy violation or insufficient justification')
    if (reason === null) return

    setProcessingId(id)
    try {
      const res = await authFetch(`${apiBase}/admin/vault/access-requests/${id}/reject`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ comment: reason }),
      })
      if (!res.ok) throw new Error('Failed to reject request')
      toast.info('Access request rejected.')
      if (onReviewed) onReviewed()
      else onRefresh()
    } catch (err: any) {
      toast.error(err.message || 'Error rejecting request.')
    } finally {
      setProcessingId(null)
    }
  }

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2 bg-card p-3 rounded-xl border border-border/60 shadow-xs">
        <div className="flex items-center gap-1.5 text-xs">
          <Filter className="w-3.5 h-3.5 text-muted-foreground mr-1" />
          {(['all', 'pending', 'approved', 'rejected'] as const).map((s) => (
            <button
              key={s}
              type="button"
              onClick={() => setFilterStatus(s)}
              className={`px-2.5 py-1 rounded-lg text-[11px] font-medium transition-colors ${
                filterStatus === s
                  ? 'bg-primary text-primary-foreground font-semibold shadow-xs'
                  : 'text-muted-foreground hover:bg-muted hover:text-foreground'
              }`}
            >
              {s === 'all' ? 'All Requests' : s.charAt(0).toUpperCase() + s.slice(1)}
            </button>
          ))}
        </div>

        <Button variant="ghost" size="sm" onClick={onRefresh} disabled={loading} className="h-7 text-xs gap-1.5">
          <RefreshCw className={`w-3.5 h-3.5 ${loading ? 'animate-spin' : ''}`} />
          Refresh
        </Button>
      </div>

      <div className="rounded-xl border border-border/60 bg-card overflow-hidden shadow-xs">
        <div className="overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead className="bg-muted/40 border-b border-border/60 text-muted-foreground font-medium">
              <tr>
                <th className="py-2.5 px-4">Requester</th>
                <th className="py-2.5 px-4">Target Resource</th>
                <th className="py-2.5 px-4">Environment</th>
                <th className="py-2.5 px-4">Duration &amp; Justification</th>
                <th className="py-2.5 px-4">Status &amp; Validity</th>
                <th className="py-2.5 px-4 text-right">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border/40">
              {filtered.length === 0 ? (
                <tr>
                  <td colSpan={6} className="py-12 text-center text-muted-foreground">
                    <ShieldAlert className="w-7 h-7 mx-auto opacity-30 mb-2" />
                    <p className="text-xs font-medium">No access requests found</p>
                    <p className="text-[11px] opacity-60">Pending requests for protected secrets will appear here.</p>
                  </td>
                </tr>
              ) : (
                paginatedRequests.map((r) => (
                  <AccessRequestRow
                    key={r.id}
                    request={r}
                    isBusy={processingId === r.id}
                    onApprove={handleApprove}
                    onReject={handleReject}
                  />
                ))
              )}
            </tbody>
          </table>
        </div>

        {filtered.length > 0 && (
          <div className="px-4 py-2.5 border-t border-border/50 bg-muted/20 flex flex-col sm:flex-row items-center justify-between gap-2.5 text-xs text-muted-foreground tabular-nums">
            <div className="flex items-center gap-2">
              <span>
                Showing <strong className="text-foreground">{Math.min(filtered.length, (page - 1) * pageSize + 1)}</strong>–
                <strong className="text-foreground">{Math.min(filtered.length, page * pageSize)}</strong> of{' '}
                <strong className="text-foreground">{filtered.length}</strong> requests
              </span>
              <div className="h-3 w-[1px] bg-border/60 mx-1 hidden sm:block" />
              <div className="hidden sm:flex items-center gap-1.5">
                <span className="text-[11px]">Rows:</span>
                <select
                  value={pageSize}
                  onChange={(e) => {
                    setPageSize(Number(e.target.value))
                    setPage(1)
                  }}
                  aria-label="Rows per page"
                  className="h-6 px-1.5 rounded-md border border-border/60 bg-background text-foreground text-[11px] font-medium focus:outline-none focus:ring-1 focus:ring-primary cursor-pointer"
                >
                  {[5, 10, 20, 50].map((size) => (
                    <option key={size} value={size}>
                      {size}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            {totalPages > 1 && (
              <div className="flex items-center gap-1">
                <Button variant="outline" size="icon" onClick={() => setPage(1)} disabled={page <= 1} className="h-7 w-7 text-xs disabled:opacity-40" title="First Page">
                  <ChevronsLeft className="w-3.5 h-3.5" />
                </Button>
                <Button variant="outline" size="icon" onClick={() => setPage((p) => Math.max(1, p - 1))} disabled={page <= 1} className="h-7 w-7 text-xs disabled:opacity-40" title="Previous Page">
                  <ChevronLeft className="w-3.5 h-3.5" />
                </Button>
                <span className="px-2 text-[11px] font-medium text-foreground">
                  {page} / {totalPages}
                </span>
                <Button variant="outline" size="icon" onClick={() => setPage((p) => Math.min(totalPages, p + 1))} disabled={page >= totalPages} className="h-7 w-7 text-xs disabled:opacity-40" title="Next Page">
                  <ChevronRight className="w-3.5 h-3.5" />
                </Button>
                <Button variant="outline" size="icon" onClick={() => setPage(totalPages)} disabled={page >= totalPages} className="h-7 w-7 text-xs disabled:opacity-40" title="Last Page">
                  <ChevronsRight className="w-3.5 h-3.5" />
                </Button>
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  )
}
