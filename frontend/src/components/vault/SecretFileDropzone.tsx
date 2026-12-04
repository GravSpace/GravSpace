import { useRef, useState } from 'react'
import { FileText, Upload } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { formatSecretFileSize } from './vaultDownload'

interface SecretFileDropzoneProps {
  value: string
  encoding: 'utf8' | 'base64'
  bytes: number
  disabled: boolean
  accept: string
  onProcessFile: (file: File) => void
  onLoadCurrent?: () => void
  loadingCurrent?: boolean
}

export function SecretFileDropzone({
  value,
  encoding,
  bytes,
  disabled,
  accept,
  onProcessFile,
  onLoadCurrent,
  loadingCurrent = false,
}: SecretFileDropzoneProps) {
  const [dragging, setDragging] = useState(false)
  const fileInputRef = useRef<HTMLInputElement>(null)

  return (
    <div
      onDragOver={(e) => {
        e.preventDefault()
        if (!disabled) setDragging(true)
      }}
      onDragLeave={() => setDragging(false)}
      onDrop={(e) => {
        e.preventDefault()
        setDragging(false)
        if (disabled) return
        const f = e.dataTransfer.files?.[0]
        if (f) onProcessFile(f)
      }}
      className={`rounded-xl border border-dashed p-4 text-center transition-colors ${
        dragging ? 'border-primary bg-primary/5' : 'border-border/80 bg-background/60 hover:bg-background/90'
      }`}
    >
      <input
        ref={fileInputRef}
        type="file"
        accept={accept}
        disabled={disabled}
        aria-label="Upload secret file"
        onChange={(e) => {
          const f = e.target.files?.[0]
          if (f) onProcessFile(f)
          e.target.value = ''
        }}
        className="hidden"
      />
      <FileText className="w-5 h-5 mx-auto text-[#4FB8B2] mb-1.5" />
      <p className="text-xs font-medium text-foreground">Drop key, config, markdown, or JSON file here</p>
      <p className="text-[10px] text-muted-foreground mt-0.5">
        .txt, .md, .json, .pem, .key, .pub, .env, .yaml, .toml, .conf, .asc (max 2 MiB)
      </p>
      <div className="mt-2.5 flex items-center justify-center gap-2">
        <Button
          type="button"
          variant="outline"
          size="sm"
          disabled={disabled}
          onClick={() => fileInputRef.current?.click()}
          className="h-7 text-[11px] gap-1"
        >
          <Upload className="w-3 h-3" /> Choose File
        </Button>
        {onLoadCurrent && (
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={disabled || loadingCurrent}
            onClick={onLoadCurrent}
            className="h-7 text-[11px]"
          >
            {loadingCurrent ? 'Loading...' : 'Load Current Content'}
          </Button>
        )}
      </div>
      {encoding === 'base64' && value && (
        <p className="mt-2 text-[10px] text-amber-600 dark:text-amber-400 font-mono tabular-nums">
          Binary file staged in Base64 ({formatSecretFileSize(bytes)}).
        </p>
      )}
    </div>
  )
}
