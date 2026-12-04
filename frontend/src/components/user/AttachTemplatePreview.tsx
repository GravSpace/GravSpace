import { Check, CheckCircle2, Copy, XCircle } from 'lucide-react'
import { Badge } from '../ui/badge'
import { Button } from '../ui/button'
import type { Policy } from './userTypes'

interface AttachTemplatePreviewProps {
  selectedPolicy: Policy
  formattedJson: string
  copied: boolean
  onCopy: () => void
}

export function AttachTemplatePreview({
  selectedPolicy,
  formattedJson,
  copied,
  onCopy,
}: AttachTemplatePreviewProps) {
  return (
    <div className="space-y-3 min-w-0">
      <div className="rounded-lg border bg-muted/25 p-3 space-y-2.5 min-w-0">
        <div className="flex items-center justify-between gap-2">
          <span className="text-xs font-medium text-foreground">Effective statements</span>
          <span className="text-[11px] font-mono text-muted-foreground">
            Version {selectedPolicy.version || '2012-10-17'}
          </span>
        </div>
        {selectedPolicy.statement.length > 0 ? (
          <div className="space-y-2 min-w-0">
            {selectedPolicy.statement.map((stmt, idx) => {
              const isAllow = stmt.effect === 'Allow'
              return (
                <div key={idx} className="rounded-md border bg-background p-2.5 space-y-2 min-w-0">
                  <div className="flex items-center justify-between gap-2 min-w-0">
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
                    <span className="text-[11px] font-mono text-muted-foreground truncate">
                      Resource: <span className="text-foreground">{stmt.resource}</span>
                    </span>
                  </div>
                  <div className="flex flex-wrap gap-1 min-w-0">
                    {stmt.action.map((act: string) => (
                      <code
                        key={act}
                        className="rounded border bg-muted/50 px-1.5 py-0.5 text-[11px] font-mono text-foreground"
                      >
                        {act}
                      </code>
                    ))}
                  </div>
                </div>
              )
            })}
          </div>
        ) : (
          <p className="text-xs text-muted-foreground">No permission statements defined.</p>
        )}
      </div>

      <div className="space-y-1.5 min-w-0">
        <div className="flex items-center justify-between">
          <span className="text-xs font-medium text-muted-foreground">Policy document</span>
          <Button type="button" variant="ghost" size="sm" className="h-7 px-2 text-xs gap-1" onClick={onCopy}>
            {copied ? <Check className="w-3 h-3 text-emerald-500" /> : <Copy className="w-3 h-3" />}
            {copied ? 'Copied' : 'Copy JSON'}
          </Button>
        </div>
        <pre className="w-full min-w-0 max-h-44 overflow-auto rounded-lg border bg-muted/40 p-3 font-mono text-[11px] leading-relaxed text-foreground">
          {formattedJson}
        </pre>
      </div>
    </div>
  )
}
