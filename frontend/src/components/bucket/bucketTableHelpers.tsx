import { File, FileText, Image, Music, Video } from 'lucide-react'

export function formatSize(bytes: number): string {
  if (!bytes || bytes === 0) return '0 B'
  const k = 1024
  const sizes = ['B', 'KB', 'MB', 'GB', 'TB']
  const i = Math.floor(Math.log(bytes) / Math.log(k))
  return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i]
}

export function formatDate(d?: string): string {
  if (!d) return '—'
  const date = new Date(d)
  if (isNaN(date.getTime())) return '—'
  return date.toLocaleString(undefined, {
    year: 'numeric',
    month: 'short',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
  })
}

export function getFileIcon(key: string) {
  const ext = key.split('.').pop()?.toLowerCase() || ''
  if (['jpg', 'jpeg', 'png', 'gif', 'webp', 'svg', 'bmp', 'ico'].includes(ext))
    return <Image className="w-4 h-4 text-pink-500" />
  if (['mp3', 'wav', 'flac', 'ogg', 'aac', 'm4a'].includes(ext))
    return <Music className="w-4 h-4 text-violet-500" />
  if (['mp4', 'webm', 'ogg', 'mov', 'avi', 'mkv'].includes(ext))
    return <Video className="w-4 h-4 text-amber-500" />
  if (ext === 'pdf') return <FileText className="w-4 h-4 text-red-500" />
  if (['txt', 'md', 'json', 'csv', 'xml', 'yml', 'yaml', 'log', 'sh', 'py', 'js', 'ts', 'jsx', 'tsx', 'go', 'rs', 'sql'].includes(ext))
    return <FileText className="w-4 h-4 text-sky-500" />
  return <File className="w-4 h-4 text-slate-400" />
}

export function isPreviewable(key: string): boolean {
  const ext = key.split('.').pop()?.toLowerCase() || ''
  return [
    'jpg', 'jpeg', 'png', 'gif', 'webp', 'svg', 'bmp', 'ico',
    'mp3', 'wav', 'flac', 'ogg', 'aac', 'm4a',
    'mp4', 'webm', 'mov',
    'pdf',
    'txt', 'md', 'json', 'csv', 'xml', 'log', 'yaml', 'yml',
    'html', 'css', 'js', 'ts', 'jsx', 'tsx', 'py', 'go', 'sh', 'sql', 'rs',
  ].includes(ext)
}

export function getDisplayName(key: string, prefix: string) {
  const relative = key.startsWith(prefix) ? key.slice(prefix.length) : key
  return relative.split('/').filter(Boolean).at(-1) || relative
}
