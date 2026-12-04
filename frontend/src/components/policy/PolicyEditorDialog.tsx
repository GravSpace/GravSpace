import { useMemo, useState } from 'react'
import { Code2, Copy, Lock, Plus, Settings2, Shield, XCircle } from 'lucide-react'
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
import { Tabs, TabsContent, TabsList, TabsTrigger } from '../ui/tabs'
import { Textarea } from '../ui/textarea'
import { PolicyStatementCard } from './PolicyStatementCard'
import { PRESETS, type Policy, type Statement, buildPolicyJson, defaultStatement } from './policyTypes'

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

  function updateStatementActions(stmtIdx: number, nextActions: string[]) {
    setStatements((prev) =>
      prev.map((s, i) => {
        if (i !== stmtIdx) return s
        const usesAdmin = nextActions.some((a) => a.startsWith('admin:'))
        const nextResource = usesAdmin && s.resource === 'arn:aws:s3:::*' ? '*' : s.resource
        return { ...s, action: nextActions, resource: nextResource }
      }),
    )
  }

  function toggleAction(stmtIdx: number, actionId: string) {
    const target = statements[stmtIdx]
    if (!target) return
    const has = target.action.includes(actionId)
    const nextActions = has
      ? target.action.filter((a) => a !== actionId)
      : [...target.action, actionId]
    updateStatementActions(stmtIdx, nextActions)
  }

  function toggleGroup(stmtIdx: number, groupIds: string[], selectAll: boolean) {
    const target = statements[stmtIdx]
    if (!target) return
    const nextActions = selectAll
      ? [...target.action, ...groupIds.filter((id) => !target.action.includes(id))]
      : target.action.filter((a) => !groupIds.includes(a))
    updateStatementActions(stmtIdx, nextActions)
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
            <Shield className="w-4 h-4 text-[#4FB8B2]" />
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
                <Settings2 className="w-3.5 h-3.5" /> Visual builder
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
                  <PolicyStatementCard
                    key={stmtIdx}
                    stmt={stmt}
                    stmtIdx={stmtIdx}
                    canRemove={statements.length > 1}
                    buckets={buckets}
                    onRemove={() => setStatements((prev) => prev.filter((_, i) => i !== stmtIdx))}
                    onSetEffect={(effect) =>
                      setStatements((prev) => prev.map((s, i) => (i === stmtIdx ? { ...s, effect } : s)))
                    }
                    onSetResource={(resource) =>
                      setStatements((prev) => prev.map((s, i) => (i === stmtIdx ? { ...s, resource } : s)))
                    }
                    onToggleAction={(actionId) => toggleAction(stmtIdx, actionId)}
                    onToggleGroup={(groupIds, selectAll) => toggleGroup(stmtIdx, groupIds, selectAll)}
                  />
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
          <div className="text-xs text-muted-foreground self-center tabular-nums">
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
