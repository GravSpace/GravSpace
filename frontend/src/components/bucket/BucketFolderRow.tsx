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
import { TONAL_CHIP } from './bucketBadgeStyles'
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
    <TableRow className={`group hover:bg-accent/30 transition-colors ${selected ? 'bg-[#4FB8B2]/10 dark:bg-[#4FB8B2]/12' : ''}`}>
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
      <TableCell onClick={() => onNavigate(prefix)} className="cursor-pointer py-2.5">
        <div className="flex items-center flex-wrap gap-2">
          <div className="h-9 w-9 flex items-center justify-center rounded-xl bg-amber-500/12 text-amber-600 dark:bg-amber-400/15 dark:text-amber-300 shrink-0 transition-colors group-hover:bg-amber-500/18">
            <Folder className="w-4 h-4" />
          </div>
          <span className="font-semibold text-[13.5px] text-foreground">{folderName}/</span>
          <FolderFederationBadge
            currentBucket={bucketName}
            folderPrefix={prefix}
            shares={shares}
            inboundShares={inboundShares}
            gdriveShares={gdriveShares}
            onDismissInbound={onDismissInbound}
          />
          {isPublicFolder && (
            <Badge variant="outline" className={TONAL_CHIP.public}>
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
              className="h-8 w-8 rounded-full sm:opacity-0 sm:group-hover:opacity-100 focus-visible:opacity-100 transition-opacity"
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
