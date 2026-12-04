import React, { useState, useEffect, useMemo } from 'react'
import { Upload, Download, Copy, Check, FileText, ChevronDown } from 'lucide-react'
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '../ui/dialog'
import { Button } from '../ui/button'
import { toast } from 'sonner'
import { type VaultEnvironment, type VaultProject, getEnvTheme } from './vaultTypes'
import { ImportEnvPanel } from './ImportEnvPanel'

interface Props {
  open: boolean
  onClose: () => void
  projects?: VaultProject[]
  currentProject?: string
  environments: VaultEnvironment[]
  currentEnv: string
  mode: 'import' | 'export'
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  onImportComplete: () => void
}

export function ImportExportDialog({
  open,
  onClose,
  projects,
  currentProject,
  environments,
  currentEnv,
  mode,
  apiBase,
  authFetch,
  onImportComplete,
}: Props) {
  const [targetEnv, setTargetEnv] = useState<string>(
    currentEnv === 'all' ? environments[0]?.slug || 'development' : currentEnv,
  )
  const [targetProject, setTargetProject] = useState<string>(
    currentProject === 'all' ? projects?.[0]?.slug || 'default' : currentProject || 'default',
  )
  const [rawEnv, setRawEnv] = useState('')
  const [submitting, setSubmitting] = useState(false)
  const [copied, setCopied] = useState(false)

  useEffect(() => {
    if (open) {
      setTargetEnv(currentEnv === 'all' ? environments[0]?.slug || 'development' : currentEnv)
      setTargetProject(currentProject === 'all' ? projects?.[0]?.slug || 'default' : currentProject || 'default')
    }
  }, [open, currentEnv, currentProject, environments, projects])

  const envObj = environments.find((e) => e.slug === targetEnv)
  const envTheme = getEnvTheme(envObj?.color)

  const parsedKeys = useMemo(
    () =>
      rawEnv
        .split('\n')
        .map((l) => l.trim())
        .filter((l) => l && !l.startsWith('#') && l.includes('='))
        .map((l) => l.slice(0, l.indexOf('=')).trim())
        .filter(Boolean),
    [rawEnv],
  )

  async function handleImport(e: React.FormEvent) {
    e.preventDefault()
    if (!rawEnv.trim()) return
    setSubmitting(true)
    try {
      const res = await authFetch(`${apiBase}/admin/vault/import`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ environment: targetEnv, project_id: targetProject, raw_env: rawEnv }),
      })
      const data = await res.json()
      if (!res.ok) throw new Error(data.message || 'Import failed')
      toast.success(`Successfully imported ${data.imported_count ?? 0} secrets into ${envObj?.name || targetEnv}.`)
      setRawEnv('')
      onImportComplete()
      onClose()
    } catch (err: any) {
      toast.error(err.message || 'Error importing .env file.')
    } finally {
      setSubmitting(false)
    }
  }

  async function handleExportDownload() {
    try {
      const projParam = targetProject && targetProject !== 'all' ? `&project=${targetProject}` : ''
      const res = await authFetch(`${apiBase}/admin/vault/export?env=${targetEnv}${projParam}`)
      if (!res.ok) throw new Error('Export failed')
      const blob = new Blob([await res.text()], { type: 'text/plain;charset=utf-8' })
      const url = URL.createObjectURL(blob)
      const a = document.createElement('a')
      a.href = url
      a.download = `.env.${targetEnv}`
      a.click()
      URL.revokeObjectURL(url)
      toast.success(`Downloaded .env.${targetEnv}`)
      onClose()
    } catch (err: any) {
      toast.error(err.message || 'Error exporting .env')
    }
  }

  async function handleExportCopy() {
    try {
      const projParam = targetProject && targetProject !== 'all' ? `&project=${targetProject}` : ''
      const res = await authFetch(`${apiBase}/admin/vault/export?env=${targetEnv}${projParam}`)
      if (!res.ok) throw new Error('Export failed')
      navigator.clipboard.writeText(await res.text())
      setCopied(true)
      toast.success('Exported .env copied to clipboard.')
      setTimeout(() => setCopied(false), 2000)
    } catch (err: any) {
      toast.error(err.message || 'Error copying .env')
    }
  }

  return (
    <Dialog open={open} onOpenChange={(o) => { if (!o) onClose() }}>
      <DialogContent className="w-full max-w-[calc(100vw-2rem)] sm:max-w-xl rounded-2xl border border-border bg-card p-0 overflow-hidden shadow-2xl max-h-[92vh] flex flex-col text-xs">
        <DialogHeader className="px-5 py-3.5 border-b border-border/50 bg-muted/20 flex flex-row items-start gap-3 shrink-0 pr-14">
          <div className="w-9 h-9 rounded-xl bg-muted border border-border flex items-center justify-center shrink-0 mt-0.5 text-[#4FB8B2]">
            {mode === 'import' ? <Upload className="w-4 h-4" /> : <Download className="w-4 h-4" />}
          </div>
          <div className="min-w-0 flex-1">
            <DialogTitle className="text-sm font-semibold tracking-tight text-foreground truncate">
              {mode === 'import' ? 'Import Environment Variables (.env)' : 'Export Environment (.env)'}
            </DialogTitle>
            <div className="flex items-center gap-2 mt-1.5 flex-wrap">
              <span className="text-[11px] text-muted-foreground font-medium">Target:</span>
              {projects && projects.length > 0 && (
                <div className="relative inline-flex items-center">
                  <select
                    value={targetProject}
                    onChange={(e) => setTargetProject(e.target.value)}
                    className="h-5 pl-2 pr-5 rounded-full text-[10px] font-semibold border border-border bg-muted/60 text-foreground appearance-none cursor-pointer transition-colors focus:outline-none focus:ring-1 focus:ring-primary"
                    title="Target Project"
                  >
                    {projects.map((p) => (
                      <option key={p.slug} value={p.slug} className="bg-popover text-popover-foreground">
                        {p.name}
                      </option>
                    ))}
                  </select>
                  <ChevronDown className="w-2.5 h-2.5 absolute right-1.5 pointer-events-none opacity-60" />
                </div>
              )}
              {environments.length > 1 && (
                <div className="relative inline-flex items-center">
                  <select
                    value={targetEnv}
                    onChange={(e) => setTargetEnv(e.target.value)}
                    className={`h-5 pl-2 pr-5 rounded-full text-[10px] font-semibold font-mono border appearance-none cursor-pointer transition-colors ${envTheme.badge} focus:outline-none focus:ring-1 focus:ring-primary`}
                    title="Target Environment"
                  >
                    {environments.map((e) => (
                      <option key={e.slug} value={e.slug} className="bg-popover text-popover-foreground font-sans">
                        ● {e.name}
                      </option>
                    ))}
                  </select>
                  <ChevronDown className="w-2.5 h-2.5 absolute right-1.5 pointer-events-none opacity-60" />
                </div>
              )}
            </div>
            <DialogDescription className="text-[11px] text-muted-foreground mt-1 truncate">
              {mode === 'import'
                ? `Bulk encrypt and insert secrets into ${envObj?.name || targetEnv}.`
                : `Download or copy decrypted variables for ${envObj?.name || targetEnv}.`}
            </DialogDescription>
          </div>
        </DialogHeader>

        {mode === 'import' ? (
          <ImportEnvPanel
            rawEnv={rawEnv}
            parsedKeys={parsedKeys}
            submitting={submitting}
            onChangeRawEnv={setRawEnv}
            onSubmit={handleImport}
            onClose={onClose}
          />
        ) : (
          <div className="p-6 space-y-4 text-center">
            <div className="p-4 rounded-xl bg-muted/30 border border-border/50 text-left space-y-1.5">
              <span className="font-semibold text-xs flex items-center gap-1.5">
                <FileText className="w-3.5 h-3.5 text-primary" />
                Target: .env.{targetEnv}
              </span>
              <p className="text-[11px] text-muted-foreground">
                All KV secrets belonging to <strong>{envObj?.name || targetEnv}</strong> will be decrypted and formatted into standard KEY="VALUE" lines.
              </p>
            </div>
            <div className="flex items-center justify-center gap-3 pt-2">
              <Button variant="outline" size="sm" onClick={handleExportCopy} className="gap-1.5 h-9 text-xs">
                {copied ? <Check className="w-3.5 h-3.5 text-emerald-500" /> : <Copy className="w-3.5 h-3.5" />}
                Copy to Clipboard
              </Button>
              <Button size="sm" onClick={handleExportDownload} className="gap-1.5 h-9 text-xs shadow-2xs">
                <Download className="w-3.5 h-3.5" />
                Download File
              </Button>
            </div>
          </div>
        )}
      </DialogContent>
    </Dialog>
  )
}
