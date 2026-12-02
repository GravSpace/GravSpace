import { useMemo, useState } from 'react'
import { Check, CheckCircle2, Copy, FileCode, Shield, XCircle } from 'lucide-react'
import { toast } from 'sonner'
import { Badge } from '../ui/badge'
import { Button } from '../ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '../ui/dialog'
import type { Policy } from './policyTypes'
import { formatPolicyDocument, parsePolicyRecord } from './policyUtils'

interface Props {
  policy: Policy | null
  onClose: () => void
}

export function PolicyViewDialog({ policy, onClose }: Props) {
  const [copied, setCopied] = useState(false)

  const normalized = useMemo(
    () => (policy ? parsePolicyRecord(policy) : null),
    [policy],
  )
  const jsonStr = useMemo(
    () => (policy ? formatPolicyDocument(policy) : ''),
    [policy],
  )

  if (!policy || !normalized) return null

  function handleCopy() {
    navigator.clipboard.writeText(jsonStr)
    setCopied(true)
    toast.success('Policy document copied to clipboard.')
    setTimeout(() => setCopied(false), 1800)
  }

  const statements = normalized.statement

  return (
    <Dialog open={!!policy} onOpenChange={(o) => { if (!o) onClose() }}>
      <DialogContent className="sm:max-w-2xl max-h-[88dvh] flex flex-col p-0 gap-0">
        <DialogHeader className="px-5 py-4 border-b shrink-0 bg-muted/20 flex flex-row items-center gap-3 text-left">
          <div className="w-9 h-9 rounded-lg bg-muted border flex items-center justify-center shrink-0">
            <Shield className="w-4 h-4 text-muted-foreground" />
          </div>
          <div className="flex-1 min-w-0">
            <div className="flex flex-wrap items-center gap-2 min-w-0">
              <DialogTitle className="text-base font-semibold tracking-tight truncate font-mono">
                {normalized.name}
              </DialogTitle>
              <Badge variant="outline" className="text-[11px] font-mono h-5 shrink-0 px-1.5">
                IAM {normalized.version || '2012-10-17'}
              </Badge>
              <Badge variant="secondary" className="text-[11px] h-5 shrink-0 px-1.5">
                {statements.length} {statements.length === 1 ? 'statement' : 'statements'}
              </Badge>
            </div>
            <DialogDescription className="text-xs text-muted-foreground mt-0.5">
              Security policy permissions and JSON definition.
            </DialogDescription>
          </div>
        </DialogHeader>

        <div className="flex-1 min-w-0 overflow-y-auto px-5 py-4 space-y-4">
          {statements.length > 0 && (
            <div className="space-y-2 min-w-0">
              <span className="text-xs font-medium text-muted-foreground">Statements</span>
              <div className="space-y-2 min-w-0">
                {statements.map((stmt, idx) => {
                  const isAllow = stmt.effect === 'Allow'
                  return (
                    <div
                      key={idx}
                      className="p-3 rounded-lg border bg-muted/25 text-xs space-y-2 min-w-0"
                    >
                      <div className="flex items-center justify-between gap-2 min-w-0">
                        <div className="flex items-center gap-2 shrink-0">
                          <Badge
                            variant="outline"
                            className={
                              isAllow
                                ? 'border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-400 gap-1'
                                : 'border-rose-500/30 bg-rose-500/10 text-rose-700 dark:text-rose-400 gap-1'
                            }
                          >
                            {isAllow ? <CheckCircle2 className="w-3 h-3" /> : <XCircle className="w-3 h-3" />}
                            {stmt.effect}
                          </Badge>
                          <span className="text-xs font-medium text-foreground">
                            Statement #{idx + 1}
                          </span>
                        </div>
                        <span className="text-[11px] font-mono text-muted-foreground truncate">
                          Resource: <code className="text-foreground font-medium">{stmt.resource || '*'}</code>
                        </span>
                      </div>

                      <div className="flex flex-wrap gap-1 min-w-0">
                        {stmt.action.map((act) => (
                          <code
                            key={act}
                            className="px-1.5 py-0.5 rounded border bg-background font-mono text-[11px] text-foreground"
                          >
                            {act}
                          </code>
                        ))}
                      </div>
                    </div>
                  )
                })}
              </div>
            </div>
          )}

          <div className="space-y-1.5 min-w-0">
            <div className="flex items-center justify-between">
              <span className="text-xs font-medium text-muted-foreground flex items-center gap-1.5">
                <FileCode className="w-3.5 h-3.5" /> Policy document
              </span>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                className="h-7 text-xs gap-1 px-2"
                onClick={handleCopy}
              >
                {copied ? <Check className="w-3 h-3 text-emerald-500" /> : <Copy className="w-3 h-3" />}
                {copied ? 'Copied' : 'Copy JSON'}
              </Button>
            </div>
            <pre className="w-full min-w-0 p-3.5 rounded-lg border bg-muted/40 font-mono text-xs leading-relaxed text-foreground overflow-x-auto max-h-72 select-text">
              {jsonStr}
            </pre>
          </div>
        </div>

        <DialogFooter className="px-5 py-3.5 border-t shrink-0 bg-muted/10 sm:justify-between">
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="gap-1.5"
            onClick={handleCopy}
          >
            {copied ? <Check className="w-3.5 h-3.5 text-emerald-500" /> : <Copy className="w-3.5 h-3.5" />}
            {copied ? 'Copied' : 'Copy JSON'}
          </Button>
          <Button type="button" size="sm" onClick={onClose}>
            Close
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
