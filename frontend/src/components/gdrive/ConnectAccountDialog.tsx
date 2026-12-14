import { useEffect, useState } from 'react'
import {
  Dialog,
  DialogBackdrop,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from '@ui-sdk/react/dialog'
import { Field, FieldLabel } from '@ui-sdk/react/field'
import { Input } from '@ui-sdk/react/input'
import { Tabs, TabsList, TabsPanel, TabsTab } from '@ui-sdk/react/tabs'
import { ArrowRight, CheckCircle2, Copy, KeyRound, X } from 'lucide-react'
import { toast } from 'sonner'
import { AppDomainUrlsBox } from './AppDomainUrlsBox'
import { Badge } from '../ui/badge'
import { Button } from '../ui/button'
import { Textarea } from '../ui/textarea'
import type { GDriveSettings } from './gdriveTypes'

interface Props {
  open: boolean
  onClose: () => void
  settings: GDriveSettings | undefined
  onSaveOAuth: (patch: { client_id: string; client_secret?: string }) => Promise<boolean>
  onStartOAuth: (loginHint?: string) => Promise<boolean>
  onConnectManual: (payload: {
    refresh_token: string
    client_id?: string
    client_secret?: string
  }) => Promise<boolean>
  initialTab?: 'oauth' | 'manual'
  reloginEmail?: string | null
}

export function ConnectAccountDialog({
  open,
  onClose,
  settings,
  onSaveOAuth,
  onStartOAuth,
  onConnectManual,
  initialTab = 'oauth',
  reloginEmail = null,
}: Props) {
  const [tab, setTab] = useState<'oauth' | 'manual'>(initialTab)
  const [clientId, setClientId] = useState(settings?.client_id || '')
  const [clientSecret, setClientSecret] = useState('')
  const [refreshToken, setRefreshToken] = useState('')
  const [submitting, setSubmitting] = useState(false)

  useEffect(() => {
    if (open) setTab(initialTab)
  }, [open, initialTab])

  const origin = typeof window !== 'undefined' ? window.location.origin : ''
  const callbackUrl = origin
    ? `${origin}/api/admin/gdrive/oauth/callback`
    : '/api/admin/gdrive/oauth/callback'

  async function handleOAuthConnect() {
    setSubmitting(true)
    try {
      if (clientId.trim() && (clientId.trim() !== settings?.client_id || clientSecret.trim())) {
        const saved = await onSaveOAuth({
          client_id: clientId.trim(),
          client_secret: clientSecret.trim() || undefined,
        })
        if (!saved) return
      }
      await onStartOAuth(reloginEmail ?? undefined)
    } finally {
      setSubmitting(false)
    }
  }

  async function handleManualSubmit(e: React.FormEvent) {
    e.preventDefault()
    if (!refreshToken.trim()) {
      toast.error('Refresh token or OAuth JSON is required.')
      return
    }
    let extractedToken = refreshToken.trim()
    let extractedCid = clientId.trim() || undefined
    let extractedSecret = clientSecret.trim() || undefined

    if (extractedToken.startsWith('{')) {
      try {
        const json = JSON.parse(extractedToken)
        extractedToken = json.refresh_token || extractedToken
        extractedCid = json.client_id || extractedCid
        extractedSecret = json.client_secret || extractedSecret
      } catch {}
    }

    setSubmitting(true)
    try {
      const ok = await onConnectManual({
        refresh_token: extractedToken,
        client_id: extractedCid,
        client_secret: extractedSecret,
      })
      if (ok) {
        setRefreshToken('')
        onClose()
      }
    } finally {
      setSubmitting(false)
    }
  }

  return (
    <Dialog open={open} onOpenChange={(next) => { if (!next) onClose() }}>
      <DialogBackdrop className="fixed inset-0 z-50 bg-black/60" />
      <DialogContent className="fixed left-1/2 top-1/2 z-50 w-[min(34rem,calc(100%-2rem))] -translate-x-1/2 -translate-y-1/2 rounded-xl border border-border bg-popover p-5 text-popover-foreground shadow-2xl space-y-4 outline-none">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-3 min-w-0">
            <div className="h-9 w-9 rounded-lg bg-muted/60 border border-border/80 flex items-center justify-center shrink-0">
              <KeyRound className="w-4 h-4 text-muted-foreground" />
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-2 flex-wrap">
                <DialogTitle className="text-sm font-semibold">
                  {reloginEmail ? 'Re-login Google Drive Account' : 'Connect Google Drive Account'}
                </DialogTitle>
                {settings?.oauth_configured && (
                  <Badge
                    variant="outline"
                    className="h-5 text-[11px] border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-400 gap-1"
                  >
                    <CheckCircle2 className="w-3 h-3" /> OAuth ready
                  </Badge>
                )}
              </div>
              <DialogDescription className="text-xs text-muted-foreground mt-0.5">
                {reloginEmail
                  ? `Re-authenticate ${reloginEmail} to refresh credentials without losing indexed files.`
                  : `Pool quota from another Google account into /${settings?.root_folder_name || 'gDrive'}.`}
              </DialogDescription>
            </div>
          </div>
          <DialogClose
            aria-label="Close connect account dialog"
            className="h-7 w-7 inline-flex items-center justify-center rounded-md text-muted-foreground hover:bg-muted cursor-pointer shrink-0"
          >
            <X className="w-4 h-4" />
          </DialogClose>
        </div>

        <Tabs value={tab} onValueChange={(v) => v && setTab(v as 'oauth' | 'manual')}>
          <TabsList aria-label="Google connection method" className="gap-2 border-b border-border/80">
            <TabsTab value="oauth" className="text-xs font-medium">
              Google OAuth
            </TabsTab>
            <TabsTab value="manual" className="text-xs font-medium">
              Refresh Token
            </TabsTab>
          </TabsList>

          <TabsPanel value="oauth" className="space-y-3.5 text-xs">
            <div className="rounded-lg border border-border/80 bg-muted/30 p-3 space-y-1.5">
              <span className="text-[11px] font-medium text-muted-foreground block">
                Authorized Redirect URI
              </span>
              <div className="flex items-center gap-2">
                <div className="flex-1 min-w-0 rounded-md border border-border/70 bg-background/80 px-2.5 py-1.5 font-mono text-[11px] text-foreground truncate">
                  {callbackUrl}
                </div>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="h-7 px-2.5 text-[11px] gap-1 shrink-0"
                  onClick={() => {
                    navigator.clipboard.writeText(callbackUrl)
                    toast.success('Redirect URI copied.')
                  }}
                >
                  <Copy className="w-3 h-3" /> Copy
                </Button>
              </div>
            </div>

            <AppDomainUrlsBox origin={origin} />

            <Field name="google_client_id" className="space-y-1.5">
              <FieldLabel className="text-xs font-medium text-foreground">Google Client ID</FieldLabel>
              <Input
                value={clientId}
                onValueChange={setClientId}
                placeholder={
                  settings?.oauth_configured
                    ? 'Configured (override optional)'
                    : 'xxxx.apps.googleusercontent.com'
                }
                className="h-9 w-full rounded-md border border-input bg-background px-3 font-mono text-xs"
              />
            </Field>

            <Field name="google_client_secret" className="space-y-1.5">
              <FieldLabel className="text-xs font-medium text-foreground">
                Google Client Secret
              </FieldLabel>
              <Input
                type="password"
                value={clientSecret}
                onValueChange={setClientSecret}
                placeholder={
                  settings?.has_client_secret ? 'Saved encrypted (leave blank to keep)' : 'GOCSPX-...'
                }
                className="h-9 w-full rounded-md border border-input bg-background px-3 font-mono text-xs"
              />
            </Field>

            <div className="flex items-center justify-end gap-2 pt-3 border-t border-border/80">
              <Button type="button" variant="outline" size="sm" onClick={onClose}>
                Cancel
              </Button>
              <Button
                type="button"
                size="sm"
                disabled={submitting}
                onClick={handleOAuthConnect}
                className="gap-1.5"
              >
                <ArrowRight className="w-3.5 h-3.5" />
                {submitting ? 'Opening Google...' : 'Sign in with Google'}
              </Button>
            </div>
          </TabsPanel>

          <TabsPanel value="manual">
            <form onSubmit={handleManualSubmit} className="space-y-3.5 text-xs">
              <Field name="manual_refresh_token" className="space-y-1.5">
                <FieldLabel className="text-xs font-medium text-foreground">
                  Refresh Token or OAuth JSON
                </FieldLabel>
                <Textarea
                  value={refreshToken}
                  onChange={(e) => setRefreshToken(e.target.value)}
                  rows={4}
                  placeholder='Paste refresh_token or {"refresh_token":"1//...","client_id":"...","client_secret":"..."}'
                  className="font-mono text-xs"
                />
              </Field>
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                <Field name="manual_cid" className="space-y-1.5">
                  <FieldLabel className="text-xs font-medium text-foreground">
                    Client ID (optional)
                  </FieldLabel>
                  <Input
                    value={clientId}
                    onValueChange={setClientId}
                    placeholder="Use saved or override"
                    className="h-9 w-full rounded-md border border-input bg-background px-3 font-mono text-xs"
                  />
                </Field>
                <Field name="manual_secret" className="space-y-1.5">
                  <FieldLabel className="text-xs font-medium text-foreground">
                    Client Secret (optional)
                  </FieldLabel>
                  <Input
                    type="password"
                    value={clientSecret}
                    onValueChange={setClientSecret}
                    placeholder="Use saved or override"
                    className="h-9 w-full rounded-md border border-input bg-background px-3 font-mono text-xs"
                  />
                </Field>
              </div>
              <div className="flex items-center justify-end gap-2 pt-3 border-t border-border/80">
                <Button type="button" variant="outline" size="sm" onClick={onClose}>
                  Cancel
                </Button>
                <Button
                  type="submit"
                  size="sm"
                  disabled={submitting || !refreshToken.trim()}
                >
                  {submitting ? 'Verifying...' : 'Connect Account'}
                </Button>
              </div>
            </form>
          </TabsPanel>
        </Tabs>
      </DialogContent>
    </Dialog>
  )
}
