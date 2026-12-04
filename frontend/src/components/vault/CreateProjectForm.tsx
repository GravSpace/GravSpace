import { useState } from 'react'
import { Folder, Plus, Bot, Smartphone, Globe, Server, Cpu, Shield, Box } from 'lucide-react'
import { Button } from '../ui/button'
import { Input } from '../ui/input'
import { Label } from '../ui/label'
import { toast } from 'sonner'

export const PROJECT_COLOR_OPTIONS = [
  { key: 'teal', label: 'Teal', dot: 'bg-[#4FB8B2]' },
  { key: 'sky', label: 'Sky', dot: 'bg-sky-500' },
  { key: 'emerald', label: 'Emerald', dot: 'bg-emerald-500' },
  { key: 'amber', label: 'Amber', dot: 'bg-amber-500' },
  { key: 'rose', label: 'Rose', dot: 'bg-rose-500' },
  { key: 'cyan', label: 'Cyan', dot: 'bg-cyan-500' },
  { key: 'orange', label: 'Orange', dot: 'bg-orange-500' },
]

export const PROJECT_ICON_OPTIONS = [
  { key: 'folder', icon: Folder, label: 'Folder' },
  { key: 'bot', icon: Bot, label: 'Bot' },
  { key: 'smartphone', icon: Smartphone, label: 'Mobile' },
  { key: 'globe', icon: Globe, label: 'Web' },
  { key: 'server', icon: Server, label: 'Server' },
  { key: 'cpu', icon: Cpu, label: 'AI/Chip' },
  { key: 'shield', icon: Shield, label: 'Security' },
  { key: 'box', icon: Box, label: 'Package' },
]

interface CreateProjectFormProps {
  apiBase: string
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  onCancel: () => void
  onCreated: () => void
}

export function CreateProjectForm({ apiBase, authFetch, onCancel, onCreated }: CreateProjectFormProps) {
  const [name, setName] = useState('')
  const [slug, setSlug] = useState('')
  const [description, setDescription] = useState('')
  const [color, setColor] = useState('teal')
  const [icon, setIcon] = useState('folder')
  const [submitting, setSubmitting] = useState(false)

  function handleNameChange(val: string) {
    setName(val)
    const generated = val
      .toLowerCase()
      .replace(/[^a-z0-9]/g, '-')
      .replace(/-+/g, '-')
      .replace(/^-|-$/g, '')
    setSlug(generated)
  }

  async function handleCreate(e: React.FormEvent) {
    e.preventDefault()
    if (!name.trim()) {
      toast.error('Project name is required')
      return
    }
    setSubmitting(true)
    try {
      const res = await authFetch(`${apiBase}/admin/vault/projects`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          name: name.trim(),
          slug: slug.trim() || undefined,
          description: description.trim() || undefined,
          color,
          icon,
        }),
      })
      if (!res.ok) {
        const data = await res.json().catch(() => ({}))
        throw new Error(data.message || 'Failed to create project')
      }
      toast.success(`Project "${name}" created`)
      onCreated()
    } catch (err: any) {
      toast.error(err.message || 'Error creating project')
    } finally {
      setSubmitting(false)
    }
  }

  return (
    <form onSubmit={handleCreate} className="space-y-3.5 text-xs">
      <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <div className="space-y-1">
          <Label className="text-xs font-semibold">
            Project Name <span className="text-rose-500">*</span>
          </Label>
          <Input
            value={name}
            onChange={(e) => handleNameChange(e.target.value)}
            placeholder="e.g. Example Mobile"
            className="h-8 text-xs font-medium"
            required
            autoFocus
          />
        </div>

        <div className="space-y-1">
          <Label className="text-xs font-semibold">Project Identifier (Slug)</Label>
          <Input
            value={slug}
            onChange={(e) => setSlug(e.target.value)}
            placeholder="example"
            className="h-8 font-mono text-xs"
          />
        </div>
      </div>

      <div className="space-y-1">
        <Label className="text-xs font-semibold">Description (Optional)</Label>
        <Input
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          placeholder="Short description of this project scope..."
          className="h-8 text-xs"
        />
      </div>

      <div className="space-y-1.5">
        <Label className="text-[11px] font-semibold text-muted-foreground">Badge Color Theme</Label>
        <div className="flex items-center gap-2">
          {PROJECT_COLOR_OPTIONS.map((c) => (
            <button
              key={c.key}
              type="button"
              onClick={() => setColor(c.key)}
              className={`w-6 h-6 rounded-full ${c.dot} border transition-opacity cursor-pointer ${
                color === c.key ? 'ring-2 ring-primary ring-offset-1 shadow-xs' : 'opacity-70 hover:opacity-100'
              }`}
              title={c.label}
              aria-label={`Color ${c.label}`}
            />
          ))}
        </div>
      </div>

      <div className="space-y-1.5">
        <Label className="text-[11px] font-semibold text-muted-foreground">Project Icon</Label>
        <div className="grid grid-cols-4 sm:grid-cols-8 gap-1.5">
          {PROJECT_ICON_OPTIONS.map((item) => {
            const IconComp = item.icon
            const isSelected = icon === item.key
            return (
              <button
                key={item.key}
                type="button"
                onClick={() => setIcon(item.key)}
                className={`p-2 rounded-lg border text-center flex flex-col items-center gap-1 transition-colors cursor-pointer ${
                  isSelected
                    ? 'bg-primary/10 border-primary text-primary font-semibold'
                    : 'bg-muted/30 border-border/60 hover:bg-muted/60 text-muted-foreground hover:text-foreground'
                }`}
              >
                <IconComp className="w-3.5 h-3.5" />
                <span className="text-[9px] truncate w-full">{item.label}</span>
              </button>
            )
          })}
        </div>
      </div>

      <div className="pt-2 flex justify-end gap-2 border-t border-border/50">
        <Button type="button" variant="outline" size="sm" onClick={onCancel} className="h-8 text-xs">
          Cancel
        </Button>
        <Button type="submit" size="sm" disabled={submitting} className="h-8 text-xs gap-1.5 font-semibold">
          <Plus className="w-3.5 h-3.5" />
          {submitting ? 'Creating...' : 'Create Project'}
        </Button>
      </div>
    </form>
  )
}
