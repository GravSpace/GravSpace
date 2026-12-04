import type { ComponentType } from 'react'

export interface StatCardItem {
  label: string
  value: string
  sub: string
  icon: ComponentType<{ className?: string }>
  accent: 'teal' | 'emerald' | 'amber' | 'neutral' | 'rose'
}

interface Props {
  stats: StatCardItem[]
}

const iconBgMap: Record<StatCardItem['accent'], string> = {
  teal: 'bg-[#4FB8B2]/10 text-[#328F97] dark:text-[#60D7CF]',
  emerald: 'bg-emerald-500/10 text-emerald-600 dark:text-emerald-400',
  amber: 'bg-amber-500/10 text-amber-600 dark:text-amber-400',
  neutral: 'bg-muted text-muted-foreground',
  rose: 'bg-rose-500/10 text-rose-600 dark:text-rose-400',
}

export function DashboardStatCards({ stats }: Props) {
  return (
    <div className="grid gap-3 grid-cols-2 lg:grid-cols-4">
      {stats.map((stat) => (
        <div
          key={stat.label}
          className="rounded-xl border border-border bg-card p-4 transition-colors hover:border-border/80"
        >
          <div className="flex items-center justify-between mb-2">
            <span className="text-xs font-medium text-muted-foreground">{stat.label}</span>
            <div className={`h-7 w-7 rounded-lg flex items-center justify-center ${iconBgMap[stat.accent]}`}>
              <stat.icon className="h-3.5 w-3.5" />
            </div>
          </div>
          <div className="text-xl font-semibold tracking-tight tabular-nums">{stat.value}</div>
          <p className="text-xs text-muted-foreground mt-0.5 tabular-nums">{stat.sub}</p>
        </div>
      ))}
    </div>
  )
}
