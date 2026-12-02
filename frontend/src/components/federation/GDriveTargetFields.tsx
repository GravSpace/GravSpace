import { Field, FieldLabel } from '@ui-sdk/react/field'
import { Input } from '@ui-sdk/react/input'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectItemIndicator,
  SelectTrigger,
  SelectValue,
} from '@ui-sdk/react/select'
import { Switch, SwitchThumb } from '@ui-sdk/react/switch'
import { Link } from '@tanstack/react-router'
import { AlertCircle, Check, ChevronDown, UploadCloud } from 'lucide-react'
import type { GDriveOverview } from '../gdrive/gdriveTypes'

const ROUTING_OPTIONS = [
  { value: 'default', label: 'Pool Default' },
  { value: 'most_available', label: 'Most Available Quota' },
  { value: 'round_robin', label: 'Round Robin' },
  { value: 'priority_order', label: 'Priority Order' },
]

interface GDriveTargetFieldsProps {
  sourceBucket: string
  rootFolderName: string
  targetSubdir: string
  setTargetSubdir: (v: string) => void
  routingOverride: string
  setRoutingOverride: (v: string) => void
  propagateDelete: boolean
  setPropagateDelete: (v: boolean) => void
  gdriveOverview?: GDriveOverview | null
}

export function GDriveTargetFields({
  sourceBucket,
  rootFolderName,
  targetSubdir,
  setTargetSubdir,
  routingOverride,
  setRoutingOverride,
  propagateDelete,
  setPropagateDelete,
  gdriveOverview,
}: GDriveTargetFieldsProps) {
  const activeAccounts = gdriveOverview?.summary.active_accounts ?? 0

  return (
    <div className="p-3 rounded-lg bg-muted/35 border border-border/60 space-y-2.5">
      <div className="text-[10px] font-bold uppercase tracking-wider text-emerald-500 flex items-center justify-between gap-1.5">
        <span className="flex items-center gap-1.5">
          <UploadCloud className="w-3 h-3" /> Google Drive Pool (/{rootFolderName})
        </span>
        {gdriveOverview && (
          <span className="font-mono text-[9.5px] text-muted-foreground">
            {activeAccounts} active acct
          </span>
        )}
      </div>

      {gdriveOverview && activeAccounts === 0 && (
        <div className="flex items-start gap-2 p-2 rounded-md border border-amber-500/30 bg-amber-500/10 text-[11px] text-amber-300">
          <AlertCircle className="w-3.5 h-3.5 shrink-0 mt-0.5 text-amber-400" />
          <div className="leading-snug">
            No active Drive account yet. Tasks will queue until you{' '}
            <Link to="/admin/gdrive" className="underline font-semibold text-amber-200">
              connect Google Drive
            </Link>
            .
          </div>
        </div>
      )}

      <Field name="target_subdir">
        <FieldLabel>Target Subfolder (/gDrive/...)</FieldLabel>
        <Input
          value={targetSubdir}
          onValueChange={setTargetSubdir}
          placeholder={sourceBucket || 'bucket-backup'}
          className="h-8 w-full rounded-md border border-border/80 bg-background px-2.5 text-xs font-mono"
        />
      </Field>

      <Field name="routing_override">
        <FieldLabel>Upload Routing Strategy</FieldLabel>
        <Select
          items={ROUTING_OPTIONS}
          value={routingOverride}
          onValueChange={(v) => setRoutingOverride(v ?? 'default')}
        >
          <SelectTrigger className="min-w-0 w-full h-8 rounded-md border border-border/80 bg-background px-2.5 text-xs">
            <SelectValue />
            <ChevronDown className="size-3 text-muted-foreground shrink-0" aria-hidden="true" />
          </SelectTrigger>
          <SelectContent className="min-w-(--anchor-width) rounded-lg border border-border bg-popover p-1 text-popover-foreground shadow-lg max-h-48">
            {ROUTING_OPTIONS.map((opt) => (
              <SelectItem
                key={opt.value}
                value={opt.value}
                label={opt.label}
                className="flex items-center justify-between gap-2 rounded-md px-2 py-1.5 text-xs cursor-pointer outline-none data-highlighted:bg-accent data-highlighted:text-accent-foreground"
              >
                <span>{opt.label}</span>
                <SelectItemIndicator>
                  <Check className="size-3 text-primary shrink-0" aria-hidden="true" />
                </SelectItemIndicator>
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </Field>

      <div className="flex items-center justify-between pt-0.5">
        <Field name="mirror_deletes">
          <FieldLabel className="text-[11px] font-medium text-foreground">Mirror Deletes to Drive</FieldLabel>
          <Switch checked={propagateDelete} onCheckedChange={setPropagateDelete} className="cursor-pointer">
            <SwitchThumb />
          </Switch>
        </Field>
      </div>
    </div>
  )
}
