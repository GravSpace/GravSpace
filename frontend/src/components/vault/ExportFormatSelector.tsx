import { FileText, Code2, Table } from 'lucide-react'
import { Label } from '@/components/ui/label'
import { type ExportFormat, type SecretType, TYPE_CONFIG } from './vaultTypes'

interface ExportFormatSelectorProps {
  format: ExportFormat
  onChangeFormat: (format: ExportFormat) => void
  allTypes: SecretType[]
  selectedTypes: SecretType[]
  onToggleType: (t: SecretType) => void
}

const FORMAT_OPTIONS: { key: ExportFormat; title: string; subtitle: string; icon: typeof FileText }[] = [
  { key: 'dotenv', title: '.env (Shell)', subtitle: 'KEY="VALUE" lines', icon: FileText },
  { key: 'json', title: 'JSON Backup', subtitle: 'Full schema & metadata', icon: Code2 },
  { key: 'csv', title: 'CSV Spreadsheet', subtitle: 'Tabular export', icon: Table },
]

export function ExportFormatSelector({
  format,
  onChangeFormat,
  allTypes,
  selectedTypes,
  onToggleType,
}: ExportFormatSelectorProps) {
  return (
    <>
      <div className="space-y-1.5">
        <Label className="text-[11px] font-semibold">Export Format</Label>
        <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
          {FORMAT_OPTIONS.map((opt) => {
            const Icon = opt.icon
            const active = format === opt.key
            return (
              <button
                key={opt.key}
                type="button"
                onClick={() => onChangeFormat(opt.key)}
                className={`p-2.5 rounded-xl border text-left transition-colors cursor-pointer flex items-center gap-2.5 ${
                  active
                    ? 'border-primary bg-primary/5 text-primary font-semibold'
                    : 'border-border/60 hover:border-border text-muted-foreground hover:text-foreground'
                }`}
              >
                <Icon className="w-4 h-4 shrink-0" />
                <div>
                  <div className="text-xs">{opt.title}</div>
                  <div className="text-[10px] opacity-70">{opt.subtitle}</div>
                </div>
              </button>
            )
          })}
        </div>
      </div>

      <div className="space-y-1.5">
        <Label className="text-[11px] font-semibold">Include Secret Types</Label>
        <div className="flex flex-wrap gap-1.5">
          {allTypes.map((t) => {
            const conf = TYPE_CONFIG[t]
            const Icon = conf.icon
            const isSelected = selectedTypes.includes(t)
            return (
              <button
                key={t}
                type="button"
                onClick={() => onToggleType(t)}
                className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-[11px] font-medium border transition-colors cursor-pointer ${
                  isSelected
                    ? 'bg-primary/10 text-primary border-primary/30 font-semibold'
                    : 'bg-muted/40 text-muted-foreground border-transparent hover:text-foreground'
                }`}
              >
                <Icon className="w-3.5 h-3.5" />
                <span>{conf.label}</span>
              </button>
            )
          })}
        </div>
      </div>
    </>
  )
}
