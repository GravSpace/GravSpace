import {
  Eye,
  EyeOff,
  Copy,
  Download,
  History,
  Trash2,
  KeyRound,
  ShieldAlert,
  ShieldCheck,
} from 'lucide-react'
import { Button } from '../ui/button'
import {
  TYPE_CONFIG,
  type VaultSecret,
  type VaultProject,
  getEnvTheme,
  getProjectTheme,
  getProjectIcon,
} from './vaultTypes'
import { detectSecretFileExt, formatSecretFileSize } from './vaultDownload'

interface SecretTableRowProps {
  secret: VaultSecret
  projects?: VaultProject[]
  currentProject?: string
  currentEnv: string
  revealedValue?: string
  isRevealing: boolean
  onCopyKeyName: (name: string) => void
  onToggleReveal: (s: VaultSecret) => void
  onCopy: (s: VaultSecret) => void
  onDownload: (s: VaultSecret, mode?: 'file' | 'bundle') => void
  onSelectDetail: (s: VaultSecret) => void
  onDelete: (id: string) => void
}

export function SecretTableRow({
  secret: s,
  projects,
  currentProject,
  currentEnv,
  revealedValue,
  isRevealing,
  onCopyKeyName,
  onToggleReveal,
  onCopy,
  onDownload,
  onSelectDetail,
  onDelete,
}: SecretTableRowProps) {
  const typeConf = TYPE_CONFIG[s.secret_type]
  const TypeIcon = typeConf?.icon || KeyRound
  const isRevealed = Boolean(revealedValue)
  const envTheme = getEnvTheme(s.environment)

  return (
    <tr className="hover:bg-muted/25 transition-colors group">
      <td className="py-2 px-3.5 max-w-[230px] sm:max-w-[320px] lg:max-w-[380px]">
        <div className="flex items-center gap-2.5 min-w-0">
          <div className="w-7 h-7 rounded-lg bg-muted/60 flex items-center justify-center shrink-0 border border-border/50">
            <TypeIcon className={`w-3.5 h-3.5 ${typeConf?.color}`} />
          </div>
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-1.5 min-w-0">
              <button
                type="button"
                onClick={() => onCopyKeyName(s.name)}
                className="font-mono font-semibold text-foreground text-xs hover:text-primary transition-colors text-left inline-flex items-center gap-1.5 min-w-0 max-w-full group/btn cursor-pointer"
                title={`${s.name} (click to copy)`}
              >
                <span className="truncate">{s.name}</span>
                <Copy className="w-3 h-3 shrink-0 opacity-0 group-hover/btn:opacity-70 transition-opacity" />
              </button>
            </div>
            {(s.description || (s.tags && s.tags.length > 0)) && (
              <div className="flex flex-wrap items-center gap-1.5 mt-0.5 min-w-0">
                {s.description && (
                  <span className="text-[11px] text-muted-foreground truncate max-w-[220px]">{s.description}</span>
                )}
                {s.tags?.map((tag) => (
                  <span
                    key={tag}
                    className="inline-flex items-center text-[10px] leading-tight py-0.5 px-1.5 rounded-md bg-muted/60 border border-border/50 text-muted-foreground font-mono"
                  >
                    #{tag}
                  </span>
                ))}
              </div>
            )}
          </div>
        </div>
      </td>

      {currentProject === 'all' && (
        <td className="py-2 px-3 whitespace-nowrap">
          {(() => {
            const proj = projects?.find((p) => p.slug === s.project_id)
            const theme = getProjectTheme(proj?.color)
            const IconComp = getProjectIcon(proj?.icon)
            return (
              <span className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-medium border ${theme.badge}`}>
                <IconComp className="w-2.5 h-2.5 shrink-0" />
                <span className="truncate max-w-[90px]">{proj?.name || s.project_id}</span>
              </span>
            )
          })()}
        </td>
      )}

      {currentEnv === 'all' && (
        <td className="py-2 px-3 whitespace-nowrap">
          <span className={`inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[10px] font-medium border ${envTheme.badge}`}>
            <span className={`w-1.5 h-1.5 rounded-full ${envTheme.dot}`} />
            <span className="capitalize">{s.environment}</span>
          </span>
        </td>
      )}

      <td className="py-2 px-3 whitespace-nowrap">
        <div className="inline-flex items-center gap-1.5">
          <span className="text-[11px] text-foreground/85 font-medium">{typeConf?.label || s.secret_type}</span>
          {s.secret_type === 'file' && (
            <span className="inline-flex items-center px-1.5 py-0.5 rounded-md bg-sky-500/10 border border-sky-500/20 text-[10px] font-mono font-medium text-sky-600 dark:text-sky-400">
              .{detectSecretFileExt(s.name, s.metadata)}
              {s.metadata?.size_bytes ? ` · ${formatSecretFileSize(s.metadata.size_bytes)}` : ''}
            </span>
          )}
        </div>
      </td>

      <td className="py-2 px-3">
        <div className="font-mono text-[11px] h-7 px-2.5 rounded-md bg-muted/35 border border-border/50 inline-flex items-center max-w-[180px] select-all truncate">
          {isRevealed ? (
            <span className="text-foreground truncate">{revealedValue}</span>
          ) : (
            <span className="text-muted-foreground tracking-wider text-[10px]">••••••••••••</span>
          )}
        </div>
      </td>

      <td className="py-2 px-3 whitespace-nowrap">
        {s.requires_approval ? (
          <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-semibold bg-amber-500/10 text-amber-600 dark:text-amber-400 border border-amber-500/20">
            <ShieldAlert className="w-3 h-3 text-amber-500" />
            PAM Guarded
          </span>
        ) : (
          <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] text-muted-foreground bg-muted/30 border border-border/50">
            <ShieldCheck className="w-3 h-3 opacity-60" />
            Direct
          </span>
        )}
      </td>

      <td className="py-2 px-3 font-mono text-[11px] whitespace-nowrap">
        <button
          type="button"
          onClick={() => onSelectDetail(s)}
          className="h-6 px-2 rounded-md border border-border/60 bg-background/50 hover:bg-muted font-mono text-[10px] font-medium text-muted-foreground hover:text-foreground transition-colors cursor-pointer tabular-nums"
          title="Click to view version history"
        >
          v{s.current_version}
        </button>
      </td>

      <td className="py-2 px-3.5 text-right whitespace-nowrap">
        <div className="inline-flex items-center gap-0.5 p-0.5 rounded-lg border border-border/60 bg-muted/25">
          <Button
            variant="ghost"
            size="icon"
            onClick={() => onToggleReveal(s)}
            disabled={isRevealing}
            aria-label={isRevealed ? `Hide ${s.name}` : `Reveal ${s.name}`}
            title={isRevealed ? 'Hide value' : 'Reveal value'}
            className="h-6 w-6 rounded-md text-muted-foreground hover:text-foreground hover:bg-background"
          >
            {isRevealed ? <EyeOff className="w-3.5 h-3.5" /> : <Eye className="w-3.5 h-3.5" />}
          </Button>
          <Button
            variant="ghost"
            size="icon"
            onClick={() => onCopy(s)}
            aria-label={`Copy ${s.name} value`}
            title="Copy decrypted value"
            className="h-6 w-6 rounded-md text-muted-foreground hover:text-foreground hover:bg-background"
          >
            <Copy className="w-3.5 h-3.5" />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            onClick={() => onDownload(s, s.secret_type === 'keystore' ? 'bundle' : 'file')}
            aria-label={`Download ${s.name}`}
            title={s.secret_type === 'keystore' ? 'Download keystore & credentials bundle (.zip)' : 'Download secret file / key'}
            className="h-6 w-6 rounded-md text-muted-foreground hover:text-primary hover:bg-background"
          >
            <Download className="w-3.5 h-3.5" />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            onClick={() => onSelectDetail(s)}
            aria-label={`Details and versions for ${s.name}`}
            title="Details, rotate, and version rollback"
            className="h-6 w-6 rounded-md text-muted-foreground hover:text-foreground hover:bg-background"
          >
            <History className="w-3.5 h-3.5" />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            onClick={() => onDelete(s.id)}
            aria-label={`Delete ${s.name}`}
            title="Delete secret"
            className="h-6 w-6 rounded-md text-muted-foreground hover:text-destructive hover:bg-destructive/10"
          >
            <Trash2 className="w-3.5 h-3.5" />
          </Button>
        </div>
      </td>
    </tr>
  )
}
