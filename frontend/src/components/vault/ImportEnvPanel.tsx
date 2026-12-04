import React, { useRef } from 'react'
import { Check, Clipboard, FileUp, Trash2, Upload } from 'lucide-react'
import { Button } from '../ui/button'
import { Textarea } from '../ui/textarea'
import { Badge } from '../ui/badge'
import { DialogFooter } from '../ui/dialog'
import { toast } from 'sonner'

interface ImportEnvPanelProps {
  rawEnv: string
  parsedKeys: string[]
  submitting: boolean
  onChangeRawEnv: (val: string) => void
  onSubmit: (e: React.FormEvent) => void
  onClose: () => void
}

export function ImportEnvPanel({
  rawEnv,
  parsedKeys,
  submitting,
  onChangeRawEnv,
  onSubmit,
  onClose,
}: ImportEnvPanelProps) {
  const fileInputRef = useRef<HTMLInputElement>(null)

  function handleFileUpload(e: React.ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0]
    if (!file) return
    const reader = new FileReader()
    reader.onload = (event) => {
      const text = event.target?.result as string
      if (text) {
        onChangeRawEnv(text)
        toast.success(`Loaded ${file.name}`)
      }
    }
    reader.readAsText(file)
  }

  async function handlePasteClipboard() {
    try {
      const text = await navigator.clipboard.readText()
      if (text) {
        onChangeRawEnv(text)
        toast.success('Pasted from clipboard')
      }
    } catch {
      toast.error('Unable to access clipboard')
    }
  }

  return (
    <form onSubmit={onSubmit} className="flex-1 overflow-y-auto flex flex-col min-h-0">
      <div className="p-5 space-y-3.5 flex-1 min-w-0 overflow-y-auto">
        <div className="flex items-center justify-between gap-2 min-w-0">
          <div className="flex items-center gap-1.5 min-w-0">
            <input
              type="file"
              accept=".env,.txt"
              ref={fileInputRef}
              onChange={handleFileUpload}
              className="hidden"
            />
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => fileInputRef.current?.click()}
              className="h-7 text-[11px] gap-1 px-2.5 border-border/70 hover:bg-muted"
            >
              <FileUp className="w-3 h-3 text-muted-foreground" />
              Upload File
            </Button>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={handlePasteClipboard}
              className="h-7 text-[11px] gap-1 px-2.5 border-border/70 hover:bg-muted"
            >
              <Clipboard className="w-3 h-3 text-muted-foreground" />
              Paste
            </Button>
            {rawEnv && (
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => onChangeRawEnv('')}
                className="h-7 text-[11px] gap-1 px-2 text-muted-foreground hover:text-rose-500"
              >
                <Trash2 className="w-3 h-3" />
                Clear
              </Button>
            )}
          </div>

          {parsedKeys.length > 0 && (
            <Badge
              variant="outline"
              className="text-[10px] h-6 px-2 bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 border-emerald-500/25 font-mono shrink-0 gap-1 flex items-center tabular-nums"
            >
              <Check className="w-2.5 h-2.5 text-emerald-500" />
              <span>
                {parsedKeys.length} {parsedKeys.length === 1 ? 'key' : 'keys'} found
              </span>
            </Badge>
          )}
        </div>

        <div className="relative rounded-xl border border-border/70 bg-zinc-950/40 overflow-hidden focus-within:border-primary/50 transition-colors w-full min-w-0">
          <Textarea
            value={rawEnv}
            onChange={(e) => onChangeRawEnv(e.target.value)}
            placeholder={'# Paste .env or drop file\nAPI_KEY=xyz_secret_token\nDATABASE_URL=postgres://...\nPORT=8080'}
            className="min-h-[160px] max-h-[260px] w-full min-w-0 font-mono text-[11px] border-0 bg-transparent resize-none p-3 leading-relaxed placeholder:text-muted-foreground/40 focus-visible:ring-0 break-all whitespace-pre-wrap"
            required
          />
        </div>

        {parsedKeys.length > 0 && (
          <div className="p-2.5 rounded-xl bg-muted/30 border border-border/50 space-y-1.5 w-full min-w-0 overflow-hidden">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] text-muted-foreground font-semibold block tabular-nums">
                Detected Variables ({parsedKeys.length}):
              </span>
              {parsedKeys.length > 8 && (
                <span className="text-[10px] text-muted-foreground font-mono">showing first 8</span>
              )}
            </div>
            <div className="flex flex-wrap gap-1 max-h-20 overflow-y-auto scrollbar-none w-full min-w-0">
              {parsedKeys.slice(0, 8).map((k) => (
                <span
                  key={k}
                  title={k}
                  className="px-2 py-0.5 rounded-md bg-background border border-border/60 text-[10px] font-mono text-foreground font-medium truncate max-w-[200px]"
                >
                  {k}
                </span>
              ))}
              {parsedKeys.length > 8 && (
                <span className="px-2 py-0.5 rounded-md bg-muted/80 text-[10px] font-mono text-muted-foreground font-semibold">
                  +{parsedKeys.length - 8} more
                </span>
              )}
            </div>
          </div>
        )}
      </div>

      <DialogFooter className="px-5 py-3 border-t border-border/50 bg-muted/20 flex flex-row items-center justify-end gap-2 shrink-0 sm:space-x-0 w-full">
        <Button type="button" variant="outline" size="sm" onClick={onClose} disabled={submitting} className="h-8 text-xs">
          Cancel
        </Button>
        <Button
          type="submit"
          size="sm"
          disabled={submitting || parsedKeys.length === 0}
          className="h-8 gap-1.5 text-xs font-semibold shadow-2xs"
        >
          <Upload className="w-3.5 h-3.5" />
          {submitting ? 'Encrypting & Storing...' : `Import ${parsedKeys.length} Secrets`}
        </Button>
      </DialogFooter>
    </form>
  )
}
