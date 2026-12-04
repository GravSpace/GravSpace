import { ShieldCheck, CheckCircle2, XCircle, Clock } from 'lucide-react'
import { Badge } from '../ui/badge'
import { Button } from '../ui/button'
import { type AccessRequest, type RequestStatus, getEnvTheme } from './vaultTypes'

interface AccessRequestRowProps {
  request: AccessRequest
  isBusy: boolean
  onApprove: (id: string, durationMinutes: number) => void
  onReject: (id: string) => void
}

function renderStatusBadge(status: RequestStatus, grantedUntil?: string) {
  if (status === 'approved') {
    const isExpired = grantedUntil ? new Date(grantedUntil).getTime() < Date.now() : false
    if (isExpired) {
      return (
        <Badge variant="outline" className="text-[10px] bg-slate-500/10 text-slate-500 border-slate-500/20">
          Expired
        </Badge>
      )
    }
    return (
      <Badge className="text-[10px] bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 border-emerald-500/20 gap-1 font-semibold">
        <CheckCircle2 className="w-3 h-3" /> Approved
      </Badge>
    )
  }
  if (status === 'pending') {
    return (
      <Badge className="text-[10px] bg-amber-500/10 text-amber-600 dark:text-amber-400 border-amber-500/20 gap-1 font-semibold">
        <Clock className="w-3 h-3" /> Pending Review
      </Badge>
    )
  }
  if (status === 'rejected') {
    return (
      <Badge variant="outline" className="text-[10px] bg-rose-500/10 text-rose-600 dark:text-rose-400 border-rose-500/20 gap-1">
        <XCircle className="w-3 h-3" /> Rejected
      </Badge>
    )
  }
  return (
    <Badge variant="outline" className="text-[10px]">
      {status}
    </Badge>
  )
}

export function AccessRequestRow({ request: r, isBusy, onApprove, onReject }: AccessRequestRowProps) {
  const envTheme = getEnvTheme(r.environment)
  const isPending = r.status === 'pending'

  return (
    <tr className="hover:bg-muted/20 transition-colors">
      <td className="py-3 px-4">
        <div className="flex items-center gap-2">
          <div className="w-7 h-7 rounded-full bg-muted border border-border text-foreground flex items-center justify-center font-semibold text-[11px]">
            {r.requester.charAt(0).toUpperCase()}
          </div>
          <div>
            <span className="font-semibold text-foreground block">{r.requester}</span>
            <span className="text-[10px] text-muted-foreground font-mono tabular-nums">{r.created_at.slice(0, 16)}</span>
          </div>
        </div>
      </td>

      <td className="py-3 px-4 font-mono font-medium text-foreground">
        {r.secret_name ? (
          <span className="text-primary font-semibold">{r.secret_name}</span>
        ) : (
          <span className="text-muted-foreground italic">Environment Wide</span>
        )}
      </td>

      <td className="py-3 px-4">
        <Badge variant="outline" className={`text-[10px] font-medium ${envTheme.badge}`}>
          <span className={`w-1.5 h-1.5 rounded-full ${envTheme.dot} mr-1 inline-block`} />
          {r.environment}
        </Badge>
      </td>

      <td className="py-3 px-4 max-w-xs">
        <span className="font-semibold text-[11px] text-foreground flex items-center gap-1 tabular-nums">
          <Clock className="w-3 h-3 text-muted-foreground" />
          {r.requested_duration_minutes} Minutes
        </span>
        <p className="text-[11px] text-muted-foreground truncate mt-0.5" title={r.justification}>
          {r.justification}
        </p>
      </td>

      <td className="py-3 px-4">
        {renderStatusBadge(r.status, r.access_granted_until)}
        {r.access_granted_until && (
          <span className="block text-[10px] text-muted-foreground font-mono mt-0.5 tabular-nums">
            Until: {r.access_granted_until.slice(11, 16)} UTC
          </span>
        )}
      </td>

      <td className="py-3 px-4 text-right">
        {isPending ? (
          <div className="flex items-center justify-end gap-1.5">
            <Button
              size="sm"
              variant="outline"
              onClick={() => onReject(r.id)}
              disabled={isBusy}
              className="h-7 text-[11px] text-rose-600 dark:text-rose-400 hover:bg-rose-500/10 border-rose-500/20"
            >
              Reject
            </Button>
            <Button
              size="sm"
              onClick={() => onApprove(r.id, r.requested_duration_minutes)}
              disabled={isBusy}
              className="h-7 text-[11px] bg-emerald-600 hover:bg-emerald-700 text-white gap-1"
            >
              <ShieldCheck className="w-3 h-3" /> Approve
            </Button>
          </div>
        ) : (
          <span className="text-[10px] text-muted-foreground italic">Reviewed</span>
        )}
      </td>
    </tr>
  )
}
