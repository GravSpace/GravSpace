import { ClipboardPaste, KeyRound } from 'lucide-react'
import { Button } from '../ui/button'
import { Input } from '../ui/input'
import { Label } from '../ui/label'
import { Textarea } from '../ui/textarea'
import { toast } from 'sonner'
import type { SecretType } from './vaultTypes'
import { SecretFileField } from './SecretFileField'

interface CreateSecretTypeFieldsProps {
  activeType: SecretType
  name: string
  value: string
  fileEncoding: 'utf8' | 'base64'
  keyAlias: string
  storePassword: string
  keyPassword: string
  certPem: string
  privateKeyPem: string
  submitting: boolean
  onChangeName: (name: string) => void
  onChangeValue: (val: string) => void
  onChangeFileEncoding: (enc: 'utf8' | 'base64') => void
  onChangeKeyAlias: (val: string) => void
  onChangeStorePassword: (val: string) => void
  onChangeKeyPassword: (val: string) => void
  onChangeCertPem: (val: string) => void
  onChangePrivateKeyPem: (val: string) => void
  onGenerateAgentToken: () => void
  onUploadKeystoreFile: (file: File) => void
}

export function CreateSecretTypeFields({
  activeType,
  name,
  value,
  fileEncoding,
  keyAlias,
  storePassword,
  keyPassword,
  certPem,
  privateKeyPem,
  submitting,
  onChangeName,
  onChangeValue,
  onChangeFileEncoding,
  onChangeKeyAlias,
  onChangeStorePassword,
  onChangeKeyPassword,
  onChangeCertPem,
  onChangePrivateKeyPem,
  onGenerateAgentToken,
  onUploadKeystoreFile,
}: CreateSecretTypeFieldsProps) {
  if (activeType === 'file') {
    return (
      <SecretFileField
        fileName={name}
        value={value}
        encoding={fileEncoding}
        disabled={submitting}
        onChange={({ value: nextVal, encoding: nextEnc, fileName }) => {
          onChangeValue(nextVal)
          onChangeFileEncoding(nextEnc)
          if (fileName) onChangeName(fileName)
        }}
      />
    )
  }

  if (activeType === 'kv') {
    return (
      <div className="space-y-1">
        <div className="flex items-center justify-between">
          <Label className="text-xs font-semibold text-foreground">
            Secret Value <span className="text-rose-500">*</span>
          </Label>
          <button
            type="button"
            onClick={async () => {
              try {
                const text = await navigator.clipboard.readText()
                if (text) {
                  onChangeValue(text)
                  toast.success('Pasted from clipboard')
                }
              } catch {}
            }}
            className="text-[11px] text-muted-foreground hover:text-primary flex items-center gap-1 transition-colors cursor-pointer"
          >
            <ClipboardPaste className="w-3 h-3" /> <span>Paste</span>
          </button>
        </div>
        <Textarea
          value={value}
          onChange={(e) => onChangeValue(e.target.value)}
          placeholder="Enter connection string, raw token, or key value..."
          className="min-h-[85px] font-mono text-xs bg-zinc-950/30 border-border/60 resize-none leading-relaxed"
          required
        />
      </div>
    )
  }

  if (activeType === 'agent_token') {
    return (
      <div className="space-y-1">
        <div className="flex items-center justify-between">
          <Label className="text-xs font-semibold text-foreground">Agent Bearer Secret</Label>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={onGenerateAgentToken}
            className="h-6 text-[11px] gap-1 text-primary border-primary/30 hover:bg-primary/10"
          >
            <KeyRound className="w-3 h-3" /> Auto-Generate Token
          </Button>
        </div>
        <Input
          value={value}
          onChange={(e) => onChangeValue(e.target.value)}
          placeholder="Click auto-generate or paste token..."
          className="h-8 font-mono text-xs"
          required
        />
      </div>
    )
  }

  if (activeType === 'keystore') {
    return (
      <div className="space-y-2.5 p-3 rounded-xl bg-muted/20 border border-border/50">
        <div className="space-y-1">
          <Label className="text-xs font-semibold text-foreground">
            Upload KeyStore (.jks, .p12, .keystore)
          </Label>
          <Input
            type="file"
            onChange={(e) => {
              const f = e.target.files?.[0]
              if (f) onUploadKeystoreFile(f)
            }}
            className="h-8 text-xs file:mr-2 file:py-0.5 file:px-2 file:rounded-md file:border-0 file:text-[10px] file:bg-primary file:text-primary-foreground cursor-pointer"
          />
        </div>
        <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
          <div className="space-y-1">
            <Label className="text-[11px] text-muted-foreground">Key Alias</Label>
            <Input
              value={keyAlias}
              onChange={(e) => onChangeKeyAlias(e.target.value)}
              placeholder="my-key-alias"
              className="h-8 font-mono text-xs"
            />
          </div>
          <div className="space-y-1">
            <Label className="text-[11px] text-muted-foreground">Store Password</Label>
            <Input
              type="password"
              value={storePassword}
              onChange={(e) => onChangeStorePassword(e.target.value)}
              placeholder="••••••••"
              className="h-8 font-mono text-xs"
            />
          </div>
          <div className="space-y-1">
            <Label className="text-[11px] text-muted-foreground">Key Password</Label>
            <Input
              type="password"
              value={keyPassword}
              onChange={(e) => onChangeKeyPassword(e.target.value)}
              placeholder="(Same as store)"
              className="h-8 font-mono text-xs"
            />
          </div>
        </div>
      </div>
    )
  }

  return (
    <div className="space-y-2">
      <div className="space-y-1">
        <Label className="text-xs font-semibold text-foreground">Certificate Body (PEM / CRT)</Label>
        <Textarea
          value={certPem}
          onChange={(e) => onChangeCertPem(e.target.value)}
          placeholder="-----BEGIN CERTIFICATE-----&#10;...&#10;-----END CERTIFICATE-----"
          className="min-h-[75px] font-mono text-xs resize-none"
          required
        />
      </div>
      <div className="space-y-1">
        <Label className="text-xs font-semibold text-foreground">Private Key (Optional)</Label>
        <Textarea
          value={privateKeyPem}
          onChange={(e) => onChangePrivateKeyPem(e.target.value)}
          placeholder="-----BEGIN RSA PRIVATE KEY-----&#10;...&#10;-----END RSA PRIVATE KEY-----"
          className="min-h-[65px] font-mono text-xs resize-none"
        />
      </div>
    </div>
  )
}
