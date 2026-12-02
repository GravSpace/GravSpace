import { useMemo, useState } from 'react'
import { Check, CheckCircle2, Code2, Copy, Lock, Plus, Shield, Sparkles, Trash2, XCircle } from 'lucide-react'
import { toast } from 'sonner'
import { Badge } from '../ui/badge'
import { Button } from '../ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '../ui/dialog'
import { Input } from '../ui/input'
import { Label } from '../ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '../ui/select'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '../ui/tabs'
import { Textarea } from '../ui/textarea'
import {
  ACTION_GROUPS,
  PRESETS,
  type Policy,
  type Statement,
  buildPolicyJson,
  defaultStatement,
} from './policyTypes'

interface Props {
  open: boolean
  onClose: () => void
  buckets: string[]
  onCreated: (policy: Policy) => void
}

export function PolicyEditorDialog({ open, onClose, buckets, onCreated }: Props) {
  const [policyName, setPolicyName] = useState('')
  const [statements, setStatements] = useState<Statement[]>([defaultStatement()])
  const [jsonMode, setJsonMode] = useState(false)
  const [rawJson, setRawJson] = useState('')
  const [jsonError, setJsonError] = useState<string | null>(null)
  const [submitting, setSubmitting] = useState(false)

  const liveJson = useMemo(
    () => buildPolicyJson(policyName || 'PolicyName', statements),
    [policyName, statements],
  )

  function handleTabChange(val: string) {
    if (val === 'json') {
      setRawJson(liveJson)
      setJsonError(null)
    }
    setJsonMode(val === 'json')
  }

  function toggleAction(stmtIdx: number, actionId: string) {
    setStatements((prev) =>
      prev.map((s, i) => {
        if (i !== stmtIdx) return s
        const has = s.action.includes(actionId)
        const nextActions = has ? s.action.filter((a) => a !== actionId) : [...s.action, actionId]
        const usesAdmin = nextActions.some((a) => a.startsWith('admin:'))
        const nextResource = usesAdmin && s.resource === 'arn:aws:s3:::*' ? '*' : s.resource
        return { ...s, action: nextActions, resource: nextResource }
      }),
    )
  }

  function setEffect(stmtIdx: number, effect: 'Allow' | 'Deny') {
    setStatements((prev) => prev.map((s, i) => (i === stmtIdx ? { ...s, effect } : s)))
  }

  function setResource(stmtIdx: number, resource: string) {
    setStatements((prev) => prev.map((s, i) => (i === stmtIdx ? { ...s, resource } : s)))
  }

  function applyPreset(preset: (typeof PRESETS)[0]) {
    const usesAdmin = preset.actions.some((a) => a.startsWith('admin:'))
    setStatements([{ effect: 'Allow', action: preset.actions, resource: usesAdmin ? '*' : 'arn:aws:s3:::*' }])
  }

  function resetDialog() {
    setPolicyName('')
    setStatements([defaultStatement()])
    setRawJson('')
    setJsonError(null)
    setJsonMode(false)
    onClose()
  }

  function handleSubmit() {
    let payload: Policy
    try {
      payload = jsonMode ? JSON.parse(rawJson) : JSON.parse(liveJson)
    } catch (e: any) {
      toast.error(`Invalid JSON: ${e.message}`)
      return
    }
    if (!payload.name?.trim()) {
      toast.error('Policy name is required.')
      return
    }

    setSubmitting(true)
    try {
      onCreated(payload)
      resetDialog()
    } finally {
      setSubmitting(false)
    }
  }

  const totalActions = statements.reduce((acc, s) => acc + s.action.length, 0)

  return (
    <Dialog open={open} onOpenChange={(o) => { if (!o) resetDialog() }}>
      <DialogContent className="sm:max-w-3xl max-h-[90dvh] flex flex-col p-0 gap-0">
        <DialogHeader className="px-5 py-4 border-b shrink-0 bg-muted/20 flex flex-row items-center gap-3 text-left">
          <div className="w-9 h-9 rounded-lg bg-muted border flex items-center justify-center shrink-0">
            <Shield className="w-4 h-4 text-muted-foreground" />
          </div>
          <div className="min-w-0">
            <DialogTitle className="text-base font-semibold tracking-tight">Create security policy</DialogTitle>
            <DialogDescription className="text-xs text-muted-foreground mt-0.5">
              Define storage and admin console permissions visually or in JSON.
            </DialogDescription>
          </div>
        </DialogHeader>

        <div className="flex-1 min-w-0 overflow-y-auto px-5 py-4 space-y-4">
          <div className="space-y-1.5">
            <Label htmlFor="new-policy-name" className="text-xs font-medium">
              Policy name
            </Label>
            <Input
              id="new-policy-name"
              value={policyName}
              onChange={(e) => setPolicyName(e.target.value)}
              placeholder="e.g. stats-and-audit-reader"
              className="font-mono text-xs"
            />
          </div>

          <Tabs value={jsonMode ? 'json' : 'builder'} onValueChange={handleTabChange} className="min-w-0">
            <TabsList className="w-full grid grid-cols-2">
              <TabsTrigger value="builder" className="gap-1.5">
                <Sparkles className="w-3.5 h-3.5" /> Visual builder
              </TabsTrigger>
              <TabsTrigger value="json" className="gap-1.5">
                <Code2 className="w-3.5 h-3.5" /> JSON editor
              </TabsTrigger>
            </TabsList>

            <TabsContent value="builder" className="space-y-4 mt-4 min-w-0">
              <div className="space-y-2 min-w-0">
                <span className="text-xs font-medium text-muted-foreground block">Quick presets</span>
                <div className="grid grid-cols-2 sm:grid-cols-5 gap-2">
                  {PRESETS.map((preset) => {
                    const Icon = preset.icon
                    return (
                      <button
                        type="button"
                        key={preset.name}
                        onClick={() => applyPreset(preset)}
                        className="flex flex-col items-start gap-1 p-2.5 rounded-lg border bg-card hover:bg-muted/50 text-left transition-colors cursor-pointer min-w-0"
                      >
                        <div className="flex items-center gap-1.5 text-foreground">
                          <Icon className="w-3.5 h-3.5 text-muted-foreground shrink-0" />
                          <span className="text-xs font-medium truncate">{preset.name}</span>
                        </div>
                        <span className="text-[11px] text-muted-foreground leading-snug line-clamp-2">
                          {preset.description}
                        </span>
                      </button>
                    )
                  })}
                </div>
              </div>

              <div className="space-y-3 min-w-0">
                {statements.map((stmt, stmtIdx) => (
                  <div key={stmtIdx} className="rounded-lg border bg-muted/20 p-3.5 space-y-3 min-w-0">
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-xs font-semibold text-foreground">Statement #{stmtIdx + 1}</span>
                      {statements.length > 1 && (
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          className="h-7 text-xs text-destructive hover:bg-destructive/10 px-2"
                          onClick={() => setStatements((prev) => prev.filter((_, i) => i !== stmtIdx))}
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
                            onClick={() => setEffect(stmtIdx, 'Allow')}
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
                            onClick={() => setEffect(stmtIdx, 'Deny')}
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
                              if (val === '*') setResource(stmtIdx, '*')
                              else if (val) setResource(stmtIdx, `arn:aws:s3:::${val}/*`)
                            }}
                          >
                            <SelectTrigger className="w-32 shrink-0 text-xs">
                              <SelectValue placeholder="Scope" />
                            </SelectTrigger>
                            <SelectContent>
                              <SelectItem value="*" className="text-xs">All (*)</SelectItem>
                              {buckets.map((b) => (
                                <SelectItem key={b} value={b} className="text-xs font-mono">
                                  {b}
                                </SelectItem>
                              ))}
                            </SelectContent>
                          </Select>
                          <Input
                            value={stmt.resource}
                            onChange={(e) => setResource(stmtIdx, e.target.value)}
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
                          const allSelected = group.actions.every((a) => stmt.action.includes(a.id))
                          const someSelected = group.actions.some((a) => stmt.action.includes(a.id))

                          return (
                            <div key={group.group} className="rounded-lg border bg-background p-3 min-w-0">
                              <button
                                type="button"
                                className="w-full flex items-center justify-between mb-2 cursor-pointer"
                                onClick={() => {
                                  if (allSelected) {
                                    setStatements((prev) =>
                                      prev.map((s, i) =>
                                        i === stmtIdx
                                          ? { ...s, action: s.action.filter((a) => !group.actions.some((ga) => ga.id === a)) }
                                          : s,
                                      ),
                                    )
                                  } else {
                                    const toAdd = group.actions.map((a) => a.id).filter((id) => !stmt.action.includes(id))
                                    setStatements((prev) =>
                                      prev.map((s, i) => {
                                        if (i !== stmtIdx) return s
                                        const nextActions = [...s.action, ...toAdd]
                                        const usesAdmin = nextActions.some((a) => a.startsWith('admin:'))
                                        const nextResource = usesAdmin && s.resource === 'arn:aws:s3:::*' ? '*' : s.resource
                                        return { ...s, action: nextActions, resource: nextResource }
                                      }),
                                    )
                                  }
                                }}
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
                                      onClick={() => toggleAction(stmtIdx, action.id)}
                                      className={`flex items-center gap-2 p-2 rounded-md text-left border transition-colors cursor-pointer min-w-0 ${
                                        checked
                                          ? 'border-primary/40 bg-primary/5'
                                          : 'border-transparent hover:bg-muted/60'
                                      }`}
                                    >
                                      <div
                                        className={`w-3.5 h-3.5 rounded border flex items-center justify-center shrink-0 ${
                                          checked
                                            ? 'bg-primary border-primary text-primary-foreground'
                                            : 'border-input'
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
                ))}
              </div>

              <Button
                type="button"
                variant="outline"
                size="sm"
                className="w-full border-dashed text-xs"
                onClick={() => setStatements((prev) => [...prev, defaultStatement()])}
              >
                <Plus className="w-3.5 h-3.5 mr-1.5" /> Add statement
              </Button>

              <div className="rounded-lg border overflow-hidden min-w-0">
                <div className="flex items-center justify-between px-3 py-1.5 bg-muted/40 border-b">
                  <span className="text-xs font-medium text-muted-foreground">JSON preview</span>
                  <button
                    type="button"
                    className="text-xs text-muted-foreground hover:text-foreground flex items-center gap-1 cursor-pointer"
                    onClick={() => {
                      navigator.clipboard.writeText(liveJson)
                      toast.success('JSON copied.')
                    }}
                  >
                    <Copy className="w-3 h-3" /> Copy
                  </button>
                </div>
                <pre className="w-full min-w-0 p-3 text-[11px] font-mono text-foreground bg-muted/20 overflow-x-auto max-h-36 leading-relaxed">
                  {liveJson}
                </pre>
              </div>
            </TabsContent>

            <TabsContent value="json" className="space-y-2 mt-4 min-w-0">
              <div className="flex items-center justify-between">
                <Label htmlFor="editor-policy-json" className="text-xs font-medium text-muted-foreground">
                  Policy document (JSON)
                </Label>
                <Badge variant="outline" className="font-mono text-[11px] h-5">
                  IAM 2012-10-17
                </Badge>
              </div>
              <Textarea
                id="editor-policy-json"
                value={rawJson}
                onChange={(e) => {
                  setRawJson(e.target.value)
                  try {
                    JSON.parse(e.target.value)
                    setJsonError(null)
                  } catch (err: any) {
                    setJsonError(err.message)
                  }
                }}
                rows={14}
                spellCheck={false}
                className="w-full min-w-0 font-mono text-xs bg-muted/40 leading-relaxed resize-y"
              />
              {jsonError && (
                <p className="text-xs text-destructive flex items-center gap-1.5">
                  <XCircle className="w-3.5 h-3.5 shrink-0" /> {jsonError}
                </p>
              )}
            </TabsContent>
          </Tabs>
        </div>

        <DialogFooter className="px-5 py-3.5 border-t bg-muted/10 shrink-0 sm:justify-between">
          <div className="text-xs text-muted-foreground self-center">
            {!jsonMode && (
              <span>
                <span className="font-semibold text-foreground">{totalActions}</span>{' '}
                {totalActions === 1 ? 'action' : 'actions'} across{' '}
                <span className="font-semibold text-foreground">{statements.length}</span>{' '}
                {statements.length === 1 ? 'statement' : 'statements'}
              </span>
            )}
          </div>
          <div className="flex gap-2">
            <Button type="button" variant="outline" size="sm" onClick={resetDialog}>
              Cancel
            </Button>
            <Button
              type="button"
              size="sm"
              className="gap-1.5"
              onClick={handleSubmit}
              disabled={!policyName.trim() || submitting || (jsonMode && !!jsonError)}
            >
              <Lock className="w-3.5 h-3.5" />
              {submitting ? 'Creating...' : 'Create policy'}
            </Button>
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
