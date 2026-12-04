import { Folder, Trash2, MoreHorizontal, Network, UploadCloud } from 'lucide-react'
import { TableCell, TableRow } from '../ui/table'
import { Button } from '../ui/button'
import { Checkbox } from '../ui/checkbox'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '../ui/dropdown-menu'
import { Badge } from '../ui/badge'
import { FolderFederationBadge } from './FederationBadge'
import type { CrossServerShare } from '../federation/federationTypes'
import type { GDriveBucketShare } from '../gdrive/gdriveTypes'
import type { InboundFederationBinding } from './federationBadgeTypes'

interface FolderRowProps {
  bucketName: string
  prefix: string
  currentPrefix: string
  selected: boolean
  isPublicFolder: boolean
  shares?: CrossServerShare[]
  inboundShares?: InboundFederationBinding[]
  gdriveShares?: GDriveBucketShare[]
  onDismissInbound?: (id: number) => void
  onToggleSelect: (key: string) => void
  onNavigate: (prefix: string) => void
  onTogglePublic: (prefix: string) => void
  onViewFederation: () => void
  onShareToGDrive?: (prefix: string) => void
  onDelete: (key: string) => void
}

export function FolderRow({
  bucketName,
  prefix,
  currentPrefix,
  selected,
  isPublicFolder,
  shares,
  inboundShares,
  gdriveShares,
  onDismissInbound,
  onToggleSelect,
  onNavigate,
  onTogglePublic,
  onViewFederation,
  onShareToGDrive,
  onDelete,
}: FolderRowProps) {
  const folderName = prefix.replace(currentPrefix, '').replace(/\/$/, '')

  return (
    <TableRow className={`group hover:bg-muted/30 transition-colors ${selected ? 'bg-primary/10 dark:bg-primary/15' : ''}`}>
      <TableCell
        onClick={(e) => {
          e.stopPropagation()
          onToggleSelect(prefix)
        }}
        className="w-10 px-3 cursor-pointer select-none"
      >
        <div className="flex items-center justify-center pointer-events-none">
          <Checkbox checked={selected} tabIndex={-1} aria-label={`Select folder ${folderName}`} />
        </div>
      </TableCell>
      <TableCell onClick={() => onNavigate(prefix)} className="cursor-pointer">
        <div className="flex items-center gap-2.5">
          <div className="h-8 w-8 flex items-center justify-center rounded-lg bg-amber-500/10">
            <Folder className="w-4 h-4 text-amber-500" />
          </div>
          <span className="font-medium text-sm">{folderName}/</span>
          <FolderFederationBadge
            currentBucket={bucketName}
            folderPrefix={prefix}
            shares={shares}
            inboundShares={inboundShares}
            gdriveShares={gdriveShares}
            onDismissInbound={onDismissInbound}
          />
          {isPublicFolder && (
            <Badge className="text-[10px] h-4 px-1.5 bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 hover:bg-emerald-500/10 border-0">
              Public
            </Badge>
          )}
        </div>
      </TableCell>
      <TableCell className="text-right text-xs text-muted-foreground hidden md:table-cell">—</TableCell>
      <TableCell className="text-xs text-muted-foreground hidden lg:table-cell">—</TableCell>
      <TableCell className="text-right" onClick={(e) => e.stopPropagation()}>
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button
              variant="ghost"
              size="icon"
              aria-label={`Folder actions for ${folderName}`}
              className="h-8 w-8 sm:opacity-0 sm:group-hover:opacity-100 focus-visible:opacity-100 transition-opacity"
            >
              <MoreHorizontal className="w-4 h-4" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="w-52">
            <DropdownMenuItem onClick={() => onTogglePublic(prefix)}>
              {isPublicFolder ? 'Make Private' : 'Make Public'}
            </DropdownMenuItem>
            <DropdownMenuItem onClick={onViewFederation}>
              <Network className="w-4 h-4 mr-2 text-[#4FB8B2]" /> View in Federation & Sync
            </DropdownMenuItem>
            {onShareToGDrive && (
              <DropdownMenuItem onClick={() => onShareToGDrive(prefix)}>
                <UploadCloud className="w-4 h-4 mr-2" /> Share Folder to gDrive
              </DropdownMenuItem>
            )}
            <DropdownMenuSeparator />
            <DropdownMenuItem onClick={() => onDelete(prefix)} className="text-destructive focus:text-destructive">
              <Trash2 className="w-4 h-4 mr-2" /> Delete Folder
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </TableCell>
    </TableRow>
  )
}
