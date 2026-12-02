import { useEffect, useMemo, useState } from 'react'
import { Check, CheckCircle2, Copy, Shield, XCircle } from 'lucide-react'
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
import { formatPolicyDocument, parsePolicyRecord } from '../policy/policyUtils'
import type { Policy } from './userTypes'

interface Props {
  open: boolean
  onClose: () => void
  targetUser: string
  templates: Policy[]
  onAttachTemplate: (templateName: string) => void
  onAttachInline: (policy: any) => void
}

const INLINE_TEMPLATE = JSON.stringify(
  {
    Version: '2012-10-17',
    Statement: [
      {
        Effect: 'Allow',
        Action: ['admin:stats', 'admin:audit'],
        Resource: ['*'],
      },
    ],
  },
  null,
  2,
)

export function AttachPolicyDialog({
  open,
  onClose,
  targetUser,
  templates,
  onAttachTemplate,
  onAttachInline,
}: Props) {
  const [tab, setTab] = useState<'template' | 'inline'>('template')
  const [selectedTemplate, setSelectedTemplate] = useState('')
  const [inlineName, setInlineName] = useState('')
  const [inlineJson, setInlineJson] = useState(INLINE_TEMPLATE)
  const [copied, setCopied] = useState(false)

  useEffect(() => {
    if (!open) return
    if (templates.length > 0 && !templates.some((t) => t.name === selectedTemplate)) {
      setSelectedTemplate(templates[0].name)
    }
  }, [open, templates, selectedTemplate])

  const selectedRaw = useMemo(
    () => templates.find((t) => t.name === selectedTemplate) ?? null,
    [templates, selectedTemplate],
  )
  const selectedPolicy = useMemo(
    () => (selectedRaw ? parsePolicyRecord(selectedRaw) : null),
    [selectedRaw],
  )
  const formattedJson = useMemo(
    () => (selectedRaw ? formatPolicyDocument(selectedRaw) : ''),
    [selectedRaw],
  )

  const inlineJsonError = useMemo(() => {
    if (!inlineJson.trim()) return 'Policy JSON is required.'
    try {
      const parsed = JSON.parse(inlineJson)
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
        return 'Policy document must be a JSON object.'
      }
      const stmts = parsed.Statement ?? parsed.statement
      if (!Array.isArray(stmts) || stmts.length === 0) {
        return 'Include a non-empty Statement array.'
      }
      return null
    } catch (e: any) {
      return e?.message || 'Invalid JSON syntax.'
    }
  }, [inlineJson])

  function handleFormatInline() {
    try {
      const parsed = JSON.parse(inlineJson)
      setInlineJson(JSON.stringify(parsed, null, 2))
    } catch {
      toast.error('Fix JSON syntax errors before formatting.')
    }
  }

  function handleCopyPreview() {
    if (!formattedJson) return
    navigator.clipboard.writeText(formattedJson)
    setCopied(true)
    toast.success('Policy JSON copied.')
    setTimeout(() => setCopied(false), 1800)
  }

  function handleSubmit() {
    if (tab === 'template') {
      if (!selectedTemplate) {
        toast.error('Select a policy template.')
        return
      }
      onAttachTemplate(selectedTemplate)
      onClose()
      return
    }

    const name = inlineName.trim()
    if (!name) {
      toast.error('Policy name is required.')
      return
    }
    if (inlineJsonError) {
      toast.error(inlineJsonError)
      return
    }

    const parsed = JSON.parse(inlineJson)
    onAttachInline({ name, ...parsed })
    onClose()
  }

  return (
    <Dialog open={open} onOpenChange={(o) => { if (!o) onClose() }}>
      <DialogContent className="sm:max-w-xl p-0 gap-0 flex flex-col max-h-[88dvh]">
        <DialogHeader className="px-5 py-4 border-b bg-muted/20 shrink-0 flex flex-row items-center gap-3 text-left">
          <div className="w-9 h-9 rounded-lg bg-muted border flex items-center justify-center shrink-0">
            <Shield className="w-4 h-4 text-muted-foreground" />
          </div>
          <div className="min-w-0 flex-1">
            <DialogTitle className="text-base font-semibold tracking-tight">Attach policy</DialogTitle>
            <DialogDescription className="text-xs text-muted-foreground mt-0.5 truncate">
              Grant storage or console permissions to <span className="font-medium text-foreground">{targetUser}</span>.
            </DialogDescription>
          </div>
        </DialogHeader>

        <div className="flex-1 min-w-0 overflow-y-auto px-5 py-4 space-y-4">
          <Tabs value={tab} onValueChange={(v) => setTab(v as 'template' | 'inline')} className="min-w-0">
            <TabsList className="grid w-full grid-cols-2">
              <TabsTrigger value="template">Global template</TabsTrigger>
              <TabsTrigger value="inline">Inline policy</TabsTrigger>
            </TabsList>

            <TabsContent value="template" className="space-y-4 mt-4 min-w-0">
              <div className="space-y-1.5 min-w-0">
                <Label htmlFor="attach-policy-template" className="text-xs font-medium">
                  Template
                </Label>
                {templates.length > 0 ? (
                  <Select value={selectedTemplate} onValueChange={setSelectedTemplate}>
                    <SelectTrigger id="attach-policy-template" className="w-full min-w-0 font-mono text-xs">
                      <SelectValue placeholder="Choose a template" />
                    </SelectTrigger>
                    <SelectContent>
                      {templates.map((t) => (
                        <SelectItem key={t.name} value={t.name} className="font-mono text-xs">
                          {t.name}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                ) : (
                  <div className="rounded-lg border border-dashed px-3 py-4 text-xs text-muted-foreground text-center">
                    No global policy templates available. Create one under Security Policies or switch to Inline policy.
                  </div>
                )}
              </div>

              {selectedPolicy && (
                <div className="space-y-3 min-w-0">
                  <div className="rounded-lg border bg-muted/25 p-3 space-y-2.5 min-w-0">
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-xs font-medium text-foreground">Effective statements</span>
                      <span className="text-[11px] font-mono text-muted-foreground">
                        Version {selectedPolicy.version || '2012-10-17'}
                      </span>
                    </div>
                    {selectedPolicy.statement.length > 0 ? (
                      <div className="space-y-2 min-w-0">
                        {selectedPolicy.statement.map((stmt, idx) => {
                          const isAllow = stmt.effect === 'Allow'
                          return (
                            <div
                              key={idx}
                              className="rounded-md border bg-background p-2.5 space-y-2 min-w-0"
                            >
                              <div className="flex items-center justify-between gap-2 min-w-0">
                                <Badge
                                  variant="outline"
                                  className={
                                    isAllow
                                      ? 'border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-400 gap-1'
                                      : 'border-rose-500/30 bg-rose-500/10 text-rose-700 dark:text-rose-400 gap-1'
                                  }
                                >
                                  {isAllow ? <CheckCircle2 className="w-3 h-3" /> : <XCircle className="w-3 h-3" />}
                                  {stmt.effect}
                                </Badge>
                                <span className="text-[11px] font-mono text-muted-foreground truncate">
                                  Resource: <span className="text-foreground">{stmt.resource}</span>
                                </span>
                              </div>
                              <div className="flex flex-wrap gap-1 min-w-0">
                                {stmt.action.map((act) => (
                                  <code
                                    key={act}
                                    className="rounded border bg-muted/50 px-1.5 py-0.5 text-[11px] font-mono text-foreground"
                                  >
                                    {act}
                                  </code>
                                ))}
                              </div>
                            </div>
                          )
                        })}
                      </div>
                    ) : (
                      <p className="text-xs text-muted-foreground">No permission statements defined.</p>
                    )}
                  </div>

                  <div className="space-y-1.5 min-w-0">
                    <div className="flex items-center justify-between">
                      <span className="text-xs font-medium text-muted-foreground">Policy document</span>
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        className="h-7 px-2 text-xs gap-1"
                        onClick={handleCopyPreview}
                      >
                        {copied ? <Check className="w-3 h-3 text-emerald-500" /> : <Copy className="w-3 h-3" />}
                        {copied ? 'Copied' : 'Copy JSON'}
                      </Button>
                    </div>
                    <pre className="w-full min-w-0 max-h-44 overflow-auto rounded-lg border bg-muted/40 p-3 font-mono text-[11px] leading-relaxed text-foreground">
                      {formattedJson}
                    </pre>
                  </div>
                </div>
              )}
            </TabsContent>

            <TabsContent value="inline" className="space-y-3.5 mt-4 min-w-0">
              <div className="space-y-1.5">
                <Label htmlFor="inline-policy-name" className="text-xs font-medium">
                  Policy name
                </Label>
                <Input
                  id="inline-policy-name"
                  value={inlineName}
                  onChange={(e) => setInlineName(e.target.value)}
                  placeholder="e.g. stats-reader"
                  className="font-mono text-xs"
                />
              </div>

              <div className="space-y-1.5 min-w-0">
                <div className="flex items-center justify-between gap-2">
                  <Label htmlFor="inline-policy-json" className="text-xs font-medium">
                    JSON policy document
                  </Label>
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    className="h-7 px-2 text-xs"
                    onClick={handleFormatInline}
                  >
                    Format JSON
                  </Button>
                </div>
                <Textarea
                  id="inline-policy-json"
                  value={inlineJson}
                  onChange={(e) => setInlineJson(e.target.value)}
                  rows={10}
                  spellCheck={false}
                  className="w-full min-w-0 font-mono text-xs bg-muted/40 leading-relaxed resize-y"
                />
                {inlineJsonError ? (
                  <p className="text-xs text-destructive flex items-center gap-1.5">
                    <XCircle className="w-3.5 h-3.5 shrink-0" />
                    <span>{inlineJsonError}</span>
                  </p>
                ) : (
                  <p className="text-xs text-muted-foreground">
                    Supports <code className="font-mono">s3:*</code> bucket actions and{' '}
                    <code className="font-mono">admin:*</code> / <code className="font-mono">admin:stats</code> console actions.
                  </p>
                )}
              </div>
            </TabsContent>
          </Tabs>
        </div>

        <DialogFooter className="px-5 py-3.5 border-t bg-muted/10 shrink-0 sm:justify-between">
          <Button type="button" variant="outline" size="sm" onClick={onClose}>
            Cancel
          </Button>
          <Button
            type="button"
            size="sm"
            onClick={handleSubmit}
            disabled={
              tab === 'template'
                ? !selectedTemplate
                : !inlineName.trim() || Boolean(inlineJsonError)
            }
          >
            Attach policy
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
