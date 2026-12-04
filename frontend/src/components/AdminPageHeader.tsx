import type { ReactNode } from 'react'

interface Props {
  title: string
  description?: string
  icon?: ReactNode
  badge?: ReactNode
  actions?: ReactNode
}

export function AdminPageHeader({ title, description, icon, badge, actions }: Props) {
  return (
    <header className="min-h-14 py-2 sm:py-2.5 border-b border-border bg-card px-4 sm:px-6 flex flex-wrap items-center justify-between gap-3 sticky top-0 z-10 shrink-0">
      <div className="flex items-center gap-2.5 min-w-0">
        {icon && (
          <div className="h-8 w-8 rounded-lg border border-border bg-muted/40 flex items-center justify-center shrink-0 text-foreground">
            {icon}
          </div>
        )}
        <div className="min-w-0">
          <div className="flex items-center gap-2">
            <h1 className="text-base font-semibold tracking-tight text-foreground truncate">{title}</h1>
            {badge}
          </div>
          {description && (
            <p className="hidden sm:block text-xs text-muted-foreground truncate">{description}</p>
          )}
        </div>
      </div>
      {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
    </header>
  )
}
