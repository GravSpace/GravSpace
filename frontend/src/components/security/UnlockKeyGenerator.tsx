import { useState } from 'react'
import { Check, Copy, RefreshCw, Eye, EyeOff, ArrowDown } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '../ui/button'
import { generateUnlockKey, type KeyGenMode } from '../../lib/keyGenerator'

interface Props {
  onUseKey: (generated: string) => void
  disabled?: boolean
}

export function UnlockKeyGenerator({ onUseKey, disabled = false }: Props) {
  const [mode, setMode] = useState<KeyGenMode>('random')
  const [generated, setGenerated] = useState('')
  const [visible, setVisible] = useState(true)
  const [copied, setCopied] = useState(false)

  function handleGenerate(nextMode: KeyGenMode = mode) {
    const value = generateUnlockKey(nextMode)
    setMode(nextMode)
    setGenerated(value)
    setCopied(false)
  }

  async function handleCopy() {
    if (!generated) return
    try {
      await navigator.clipboard.writeText(generated)
      setCopied(true)
      toast.success('Generated key copied to clipboard')
      window.setTimeout(() => setCopied(false), 1800)
    } catch {
      toast.error('Clipboard permission denied; select and copy manually')
    }
  }

  return (
    <div className="rounded-xl border border-border/80 bg-muted/35 p-3 space-y-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="inline-flex items-center rounded-full bg-background/80 p-0.5 border border-border/60 text-[11px]">
          <button
            type="button"
            disabled={disabled}
            onClick={() => handleGenerate('random')}
            className={`px-2.5 py-0.5 rounded-full transition-colors cursor-pointer ${
              mode === 'random'
                ? 'bg-[#4FB8B2]/15 text-[#17595d] dark:text-[#7ee0da] font-medium'
                : 'text-muted-foreground hover:text-foreground'
            }`}
          >
            Random key
          </button>
          <button
            type="button"
            disabled={disabled}
            onClick={() => handleGenerate('passphrase')}
            className={`px-2.5 py-0.5 rounded-full transition-colors cursor-pointer ${
              mode === 'passphrase'
                ? 'bg-[#4FB8B2]/15 text-[#17595d] dark:text-[#7ee0da] font-medium'
                : 'text-muted-foreground hover:text-foreground'
            }`}
          >
            Passphrase
          </button>
        </div>

        <Button
          type="button"
          variant="outline"
          size="sm"
          disabled={disabled}
          onClick={() => handleGenerate(mode)}
          className="h-7 px-2.5 rounded-full text-[11px] gap-1.5"
        >
          <RefreshCw className="w-3.5 h-3.5 text-[#4FB8B2]" />
          {generated ? 'Regenerate' : 'Generate key'}
        </Button>
      </div>

      {generated && (
        <div className="space-y-2">
          <div className="flex items-center gap-1.5 rounded-lg border border-border/70 bg-background px-2.5 py-1.5">
            <code
              className={`flex-1 min-w-0 font-mono text-xs break-all select-all text-foreground ${
                visible ? '' : 'blur-[5px]'
              }`}
            >
              {generated}
            </code>
            <Button
              type="button"
              variant="ghost"
              size="icon"
              onClick={() => setVisible((v) => !v)}
              aria-label={visible ? 'Hide generated key' : 'Show generated key'}
              className="h-6.5 w-6.5 rounded-full shrink-0"
            >
              {visible ? <EyeOff className="w-3.5 h-3.5" /> : <Eye className="w-3.5 h-3.5" />}
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="icon"
              onClick={() => void handleCopy()}
              aria-label="Copy generated key"
              className="h-6.5 w-6.5 rounded-full shrink-0"
            >
              {copied ? <Check className="w-3.5 h-3.5 text-emerald-500" /> : <Copy className="w-3.5 h-3.5" />}
            </Button>
          </div>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="text-[11px] text-amber-700 dark:text-amber-300">
              Save this key now — raw keys cannot be viewed again after saving.
            </p>
            <Button
              type="button"
              size="sm"
              disabled={disabled}
              onClick={() => onUseKey(generated)}
              className="h-7 px-2.5 rounded-full text-[11px] gap-1"
            >
              <ArrowDown className="w-3 h-3" />
              Use this key
            </Button>
          </div>
        </div>
      )}
    </div>
  )
}
