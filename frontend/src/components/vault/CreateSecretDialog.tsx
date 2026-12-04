import { useState, useEffect } from 'react'
import { Plus, ShieldAlert } from 'lucide-react'
import { Dialog, DialogContent, DialogFooter } from '../ui/dialog'
import { Button } from '../ui/button'
import { Input } from '../ui/input'
import { Label } from '../ui/label'
import { Switch } from '../ui/switch'
import { toast } from 'sonner'
import { TYPE_CONFIG, type VaultEnvironment, type VaultProject, type SecretType } from './vaultTypes'
import { CreateSecretHeader } from './CreateSecretHeader'
import { CreateSecretTypeFields } from './CreateSecretTypeFields'

interface Props {
  open: boolean
  onClose: () => void
  projects?: VaultProject[]
  currentProject?: string
  environments: VaultEnvironment[]
  currentEnv: string
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  onSecretCreated: () => void
}

const NAME_PLACEHOLDERS: Record<SecretType, string> = {
  kv: 'e.g. DATABASE_URL',
  agent_token: 'e.g. AGENT_PAYMENT_BOT',
  file: 'e.g. service-account.json',
  keystore: 'e.g. release-keystore.jks',
  certificate: 'e.g. wildcard.domain.crt',
}

export function CreateSecretDialog({
  open,
  onClose,
  projects,
  currentProject,
  environments,
  currentEnv,
  apiBase,
  authFetch,
  onSecretCreated,
}: Props) {
  const [targetEnv, setTargetEnv] = useState<string>(
    currentEnv === 'all' ? environments[0]?.slug || 'development' : currentEnv,
  )
  const [targetProject, setTargetProject] = useState<string>(
    currentProject === 'all' ? projects?.[0]?.slug || 'default' : currentProject || 'default',
  )

  useEffect(() => {
    if (open) {
      setTargetEnv(currentEnv === 'all' ? environments[0]?.slug || 'development' : currentEnv)
      setTargetProject(currentProject === 'all' ? projects?.[0]?.slug || 'default' : currentProject || 'default')
    }
  }, [open, currentEnv, currentProject, environments, projects])

  const [activeType, setActiveType] = useState<SecretType>('kv')
  const [name, setName] = useState('')
  const [value, setValue] = useState('')
  const [description, setDescription] = useState('')
  const [tagsStr, setTagsStr] = useState('')
  const [requiresApproval, setRequiresApproval] = useState(false)
  const [submitting, setSubmitting] = useState(false)
  const [keyAlias, setKeyAlias] = useState('')
  const [storePassword, setStorePassword] = useState('')
  const [keyPassword, setKeyPassword] = useState('')
  const [certPem, setCertPem] = useState('')
  const [privateKeyPem, setPrivateKeyPem] = useState('')
  const [fileEncoding, setFileEncoding] = useState<'utf8' | 'base64'>('utf8')

  function handleGenerateAgentToken() {
    const raw = crypto.randomUUID().replace(/-/g, '') + crypto.randomUUID().replace(/-/g, '')
    setValue(`agy_sec_${raw.slice(0, 48)}`)
    toast.success('Generated high-entropy agent token')
  }

  function handleFileRead(file: File) {
    const reader = new FileReader()
    reader.onload = () => {
      const b64 = reader.result?.toString().split(',')[1] || ''
      setValue(b64)
      setName(file.name.replace(/[^a-zA-Z0-9_\-\.]/g, '_'))
      toast.success(`Loaded file "${file.name}" (${(file.size / 1024).toFixed(1)} KB)`)
    }
    reader.readAsDataURL(file)
  }

  function resetForm() {
    setName('')
    setValue('')
    setDescription('')
    setTagsStr('')
    setRequiresApproval(false)
    setKeyAlias('')
    setStorePassword('')
    setKeyPassword('')
    setCertPem('')
    setPrivateKeyPem('')
    setFileEncoding('utf8')
    onClose()
  }

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    if (!name.trim()) {
      toast.error('Secret name is required.')
      return
    }

    let finalValue = value
    let metadata: Record<string, any> = {}

    if (activeType === 'keystore') {
      if (!finalValue) {
        toast.error('KeyStore binary file or payload is required.')
        return
      }
      metadata = { key_alias: keyAlias.trim(), store_password: storePassword, key_password: keyPassword || storePassword }
    } else if (activeType === 'certificate') {
      if (!certPem.trim()) {
        toast.error('Certificate PEM is required.')
        return
      }
      finalValue = JSON.stringify({ certificate: certPem.trim(), private_key: privateKeyPem.trim() })
    } else if (activeType === 'file') {
      if (!finalValue.trim()) {
        toast.error('Secret file content is required.')
        return
      }
      metadata = { file_name: name.trim(), encoding: fileEncoding }
    } else if (!finalValue.trim()) {
      toast.error('Secret value is required.')
      return
    }

    const tags = tagsStr.split(',').map((t) => t.trim()).filter(Boolean)

    setSubmitting(true)
    try {
      const res = await authFetch(`${apiBase}/admin/vault/secrets`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          name: name.trim(),
          project_id: targetProject,
          environment: targetEnv,
          secret_type: activeType,
          value: finalValue,
          description: description.trim() || null,
          tags: tags.length ? tags : null,
          metadata: Object.keys(metadata).length ? metadata : null,
          requires_approval: requiresApproval,
        }),
      })
      if (!res.ok) {
        const err = await res.json().catch(() => ({}))
        throw new Error(err.message || 'Failed to create secret')
      }
      toast.success(`Secret "${name}" secured in ${targetEnv}.`)
      onSecretCreated()
      resetForm()
    } catch (err: any) {
      toast.error(err.message || 'Error creating secret.')
    } finally {
      setSubmitting(false)
    }
  }

  return (
    <Dialog open={open} onOpenChange={(o) => { if (!o) resetForm() }}>
      <DialogContent className="w-full max-w-[calc(100vw-2rem)] sm:max-w-3xl rounded-2xl border border-border bg-card p-0 overflow-hidden shadow-2xl max-h-[92vh] flex flex-col text-xs">
        <CreateSecretHeader
          projects={projects}
          targetProject={targetProject}
          onChangeProject={setTargetProject}
          environments={environments}
          targetEnv={targetEnv}
          onChangeEnv={setTargetEnv}
        />

        <form onSubmit={handleSubmit} className="flex-1 overflow-y-auto px-5 py-3.5 space-y-3.5 text-xs">
          <div className="space-y-1.5">
            <Label className="text-[11px] font-semibold text-muted-foreground">Secret Category</Label>
            <div className="grid grid-cols-2 sm:grid-cols-5 gap-1.5 p-1 rounded-xl bg-muted/40 border border-border/60">
              {(['kv', 'agent_token', 'file', 'keystore', 'certificate'] as const).map((type) => {
                const conf = TYPE_CONFIG[type]
                const Icon = conf.icon
                const isSelected = activeType === type
                return (
                  <button
                    key={type}
                    type="button"
                    onClick={() => setActiveType(type)}
                    className={`py-2 px-1.5 rounded-lg text-center transition-colors flex flex-col items-center gap-1 cursor-pointer select-none ${
                      isSelected
                        ? 'bg-card text-foreground border border-border shadow-2xs font-semibold'
                        : 'text-muted-foreground hover:text-foreground hover:bg-muted/50 border border-transparent'
                    }`}
                  >
                    <Icon className={`w-3.5 h-3.5 ${isSelected ? 'text-primary' : conf.color}`} />
                    <span className="text-[11px] leading-tight truncate w-full">{conf.label}</span>
                  </button>
                )
              })}
            </div>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
            <div className="space-y-1">
              <Label className="text-xs font-semibold flex items-center gap-1 text-foreground">
                Secret Name / Key <span className="text-rose-500">*</span>
              </Label>
              <Input value={name} onChange={(e) => setName(e.target.value)} placeholder={NAME_PLACEHOLDERS[activeType]} className="h-8 font-mono text-xs" required />
            </div>

            <div className="space-y-1">
              <Label className="text-xs font-semibold text-foreground">Tags (comma-separated)</Label>
              <Input value={tagsStr} onChange={(e) => setTagsStr(e.target.value)} placeholder="database, payment, ai" className="h-8 text-xs" />
            </div>
          </div>

          <CreateSecretTypeFields
            activeType={activeType}
            name={name}
            value={value}
            fileEncoding={fileEncoding}
            keyAlias={keyAlias}
            storePassword={storePassword}
            keyPassword={keyPassword}
            certPem={certPem}
            privateKeyPem={privateKeyPem}
            submitting={submitting}
            onChangeName={setName}
            onChangeValue={setValue}
            onChangeFileEncoding={setFileEncoding}
            onChangeKeyAlias={setKeyAlias}
            onChangeStorePassword={setStorePassword}
            onChangeKeyPassword={setKeyPassword}
            onChangeCertPem={setCertPem}
            onChangePrivateKeyPem={setPrivateKeyPem}
            onGenerateAgentToken={handleGenerateAgentToken}
            onUploadKeystoreFile={handleFileRead}
          />

          <div className="space-y-1">
            <Label className="text-xs font-semibold text-foreground">Description / Notes</Label>
            <Input value={description} onChange={(e) => setDescription(e.target.value)} placeholder="e.g. Master database connection for billing services" className="h-8 text-xs" />
          </div>

          <div className="p-2.5 rounded-xl bg-amber-500/5 border border-amber-500/20 flex items-center justify-between gap-3 hover:bg-amber-500/10 transition-colors">
            <div className="flex items-center gap-2.5 min-w-0">
              <div className="w-7 h-7 rounded-lg bg-amber-500/10 border border-amber-500/20 flex items-center justify-center shrink-0">
                <ShieldAlert className="w-3.5 h-3.5 text-amber-500" />
              </div>
              <div className="min-w-0">
                <Label className="text-xs font-semibold text-foreground block cursor-pointer">
                  Require Privileged Access Approval (PAM)
                </Label>
                <p className="text-[10px] text-muted-foreground truncate">
                  Plaintext reveal requires Just-In-Time administrator approval (Dual-Control).
                </p>
              </div>
            </div>
            <Switch checked={requiresApproval} onCheckedChange={setRequiresApproval} className="shrink-0 data-[state=checked]:bg-amber-500" />
          </div>

          <DialogFooter className="pt-3 border-t border-border/50 flex items-center justify-end gap-2 shrink-0">
            <Button type="button" variant="outline" size="sm" onClick={resetForm} disabled={submitting} className="h-8 text-xs">
              Cancel
            </Button>
            <Button type="submit" size="sm" disabled={submitting} className="h-8 text-xs gap-1.5 shadow-2xs font-semibold">
              <Plus className="w-3.5 h-3.5" />
              {submitting ? 'Encrypting & Storing...' : 'Save Secret'}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
