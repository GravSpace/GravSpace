// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest'
import {
  resetGDriveSyncNotificationState,
  useGDriveSync,
} from '../components/gdrive/useGDriveSync'

const { toastMock, wsListeners } = vi.hoisted(() => ({
  toastMock: {
    info: vi.fn(),
    success: vi.fn(),
    warning: vi.fn(),
    error: vi.fn(),
  },
  wsListeners: new Set<(msg: { event: string; data: unknown; timestamp: string }) => void>(),
}))

vi.mock('sonner', () => ({
  toast: toastMock,
}))

vi.mock('../hooks/useFederationStream', () => ({
  useFederationStream: ({
    onEvent,
  }: {
    onEvent?: (msg: { event: string; data: unknown; timestamp: string }) => void
  }) => {
    if (onEvent) {
      wsListeners.clear()
      wsListeners.add(onEvent)
    }
    return { isConnected: true, lastEvent: null }
  },
}))

function SyncHarness({
  authFetch,
  onSyncCompleted,
}: {
  authFetch: (url: string, init?: RequestInit) => Promise<Response>
  onSyncCompleted: () => void
}) {
  const { syncingDrive, syncDrive } = useGDriveSync({
    apiBase: '/api',
    authFetch,
    onSyncCompleted,
  })
  return (
    <div>
      <span data-testid="sync-status">{syncingDrive ? 'running' : 'idle'}</span>
      <button type="button" onClick={() => void syncDrive()} disabled={syncingDrive}>
        Sync Drive
      </button>
    </div>
  )
}

describe('useGDriveSync async background sync', () => {
  beforeEach(() => {
    resetGDriveSyncNotificationState()
    wsListeners.clear()
    toastMock.info.mockReset()
    toastMock.success.mockReset()
    toastMock.warning.mockReset()
    toastMock.error.mockReset()
  })

  afterEach(() => {
    cleanup()
    vi.useRealTimers()
  })

  test('dispatches 202 async job and notifies once on WebSocket completion', async () => {
    const onSyncCompleted = vi.fn()
    const authFetch = vi.fn(async (url: string, init?: RequestInit) => {
      if (url === '/api/admin/gdrive/sync/status') {
        return new Response(
          JSON.stringify({ status: 'idle', started_at: null, finished_at: null, summary: null, error: null }),
          { status: 200 },
        )
      }
      if (url === '/api/admin/gdrive/sync' && init?.method === 'POST') {
        return new Response(
          JSON.stringify({
            mode: 'async_job',
            already_running: false,
            status: 'running',
            started_at: '2026-12-10T05:00:00Z',
          }),
          { status: 202 },
        )
      }
      return new Response('not found', { status: 404 })
    })

    render(<SyncHarness authFetch={authFetch} onSyncCompleted={onSyncCompleted} />)
    fireEvent.click(screen.getByRole('button', { name: 'Sync Drive' }))

    await waitFor(() => {
      expect(screen.getByTestId('sync-status').textContent).toBe('running')
    })
    expect(toastMock.info).toHaveBeenCalledWith(
      'Sync Drive started in the background. You will be notified when it finishes.',
    )

    const completedPayload = {
      event: 'gdrive_sync_updated',
      timestamp: '2026-12-10T05:01:00Z',
      data: {
        status: 'completed',
        started_at: '2026-12-10T05:00:00Z',
        finished_at: '2026-12-10T05:01:00Z',
        summary: {
          accounts_synced: 2,
          files_upserted: 45,
          files_pruned: 3,
          folders_deduplicated: 1,
          errors: [],
        },
        error: null,
      },
    }

    act(() => {
      for (const listener of wsListeners) {
        listener(completedPayload)
        listener(completedPayload)
      }
    })

    await waitFor(() => {
      expect(screen.getByTestId('sync-status').textContent).toBe('idle')
    })
    expect(toastMock.success).toHaveBeenCalledTimes(1)
    expect(toastMock.success).toHaveBeenCalledWith(
      'Sync Drive complete: 2 accounts, 45 indexed, 3 pruned, 1 duplicate folders merged.',
    )
    expect(onSyncCompleted).toHaveBeenCalled()
  })

  test('shows error toast when WebSocket reports failed sync', async () => {
    const onSyncCompleted = vi.fn()
    const authFetch = vi.fn(async () => {
      return new Response(
        JSON.stringify({ status: 'running', started_at: '2026-12-10T05:00:00Z', finished_at: null, summary: null, error: null }),
        { status: 200 },
      )
    })

    render(<SyncHarness authFetch={authFetch} onSyncCompleted={onSyncCompleted} />)

    await waitFor(() => {
      expect(screen.getByTestId('sync-status').textContent).toBe('running')
    })

    act(() => {
      for (const listener of wsListeners) {
        listener({
          event: 'gdrive_sync_updated',
          timestamp: '2026-12-10T05:02:00Z',
          data: {
            status: 'failed',
            started_at: '2026-12-10T05:00:00Z',
            finished_at: '2026-12-10T05:02:00Z',
            summary: null,
            error: 'OAuth token revoked',
          },
        })
      }
    })

    await waitFor(() => {
      expect(screen.getByTestId('sync-status').textContent).toBe('idle')
    })
    expect(toastMock.error).toHaveBeenCalledWith('Sync Drive failed: OAuth token revoked')
    expect(onSyncCompleted).not.toHaveBeenCalled()
  })
})
