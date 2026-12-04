import { useState, useEffect, useMemo } from 'react'
import { Lock, Plus, Upload, ChevronLeft, ChevronRight, ChevronsLeft, ChevronsRight } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '../ui/button'
import type { VaultSecret, VaultProject } from './vaultTypes'
import { SecretTableRow } from './SecretTableRow'

interface Props {
  secrets: VaultSecret[]
  projects?: VaultProject[]
  currentProject?: string
  revealedMap: Record<string, string>
  revealingId: string | null
  currentEnv: string
  envLabel: string
  onToggleReveal: (s: VaultSecret) => void
  onCopy: (s: VaultSecret) => void
  onDownload: (s: VaultSecret, mode?: 'file' | 'bundle') => void
  onSelectDetail: (s: VaultSecret) => void
  onDelete: (id: string) => void
  onOpenCreate: () => void
  onOpenImport: () => void
}

export function SecretsTable({
  secrets,
  projects,
  currentProject,
  revealedMap,
  revealingId,
  currentEnv,
  envLabel,
  onToggleReveal,
  onCopy,
  onDownload,
  onSelectDetail,
  onDelete,
  onOpenCreate,
  onOpenImport,
}: Props) {
  function copyKeyName(name: string) {
    navigator.clipboard.writeText(name)
    toast.success(`Secret name "${name}" copied`)
  }

  const [page, setPage] = useState(1)
  const [pageSize, setPageSize] = useState(10)

  useEffect(() => {
    setPage(1)
  }, [secrets.length, currentEnv, currentProject])

  const totalPages = Math.max(1, Math.ceil(secrets.length / pageSize))
  const paginatedSecrets = useMemo(() => {
    const start = (page - 1) * pageSize
    return secrets.slice(start, start + pageSize)
  }, [secrets, page, pageSize])

  return (
    <div className="rounded-xl border border-border/60 bg-card overflow-hidden shadow-2xs">
      <div className="overflow-x-auto">
        <table className="w-full text-left text-xs">
          <thead className="bg-muted/35 border-b border-border/50 text-muted-foreground font-medium text-[11px]">
            <tr className="whitespace-nowrap">
              <th className="py-2 px-3.5">Key / Secret Name</th>
              {currentProject === 'all' && <th className="py-2 px-3">Project</th>}
              {currentEnv === 'all' && <th className="py-2 px-3">Environment</th>}
              <th className="py-2 px-3">Type</th>
              <th className="py-2 px-3">Value</th>
              <th className="py-2 px-3">PAM Security</th>
              <th className="py-2 px-3">Version</th>
              <th className="py-2 px-3.5 text-right">Actions</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-border/30">
            {secrets.length === 0 ? (
              <tr>
                <td colSpan={(currentEnv === 'all' ? 1 : 0) + (currentProject === 'all' ? 1 : 0) + 6} className="py-12 px-4 text-center">
                  <div className="max-w-sm mx-auto p-6 rounded-2xl border border-dashed border-border/80 bg-muted/20 text-center space-y-3">
                    <div className="w-10 h-10 rounded-xl bg-muted/60 border border-border/60 flex items-center justify-center mx-auto text-muted-foreground">
                      <Lock className="w-5 h-5 opacity-50" />
                    </div>
                    <div className="space-y-1">
                      <p className="text-xs font-semibold text-foreground">No secrets found in {envLabel}</p>
                      <p className="text-[11px] text-muted-foreground leading-normal">
                        Store API keys, credentials, certificates, or tokens encrypted with AES-256-GCM.
                      </p>
                    </div>
                    <div className="flex items-center justify-center gap-2 pt-1">
                      <Button size="sm" onClick={onOpenCreate} className="h-7 text-xs gap-1.5 shadow-2xs">
                        <Plus className="w-3 h-3" />
                        <span>Add Secret</span>
                      </Button>
                      <Button variant="outline" size="sm" onClick={onOpenImport} className="h-7 text-xs gap-1.5">
                        <Upload className="w-3 h-3 text-muted-foreground" />
                        <span>Import .env</span>
                      </Button>
                    </div>
                  </div>
                </td>
              </tr>
            ) : (
              paginatedSecrets.map((s) => (
                <SecretTableRow
                  key={s.id}
                  secret={s}
                  projects={projects}
                  currentProject={currentProject}
                  currentEnv={currentEnv}
                  revealedValue={revealedMap[s.id]}
                  isRevealing={revealingId === s.id}
                  onCopyKeyName={copyKeyName}
                  onToggleReveal={onToggleReveal}
                  onCopy={onCopy}
                  onDownload={onDownload}
                  onSelectDetail={onSelectDetail}
                  onDelete={onDelete}
                />
              ))
            )}
          </tbody>
        </table>
      </div>

      {secrets.length > 0 && (
        <div className="px-3.5 py-2 border-t border-border/50 bg-muted/20 flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground tabular-nums">
          <div className="flex items-center gap-2">
            <span>
              Showing <strong className="text-foreground">{Math.min(secrets.length, (page - 1) * pageSize + 1)}</strong>–
              <strong className="text-foreground">{Math.min(secrets.length, page * pageSize)}</strong> of{' '}
              <strong className="text-foreground">{secrets.length}</strong> secrets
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
  )
}
