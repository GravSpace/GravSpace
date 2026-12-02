import { Button } from '../ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '../ui/dialog'
import { Input } from '../ui/input'
import { Label } from '../ui/label'

interface Props {
  open: boolean
  onOpenChange: (open: boolean) => void
  bucketName: string
  onBucketNameChange: (val: string) => void
  creating: boolean
  onSubmit: () => void
}

export function CreateBucketDialog({
  open,
  onOpenChange,
  bucketName,
  onBucketNameChange,
  creating,
  onSubmit,
}: Props) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Provision New Bucket</DialogTitle>
          <DialogDescription>
            Create a new S3-compatible object storage container.
          </DialogDescription>
        </DialogHeader>
        <div className="space-y-4 py-4">
          <div className="space-y-2">
            <Label htmlFor="bucket-name">Bucket Name</Label>
            <Input
              id="bucket-name"
              value={bucketName}
              onChange={(e) => onBucketNameChange(e.target.value)}
              placeholder="e.g. my-storage-bucket"
              onKeyDown={(e) => e.key === 'Enter' && onSubmit()}
              autoFocus
              className="h-10"
            />
            <p className="text-[10px] text-muted-foreground">
              Lowercase letters, numbers, and hyphens only. 3–63 characters.
            </p>
          </div>
          <div className="flex justify-end gap-3 mt-4">
            <Button variant="outline" onClick={() => onOpenChange(false)}>
              Cancel
            </Button>
            <Button onClick={onSubmit} disabled={!bucketName.trim() || creating}>
              {creating ? 'Provisioning...' : 'Create Bucket'}
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  )
}
