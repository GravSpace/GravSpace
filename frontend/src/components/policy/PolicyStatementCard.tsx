import { Check, CheckCircle2, Trash2, XCircle } from 'lucide-react'
import { Button } from '../ui/button'
import { Input } from '../ui/input'
import { Label } from '../ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '../ui/select'
import { ACTION_GROUPS, type Statement } from './policyTypes'

interface PolicyStatementCardProps {
  stmt: Statement
  stmtIdx: number
  canRemove: boolean
  buckets: string[]
  onRemove: () => void
  onSetEffect: (effect: 'Allow' | 'Deny') => void
  onSetResource: (resource: string) => void
  onToggleAction: (actionId: string) => void
  onToggleGroup: (groupActionIds: string[], selectAll: boolean) => void
}

export function PolicyStatementCard({
  stmt,
  stmtIdx,
  canRemove,
  buckets,
  onRemove,
  onSetEffect,
  onSetResource,
  onToggleAction,
  onToggleGroup,
}: PolicyStatementCardProps) {
  return (
    <div className="rounded-lg border bg-muted/20 p-3.5 space-y-3 min-w-0">
      <div className="flex items-center justify-between gap-2">
        <span className="text-xs font-semibold text-foreground">Statement #{stmtIdx + 1}</span>
        {canRemove && (
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="h-7 text-xs text-destructive hover:bg-destructive/10 px-2"
            onClick={onRemove}
          >
            <Trash2 className="w-3 h-3 mr-1" /> Remove
          </Button>
        )}
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 min-w-0">
        <div className="space-y-1.5">
          <Label className="text-xs font-medium text-muted-foreground">Effect</Label>
          <div className="flex gap-1.5">
            <button
              type="button"
              onClick={() => onSetEffect('Allow')}
              className={`flex-1 h-9 rounded-md border text-xs font-medium transition-colors cursor-pointer flex items-center justify-center gap-1.5 ${
                stmt.effect === 'Allow'
                  ? 'border-emerald-500/40 bg-emerald-500/15 text-emerald-700 dark:text-emerald-400'
                  : 'bg-background hover:bg-muted text-muted-foreground'
              }`}
            >
              <CheckCircle2 className="w-3.5 h-3.5" /> Allow
            </button>
            <button
              type="button"
              onClick={() => onSetEffect('Deny')}
              className={`flex-1 h-9 rounded-md border text-xs font-medium transition-colors cursor-pointer flex items-center justify-center gap-1.5 ${
                stmt.effect === 'Deny'
                  ? 'border-rose-500/40 bg-rose-500/15 text-rose-700 dark:text-rose-400'
                  : 'bg-background hover:bg-muted text-muted-foreground'
              }`}
            >
              <XCircle className="w-3.5 h-3.5" /> Deny
            </button>
          </div>
        </div>

        <div className="space-y-1.5 min-w-0">
          <Label className="text-xs font-medium text-muted-foreground">Resource target</Label>
          <div className="flex gap-1.5 min-w-0">
            <Select
              onValueChange={(val) => {
                if (val === '*') onSetResource('*')
                else if (val) onSetResource(`arn:aws:s3:::${val}/*`)
              }}
            >
              <SelectTrigger className="w-32 shrink-0 text-xs">
                <SelectValue placeholder="Scope" />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="*" className="text-xs">
                  All (*)
                </SelectItem>
                {buckets.map((b) => (
                  <SelectItem key={b} value={b} className="text-xs font-mono">
                    {b}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            <Input
              value={stmt.resource}
              onChange={(e) => onSetResource(e.target.value)}
              placeholder="*"
              className="text-xs font-mono flex-1 min-w-0"
            />
          </div>
        </div>
      </div>

      <div className="space-y-2 min-w-0">
        <Label className="text-xs font-medium text-muted-foreground">Actions</Label>
        <div className="space-y-2 min-w-0">
          {ACTION_GROUPS.map((group) => {
            const GroupIcon = group.icon
            const groupIds = group.actions.map((a) => a.id)
            const allSelected = groupIds.every((id) => stmt.action.includes(id))
            const someSelected = groupIds.some((id) => stmt.action.includes(id))

            return (
              <div key={group.group} className="rounded-lg border bg-background p-3 min-w-0">
                <button
                  type="button"
                  className="w-full flex items-center justify-between mb-2 cursor-pointer"
                  onClick={() => onToggleGroup(groupIds, !allSelected)}
                >
                  <div className="flex items-center gap-2">
                    <GroupIcon className="w-3.5 h-3.5 text-muted-foreground" />
                    <span className="text-xs font-medium text-foreground">{group.group}</span>
                  </div>
                  <div
                    className={`w-4 h-4 rounded border flex items-center justify-center ${
                      allSelected || someSelected
                        ? 'bg-primary border-primary text-primary-foreground'
                        : 'border-input'
                    }`}
                  >
                    {allSelected && <Check className="w-3 h-3" />}
                    {someSelected && !allSelected && <span className="text-[10px] leading-none">–</span>}
                  </div>
                </button>

                <div className="grid grid-cols-1 sm:grid-cols-2 gap-1.5 min-w-0">
                  {group.actions.map((action) => {
                    const checked = stmt.action.includes(action.id)
                    return (
                      <button
                        type="button"
                        key={action.id}
                        onClick={() => onToggleAction(action.id)}
                        className={`flex items-center gap-2 p-2 rounded-md text-left border transition-colors cursor-pointer min-w-0 ${
                          checked ? 'border-primary/40 bg-primary/5' : 'border-transparent hover:bg-muted/60'
                        }`}
                      >
                        <div
                          className={`w-3.5 h-3.5 rounded border flex items-center justify-center shrink-0 ${
                            checked ? 'bg-primary border-primary text-primary-foreground' : 'border-input'
                          }`}
                        >
                          {checked && <Check className="w-2.5 h-2.5" />}
                        </div>
                        <div className="min-w-0 flex-1">
                          <p className="text-xs font-medium leading-tight truncate text-foreground">
                            {action.label}
                          </p>
                          <p className="text-[11px] font-mono text-muted-foreground truncate mt-0.5">
                            {action.id}
                          </p>
                        </div>
                      </button>
                    )
                  })}
                </div>
              </div>
            )
          })}
        </div>
      </div>
    </div>
  )
}
