import { useEffect, useState } from 'react'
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
import { Settings2, X } from 'lucide-react'
import type { GDriveSettings } from './gdriveTypes'

interface Props {
  open: boolean
  onClose: () => void
  settings: GDriveSettings | undefined
  onSave: (patch: {
    root_folder_name: string
    client_id?: string
    client_secret?: string
  }) => Promise<boolean>
}

export function PoolSettingsDialog({ open, onClose, settings, onSave }: Props) {
  const [rootFolderName, setRootFolderName] = useState('gDrive')
  const [clientId, setClientId] = useState('')
  const [clientSecret, setClientSecret] = useState('')
  const [saving, setSaving] = useState(false)

  useEffect(() => {
    if (!open) return
    setRootFolderName(settings?.root_folder_name || 'gDrive')
    setClientId(settings?.client_id || '')
    setClientSecret('')
  }, [open, settings])

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    setSaving(true)
    try {
      const ok = await onSave({
        root_folder_name: rootFolderName.trim() || 'gDrive',
        client_id: clientId.trim() || undefined,
        client_secret: clientSecret.trim() || undefined,
      })
      if (ok) onClose()
    } finally {
      setSaving(false)
    }
  }

  return (
    <Dialog open={open} onOpenChange={(next) => { if (!next) onClose() }}>
      <DialogBackdrop className="fixed inset-0 z-50 bg-black/55 backdrop-blur-[2px]" />
      <DialogContent className="fixed left-1/2 top-1/2 z-50 w-[min(30rem,calc(100%-2rem))] -translate-x-1/2 -translate-y-1/2 rounded-xl border bg-popover p-5 text-popover-foreground shadow-2xl space-y-4 outline-none">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="h-9 w-9 rounded-lg bg-muted border flex items-center justify-center shrink-0">
              <Settings2 className="w-4 h-4 text-muted-foreground" />
            </div>
            <div>
              <DialogTitle className="text-sm font-semibold">gDrive Pool Settings</DialogTitle>
              <DialogDescription className="text-xs text-muted-foreground mt-0.5">
                Configure target folder name and Google OAuth credentials.
              </DialogDescription>
            </div>
          </div>
          <DialogClose
            aria-label="Close pool settings"
            className="h-7 w-7 inline-flex items-center justify-center rounded-md text-muted-foreground hover:bg-muted cursor-pointer"
          >
            <X className="w-4 h-4" />
          </DialogClose>
        </div>

        <form onSubmit={handleSubmit} className="space-y-3 text-xs">
          <Field name="root_folder_name" className="space-y-1">
            <FieldLabel className="text-xs font-medium">Root Folder Name in Google Drive</FieldLabel>
            <Input
              value={rootFolderName}
              onValueChange={setRootFolderName}
              placeholder="gDrive"
              className="h-8.5 w-full rounded-md border border-input bg-background px-2.5 font-mono text-xs"
            />
          </Field>
          <Field name="pool_client_id" className="space-y-1">
            <FieldLabel className="text-xs font-medium">Google OAuth Client ID</FieldLabel>
            <Input
              value={clientId}
              onValueChange={setClientId}
              placeholder="xxxx.apps.googleusercontent.com"
              className="h-8.5 w-full rounded-md border border-input bg-background px-2.5 font-mono text-xs"
            />
          </Field>
          <Field name="pool_client_secret" className="space-y-1">
            <FieldLabel className="text-xs font-medium">Google OAuth Client Secret</FieldLabel>
            <Input
              type="password"
              value={clientSecret}
              onValueChange={setClientSecret}
              placeholder={settings?.has_client_secret ? 'Saved encrypted (blank to keep)' : 'GOCSPX-...'}
              className="h-8.5 w-full rounded-md border border-input bg-background px-2.5 font-mono text-xs"
            />
          </Field>
          <div className="flex justify-end gap-2 pt-2 border-t">
            <Button type="button" onClick={onClose} className="h-8 px-3 rounded-md border text-xs cursor-pointer">
              Cancel
            </Button>
            <Button
              type="submit"
              disabled={saving}
              className="h-8 px-3.5 rounded-md bg-primary text-primary-foreground text-xs font-medium cursor-pointer"
            >
              {saving ? 'Saving...' : 'Save Settings'}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  )
}
