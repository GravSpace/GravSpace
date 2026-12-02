import { Radio, RadioGroup, RadioIndicator } from '@ui-sdk/react/radio'
import { Folder, HardDrive, Layers, RefreshCw } from 'lucide-react'
import type { GDriveSettings, RoutingStrategy } from './gdriveTypes'

const STRATEGY_ITEMS: Array<{
  value: RoutingStrategy
  label: string
  hint: string
  icon: typeof HardDrive
}> = [
  {
    value: 'most_available',
    label: 'Most Available',
    hint: 'Pick the account with the largest free quota',
    icon: HardDrive,
  },
  {
    value: 'round_robin',
    label: 'Round-Robin',
    hint: 'Distribute uploads evenly across accounts',
    icon: RefreshCw,
  },
  {
    value: 'priority_order',
    label: 'Priority Order',
    hint: 'Fill top priority first, spill over when full',
    icon: Layers,
  },
]

interface Props {
  settings: GDriveSettings | undefined
  onChangeStrategy: (strategy: RoutingStrategy) => void
}

export function RoutingStrategyBar({ settings, onChangeStrategy }: Props) {
  const activeStrategy = settings?.routing_strategy ?? 'most_available'
  const folderName = settings?.root_folder_name || 'gDrive'

  return (
    <section
      className="rounded-xl border border-border/80 bg-card p-3.5 space-y-2.5 shadow-xs"
      aria-label="Upload routing rule"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-xs font-semibold text-foreground">Automatic Upload Routing</h2>
          <p className="text-[11px] text-muted-foreground">
            New uploads and bucket shares are automatically routed into{' '}
            <span className="font-mono font-medium text-foreground">/{folderName}</span>.
          </p>
        </div>
        <span className="inline-flex items-center gap-1.5 rounded-md border bg-muted/40 px-2.5 py-1 text-[11px] font-mono text-muted-foreground">
          <Folder className="w-3.5 h-3.5 text-amber-500" />
          Target: /{folderName}
        </span>
      </div>

      <RadioGroup
        value={activeStrategy}
        aria-label="Upload routing rule"
        onValueChange={(val) => val && onChangeStrategy(val as RoutingStrategy)}
        className="grid grid-cols-1 md:grid-cols-3 gap-2"
      >
        {STRATEGY_ITEMS.map((item) => {
          const selected = activeStrategy === item.value
          const Icon = item.icon
          return (
            <label
              key={item.value}
              className={`flex items-start gap-2.5 rounded-lg border p-2.5 cursor-pointer transition-colors ${
                selected
                  ? 'border-sky-500/50 bg-sky-500/8'
                  : 'border-border/70 bg-background/50 hover:bg-muted/40'
              }`}
            >
              <Radio value={item.value} className="mt-0.5 shrink-0 [--ui-primary:#0ea5e9] [--ui-primary-foreground:#ffffff]">
                <RadioIndicator />
              </Radio>
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-1.5">
                  <Icon className={`w-3.5 h-3.5 shrink-0 ${selected ? 'text-sky-500' : 'text-muted-foreground'}`} />
                  <span className="text-xs font-semibold text-foreground">{item.label}</span>
                </div>
                <p className="text-[11px] text-muted-foreground mt-0.5 leading-snug">{item.hint}</p>
              </div>
            </label>
          )
        })}
      </RadioGroup>
    </section>
  )
}
