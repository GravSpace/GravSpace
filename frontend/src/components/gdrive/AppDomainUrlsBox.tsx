import { Copy } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'

interface AppDomainUrlsBoxProps {
  origin: string
}

export function AppDomainUrlsBox({ origin }: AppDomainUrlsBoxProps) {
  const baseUrl = origin.replace(/\/+$/, '')
  const rows = [
    { label: 'Home page', url: `${baseUrl || ''}/` },
    { label: 'Privacy policy', url: `${baseUrl}/privacy` },
    { label: 'Terms of service', url: `${baseUrl}/terms` },
  ]

  return (
    <div className="rounded-lg border border-border/80 bg-muted/20 p-3 space-y-2">
      <div className="space-y-0.5">
        <span className="text-[11px] font-medium text-muted-foreground block">
          OAuth Consent Screen · App Domain URLs
        </span>
        <p className="text-[11px] text-muted-foreground leading-snug">
          Copy into Google Cloud Console &rarr; Branding / App domain.
        </p>
      </div>

      <div className="space-y-1.5">
        {rows.map((row) => (
          <div key={row.label} className="flex items-center gap-2">
            <span className="w-24 shrink-0 text-[11px] text-muted-foreground">
              {row.label}
            </span>
            <div className="flex-1 min-w-0 rounded-md border border-border/70 bg-background/80 px-2 py-1 font-mono text-[11px] text-foreground truncate">
              {row.url}
            </div>
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-6 px-2 text-[11px] gap-1 shrink-0"
              onClick={() => {
                navigator.clipboard.writeText(row.url)
                toast.success(`${row.label} URL copied.`)
              }}
            >
              <Copy className="w-3 h-3" /> Copy
            </Button>
          </div>
        ))}
      </div>
    </div>
  )
}
