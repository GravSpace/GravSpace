import { Lock, ChevronDown } from 'lucide-react'
import { DialogHeader, DialogTitle, DialogDescription } from '../ui/dialog'
import { type VaultEnvironment, type VaultProject, getEnvTheme } from './vaultTypes'
import { Folder } from '#/lib/iconsax-adapter'

interface CreateSecretHeaderProps {
  projects?: VaultProject[]
  targetProject: string
  onChangeProject: (slug: string) => void
  environments: VaultEnvironment[]
  targetEnv: string
  onChangeEnv: (slug: string) => void
}

export function CreateSecretHeader({
  projects,
  targetProject,
  onChangeProject,
  environments,
  targetEnv,
  onChangeEnv,
}: CreateSecretHeaderProps) {
  const currentEnvObj = environments.find((e) => e.slug === targetEnv)
  const envTheme = getEnvTheme(currentEnvObj?.color)

  return (
    <DialogHeader className="px-5 py-3.5 border-b border-border/50 bg-muted/20 flex flex-row items-center justify-between shrink-0 pr-12">
      <div className="flex items-center gap-3 min-w-0">
        <div className="w-9 h-9 rounded-xl bg-muted border border-border flex items-center justify-center text-[#4FB8B2] shrink-0">
          <Lock className="w-4 h-4" />
        </div>
        <div className="min-w-0">
          <div className="flex items-center gap-2 flex-wrap">
            <DialogTitle className="text-sm font-semibold tracking-tight text-foreground">Add New Secret</DialogTitle>
            {projects && projects.length > 0 && (
              <div className="relative inline-flex items-center">
                <Folder size={11} variant="Linear" className="w-3 h-3 absolute left-2 pointer-events-none text-muted-foreground shrink-0" />
                <select
                  value={targetProject}
                  onChange={(e) => onChangeProject(e.target.value)}
                  className="h-5 pl-6 pr-5 rounded-full text-[10px] font-semibold border border-border bg-muted/60 text-foreground appearance-none cursor-pointer transition-colors focus:outline-none focus:ring-1 focus:ring-primary"
                  title="Target Project"
                >
                  {projects.map((p) => (
                    <option key={p.slug} value={p.slug} className="bg-popover text-popover-foreground">
                      {p.name}
                    </option>
                  ))}
                </select>
                <ChevronDown className="w-2.5 h-2.5 absolute right-1.5 pointer-events-none opacity-60" />
              </div>
            )}
            <div className="relative inline-flex items-center">
              <select
                value={targetEnv}
                onChange={(e) => onChangeEnv(e.target.value)}
                className={`h-5 pl-2 pr-5 rounded-full text-[10px] font-semibold font-mono border appearance-none cursor-pointer transition-colors ${envTheme.badge} focus:outline-none focus:ring-1 focus:ring-primary`}
                title="Target Environment"
              >
                {environments.map((e) => (
                  <option key={e.slug} value={e.slug} className="bg-popover text-popover-foreground font-sans">
                    ● {e.name}
                  </option>
                ))}
              </select>
              <ChevronDown className="w-2.5 h-2.5 absolute right-1.5 pointer-events-none opacity-60" />
            </div>
          </div>
          <DialogDescription className="text-[11px] text-muted-foreground mt-0.5 truncate">
            Encrypted at rest with AES-256-GCM authenticated encryption.
          </DialogDescription>
        </div>
      </div>
    </DialogHeader>
  )
}
