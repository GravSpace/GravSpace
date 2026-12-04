import { Copy, Download, Key } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '../ui/button'
import { type VaultSecret, downloadKeyStoreCredentials } from './vaultTypes'

interface SecretKeystoreCardProps {
  secret: VaultSecret
}

export function SecretKeystoreCard({ secret }: SecretKeystoreCardProps) {
  if (secret.secret_type !== 'keystore' || !secret.metadata) return null

  return (
    <div className="p-3.5 rounded-xl bg-muted/40 border border-border/60 space-y-2.5 text-xs">
      <div className="flex items-center justify-between">
        <span className="font-semibold text-[11px] text-muted-foreground flex items-center gap-1.5">
          <Key className="w-3.5 h-3.5 text-amber-500" />
          KeyStore Parameters
        </span>
        <Button
          type="button"
          variant="outline"
          size="sm"
          onClick={() => {
            downloadKeyStoreCredentials(secret)
            toast.success('Downloaded credentials text file')
          }}
          className="h-6 text-[10px] gap-1 px-2 border-border/60 hover:bg-card"
        >
          <Download className="w-3 h-3" /> Download Credentials (.txt)
        </Button>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-2 gap-2 pt-0.5 font-mono text-[11px]">
        {secret.metadata.key_alias && (
          <div className="p-2.5 rounded-lg bg-background border border-border/40 flex items-center justify-between">
            <div>
              <span className="text-[10px] text-muted-foreground block font-sans">Key Alias</span>
              <span className="text-foreground font-semibold select-all">{secret.metadata.key_alias}</span>
            </div>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => {
                navigator.clipboard.writeText(secret.metadata?.key_alias || '')
                toast.success('Key alias copied')
              }}
              className="h-6 w-6 p-0 text-muted-foreground hover:text-foreground"
              title="Copy Alias"
            >
              <Copy className="w-3 h-3" />
            </Button>
          </div>
        )}
        {secret.metadata.store_password && (
          <div className="p-2.5 rounded-lg bg-background border border-border/40 flex items-center justify-between">
            <div>
              <span className="text-[10px] text-muted-foreground block font-sans">Store Password</span>
              <span className="text-foreground font-semibold select-all">{secret.metadata.store_password}</span>
            </div>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => {
                navigator.clipboard.writeText(secret.metadata?.store_password || '')
                toast.success('Store password copied')
              }}
              className="h-6 w-6 p-0 text-muted-foreground hover:text-foreground"
              title="Copy Password"
            >
              <Copy className="w-3 h-3" />
            </Button>
          </div>
        )}
      </div>
    </div>
  )
}
