import { useEffect, useState } from 'react'
import { useNavigate } from '@tanstack/react-router'
import { Dialog, DialogBackdrop, DialogContent, DialogTitle } from '@ui-sdk/react/dialog'
import { Input } from '@ui-sdk/react/input'
import { FileText, Loader2, Search } from 'lucide-react'
import { Badge } from './ui/badge'
import { formatBytes } from '../lib/utils'

interface SearchHit {
  Bucket: string
  Key: string
  Size: number
}

interface Props {
  open: boolean
  onOpenChange: (open: boolean) => void
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  apiBase: string
}

export function GlobalSearchDialog({ open, onOpenChange, authFetch, apiBase }: Props) {
  const navigate = useNavigate()
  const [query, setQuery] = useState('')
  const [results, setResults] = useState<SearchHit[]>([])
  const [searching, setSearching] = useState(false)

  useEffect(() => {
    if (!open || !query.trim()) {
      setResults([])
      return
    }
    let cancelled = false
    const timer = setTimeout(async () => {
      setSearching(true)
      try {
        const res = await authFetch(`${apiBase}/admin/search?q=${encodeURIComponent(query)}`)
        if (res.ok && !cancelled) setResults((await res.json()) || [])
      } catch {
      } finally {
        if (!cancelled) setSearching(false)
      }
    }, 250)
    return () => {
      cancelled = true
      clearTimeout(timer)
    }
  }, [open, query, authFetch, apiBase])

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogBackdrop className="fixed inset-0 z-50 bg-black/50" />
      <DialogContent className="fixed left-1/2 top-24 z-50 w-[min(40rem,calc(100%-2rem))] -translate-x-1/2 rounded-xl border border-border bg-popover p-0 text-popover-foreground shadow-lg overflow-hidden outline-none">
        <DialogTitle className="sr-only">Search objects across buckets</DialogTitle>
        <div className="flex items-center gap-2.5 px-4 py-2.5 border-b border-border bg-muted/30">
          <Search className="w-4 h-4 text-muted-foreground shrink-0" />
          <Input
            value={query}
            onValueChange={setQuery}
            placeholder="Search objects by name or prefix"
            aria-label="Search objects across all S3 buckets"
            className="flex-1 bg-transparent text-sm h-8 outline-none placeholder:text-muted-foreground"
            autoFocus
          />
          {searching && <Loader2 className="w-3.5 h-3.5 text-muted-foreground animate-spin shrink-0" />}
          <kbd className="select-none rounded bg-muted px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground border border-border shrink-0">
            ESC
          </kbd>
        </div>

        <div className="max-h-96 overflow-y-auto divide-y divide-border text-xs">
          {!query.trim() ? (
            <div className="py-12 px-4 text-center text-muted-foreground space-y-1">
              <p className="text-sm font-medium text-foreground">S3 Object Index</p>
              <p className="text-xs">Type a file name, prefix, or extension to jump directly to a bucket.</p>
            </div>
          ) : results.length > 0 ? (
            results.map((item) => {
              const parts = item.Key.split('/')
              const fileName = parts.pop() || item.Key
              const folder = parts.join('/')
              return (
                <button
                  key={`${item.Bucket}/${item.Key}`}
                  type="button"
                  onClick={() => {
                    onOpenChange(false)
                    setQuery('')
                    navigate({
                      to: `/admin/buckets/${item.Bucket}`,
                      search: { prefix: folder ? `${folder}/` : '' },
                    })
                  }}
                  className="w-full text-left px-4 py-3 hover:bg-muted/40 flex items-center justify-between gap-3 transition-colors cursor-pointer"
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <div className="h-8 w-8 rounded-lg border border-border bg-muted/40 flex items-center justify-center shrink-0">
                      <FileText className="w-4 h-4 text-[#4FB8B2]" />
                    </div>
                    <div className="min-w-0">
                      <p className="font-medium text-foreground truncate">{fileName}</p>
                      <p className="text-[11px] text-muted-foreground font-mono truncate">
                        {item.Bucket}/{item.Key}
                      </p>
                    </div>
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    <Badge variant="outline" className="text-[11px] font-mono">
                      {item.Bucket}
                    </Badge>
                    <span className="text-[11px] font-mono text-muted-foreground tabular-nums">
                      {formatBytes(item.Size)}
                    </span>
                  </div>
                </button>
              )
            })
          ) : (
            <div className="py-12 text-center text-muted-foreground">No matching S3 objects found.</div>
          )}
        </div>
      </DialogContent>
    </Dialog>
  )
}
