import { useCallback, useEffect, useRef, useState } from 'react'
import { fetchWsTicketOrToken, getAuditStreamWsUrl } from '../lib/utils'

const API_BASE = import.meta.env.VITE_API_BASE ?? '/api'
export const AUDIT_PAGE_LIMIT = 50

export interface AuditLogEntry {
  id: string
  timestamp: string
  username: string
  action: string
  resource: string
  result: string
  ip: string
}

function normaliseDB(r: any): AuditLogEntry {
  return {
    id: String(r.ID ?? r.id ?? Math.random()),
    timestamp: r.Timestamp || r.timestamp || '',
    username: r.Username || r.username || 'anonymous',
    action: r.Action || r.action || '',
    resource: r.Resource || r.resource || '',
    result: r.Result || r.result || '',
    ip: r.IP || r.ip || '',
  }
}

function normaliseWS(r: any): AuditLogEntry {
  return {
    id: `ws-${Date.now()}-${Math.random()}`,
    timestamp: r.timestamp || r.Timestamp || '',
    username: r.user || r.username || r.Username || 'anonymous',
    action: r.action || r.Action || '',
    resource: r.resource || r.Resource || '',
    result: r.result || r.Result || r.status || r.Status || '',
    ip: r.ip || r.IP || '',
  }
}

export function useAuditLogs(
  authFetch: (url: string, init?: RequestInit) => Promise<Response>,
  token: string,
) {
  const [logs, setLogs] = useState<AuditLogEntry[]>([])
  const [loading, setLoading] = useState(false)
  const [wsConnected, setWsConnected] = useState(false)
  const [offset, setOffset] = useState(0)
  const [hasMore, setHasMore] = useState(true)
  const wsRef = useRef<WebSocket | null>(null)

  const fetchLogs = useCallback(
    async (off = 0) => {
      setLoading(true)
      try {
        const res = await authFetch(
          `${API_BASE}/admin/audit-logs?limit=${AUDIT_PAGE_LIMIT}&offset=${off}`,
        )
        if (res.ok) {
          const data: any[] = (await res.json()) || []
          const normalised = data.map(normaliseDB)
          setLogs((prev) => (off === 0 ? normalised : [...prev, ...normalised]))
          setHasMore(data.length === AUDIT_PAGE_LIMIT)
          setOffset(off)
        }
      } finally {
        setLoading(false)
      }
    },
    [authFetch],
  )

  useEffect(() => {
    void fetchLogs(0)
    let ws: WebSocket
    let reconnectTimer: ReturnType<typeof setTimeout>
    let isDisposed = false

    async function connect() {
      const { credential, useTicket } = await fetchWsTicketOrToken(authFetch, token)
      if (isDisposed || !credential) return
      ws = new WebSocket(getAuditStreamWsUrl(credential, useTicket))
      wsRef.current = ws
      ws.onopen = () => setWsConnected(true)
      ws.onclose = () => {
        setWsConnected(false)
        if (!isDisposed) reconnectTimer = setTimeout(connect, 3000)
      }
      ws.onerror = () => ws.close()
      ws.onmessage = (e) => {
        try {
          const entry = JSON.parse(e.data)
          setLogs((prev) => [normaliseWS(entry), ...prev].slice(0, 500))
        } catch {}
      }
    }

    void connect()
    return () => {
      isDisposed = true
      clearTimeout(reconnectTimer)
      wsRef.current?.close()
    }
  }, [fetchLogs, authFetch, token])

  return { logs, loading, wsConnected, offset, hasMore, fetchLogs }
}
