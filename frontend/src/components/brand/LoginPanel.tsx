import { useState, type FormEvent } from 'react'
import { Button } from '@ui-sdk/react/button'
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
import { ChevronRight, ShieldAlert, X } from 'lucide-react'
import { RefreshRightIcon } from '#/components/icon/RefreshRightIcon'
import { GravSpaceMark } from './GravSpaceMark'

interface LoginPanelProps {
  onAuthenticate: (accessKeyId: string, secretAccessKey: string) => Promise<boolean>
  onAuthenticated: () => void
}

export function LoginPanel({ onAuthenticate, onAuthenticated }: LoginPanelProps) {
  const [accessKeyId, setAccessKeyId] = useState('')
  const [secretAccessKey, setSecretAccessKey] = useState('')
  const [isLoading, setIsLoading] = useState(false)
  const [alertState, setAlertState] = useState<{ title: string; desc: string } | null>(null)

  async function handleSubmit(e: FormEvent) {
    e.preventDefault()
    if (!accessKeyId.trim() || !secretAccessKey) return
    setIsLoading(true)
    try {
      const ok = await onAuthenticate(accessKeyId.trim(), secretAccessKey)
      if (ok) {
        onAuthenticated()
      } else {
        setAlertState({
          title: 'Authentication failed',
          desc: 'Check your username, access key, or secret key and try again.',
        })
      }
    } catch {
      setAlertState({
        title: 'Sign-in error',
        desc: 'Unable to reach the authentication endpoint. Try again shortly.',
      })
    } finally {
      setIsLoading(false)
    }
  }

  return (
    <div
      className="min-h-screen flex items-center justify-center bg-[#090F12] text-[#F1F5F4] px-4 py-8"
      style={{
        backgroundImage:
          'linear-gradient(to right, rgba(141, 229, 219, 0.035) 1px, transparent 1px), linear-gradient(to bottom, rgba(141, 229, 219, 0.035) 1px, transparent 1px)',
        backgroundSize: '48px 48px',
      }}
    >
      <div className="w-full max-w-sm">
        <div className="flex items-center gap-3 mb-6">
          <GravSpaceMark
            variant="tile"
            size={44}
            className="w-11 h-11 rounded-xl ring-1 ring-[#8DE5DB]/20 shrink-0"
          />
          <div>
            <h1 className="text-xl font-semibold tracking-tight text-[#F1F5F4] leading-tight">
              GravSpace
            </h1>
            <p className="text-xs text-[#94ABA8]">S3 storage, federation and secrets console</p>
          </div>
        </div>

        <div className="rounded-xl border border-[#8DE5DB]/15 bg-[#101D22] p-6 shadow-xl">
          <div className="mb-5">
            <h2 className="text-base font-medium text-[#F1F5F4]">Sign in</h2>
            <p className="text-xs text-[#8DA5A2] mt-1">
              Use your administrator account or IAM access key
            </p>
          </div>

          <form onSubmit={handleSubmit} className="space-y-4" suppressHydrationWarning>
            <Field name="accessKeyId">
              <FieldLabel className="text-xs font-medium text-[#CFE0DE]">
                Username or access key
              </FieldLabel>
              <Input
                value={accessKeyId}
                onValueChange={setAccessKeyId}
                placeholder="admin"
                required
                autoComplete="username"
                className="h-10 w-full rounded-lg border border-[#8DE5DB]/18 bg-[#0A1317] px-3 text-sm text-[#F1F5F4] placeholder:text-[#526B69] focus:outline-none focus:border-[#4FB8B2] focus:ring-2 focus:ring-[#4FB8B2]/25 transition-colors"
              />
            </Field>

            <Field name="secretAccessKey">
              <FieldLabel className="text-xs font-medium text-[#CFE0DE]">
                Password or secret key
              </FieldLabel>
              <Input
                value={secretAccessKey}
                onValueChange={setSecretAccessKey}
                type="password"
                placeholder="Enter secret key"
                required
                autoComplete="current-password"
                className="h-10 w-full rounded-lg border border-[#8DE5DB]/18 bg-[#0A1317] px-3 text-sm text-[#F1F5F4] placeholder:text-[#526B69] focus:outline-none focus:border-[#4FB8B2] focus:ring-2 focus:ring-[#4FB8B2]/25 transition-colors"
              />
            </Field>

            <Button
              type="submit"
              disabled={isLoading}
              pendingAnnouncement="Signing in to GravSpace console"
              className="w-full h-10 mt-2 rounded-lg bg-[#4FB8B2] hover:bg-[#60D7CF] text-[#081316] text-sm font-semibold inline-flex items-center justify-center gap-2 transition-colors cursor-pointer disabled:opacity-60"
            >
              {isLoading ? (
                <>
                  <RefreshRightIcon className="w-4 h-4 animate-spin" aria-hidden="true" />
                  <span>Verifying credentials</span>
                </>
              ) : (
                <>
                  <span>Continue to console</span>
                  <ChevronRight className="w-4 h-4" aria-hidden="true" />
                </>
              )}
            </Button>
          </form>
        </div>

        <p className="mt-6 text-center text-xs text-[#69827F]">
          Encrypted console session · GravSpace {new Date().getFullYear()}
        </p>
        <div className="mt-2 flex items-center justify-center gap-3 text-[11px] text-[#69827F]">
          <a href="/" className="hover:text-[#D5EAE7] transition-colors">
            Overview
          </a>
          <span aria-hidden="true">·</span>
          <a href="/privacy" className="hover:text-[#D5EAE7] transition-colors">
            Privacy Policy
          </a>
          <span aria-hidden="true">·</span>
          <a href="/terms" className="hover:text-[#D5EAE7] transition-colors">
            Terms of Service
          </a>
        </div>
      </div>

      <Dialog open={alertState !== null} onOpenChange={(open) => { if (!open) setAlertState(null) }}>
        <DialogBackdrop className="fixed inset-0 z-50 bg-black/60 data-starting-style:opacity-0 data-ending-style:opacity-0 transition-opacity duration-150" />
        <DialogContent className="w-[min(24rem,calc(100%-2rem))] p-5 rounded-xl border border-[#8DE5DB]/15 bg-[#101D22] text-[#F1F5F4] shadow-2xl outline-none">
          <div className="flex items-start justify-between gap-3">
            <div className="flex items-start gap-3">
              <div className="w-9 h-9 rounded-lg bg-rose-500/12 border border-rose-500/25 flex items-center justify-center text-rose-400 shrink-0">
                <ShieldAlert className="w-4 h-4" aria-hidden="true" />
              </div>
              <div>
                <DialogTitle className="text-sm font-semibold text-[#F1F5F4]">
                  {alertState?.title ?? 'Authentication error'}
                </DialogTitle>
                <DialogDescription className="text-xs text-[#9BB0AD] mt-1 leading-relaxed">
                  {alertState?.desc ?? ''}
                </DialogDescription>
              </div>
            </div>
            <DialogClose
              aria-label="Close error dialog"
              className="h-7 w-7 inline-flex items-center justify-center rounded-md text-[#8DA5A2] hover:text-[#F1F5F4] hover:bg-white/5 cursor-pointer"
            >
              <X className="w-4 h-4" aria-hidden="true" />
            </DialogClose>
          </div>
          <div className="mt-4 flex justify-end">
            <DialogClose className="h-8 px-4 rounded-lg bg-[#4FB8B2] hover:bg-[#60D7CF] text-[#081316] text-xs font-semibold cursor-pointer transition-colors">
              Dismiss
            </DialogClose>
          </div>
        </DialogContent>
      </Dialog>
    </div>
  )
}
