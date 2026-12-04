import { useState } from 'react'
import { Link, useNavigate, useRouterState } from '@tanstack/react-router'
import { Button } from '@ui-sdk/react/button'
import { ArrowLeft, Check, Compass, Copy, FolderSearch, Home, ShieldCheck, Trash2 } from 'lucide-react'
import { GravSpaceMark } from './brand/GravSpaceMark'
import { useAuth } from '../hooks/useAuth'

export function NotFound() {
  const navigate = useNavigate()
  const routerState = useRouterState()
  const { authState } = useAuth()
  const [copied, setCopied] = useState(false)

  const currentPath = routerState.location.pathname

  function handleCopyPath() {
    if (typeof window !== 'undefined' && navigator.clipboard) {
      void navigator.clipboard.writeText(currentPath)
      setCopied(true)
      setTimeout(() => setCopied(false), 2000)
    }
  }

  function handleGoBack() {
    if (typeof window !== 'undefined' && window.history.length > 1) {
      window.history.back()
    } else {
      navigate({ to: authState.isAuthenticated ? '/admin/dashboard' : '/login' })
    }
  }

  return (
    <div className="min-h-screen w-full bg-background text-foreground flex items-center justify-center p-4 sm:p-8">
      <div className="max-w-xl w-full space-y-6">
        <div className="rounded-xl border border-border bg-card p-6 sm:p-8 space-y-5">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <GravSpaceMark variant="tile" size={28} className="w-7 h-7 rounded-md" />
              <span className="text-sm font-semibold tracking-tight">GravSpace</span>
            </div>
            <span className="px-2 py-0.5 rounded border border-border bg-muted/50 text-[11px] font-mono text-muted-foreground tabular-nums">
              HTTP 404
            </span>
          </div>

          <div className="space-y-2">
            <p className="text-4xl font-semibold tracking-tight tabular-nums text-foreground">404</p>
            <h1 className="text-lg font-medium text-foreground">Object or page not found</h1>
            <p className="text-sm text-muted-foreground leading-relaxed">
              The requested route or storage resource is unavailable or has moved.
            </p>
          </div>

          {currentPath && (
            <div className="rounded-lg border border-border bg-muted/40 px-3 py-2 flex items-center justify-between gap-2 text-xs font-mono">
              <span className="inline-flex items-center gap-2 min-w-0 text-muted-foreground">
                <Compass className="w-3.5 h-3.5 text-[#4FB8B2] shrink-0" />
                <span className="truncate">{currentPath}</span>
              </span>
              <Button
                type="button"
                onClick={handleCopyPath}
                className="h-7 px-2 rounded border border-border bg-background hover:bg-muted text-[11px] text-foreground inline-flex items-center gap-1 shrink-0 cursor-pointer transition-colors"
              >
                {copied ? <Check className="w-3 h-3 text-emerald-500" /> : <Copy className="w-3 h-3" />}
                <span>{copied ? 'Copied' : 'Copy'}</span>
              </Button>
            </div>
          )}

          <div className="flex flex-col sm:flex-row items-stretch sm:items-center gap-2.5 pt-1">
            <Button
              type="button"
              onClick={() => navigate({ to: authState.isAuthenticated ? '/admin/dashboard' : '/login' })}
              className="h-9 px-4 rounded-lg bg-[#173A40] text-white hover:bg-[#1e4a52] text-xs font-medium inline-flex items-center justify-center gap-2 cursor-pointer transition-colors"
            >
              <Home className="w-3.5 h-3.5" />
              Back to dashboard
            </Button>
            <Button
              type="button"
              onClick={handleGoBack}
              className="h-9 px-4 rounded-lg border border-border bg-background hover:bg-muted text-foreground text-xs font-medium inline-flex items-center justify-center gap-2 cursor-pointer transition-colors"
            >
              <ArrowLeft className="w-3.5 h-3.5" />
              Go back
            </Button>
          </div>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
          {[
            { to: '/admin/buckets', icon: FolderSearch, title: 'Buckets', desc: 'Browse S3 objects' },
            { to: '/admin/trash', icon: Trash2, title: 'Recycle Bin', desc: 'Recently deleted items' },
            { to: '/admin/audit', icon: ShieldCheck, title: 'Audit Logs', desc: 'Cluster activity trail' },
          ].map((item) => (
            <Link
              key={item.to}
              to={item.to}
              className="p-3.5 rounded-xl border border-border bg-card hover:bg-muted/30 transition-colors flex flex-col gap-1"
            >
              <item.icon className="w-4 h-4 text-[#4FB8B2]" />
              <span className="text-xs font-medium text-foreground mt-1">{item.title}</span>
              <span className="text-[11px] text-muted-foreground">{item.desc}</span>
            </Link>
          ))}
        </div>
      </div>
    </div>
  )
}
