import { useEffect, useMemo, useState } from 'react'
import { Shield, XCircle } from 'lucide-react'
import { toast } from 'sonner'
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
import { AttachTemplatePreview } from './AttachTemplatePreview'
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
            <Shield className="w-4 h-4 text-[#4FB8B2]" />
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
                <AttachTemplatePreview
                  selectedPolicy={selectedPolicy}
                  formattedJson={formattedJson}
                  copied={copied}
                  onCopy={handleCopyPreview}
                />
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
                  <Button type="button" variant="ghost" size="sm" className="h-7 px-2 text-xs" onClick={handleFormatInline}>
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
            disabled={tab === 'template' ? !selectedTemplate : !inlineName.trim() || Boolean(inlineJsonError)}
          >
            Attach policy
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
